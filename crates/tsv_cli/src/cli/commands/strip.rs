use crate::cli::input::{
    InputArgs, NamedParser, parse_source_type_arg, refuse_conflicting_inputs, refuse_directory,
};
use crate::cli::out::{exit_with_error, exit_with_parse_error, write_stdout};
use argh::FromArgs;

/// Strip the types from TypeScript, keeping every character's line and column.
///
/// Exit codes: 0 stripped, 1 refused (TypeScript that type blanking cannot erase, such as
/// an enum), 2 a parse error, a read error or a usage error.
///
/// The help `tsv strip --help` prints is `help/strip.txt` (`cli::help_text`), not these
/// doc comments: argh requires a description on every field, but never prints one here.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "strip")]
pub struct StripCommand {
    /// content to strip
    #[argh(option)]
    content: Option<String>,

    /// read from stdin
    #[argh(switch)]
    stdin: bool,

    /// parse goal (unset: module, retried as a script)
    #[argh(option)]
    source_type: Option<String>,

    /// write nothing to stdout
    #[argh(switch)]
    check: bool,

    /// file path (.ts/.mts/.cts)
    #[argh(positional)]
    file: Option<String>,
}

impl StripCommand {
    /// Strip one input. Every argument is graded before anything is read, so a refused
    /// `--stdin` never waits on its writer: more than one input, a path beside
    /// `--source-type`, a directory, an extension the strip does not take, a
    /// `--source-type` naming neither goal.
    pub fn run(self) {
        if let Err(e) =
            refuse_conflicting_inputs(self.content.is_some(), self.stdin, self.file.is_some())
        {
            exit_with_error(2, format_args!("Error: {e}"));
        }
        if let Some(path) = &self.file {
            // a path's goal is its extension's, as `format` reads it, so a set
            // `--source-type` beside one is refused in `format`'s words
            if self.source_type.is_some() {
                exit_with_error(
                    2,
                    "Error: --source-type applies to --content/--stdin; a file path's goal is its extension's (.mjs/.mts a module, any other JS/TS extension the module grammar retried as a script)",
                );
            }
            if let Err(e) = refuse_directory(path) {
                exit_with_error(2, format_args!("Error: {e}"));
            }
            if let Some(e) = tsv_discover::unstrippable_extension_error(path) {
                exit_with_error(2, format_args!("Error: {e}"));
            }
        }
        let goal = parse_source_type_arg(self.source_type.as_deref())
            .unwrap_or_else(|e| exit_with_error(2, format_args!("Error: {e}")));
        // a `.mts` is a module by name and takes no retry (`tsv_ts::Goal::from_extension`)
        let goal = goal.or_else(|| self.file.as_deref().and_then(tsv_ts::Goal::from_extension));
        let (input, _) = InputArgs {
            content: self.content,
            stdin: self.stdin,
            parser: Some(NamedParser::TypeScript),
            file: self.file,
        }
        .resolve()
        .unwrap_or_else(|e| exit_with_error(2, format_args!("Error: {e}")));
        let source = input.content();
        let mut stores = tsv_ts::ast::AstStores::for_source(source.len());
        match tsv_ts::__private::strip_into(source, goal, &mut stores) {
            Ok(stripped) => {
                if !self.check {
                    write_stdout(stripped.code.as_bytes());
                }
            }
            // a parse error (or the size cap) is the error channel, as `tsv parse` prints it
            Err(tsv_ts::StripError::Parse(e)) => exit_with_parse_error(2, &e),
            // a refusal is the strip's verdict, as `format --check`'s "would change" is
            Err(error) => exit_with_error(1, format_args!("Error: {error:#}")),
        }
    }
}
