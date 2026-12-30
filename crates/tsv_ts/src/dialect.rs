//! Which language a text is written in: TypeScript, or plain JS.
//!
//! The two share most of a grammar, and where they part a text can be valid in both and mean
//! different things: `f(a < b, c > (d))` calls a generic function in TypeScript and passes two
//! comparisons in JS. The text can't say which it is, so the caller does.
//!
//! The dialect is orthogonal to the [`Goal`]: a module or a script is written in either. A
//! [`Reading`] carries the two together.

use crate::Goal;
use std::path::Path;

/// The language a parse reads its text in.
///
/// Recorded on the parser and on the [`Program`](crate::ast::Program) it builds.
///
/// JS reads as JS wherever the two grammars would read one text apart: a `<`
/// behind an operand is never a type-argument list's, the `:` behind a parenthesized head in a
/// conditional or a `case` clause is never a return type's, and `global {` opens no
/// declaration. **It doesn't yet refuse every TypeScript construct**: one that is no JS
/// at all (`x as T`, `let a: T`, `enum E {}`) still parses under either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Dialect {
    /// Plain JS.
    Js,
    /// TypeScript, the default: a caller that names no language gets it.
    #[default]
    Ts,
}

impl Dialect {
    /// The dialect's name in the bindings' `dialect` option: `"js"` or `"ts"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Dialect::Js => "js",
            Dialect::Ts => "ts",
        }
    }

    /// The dialect [`name`](Self::name) names, case-sensitively, or `None` for any other text.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Dialect::Js, Dialect::Ts]
            .into_iter()
            .find(|dialect| dialect.name() == name)
    }

    /// The dialect a path's extension names: JS for `.js`, `.mjs` and `.cjs`, so for a
    /// `.svelte.js` too, and TypeScript for every other path.
    ///
    /// The extension is `Path::extension`'s, read without regard to ASCII case, as
    /// [`Goal::from_extension`] reads it.
    #[must_use]
    pub fn from_extension(path: impl AsRef<Path>) -> Self {
        let js = path.as_ref().extension().is_some_and(|ext| {
            ["js", "mjs", "cjs"]
                .iter()
                .any(|name| ext.eq_ignore_ascii_case(name))
        });
        if js { Dialect::Js } else { Dialect::Ts }
    }
}

/// How a standalone source is read: the goal its caller named, if any, and its language.
///
/// The default is a caller's that names neither: no goal, and TypeScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Reading {
    /// The goal named, or `None` where none was, which each entry point reads its own way:
    /// a format, a strip and an imports parse as a module retried as a script, a parse to a
    /// tree as a module.
    pub goal: Option<Goal>,
    /// The language. Both attempts of a goal's fallback read the source in it.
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
    #[must_use]
    pub fn from_extension(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        Self {
            goal: Goal::from_extension(path),
            dialect: Dialect::from_extension(path),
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
    use super::{Dialect, IslandHost, Reading};
    use crate::__private::{acorn_island_grammar, operand_grammar};
    use crate::Goal;
    use crate::ast::AstStores;

    #[test]
    fn a_name_round_trips() {
        for dialect in [Dialect::Js, Dialect::Ts] {
            assert_eq!(Dialect::from_name(dialect.name()), Some(dialect));
        }
        for text in ["", "JS", "Ts", "javascript", "typescript", "tsx"] {
            assert_eq!(Dialect::from_name(text), None, "{text}");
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
            assert_eq!(Dialect::from_extension(path), Dialect::Js, "{path}");
        }
        for path in [
            "a.ts",
            "a.mts",
            "a.cts",
            "a.svelte.ts",
            "a.d.ts",
            "a.svelte",
            "a.css",
            "a.jsx",
            "a.json",
            "dir.js/a",
            ".js",
            "js",
            "",
        ] {
            assert_eq!(Dialect::from_extension(path), Dialect::Ts, "{path}");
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
        assert_eq!(Reading::from_extension("a.ts"), Reading::default());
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
