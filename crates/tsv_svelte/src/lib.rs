//! Svelte formatting, import records, and parsing to the wire JSON of Svelte's modern
//! `parse()` — part of [tsv](https://github.com/fuzdev/tsv).
//!
//! [`format()`] formats one component in one call; a [`Formatter`] formats many on one
//! thread, keeping its allocations warm between calls. Each `<script>`, `<style>` and template
//! expression is formatted by [`tsv_ts`](https://docs.rs/tsv_ts) or
//! [`tsv_css`](https://docs.rs/tsv_css) as part of one document. The formatter is
//! non-configurable: Prettier's style with a print width of 100, tabs, single quotes and no
//! trailing commas. Formatting output is not frozen — it changes between releases as
//! formatting bugs are fixed.
//!
//! ## Usage
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use tsv_svelte::{Formatter, format};
//!
//! assert_eq!(
//!     format("<script>let x=1</script><p>{x}</p>")?,
//!     "<script>\n\tlet x = 1;\n</script>\n\n<p>{x}</p>\n"
//! );
//! let mut formatter = Formatter::new();
//! assert_eq!(formatter.format("<p  class=\"a\">y</p>")?, "<p class=\"a\">y</p>\n");
//!
//! // Parse to the wire JSON AST (the `json` feature, on by default)
//! # #[cfg(feature = "json")]
//! # {
//! let json = tsv_svelte::parse_to_json("<p>x</p>")?;
//! assert!(json.contains(r#""type":"Root""#));
//! # }
//! # Ok(())
//! # }
//! ```
//!
//! The wire JSON is the AST as JSON in the canonical parser's shape — Svelte's modern
//! `parse()`'s here. Its `start` / `end` are UTF-16 offsets, and the default wire is
//! span-only: no `loc` (the `locations` feature adds it). [`Error::span`], unlike the wire, is
//! a UTF-8 byte range.
//!
//! ## Errors
//!
//! A source the format cannot take is an [`Error`] — here a refusal of one that parses:
//!
//! ```
//! use tsv_svelte::{ErrorKind, Span, format};
//!
//! // formatting folds this `\r` to `\n`, which would end the in-tag comment early
//! let err = format("<div // a\rb\n></div>").unwrap_err();
//! assert_eq!(err.kind(), ErrorKind::Refusal);
//! assert_eq!(err.span(), Some(Span { start: 9, end: 10 }));
//! ```
//!
//! Every tsv language crate returns the same [`Error`]: its [`Error::kind`], its
//! [`Error::span`] in the input's UTF-8 bytes, and [`Error::to_report`] — how tsv's bindings
//! (its npm packages) report it — in the wire's UTF-16 offsets and lines; one line under
//! `{}`, the `tsv` CLI's frame under `{:#}`.
//!
//! ## Memory
//!
//! The free functions — [`format()`], [`parse_imports`], `parse_to_json` and
//! `parse_to_json_with` — reuse their thread's allocations: each call runs on the thread's
//! parked stores (a component's TypeScript and CSS halves are `tsv_ts`'s and `tsv_css`'s
//! slots, its template's half this crate's), and a format call on its parked doc arena too,
//! each taken for the call and parked back after it. A slot is parked back only while its
//! capacity is at most 1 MiB, and dropped otherwise, so a thread keeps at most 1 MiB a slot
//! across every tsv language crate it calls until it exits; a larger component's allocations
//! are freed when its call returns, and the next call starts cold. No output depends on it. A
//! [`Formatter`] keeps its allocations in the value instead, uncapped, for as long as the
//! caller holds it.
//!
//! ## Deep input
//!
//! The parser refuses a tree past its depth limits with [`ErrorKind::TooDeep`], so every
//! walk of an accepted tree fits a 2 MiB thread in an optimized build and a 16 MiB one in a
//! debug build. The limits count a whole
//! component, its `<script>`, `<style>` and template expressions included, against one
//! budget. A stack overflow aborts the process rather than panicking, so a debug
//! build handling input it does not control — `cargo test` runs each test on a 2 MiB thread —
//! wraps the call in [`run_with_stack`], which runs it on a thread reserving [`STACK_SIZE`].
//!
//! ## Features
//!
#![cfg_attr(
    feature = "json",
    doc = " - `json` (default) — [`parse_to_json`], [`parse_to_json_with`] and [`JsonOptions`]. Turn"
)]
#![cfg_attr(
    not(feature = "json"),
    doc = " - `json` (default) — `parse_to_json`, `parse_to_json_with` and `JsonOptions`. Turn"
)]
//!   default features off for a format-only build.
//! - `locations` — `JsonOptions::locations`, adding a `loc` (line and column) to every
//!   positioned object of the wire, and a `name_loc` to elements, attributes and directives.
//!
//! The underscored features (`_tape`, `_internal_*`) are tsv's own plumbing, not for consumers
//! ([Stability](#stability)).
//!
//! ## Stability
//!
//! This release exposes no AST: parsing returns the wire JSON, in Svelte's modern
//! `parse()` shape, which `@fuzdev/tsv-parse-wasm`'s [`tsv_ast.d.ts`] types.
//!
//! [`tsv_ast.d.ts`]: https://github.com/fuzdev/tsv/blob/main/crates/tsv_wasm/types/tsv_ast.d.ts
//!
//! Items hidden from these docs (`__private`, `ast` and every other `#[doc(hidden)]` item)
//! and the underscored features (`_tape`, `_internal_*`) are tsv's own plumbing for its sibling
//! crates, which pin each other exactly; they change in any release, outside semver.

