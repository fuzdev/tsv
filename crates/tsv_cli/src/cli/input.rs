use std::fs;
use std::io::{self, Read as _};
use std::path::Path;
use std::str::FromStr;
use tsv_ts::__private::Reading;

/// Input source for parsing or formatting (just the content string)
#[derive(Debug)]
pub struct Input(String);

impl Input {
    pub fn content(&self) -> &str {
        &self.0
    }

    /// Read from file path
    pub fn from_file(path: &str) -> Result<Self, String> {
        let content = fs::read_to_string(path).map_err(|e| {
            // the `<path>: detail` shape every other path diagnostic takes, with no
            // quotes of its own: a name `quote_path` quotes would otherwise read `'"…"'`
            format!("Error reading file {}: {e}", tsv_discover::quote_path(path))
        })?;
        Ok(Input(content))
    }

    /// Read from stdin
    pub fn from_stdin() -> Result<Self, String> {
        read_stdin_to_string()
            .map(Input)
            .map_err(|e| format!("Error reading from stdin: {e}"))
    }

    /// Direct string content
    pub fn from_content(content: String) -> Self {
        Input(content)
    }
}

/// Read stdin to EOF as strict UTF-8, waiting out `WouldBlock` the way
/// `cli::out::write_or_stop` does. Whether fd 0 blocks belongs to the open file
/// description this process shares with its parent, and a Node parent that opens its
/// own piped `process.stdin` flips it to non-blocking under the child — where
/// `read_to_string` answers the first momentarily empty pipe with `EAGAIN`, reporting
/// a slow writer as a read error. Any other error, and invalid UTF-8, stay errors; the
/// UTF-8 one keeps `read_to_string`'s own wording, which `cli.js` mirrors.
fn read_stdin_to_string() -> io::Result<String> {
    use crate::cli::out::{WOULD_BLOCK_MAX_WAIT, WOULD_BLOCK_MIN_WAIT};
    let mut stdin = io::stdin().lock();
    let mut bytes = Vec::new();
    let mut chunk = vec![0_u8; 64 * 1024];
    let mut wait = WOULD_BLOCK_MIN_WAIT;
    loop {
        match stdin.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                wait = WOULD_BLOCK_MIN_WAIT;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(wait);
                wait = (wait * 2).min(WOULD_BLOCK_MAX_WAIT);
            }
            Err(e) => return Err(e),
        }
    }
    String::from_utf8(bytes).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )
    })
}

/// Parser/formatter type, one per language. [`ParserType::TypeScript`] is JS's too: which of the
/// two it reads is a [`Dialect`](tsv_ts::Dialect), carried beside it in a [`SourceReading`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParserType {
    Svelte,
    TypeScript,
    Css,
}

impl ParserType {
    /// Canonical lowercase name — the language's `--parser` value and its
    /// `tsv_debug` sidecar tool key.
    pub const fn name(self) -> &'static str {
        match self {
            ParserType::Svelte => "svelte",
            ParserType::TypeScript => "typescript",
            ParserType::Css => "css",
        }
    }

    /// The parser a path's extension picks, read without regard to ASCII case as
    /// `tsv_discover::is_formattable` reads it (`App.SVELTE` is a Svelte file): `.svelte`,
    /// `.css`, and TypeScript for everything else, JS included — the dispatch has no unknown
    /// arm, which is why a named file is held to the extension check first.
    ///
    /// Private: a caller with a path takes [`SourceReading::from_path`], which holds this.
    fn from_extension(path: &Path) -> Self {
        if has_extension_ignoring_case(path, "svelte") {
            ParserType::Svelte
        } else if has_extension_ignoring_case(path, "css") {
            ParserType::Css
        } else {
            ParserType::TypeScript
        }
    }
}

/// Whether `path`'s extension is `ext`, ignoring ASCII case — read by `Path::extension`,
/// the one reading every dispatch takes (`tsv_discover::is_formattable`,
/// `tsv_ts::Goal::from_extension`), so a bare dotfile like `.svelte` is a stem with no
/// extension here as it is there.
fn has_extension_ignoring_case(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(ext))
}

