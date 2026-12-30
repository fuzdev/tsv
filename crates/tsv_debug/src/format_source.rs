//! "Format with tsv", keyed by how the source is read: the one spelling every tool here formats
//! through.
//!
//! The format itself is each language crate's public one-shot `format` (`tsv_ts::format` /
//! `format_with`, `tsv_css::format`, `tsv_svelte::format`) — the same parse and print
//! the `tsv format` CLI runs through each language's `Formatter`, which shares the one-shot
//! function's body. This module only dispatches on the parser, so `compare`, `ast_diff`,
//! fixture validation and every audit agree on what "ours" is. The CLI keeps its own copy
//! of this dispatch (`commands/format.rs`), so a change to which function or options a
//! parser reaches belongs in both.
//!
//! # What a caller names
//!
//! A [`SourceReading`]: the parser, and for TypeScript's the goal and the dialect. A path
//! settles all three (`SourceReading::from_path`), so a tool that shows "ours" for a named file
//! (`compare`, `ast_diff`) reads it as `tsv format <path>` does. A bare [`ParserType`] converts
//! to a source with no path: TypeScript, no goal named.
//!
//! A named goal is exact. An unnamed one parses at `Module` and retries at `Script` only if that
//! *fails*, so a legacy sloppy script formats without anyone naming a grammar, and a
//! module-valid source is never reinterpreted. Which error a source both grammars reject reports
//! is stated once, in `tsv_ts`'s crate docs (§Goals).
//!
//! The corpus-walking audits read each seed through [`seed_reading`], which keeps the path's
//! dialect and takes the fallback whatever its extension (`docs/audits.md`).

use std::path::Path;
use tsv_cli::cli::input::{ParserType, SourceReading};
use tsv_ts::Dialect;

/// How an audit reads the file at `path`: the parser and dialect its extension settles, and no
/// goal, so a `.mjs` / `.mts` takes the module-then-script fallback as every other seed does.
#[must_use]
pub fn seed_reading(path: impl AsRef<Path>) -> SourceReading {
    SourceReading::from_path(path).with_unset_goal()
}

/// The extension a dumped source read as `reading` is written under: one that a tool given the
/// dump reads the same way.
#[must_use]
pub(crate) const fn dump_extension(reading: SourceReading) -> &'static str {
    match reading.parser {
        ParserType::Svelte => "svelte",
        ParserType::Css => "css",
        ParserType::TypeScript => match reading.reading.dialect {
            Dialect::Js => "js",
            _ => "ts",
        },
    }
}

/// Parse and format `source` with tsv's formatter, read as `reading` says (the module doc).
///
/// `Goal::Script` parses a standalone script, which is sloppy unless a `"use strict"` directive
/// prologue says otherwise, so a `with` statement and a leading-zero numeric literal format only
/// through that goal. The goal and the dialect are consulted only for the
/// `ParserType::TypeScript` arm (Svelte is always a module in the language its `lang` names,
/// CSS has neither).
///
/// # Errors
///
/// The language's format error: a parse error (for TypeScript with no goal named, under both
/// goals), the size cap, or a format refusal.
pub fn format_source(
    source: &str,
    reading: impl Into<SourceReading>,
) -> Result<String, tsv_lang::Error> {
    let reading = reading.into();
    match reading.parser {
        ParserType::Svelte => tsv_svelte::format(source),
        ParserType::Css => tsv_css::format(source),
        ParserType::TypeScript => tsv_ts::format_with(source, reading.format_options()),
    }
}

#[cfg(test)]
mod tests {
    use super::{dump_extension, format_source, seed_reading};
    use tsv_cli::cli::input::{NamedParser, ParserType, SourceReading};
    use tsv_ts::__private::Reading;

    #[test]
    fn a_seed_keeps_its_dialect_and_names_no_goal() {
        for (path, reading, extension) in [
            ("a.js", Reading::js(None), "js"),
            ("a.mjs", Reading::js(None), "js"),
            ("a.svelte.js", Reading::js(None), "js"),
            ("a.ts", Reading::ts(None), "ts"),
            ("a.mts", Reading::ts(None), "ts"),
        ] {
            let seed = seed_reading(path);
            assert_eq!(
                seed,
                SourceReading {
                    parser: ParserType::TypeScript,
                    reading
                },
                "{path}"
            );
            assert_eq!(dump_extension(seed), extension, "{path}");
            assert_eq!(seed_reading(format!("dump.{extension}")), seed, "{path}");
        }
    }

    #[test]
    fn a_format_reads_the_dialect_named() {
        let source = "f(a < (x | y), c > (d));\n";
        assert_eq!(
            format_source(source, seed_reading("a.js")).as_deref(),
            Ok("f(a < (x | y), c > d);\n")
        );
        assert_eq!(
            format_source(source, ParserType::TypeScript).as_deref(),
            Ok("f(a<x | y, c>(d));\n")
        );
        assert_eq!(
            format_source(source, NamedParser::Js),
            format_source(source, seed_reading("a.js"))
        );
    }
}