#![warn(missing_docs)]

// The README's example compiles as a doctest, so the crates.io page cannot drift.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[doc(hidden)]
pub mod __private;
#[doc(hidden)]
// A hidden module renders nowhere public, so its links to private items are maintainer
// navigation (`docs:audit` documents private items); only the public-only docs.rs build
// fires the lint, which `docs:audit:docsrs` denies everywhere else.
#[expect(rustdoc::private_intra_doc_links)]
pub mod ast;
mod formatter;
mod html;
mod language;
mod lexer;
mod parser;
mod printer;
#[cfg(test)]
mod test_support;
mod whitespace;

use __private::{format_folded_in, parse_folded_into};
use ast::{ParsedSvelte, Root, SvelteStores};
pub use formatter::Formatter;
pub use tsv_lang::{
    Error, ErrorKind, ErrorReport, Result, STACK_SIZE, Span, WirePoint, run_with_stack,
};
use tsv_lang::{LeadingBom, LineRule, WireCoordinates};
pub use tsv_ts::{ImportPhase, ImportRecord, ImportRecordKind, Imports, TypeOnly};

// `tests/public_reexports.rs` (outside this crate) names every item above through this
// crate's path: cargo-semver-checks cannot see a dropped or demoted re-export.

/// The coordinates a Svelte document's positions are reported in — Svelte's: a leading
/// BOM **elided** (Svelte's `parse` strips it before parsing, so every offset indexes the
/// BOM-less string, its acorn islands included), and `\n` alone ending a line, in the
/// markup and in every `<script>`, template expression and `<style>` alike. The wire
/// writer's tables and every parse error's point (`Error::wire_point`, and the
/// `line:col` its message prints) read this one statement. Hidden: plumbing for the sibling
/// crates.
#[doc(hidden)]
pub const WIRE_COORDINATES: WireCoordinates =
    WireCoordinates::new(LineRule::Lf, LeadingBom::Elided);

/// `parse_folded`'s refusal: parse the author's own bytes, and refuse the first in-tag `//`
/// comment that holds a lone `<CR>`. Its parse lands in stores of its own, dropped as it
/// returns — a cost only a document holding a lone `<CR>` pays.
#[cold]
#[inline(never)]
fn refuse_lone_cr_in_tag_line_comment(source: &str) -> Result<()> {
    let root = __private::parse(source)?;
    let bytes = source.as_bytes();
    for comment in root.view().ts().comments(root.comments) {
        // Only the template reader's `//` runs to a `\n` alone; acorn's and the CSS
        // parser's end at a `<CR>` already.
        if !comment.from_template_reader || comment.is_block {
            continue;
        }
        // A `<CR>` opening a `<CR><LF>` is the comment's own line end, folded with its pair;
        // a lone one with only whitespace after it (`<CR><CR><LF>`, a doubled line ending)
        // ends the comment where the fold does, so nothing turns into markup.
        let content = comment.content_span.range();
        let end = content.end;
        let lone =
            (content.start..end).find(|&i| bytes[i] == b'\r' && bytes.get(i + 1) != Some(&b'\n'));
        if let Some(position) = lone
            && bytes[position + 1..end]
                .iter()
                .any(|b| !matches!(b, b' ' | b'\t' | b'\r'))
        {
            return Err(Error::refusal(
                "Lone carriage return inside a '//' comment in a tag: formatting folds it to a \
                 line feed, which would end the comment early",
                source,
                // the span is the `<CR>` itself, the one character the refusal is about
                position,
                position + 1,
                WIRE_COORDINATES,
            ));
        }
    }
    Ok(())
}

