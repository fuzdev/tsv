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
/// Recorded on the parser and on the [`Program`](crate::ast::Program) it builds. **No grammar
/// rule reads it yet**: a text parses as TypeScript under either one.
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
}