/// How a source is read: its parser, and for TypeScript's the goal and the dialect too.
///
/// One value, because a path's extension settles all three: a caller that took the parser
/// alone would read a `.js` file as TypeScript.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceReading {
    pub parser: ParserType,
    /// The goal and dialect, which only [`ParserType::TypeScript`] reads. The default on the
    /// other two.
    pub reading: Reading,
}

impl SourceReading {
    /// What a path's extension settles: the parser, `.mjs` and `.mts` as modules
    /// (`tsv_ts::Goal::from_extension`), and JS for `.js`, `.mjs` and `.cjs`
    /// (`tsv_ts::Dialect::from_extension`), each without regard to ASCII case. `tsv format <path>`
    /// and `tsv parse <path>` read a file as this says; `cli.js` mirrors it.
    ///
    /// An extension that names nothing is read as TypeScript, the last arm of the dispatch.
    #[must_use]
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        let parser = ParserType::from_extension(path);
        let reading = match parser {
            ParserType::TypeScript => Reading::from_extension(path),
            ParserType::Svelte | ParserType::Css => Reading::default(),
        };
        Self { parser, reading }
    }

    /// A file whose parser the caller named: the parser and the dialect are what was named,
    /// whatever the extension. The goal, which `--parser` says nothing about, stays the
    /// extension's.
    fn from_path_as(path: &str, named: NamedParser) -> Self {
        let mut source = Self::from(named);
        if source.parser == ParserType::TypeScript {
            source.reading.goal = tsv_ts::Goal::from_extension(path);
        }
        source
    }

    /// The same source with no goal named, so a TypeScript or JS one is parsed as a module and
    /// retried as a script whatever its extension.
    #[must_use]
    pub const fn with_unset_goal(mut self) -> Self {
        self.reading.goal = None;
        self
    }

    /// The options that make `tsv_ts`'s format read the source this way.
    #[must_use]
    pub const fn format_options(self) -> tsv_ts::FormatOptions {
        let options = tsv_ts::FormatOptions::new().dialect(self.reading.dialect);
        match self.reading.goal {
            Some(goal) => options.goal(goal),
            None => options,
        }
    }
}

/// A source with no path: no goal named, and TypeScript.
impl From<ParserType> for SourceReading {
    fn from(parser: ParserType) -> Self {
        Self {
            parser,
            reading: Reading::default(),
        }
    }
}

/// What a `--parser` names, and so what the source is read as: a language, or `js`, which is the
/// TypeScript parser in its JS dialect.
///
/// Apart from [`ParserType`] so that a command taking the flag gets the two together, through
/// [`SourceReading`]'s `From`: one that took the parser alone would read `--parser js` as
/// TypeScript. `cli.js` restates it as `NAMED_PARSERS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedParser {
    Svelte,
    TypeScript,
    Js,
    Css,
}

/// A source with no path, read as `--parser` says: no goal named.
impl From<NamedParser> for SourceReading {
    fn from(named: NamedParser) -> Self {
        let (parser, reading) = match named {
            NamedParser::Svelte => (ParserType::Svelte, Reading::default()),
            NamedParser::TypeScript => (ParserType::TypeScript, Reading::ts(None)),
            NamedParser::Js => (ParserType::TypeScript, Reading::js(None)),
            NamedParser::Css => (ParserType::Css, Reading::default()),
        };
        Self { parser, reading }
    }
}

impl FromStr for NamedParser {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "svelte" => Ok(NamedParser::Svelte),
            "typescript" | "ts" => Ok(NamedParser::TypeScript),
            "js" => Ok(NamedParser::Js),
            "css" => Ok(NamedParser::Css),
            _ => Err(format!(
                "Unknown parser type: '{s}'. Valid types: svelte, typescript, js, css"
            )),
        }
    }
}