/// Parse and format `source` in one call.
///
/// Carriage returns (`\r\n` and a lone `\r`) are folded to `\n` ahead of the parse, so
/// the output is LF-only.
/// A leading byte-order mark is not echoed — except ahead of a content U+FEFF at the start of
/// the output, which needs it to survive the next read — so a caller that keeps a file's BOM
/// writes it back only when the output does not already begin with U+FEFF. A source with
/// nothing to print — empty, or whitespace alone — formats to the empty string, not to a newline.
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// assert_eq!(tsv_svelte::format("<p>{ x }</p>")?, "<p>{x}</p>\n");
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores and doc arena, each kept for the next call while it
/// holds at most 1 MiB and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error, or a refusal of a lone `\r` inside an in-tag `//` comment, where the
/// fold would end the comment early.
pub fn format(source: &str) -> Result<String> {
    ast::with_one_shot_stores(source.len(), |stores| {
        tsv_lang::doc::arena::with_one_shot_doc_arena(|arena| {
            format_in(source, stores, move |folded| {
                tsv_lang::doc::arena::OneShotDocArena::get(arena, folded)
            })
        })
    })
}

/// The one format path, shared by [`format()`] and [`Formatter`]: fold, parse into `stores`,
/// then print into the doc arena `doc_arena` hands over once the parse has succeeded (handed
/// the folded text, so a fresh one is sized to it and a failed parse never builds one).
/// Nothing borrowed from the doc arena escapes: the result is owned.
pub(crate) fn format_in<D: std::borrow::Borrow<tsv_lang::doc::arena::DocArena>>(
    source: &str,
    stores: &mut SvelteStores,
    doc_arena: impl FnOnce(&str) -> D,
) -> Result<String> {
    // The format path's line-terminator fold, ahead of the parse (see
    // `tsv_lang::printing::normalize_carriage_returns`); `parse` leaves the author's bytes
    // alone so its offsets stay a drop-in contract with Svelte's.
    let folded = tsv_lang::printing::normalize_carriage_returns(source);
    let root = parse_folded_into(&folded, stores)?;
    let doc_arena = doc_arena(folded.text());
    Ok(format_folded_in(
        __private::parsed_ref(&root, stores),
        &folded,
        doc_arena.borrow(),
    ))
}

/// What [`parse_to_json_with`]'s wire carries. The default is [`parse_to_json`]'s: the
/// span-only wire. Its one option, `locations`, requires the `locations` feature.
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// # #[cfg(feature = "locations")]
/// # {
/// use tsv_svelte::{JsonOptions, parse_to_json_with};
///
/// let json = parse_to_json_with("<p>x</p>", JsonOptions::new().locations(true))?;
/// assert!(json.contains(r#""loc":"#));
/// assert!(json.contains(r#""name_loc":"#));
/// # }
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "json")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct JsonOptions {
    #[cfg(feature = "locations")]
    locations: bool,
}

#[cfg(feature = "json")]
impl JsonOptions {
    /// The default options: the span-only wire.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            #[cfg(feature = "locations")]
            locations: false,
        }
    }

    /// Add a `loc` to every object carrying `start` / `end`: the line (1-based) and column
    /// (0-based, UTF-16 code units) of those offsets, under `\n` alone — the one line rule for
    /// a Svelte document and everything embedded in it (a superset of Svelte's `loc`, which
    /// acorn-parsed nodes alone carry); elements, attributes and directives also gain their
    /// `name_loc`. `tsv parse --locations` writes it. Default `false`, the span-only wire.
    /// Requires the `locations` feature.
    #[cfg(feature = "locations")]
    #[must_use]
    pub const fn locations(mut self, locations: bool) -> Self {
        self.locations = locations;
        self
    }
}

// Options are plain data a caller may build once and share across threads; pin that so a
// field added later cannot take it away unnoticed.
#[cfg(feature = "json")]
const _: () = {
    const fn assert_send_sync_static<T: Send + Sync + 'static>() {}
    assert_send_sync_static::<JsonOptions>();
};

