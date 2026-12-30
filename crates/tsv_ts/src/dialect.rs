//! Which of its two dialects a text of this crate's language is written in: TypeScript, or JS.
//!
//! The two share most of a grammar, and where they part a text can be valid in both and mean
//! different things: `f(a < b, c > (d))` calls a generic function in TypeScript and passes two
//! comparisons in JS. The text can't say which it is, so the caller does.
//!
//! The dialect is orthogonal to the [`Goal`]: a module or a script is written in either. A
//! [`Reading`] carries the two together.

use crate::Goal;
use std::fmt;
use std::path::Path;
use std::str::FromStr;

/// The dialect a parse reads its text in: TypeScript or JS ([Dialects](crate#dialects)).
///
/// Defaults to [`Dialect::Ts`]. JS reads as JS wherever the two grammars would read one text
/// apart: a `<` behind an operand is a comparison (a class's `extends B<T>` aside), the `:`
/// behind a parenthesized head in a conditional or a `case` clause is never a return type's, and
/// `global {` opens no declaration.
///
/// **[`Dialect::Js`] is no check that a source is JS.** Most TypeScript that is no JS
/// (`let a: T`, `x as T`, `enum E {}`) is accepted under either; a type-argument list JS has no
/// reading for (`f<T>()`) is an error.
///
/// It is orthogonal to the [`Goal`]: a module or a script is written in either.
///
/// A dialect may be added, so a match outside this crate carries a wildcard arm.
// Recorded on the parser and on the `Program` it builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Dialect {
    /// JS: what a `.js`, `.mjs` or `.cjs` file holds.
    Js,
    /// TypeScript, the default: a caller that names no dialect gets it.
    #[default]
    Ts,
}

impl Dialect {
    /// The dialect's name, `"js"` or `"ts"`: the vocabulary its [`FromStr`] reads back and its
    /// [`Display`](fmt::Display) writes. Hidden: those two are the public spelling; this is the
    /// `const` form tsv's tooling reads.
    #[doc(hidden)]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Dialect::Js => "js",
            Dialect::Ts => "ts",
        }
    }

    /// The dialect a path's extension names: JS for `.js`, `.mjs` and `.cjs`, so for a
    /// `.svelte.js` too, and TypeScript for `.ts`, `.mts` and `.cts`. The `tsv` CLI reads its
    /// paths through it.
    ///
    /// `None` for every other path, `.jsx` and `.tsx` included, leaving the caller's own default
    /// in force.
    ///
    /// The extension is `Path::extension`'s, read without regard to ASCII case, as
    /// [`Goal::from_extension`] reads it.
    ///
    /// ```
    /// use tsv_ts::{Dialect, FormatOptions, format_with};
    ///
    /// assert_eq!(Dialect::from_extension("src/a.JS"), Some(Dialect::Js));
    /// assert_eq!(Dialect::from_extension("a.svelte.js"), Some(Dialect::Js));
    /// assert_eq!(Dialect::from_extension("a.mts"), Some(Dialect::Ts));
    /// // no extension this crate reads
    /// assert_eq!(Dialect::from_extension("a.jsx"), None);
    ///
    /// // TypeScript where the path names neither
    /// let dialect = Dialect::from_extension("a.js").unwrap_or_default();
    /// let options = FormatOptions::new().dialect(dialect);
    /// assert_eq!(format_with("f(a<b, c>(d))", options).unwrap(), "f(a < b, c > d);\n");
    /// ```
    #[must_use]
    pub fn from_extension(path: impl AsRef<Path>) -> Option<Self> {
        let extension = path.as_ref().extension()?;
        let is_any = |names: [&str; 3]| {
            names
                .iter()
                .any(|name| extension.eq_ignore_ascii_case(name))
        };
        if is_any(["js", "mjs", "cjs"]) {
            Some(Dialect::Js)
        } else if is_any(["ts", "mts", "cts"]) {
            Some(Dialect::Ts)
        } else {
            None
        }
    }
}