/// Shared input arguments for commands that accept a file path, `--content`, or `--stdin`.
///
/// Each command declares the four argh fields on its own struct and assembles an
/// `InputArgs` to call [`InputArgs::resolve`] — or [`InputArgs::resolve_with_source_type`]
/// where the command also takes `--source-type` (`tsv parse`, `tsv format --content`), which
/// grades that flag against the parser ahead of the read.
/// argh has no struct-flattening attribute, so the field declarations are repeated per command.
#[derive(Debug)]
pub struct InputArgs {
    pub content: Option<String>,
    pub stdin: bool,
    pub parser: Option<NamedParser>,
    pub file: Option<String>,
}

/// What [`InputArgs::resolve_with_source_type`] settles: the input, and how it is read. The
/// goal is a `--source-type`'s, else the one a file's extension settles, else `None`, which each
/// command reads its own way (`parse` as `Module`, `format` as the module-then-script
/// fallback).
#[derive(Debug)]
pub struct ResolvedInput {
    pub input: Input,
    pub reading: SourceReading,
}

/// The refusal when no input arm is named — the same line from [`InputArgs::source_reading`]
/// and [`InputArgs::read`], since both walk the arms.
const NO_INPUT: &str = "No input provided. Use a file path, --content, or --stdin";

/// Refuse more than one input arm — any two of a file path, `--content` and `--stdin`, on
/// every command. One input is all a command reads, and naming a second can only mean the
/// caller lost track of one: silently picking a winner would parse or format text the
/// caller did not mean. One sentence for every pairing, so the refusal never depends on
/// which two were given; `cli.js` mirrors it word for word.
///
/// Asked first, ahead of every other argument check: the arms a later check reads
/// (`--content requires --parser`, `--jobs applies to file paths`) are settled only once
/// one input is.
pub(crate) fn refuse_conflicting_inputs(
    content: bool,
    stdin: bool,
    path: bool,
) -> Result<(), String> {
    if usize::from(content) + usize::from(stdin) + usize::from(path) > 1 {
        return Err("--content, --stdin and a file path are exclusive; give one".to_string());
    }
    Ok(())
}

impl InputArgs {
    /// Resolve to an `Input` + `SourceReading`: [`Self::source_reading`], then [`Self::read`].
    ///
    /// Exactly one of `--content`, `--stdin` and the file positional names the input
    /// ([`refuse_conflicting_inputs`]). `--content` and `--stdin` require `--parser`. A file
    /// is read as `--parser` names, whatever its extension, and with none named as its
    /// extension — which must then be one tsv handles. The dispatch behind a path has
    /// no unknown arm (everything that isn't `.svelte` or `.css` is TypeScript or JS), so
    /// without the check `tsv parse README.md` reports a baffling TypeScript syntax
    /// error rather than saying the file is out of scope. Same check, same message, as
    /// `tsv format <file>` (`tsv_discover::unsupported_extension_error`), where it is an
    /// argument error for the same reason.
    pub fn resolve(self) -> Result<(Input, SourceReading), String> {
        let ResolvedInput { input, reading } = self.resolve_with_source_type(None)?;
        Ok((input, reading))
    }

    /// [`Self::resolve`] for a command that also takes `--source-type`: conflicting inputs are
    /// refused first ([`refuse_conflicting_inputs`]), then the flag's value is graded
    /// ([`parse_source_type_arg`]), then the parser is settled and the flag graded against it
    /// ([`check_source_type_language`]), and only then is the input read. The flag wins over
    /// what a file's extension settles.
    /// The order is the point, and it is stated here so neither command restates it: a
    /// `--stdin` this turns away must not first wait on its writer (an open, empty stdin
    /// would hang the refusal), and a file arm's refusal does not turn on whether the file
    /// exists.
    pub(crate) fn resolve_with_source_type(
        self,
        source_type: Option<&str>,
    ) -> Result<ResolvedInput, String> {
        refuse_conflicting_inputs(self.content.is_some(), self.stdin, self.file.is_some())?;
        let goal = parse_source_type_arg(source_type)?;
        let mut reading = self.source_reading()?;
        check_source_type_language(goal, reading.parser)?;
        reading.reading.goal = goal.or(reading.reading.goal);
        Ok(ResolvedInput {
            input: self.read()?,
            reading,
        })
    }