/// Parse `source` and return its wire JSON AST: compact JSON in Svelte's modern `parse()`
/// shape, every node's `start` / `end` a UTF-16 offset and no `loc`.
///
/// The span-only wire every binding ships and `tsv parse` writes by default. Line and
/// column are a pure function of those offsets plus the source, so a consumer holding the
/// source loses nothing; `JsonOptions::locations` (the `locations` feature) adds them. The
/// source is read as written — no line-terminator fold — so the offsets index the caller's
/// own text.
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// let json = tsv_svelte::parse_to_json("<p>x</p>")?;
/// assert!(json.starts_with(r#"{"css":null,"js":[],"start":0,"end":8,"type":"Root""#));
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error.
#[cfg(feature = "json")]
pub fn parse_to_json(source: &str) -> Result<String> {
    parse_to_json_with(source, JsonOptions::new())
}

/// [`parse_to_json`] under `options`: whether the wire carries `loc`.
///
/// ```
/// # fn main() -> tsv_svelte::Result<()> {
/// use tsv_svelte::{JsonOptions, parse_to_json, parse_to_json_with};
///
/// // the default options are `parse_to_json`'s
/// assert_eq!(parse_to_json_with("<p>x</p>", JsonOptions::new())?, parse_to_json("<p>x</p>")?);
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error.
#[cfg(feature = "json")]
pub fn parse_to_json_with(source: &str, options: JsonOptions) -> Result<String> {
    // the thread's parked stores, the TypeScript half sized for the document when its slot is
    // empty, as every free function's; `__private::parse` keeps growing fresh ones from empty,
    // since the printer re-parses a whole document through it inside a format call, the
    // bindings' warm ones included
    ast::with_one_shot_stores(source.len(), |stores| {
        let root = __private::parse_into(source, stores)?;
        let ast = __private::parsed_ref(&root, stores);
        #[cfg(feature = "locations")]
        if options.locations {
            return Ok(wire_string(
                __private::convert_ast_json_bytes_with_locations(ast, source),
            ));
        }
        #[cfg(not(feature = "locations"))]
        let _ = options;
        Ok(__private::convert_ast_json_string(ast, source))
    })
}

/// Collect the import records of a Svelte component: its instance `<script>` and its
/// module `<script>` (`<script module>` / `<script context="module">`), in source order —
/// the module script may come second. Every position is a UTF-8 byte offset into the
/// whole document.
///
/// Only the two top-level scripts hold records. A `<script>` nested in markup is markup,
/// not the component's code, and an `import(…)` in a template expression
/// (`{#await import('./a.svelte')}`) is not a record either. `has_module_syntax` answers
/// for both scripts together.
///
/// The records are `tsv_ts`'s ([`tsv_ts::parse_imports`] states what each holds).
///
/// ```
/// use tsv_svelte::ImportRecordKind;
///
/// # fn main() -> tsv_svelte::Result<()> {
/// let source = "<script>import a from './a';</script>\n<script module>import('./m');</script>";
/// let imports = tsv_svelte::parse_imports(source)?;
/// assert!(imports.has_module_syntax);
/// let [a, m] = &imports.records[..] else {
///     panic!("two records");
/// };
/// assert_eq!(a.kind, ImportRecordKind::Static);
/// assert_eq!(a.span.text(source), "import a from './a';");
/// assert_eq!(m.kind, ImportRecordKind::Dynamic);
/// assert_eq!(m.specifier.map(|s| s.text(source)), Some("./m"));
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error.
pub fn parse_imports(source: &str) -> Result<Imports> {
    ast::with_one_shot_stores(source.len(), |stores| {
        __private::parse_imports_into(source, stores)
    })
}

/// The wire's bytes as the `String` they are: the writer emits source slices and ASCII
/// fragments alone.
#[cfg(feature = "locations")]
#[expect(clippy::expect_used)]
fn wire_string(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("writer emits valid UTF-8 (source slices + ASCII fragments)")
}

/// Byte spans of the instance/module `<script>` element contents.
///
/// Comments inside these spans belong to the embedded TS programs; comments
/// outside them are template expression comments. The wire writer partitions
/// the root comment list on it.
#[cfg(feature = "json")]
pub(crate) fn script_content_spans(root: &Root) -> Vec<(u32, u32)> {
    let mut script_spans: Vec<(u32, u32)> = Vec::new();
    if let Some(script) = &root.instance {
        script_spans.push((script.content.span.start, script.content.span.end));
    }
    if let Some(script) = &root.module {
        script_spans.push((script.content.span.start, script.content.span.end));
    }
    script_spans
}