/// Reads a dialect from the string its [`Display`](fmt::Display) writes (`"js"` / `"ts"`),
/// case-sensitively: the vocabulary of the npm packages' `dialect` option.
///
/// ```
/// use tsv_ts::Dialect;
///
/// assert_eq!("js".parse::<Dialect>(), Ok(Dialect::Js));
/// let error = "JS".parse::<Dialect>().unwrap_err();
/// assert_eq!(error.to_string(), "expected 'js' or 'ts'");
/// ```
// The one reader of the vocabulary: the JS bindings' option and `tsv_debug`'s requests both go
// through it, each with its own error text around it.
impl FromStr for Dialect {
    type Err = ParseDialectError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "js" => Ok(Dialect::Js),
            "ts" => Ok(Dialect::Ts),
            _ => Err(ParseDialectError),
        }
    }
}

/// Writes the dialect's name: `"js"` or `"ts"`.
impl fmt::Display for Dialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The error [`Dialect`]'s [`FromStr`] returns for a string that names no dialect: anything but
/// `"js"` or `"ts"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ParseDialectError;

impl fmt::Display for ParseDialectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected 'js' or 'ts'")
    }
}

impl std::error::Error for ParseDialectError {}

/// How a standalone source is read: the goal its caller named, if any, and its dialect.
///
/// The default is a caller's that names neither: no goal, and TypeScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Reading {
    /// The goal named, or `None` where none was, which each entry point reads its own way:
    /// a format, a strip and an imports parse as a module retried as a script, a parse to a
    /// tree as a module.
    pub goal: Option<Goal>,
    /// The dialect. Both attempts of a goal's fallback read the source in it.
    pub dialect: Dialect,
}

impl Reading {
    /// JS at `goal`.
    #[must_use]
    pub const fn js(goal: Option<Goal>) -> Self {
        Self {
            goal,
            dialect: Dialect::Js,
        }
    }

    /// TypeScript at `goal`.
    #[must_use]
    pub const fn ts(goal: Option<Goal>) -> Self {
        Self {
            goal,
            dialect: Dialect::Ts,
        }
    }

    /// What a path's extension settles: [`Goal::from_extension`] and
    /// [`Dialect::from_extension`].
    ///
    /// An extension that names no dialect (`.jsx`, `.txt`, none at all) is read as TypeScript: a
    /// caller hands over a path it has already chosen to read as a JS or TypeScript source, so it
    /// needs an answer. A caller that has to tell an unknown extension apart asks
    /// [`Dialect::from_extension`].
    #[must_use]
    pub fn from_extension(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        Self {
            goal: Goal::from_extension(path),
            dialect: Dialect::from_extension(path).unwrap_or(Dialect::Ts),
        }
    }
}

/// What an embedded parse takes from the document that holds its text.
///
/// The default is a text with no host, read as TypeScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IslandHost {
    /// The nesting the host has spent around the island, in wire levels (`0` for a top-level
    /// one). The parse counts its own on top of it against `tsv_lang::NESTING_LIMIT`, so the
    /// document's depth budget is shared with the markup that holds the island.
    pub nesting: u32,
    /// The language the host reads the island in. It's the document's, never one read off the
    /// island's own text.
    pub dialect: Dialect,
}