    /// How the arguments say the input is read, decided before anything is read — so
    /// [`Self::resolve_with_source_type`] can grade a flag against it ahead of the read.
    /// Everything about the arguments themselves is graded here: a missing `--parser` on
    /// `--content`/`--stdin`, a directory named as the file, an extension tsv does not
    /// handle, no input at all.
    fn source_reading(&self) -> Result<SourceReading, String> {
        if self.content.is_some() {
            self.parser
                .map(SourceReading::from)
                .ok_or_else(|| "--content requires --parser <svelte|typescript|js|css>".to_string())
        } else if self.stdin {
            self.parser
                .map(SourceReading::from)
                .ok_or_else(|| "--stdin requires --parser <svelte|typescript|js|css>".to_string())
        } else if let Some(path) = &self.file {
            // a directory is refused by name ahead of the parser choice: every command
            // resolving through here reads one file (`tsv parse`, the `tsv_debug` commands),
            // and the read would report `Is a directory` under a message that calls it
            // one. Neutral wording for that reason; `cli.js` mirrors it word for word
            refuse_directory(path)?;
            match self.parser {
                Some(named) => Ok(SourceReading::from_path_as(path, named)),
                None => match tsv_discover::unsupported_extension_error(path) {
                    Some(error) => Err(error),
                    None => Ok(SourceReading::from_path(path)),
                },
            }
        } else {
            Err(NO_INPUT.to_string())
        }
    }

    /// The input itself, from the one arm [`Self::source_reading`] graded the arguments
    /// under — called after it, since this reads without re-grading them.
    fn read(self) -> Result<Input, String> {
        if let Some(content) = self.content {
            Ok(Input::from_content(content))
        } else if self.stdin {
            Input::from_stdin()
        } else if let Some(path) = self.file {
            Input::from_file(&path)
        } else {
            Err(NO_INPUT.to_string())
        }
    }
}

/// Refuse a directory named where one file is expected — by name, ahead of any read,
/// which would report `Is a directory` under a message that calls it one. Neutral
/// wording, since every single-file command asks it (`tsv parse`, `tsv strip`, the
/// `tsv_debug` commands); `cli.js` mirrors it word for word.
pub(crate) fn refuse_directory(path: &str) -> Result<(), String> {
    if fs::metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(format!(
            "{}: is a directory (one file is expected)",
            tsv_discover::quote_path(path)
        ));
    }
    Ok(())
}

/// Parse the `--source-type` argument into a [`tsv_ts::Goal`]. Absent stays
/// **absent** — `module`/`script` map to the goals, and what an unnamed source
/// type means is the caller's to decide: `parse` reads it as `Module` (the wire's
/// `Program.sourceType` is a claim, so one grammar produces it), `format` as the
/// module-then-script fallback. Shared by both.
pub(crate) fn parse_source_type_arg(
    source_type: Option<&str>,
) -> Result<Option<tsv_ts::Goal>, String> {
    match source_type {
        None => Ok(None),
        Some(s) => s
            .parse::<tsv_ts::Goal>()
            .map(Some)
            .map_err(|_| format!("invalid --source-type '{s}' (expected 'script' or 'module')")),
    }
}

