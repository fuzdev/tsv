//! Which language a text is written in: TypeScript, or plain JavaScript.
//!
//! The two share most of a grammar, and where they part a text can be valid in both and mean
//! different things: `f(a < b, c > (d))` calls a generic function in TypeScript and passes two
//! comparisons in JavaScript. The text can't say which it is, so the caller does.
//!
//! The dialect is orthogonal to the [`Goal`](crate::Goal): a module or a script is written in
//! either.

/// The language a parse reads its text in.
///
/// Recorded on the parser and on the [`Program`](crate::ast::Program) it builds.
///
/// JavaScript reads as JavaScript wherever the two grammars would read one text apart: a `<`
/// behind an operand is never a type-argument list's, the `:` behind a parenthesized head in a
/// conditional or a `case` clause is never a return type's, and `global {` opens no
/// declaration. **It doesn't yet refuse every TypeScript construct**: one that is no JavaScript
/// at all (`x as T`, `let a: T`, `enum E {}`) still parses under either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Dialect {
    /// Plain JavaScript.
    Js,
    /// TypeScript, the default: a caller that names no language gets it.
    #[default]
    Ts,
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
    use super::{Dialect, IslandHost};
    use crate::__private::{acorn_island_grammar, operand_grammar};
    use crate::ast::AstStores;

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
    /// type-argument list, and a regex behind JavaScript's operator, in an interpolation too.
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
    /// JavaScript the first `/` opens a regex, whose bracket is none of the walk's.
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