impl IslandHost {
    /// A text that is a document of its own.
    pub(crate) fn standalone(dialect: Dialect) -> Self {
        Self {
            nesting: 0,
            dialect,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Dialect, IslandHost, ParseDialectError, Reading};
    use crate::__private::{acorn_island_grammar, operand_grammar};
    use crate::Goal;
    use crate::ast::AstStores;

    #[test]
    fn a_name_round_trips() {
        for dialect in [Dialect::Js, Dialect::Ts] {
            assert_eq!(dialect.name().parse(), Ok(dialect));
            assert_eq!(dialect.to_string(), dialect.name());
        }
        for text in ["", "JS", "Ts", "javascript", "typescript", "tsx"] {
            assert_eq!(text.parse::<Dialect>(), Err(ParseDialectError), "{text}");
        }
    }

    #[test]
    fn an_extension_names_the_dialect_in_any_case() {
        for path in [
            "a.js",
            "a.mjs",
            "a.cjs",
            "a.svelte.js",
            "A.JS",
            "a.Mjs",
            "dir.ts/a.CJS",
        ] {
            assert_eq!(Dialect::from_extension(path), Some(Dialect::Js), "{path}");
        }
        for path in [
            "a.ts",
            "a.mts",
            "a.cts",
            "a.svelte.ts",
            "a.d.ts",
            "A.TS",
            "a.Mts",
            "dir.js/a.CTS",
        ] {
            assert_eq!(Dialect::from_extension(path), Some(Dialect::Ts), "{path}");
        }
        for path in [
            "a.svelte", "a.css", "a.jsx", "a.tsx", "a.md", "a.json", "dir.js/a", ".js", "js", "",
        ] {
            assert_eq!(Dialect::from_extension(path), None, "{path}");
        }
    }

    #[test]
    fn a_reading_takes_both_halves_off_the_path() {
        let module = Some(Goal::Module);
        assert_eq!(Reading::from_extension("a.js"), Reading::js(None));
        assert_eq!(Reading::from_extension("a.cjs"), Reading::js(None));
        assert_eq!(Reading::from_extension("a.mjs"), Reading::js(module));
        assert_eq!(Reading::from_extension("a.ts"), Reading::ts(None));
        assert_eq!(Reading::from_extension("a.mts"), Reading::ts(module));
        // an extension that names no dialect is TypeScript's
        for path in ["a.jsx", "a.tsx", "a.txt", "a"] {
            assert_eq!(Reading::from_extension(path), Reading::ts(None), "{path}");
        }
    }

    /// The program records the language its host named, whichever parse the driver keeps: the
    /// first one, or the re-read with acorn's lists.
    #[test]
    fn a_program_records_the_dialect_it_was_parsed_in() {
        for source in ["f(a);", "a = f<T, U><V>(x);"] {
            for dialect in [Dialect::Js, Dialect::Ts] {
                let host = IslandHost {
                    nesting: 0,
                    dialect,
                };
                let mut stores = AstStores::new();
                let program =
                    crate::__private::parse_embedded(source, 0, host, &mut stores).expect(source);
                assert_eq!(program.dialect, dialect, "{source}");
            }
        }
    }

    /// Every raw scan reads the `/` behind a `>` by the language: a division behind a
    /// type-argument list, and a regex behind JS's operator, in an interpolation too.
    #[test]
    fn a_raw_scan_reads_a_slash_behind_a_gt_by_the_dialect() {
        for grammar_of in [operand_grammar, acorn_island_grammar] {
            for (text, js, ts) in [("a<b> /}/g}", 9, 6), ("`${a<b> /}`/g}`}", 15, 13)] {
                let close = |dialect| {
                    tsv_lang::source_scan::scan_to_matching_brace(
                        text.as_bytes(),
                        0,
                        text.len(),
                        *grammar_of(dialect),
                    )
                };
                assert_eq!(close(Dialect::Js), Some(js), "{text}");
                assert_eq!(close(Dialect::Ts), Some(ts), "{text}");
            }
        }
    }

    /// The walk that places a `)` and a `}` reads the text ahead of them by the language too: in
    /// JS the first `/` opens a regex, whose bracket is none of the walk's.
    #[test]
    fn a_walk_reads_the_text_ahead_by_the_dialect() {
        for grammar_of in [operand_grammar, acorn_island_grammar] {
            for text in [
                "a<b> /(/g, () => { if (c) /}/ }}",
                "a<b> /(/g, {} / 2, /}/}",
            ] {
                let close = tsv_lang::source_scan::scan_to_matching_brace(
                    text.as_bytes(),
                    0,
                    text.len(),
                    *grammar_of(Dialect::Js),
                );
                assert_eq!(close, Some(text.len() - 1), "{text}");
            }
        }
    }
}