/// Refuse a `--source-type` on a language that has no goal. Svelte hard-wires `Module` and CSS
/// has no goal at all, so a caller naming one there asked for something
/// that cannot be honored and must be told — the stance every binding takes
/// (`tsv_wasm`'s `wasm_reading`, `tsv_ffi`'s `ffi_reading`, `tsv_napi`'s `napi_reading`), so the
/// CLI is not the one surface where the flag is silently dropped — the JS mirror
/// (`crates/tsv_wasm/npm/cli.js`, the bin of both npm CLIs) carries the same
/// refusal word for word, so the two shipped `tsv` bins cannot drift. Shared by
/// `parse` and `format`; the flag's *value* is validated ahead of this, so this only asks
/// whether it was named at all.
fn check_source_type_language(
    goal: Option<tsv_ts::Goal>,
    parser_type: ParserType,
) -> Result<(), String> {
    if goal.is_some() && parser_type != ParserType::TypeScript {
        return Err(format!(
            "--source-type is only supported for typescript and js (the {} parser has no source type)",
            parser_type.name()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{InputArgs, NamedParser, ParserType, Reading, SourceReading};
    use tsv_ts::Goal;

    #[test]
    fn a_path_settles_the_parser_the_goal_and_the_dialect() {
        use ParserType::{Css, Svelte, TypeScript};
        let module = Some(Goal::Module);
        for (path, parser, reading) in [
            ("a.js", TypeScript, Reading::js(None)),
            ("a.mjs", TypeScript, Reading::js(module)),
            ("a.cjs", TypeScript, Reading::js(None)),
            ("a.svelte.js", TypeScript, Reading::js(None)),
            ("A.JS", TypeScript, Reading::js(None)),
            ("a.ts", TypeScript, Reading::ts(None)),
            ("a.mts", TypeScript, Reading::ts(module)),
            ("a.cts", TypeScript, Reading::ts(None)),
            ("a.svelte.ts", TypeScript, Reading::ts(None)),
            ("a.svelte", Svelte, Reading::default()),
            ("a.css", Css, Reading::default()),
        ] {
            let of_path = SourceReading::from_path(path);
            assert_eq!(of_path, SourceReading { parser, reading }, "{path}");
            assert_eq!(of_path.with_unset_goal().reading.goal, None, "{path}");
            assert_eq!(
                of_path.with_unset_goal().reading.dialect,
                reading.dialect,
                "{path}"
            );
        }
    }

    /// A named parser settles the parser and the dialect whatever the path, and the goal stays
    /// the extension's.
    #[test]
    fn a_named_parser_is_what_a_path_is_read_as() {
        let module = Some(Goal::Module);
        for (path, goal) in [
            ("no_such_file.js", None),
            ("no_such_file.ts", None),
            ("no_such_file.mjs", module),
            ("no_such_file.mts", module),
            ("no_such_file.svelte", None),
            ("no_such_file.txt", None),
        ] {
            for (named, parser, reading) in [
                (NamedParser::Js, ParserType::TypeScript, Reading::js(goal)),
                (
                    NamedParser::TypeScript,
                    ParserType::TypeScript,
                    Reading::ts(goal),
                ),
                (NamedParser::Svelte, ParserType::Svelte, Reading::default()),
                (NamedParser::Css, ParserType::Css, Reading::default()),
            ] {
                let args = InputArgs {
                    content: None,
                    stdin: false,
                    parser: Some(named),
                    file: Some(path.to_string()),
                };
                assert_eq!(
                    args.source_reading(),
                    Ok(SourceReading { parser, reading }),
                    "{path} as {named:?}"
                );
            }
        }
    }

    #[test]
    fn a_text_with_no_path_is_read_as_the_parser_named() {
        for (value, parser, reading) in [
            ("svelte", ParserType::Svelte, Reading::default()),
            ("typescript", ParserType::TypeScript, Reading::ts(None)),
            ("ts", ParserType::TypeScript, Reading::ts(None)),
            ("js", ParserType::TypeScript, Reading::js(None)),
            ("css", ParserType::Css, Reading::default()),
        ] {
            let content = InputArgs {
                content: Some(String::new()),
                stdin: false,
                parser: value.parse().ok(),
                file: None,
            };
            assert_eq!(
                content.source_reading(),
                Ok(SourceReading { parser, reading }),
                "{value}"
            );
        }
        for value in ["JS", "javascript", "jsx", "mjs", "tsx", ""] {
            assert_eq!(
                value.parse::<NamedParser>(),
                Err(format!(
                    "Unknown parser type: '{value}'. Valid types: svelte, typescript, js, css"
                ))
            );
        }
    }
}
