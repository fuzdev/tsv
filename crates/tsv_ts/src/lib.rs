//! TypeScript and JS formatting, type stripping, import records, and parsing to
//! acorn-typescript's wire JSON — part of [tsv](https://github.com/fuzdev/tsv).
//!
//! [`format()`] formats one source in one call; a [`Formatter`] formats many on one thread,
//! keeping its allocations warm between calls. The formatter is non-configurable: Prettier's style
//! with a print width of 100, tabs, single quotes and no trailing commas. Formatting output is
//! not frozen — it changes between releases as formatting bugs are fixed.
//!
//! JSX and TSX are not supported: JSX is never read as JSX, so a source holding it fails
//! to parse or is misread.
//!
//! ## Usage
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use tsv_ts::{FormatOptions, Formatter, Goal, format, format_with, strip};
//!
//! // Format in one call: Module, retried as Script only if that fails
//! assert_eq!(format("const x=42;")?, "const x = 42;\n");
//! // ...or at exactly one goal, with no retry
//! assert!(format_with("with (a) b;", FormatOptions::new().goal(Goal::Module)).is_err());
//! // Many sources on one thread: a `Formatter` keeps its allocations warm between calls
//! let mut formatter = Formatter::new();
//! assert_eq!(formatter.format("let y=1")?, "let y = 1;\n");
//!
//! // Strip the types, keeping every surviving character at its line and column
//! assert_eq!(strip("let x: number = 1;")?.code, "let x         = 1;");
//!
//! // Parse to the wire JSON AST (the `json` feature, on by default)
//! # #[cfg(feature = "json")]
//! # {
//! let json = tsv_ts::parse_to_json("const x: number = 42;")?;
//! assert!(json.starts_with(r#"{"type":"Program""#));
//! # }
//! # Ok(())
//! # }
//! ```
//!
//! [`parse_imports`] collects a source's import records — every module it requests, with
//! its specifier, span, kind and whether it is for types alone — and
//! [`strip_and_parse_imports`] returns the stripped JS and those records from one parse and one
//! walk. Plain [`strip()`] collects no records.
//!
//! The wire JSON is the AST as JSON in the canonical parser's shape — acorn-typescript's
//! here. Its `start` / `end` are UTF-16 offsets, and the default wire is span-only: no `loc`
//! (the `locations` feature adds it). [`Error::span`], unlike the wire, is a UTF-8 byte range.
//!
//! ## Errors
//!
//! Formatting and parsing return an [`Error`] that says what kind of failure it is
//! ([`Error::kind`]), what went wrong on one line ([`Error::message`]), where it is in the
//! input's UTF-8 bytes ([`Error::span`]), and how tsv's bindings (its npm packages) report it
//! ([`Error::to_report`]: the message and the frame apart, positions in UTF-16 offsets and
//! 1-based lines). `{}` prints one line; `{:#}` adds the frame the `tsv` CLI prints.
//!
//! ```
//! use tsv_ts::{ErrorKind, Span, format};
//!
//! let err = format("const x=").unwrap_err();
//! assert_eq!(err.kind(), ErrorKind::Syntax);
//! assert_eq!(err.span(), Some(Span { start: 8, end: 8 }));
//! assert_eq!(err.message(), "Expected expression, found end of input");
//! assert_eq!(err.to_string(), "Expected expression, found end of input (1:9)");
//! assert_eq!(
//!     format!("{err:#}"),
//!     "Expected expression, found end of input\n1:9 const x=\n            ^ here"
//! );
//! let report = err.to_report().expect("a located error reports");
//! assert_eq!((report.start.offset, report.start.line, report.start.column), (8, 1, 8));
//! ```
//!
//! Every tsv language crate re-exports this same [`Error`] (`tsv_css::Error` and
//! `tsv_svelte::Error` are this type), so one match covers them all.
//!
//! A refusal ([`ErrorKind::Refusal`]) is a source that parses but that an operation cannot
//! handle, with a span over the refused bytes; the type strip reports its refusals as
//! [`StripError::Refused`]. A source longer than 4 GiB − 1 bytes is
//! [`ErrorKind::TooLarge`], with no span.
//!
//! ## Goals
//!
//! A TypeScript source parses against a [`Goal`] — ECMAScript's `Module` or `Script` grammar —
//! and each entry point reads it in one of two tiers:
//!
//! - **The bare name** names no goal. [`format()`], [`strip()`], [`strip_and_parse_imports`] and
//!   [`parse_imports`] parse at `Module` and retry at `Script` only if that fails, so a
//!   legacy sloppy script (a `with` statement, a leading-zero literal, `await` as a name)
//!   formats and strips while a module-valid source is never reinterpreted — no output
//!   depends on which grammar read it.
//!   `parse_to_json` parses at `Module` alone, with no retry: the wire's
//!   `Program.sourceType` is a claim about which grammar produced it, which a retry would
//!   make depend on the input.
//! - **A named goal** — the `goal` of [`FormatOptions`], [`StripOptions`] and
//!   [`ImportsOptions`] for the `*_with` twins ([`format_with`], [`strip_with`],
//!   [`strip_and_parse_imports_with`], [`parse_imports_with`]), and `JsonOptions::goal` for
//!   `parse_to_json_with` — parses at exactly that goal, with
//!   no retry: a source the goal's grammar rejects is an error even when the other goal
//!   would accept it.
//!
//! When both attempts of a fallback fail, the error reported is the attempt's whose grammar
//! the file was written against, decided in two steps. **A script attempt that died on a
//! goal gate** — a top-level `import` / `export`, an `import.meta`, a top-level `for await`,
//! or the operand a module reads after a top-level `await`, the constructs only a module
//! holds — has proved the file a module whatever else is in it, so the module attempt's
//! error is the file's own, even one that sits *after* the real error (definitions first,
//! `export` at the bottom). **Otherwise the error that reached furthest into the source**
//! is the file's own, the module attempt's on a tie: a broken sloppy script's module attempt
//! dies early at its first `with` / legacy literal / `await` name — the very construct the
//! retry exists to admit — so reporting *that* would point a legacy script's author away
//! from their typo. A module attempt the depth limit refused ([`ErrorKind::TooDeep`]) takes
//! no retry: the limit is no verdict on the grammar.
//!
//! ## Dialects
//!
//! This crate reads one language in two dialects, JS and TypeScript, which give some texts
//! different meanings: `f(a<b, c>(d))` passes two
//! comparisons in JS and is one generic call in TypeScript. The text can't say which it is,
//! so the caller does, with a [`Dialect`] beside the goal: the `dialect` of [`FormatOptions`]
//! and [`ImportsOptions`], and `JsonOptions::dialect`. An entry point given none reads
//! TypeScript, and [`Dialect::from_extension`] reads it off a path that names one.
//!
//! ```
//! # fn main() -> tsv_ts::Result<()> {
//! use tsv_ts::{Dialect, FormatOptions, format, format_with};
//!
//! let js = FormatOptions::new().dialect(Dialect::Js);
//! assert_eq!(format_with("f(a<b, c>(d))", js)?, "f(a < b, c > d);\n");
//! assert_eq!(format("f(a<b, c>(d))")?, "f(a<b, c>(d));\n");
//! # Ok(())
//! # }
//! ```
//!
//! [`Dialect::Js`] is no check that a source is JS: type annotations and most other TypeScript
//! are still accepted, and formatted as TypeScript formats them. The type strip takes no
//! dialect, since it reads TypeScript.
//!
//! ## Memory
//!
//! The free functions — [`format()`], [`format_with`], [`strip()`], [`strip_with`],
//! [`strip_and_parse_imports`], [`strip_and_parse_imports_with`], [`parse_imports`],
//! [`parse_imports_with`], `parse_to_json` and `parse_to_json_with` — reuse their
//! thread's allocations: each call runs on the thread's parked AST stores, and a format call
//! on its parked doc arena too, each taken for the call and parked back after it. A slot is
//! parked back only while its capacity is at most 1 MiB, and dropped otherwise, so a thread
//! keeps at most 1 MiB a slot across every tsv language crate it calls (`tsv_css` and
//! `tsv_svelte` share these slots) until it exits; a larger document's allocations are freed
//! when its call returns, and the next call starts cold. No output depends on it. A
//! [`Formatter`] keeps its allocations in the value instead, uncapped, for as long as the
//! caller holds it.
//!
//! ## Deep input
//!
//! The parsers refuse a tree past their depth limits with [`ErrorKind::TooDeep`], so every
//! walk of an accepted tree fits a 2 MiB thread in an optimized build and a 16 MiB one in a
//! debug build. A stack overflow aborts the process rather than panicking, so a debug build
//! handling input it does not control — `cargo test` runs each test on a 2 MiB thread — wraps
//! the call in [`run_with_stack`], which runs it on a thread reserving [`STACK_SIZE`].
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
//!   default features off for a format-and-strip build.
//! - `locations` — `JsonOptions::locations`, adding a `loc` (line and column) to every node
//!   of the wire.
//!
//! The underscored features (`_tape`, `_internal_*`) are tsv's own plumbing, not for consumers
//! ([Stability](#stability)).
//!
//! ## Stability
//!
//! This release exposes no AST: parsing returns the wire JSON, in acorn-typescript's shape,
//! which `@fuzdev/tsv-parse-wasm`'s [`tsv_ast.d.ts`] types.
//!
//! [`tsv_ast.d.ts`]: https://github.com/fuzdev/tsv/blob/main/crates/tsv_wasm/types/tsv_ast.d.ts
//!
//! Items hidden from these docs (`__private`, `ast` and every other `#[doc(hidden)]` item)
//! and the underscored features (`_tape`, `_internal_*`) are tsv's own plumbing for its sibling
//! crates, which pin each other exactly; they change in any release, outside semver.

#![warn(missing_docs)]

#[doc(hidden)]
// See `ast` below.
#[expect(rustdoc::private_intra_doc_links)]
pub mod __private;
#[doc(hidden)]
// A hidden module renders nowhere public, so its links to private items are maintainer
// navigation (`docs:audit` documents private items); only the public-only docs.rs build
// fires the lint, which `docs:audit:docsrs` denies everywhere else. Its private links are
// all in the `json` writer.
#[cfg_attr(feature = "json", expect(rustdoc::private_intra_doc_links))]
pub mod ast;
mod dialect;
mod formatter;
mod goal;
mod imports;
mod lexer;
mod parser;
mod printer;
mod strip;

use __private::{PrinterInputs, Reading, format_folded_in, parse_folded_into};
use ast::{AstStores, AstView, ParsedTsRef, Program};
use tsv_lang::doc::arena::{DocArena, DocId, OneShotDocArena, with_one_shot_doc_arena};
use tsv_lang::is_format_ignore_directive;
use tsv_lang::printing::{FoldedSource, LineBreaks, LineTable};
use tsv_lang::{CommentFreeWindow, EmbedContext};
pub use tsv_lang::{
    Error, ErrorKind, ErrorReport, Result, STACK_SIZE, Span, WirePoint, run_with_stack,
};
use tsv_lang::{LeadingBom, LineRule, WireCoordinates};

// `tests/public_reexports.rs` (outside this crate) names every item above through this
// crate's path: cargo-semver-checks cannot see a dropped or demoted re-export.

// The README's example compiles as a doctest, so the crates.io page cannot drift.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

pub use dialect::{Dialect, ParseDialectError};
pub use formatter::Formatter;
pub use goal::{Goal, ParseGoalError};
pub use imports::{
    ImportPhase, ImportRecord, ImportRecordKind, Imports, ImportsOptions, TypeOnly, parse_imports,
    parse_imports_with,
};
pub use strip::{
    StripError, StripOptions, StripRefusedConstruct, Stripped, strip, strip_and_parse_imports,
    strip_and_parse_imports_with, strip_with,
};

/// The coordinates a TypeScript document's positions are reported in — acorn's: a
/// leading BOM **counted** (acorn reads U+FEFF as whitespace, so it is one UTF-16 unit at
/// offset 0), and ECMAScript's line terminators (LF, CR, CRLF as one, U+2028, U+2029).
/// The wire writer's tables and every parse error's point (`Error::wire_point`, and
/// the `line:col` its message prints) read this one statement. Hidden: plumbing for the
/// sibling crates.
#[doc(hidden)]
pub const WIRE_COORDINATES: WireCoordinates =
    WireCoordinates::new(LineRule::Ecmascript, LeadingBom::Counted);

/// Build an *output* printer — pre-sizes the output buffer to the source
/// length for the rendering path. Used by the entry points that write the
/// buffer and return a `String` (`format`, `format_canonical`).
fn make_printer<'a>(
    arena: &'a DocArena,
    inputs: &PrinterInputs<'a>,
    embed: EmbedContext,
) -> printer::Printer<'a> {
    printer::Printer::with_context(arena, inputs, embed, inputs.source.len())
}

/// Build a *doc-only* printer for the embedding entry points (`build_*_doc`):
/// they emit a `DocId` into the caller's arena and never render, so the
/// source-length output buffer [`make_printer`] reserves would be a pure
/// per-call allocation (one per template `{expr}` / directive / `<script>`).
/// A zero-capacity `String` does not allocate, so the buffer stays free unless
/// something writes to it — which these paths never do.
fn make_doc_printer<'a>(
    arena: &'a DocArena,
    inputs: &PrinterInputs<'a>,
    embed: EmbedContext,
) -> printer::Printer<'a> {
    printer::Printer::with_context(arena, inputs, embed, 0)
}

/// Run `build` on a doc-only printer over `inputs` ([`make_doc_printer`]), then hand the
/// comment-free window its searches drew back to the embedding printer
/// (`PrinterInputs::comment_free_window`), so the next island that printer constructs —
/// and its own next ask — start from where this one left off; likewise its answer to the
/// statement tail's comment question (`PrinterInputs::has_paren_closing_comment`), so no
/// later island scans the array again.
fn with_doc_printer<'a, R>(
    arena: &'a DocArena,
    inputs: &PrinterInputs<'a>,
    embed: EmbedContext,
    build: impl FnOnce(&printer::Printer<'a>) -> R,
) -> R {
    let printer = make_doc_printer(arena, inputs, embed);
    let out = build(&printer);
    if let Some(window) = inputs.comment_free_window {
        window.take_from(&printer.comment_free_gap);
    }
    if let Some(answer) = inputs.has_paren_closing_comment
        && let Some(asked) = printer.has_paren_closing_comment.get()
    {
        answer.set(Some(asked));
    }
    out
}

/// Parse and format `source` in one call, with no source type named.
///
/// Carriage returns (`\r\n` and a lone `\r`) are folded to `\n` ahead of the parse, so
/// the output is LF-only.
/// A leading byte-order mark is dropped (a caller that keeps a file's BOM writes it back
/// itself), and a source with nothing to print — empty, or whitespace alone — formats to the
/// empty string, not to a newline.
///
/// No goal is named, so the parse is the bare-name tier of [Goals](crate#goals) — `Module`,
/// retried at `Script` only if that fails — which is what every format surface that takes
/// no source type from its caller runs. [`format_with`] names a goal.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// assert_eq!(tsv_ts::format("let x:number=1")?, "let x: number = 1;\n");
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores and doc arena, each kept for the next call while it
/// holds at most 1 MiB and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error under both goals (the one [Goals](crate#goals) picks).
pub fn format(source: &str) -> Result<String> {
    format_as(source, Reading::default())
}

/// How [`format_with`] and [`Formatter::format_with`] parse.
///
/// The default is [`format()`]'s: no goal named, so `Module`, retried at `Script` only if
/// that fails ([Goals](crate#goals)), and TypeScript ([Dialects](crate#dialects)).
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// use tsv_ts::{FormatOptions, Goal, format_with};
///
/// let options = FormatOptions::new().goal(Goal::Script);
/// assert_eq!(format_with("with (a) b", options)?, "with (a) b;\n");
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct FormatOptions {
    reading: Reading,
}

impl FormatOptions {
    /// The default options: no goal named, and [`Dialect::Ts`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            reading: Reading::ts(None),
        }
    }

    /// Parse at exactly `goal`, with no Module-to-Script fallback: a source the goal's
    /// grammar rejects is an error even when the other goal would accept it (`with (a) b;`
    /// is an error under [`Goal::Module`]; `import x from 'y';` is one under
    /// [`Goal::Script`]). Default: none, the fallback of [Goals](crate#goals).
    #[must_use]
    pub const fn goal(mut self, goal: Goal) -> Self {
        self.reading.goal = Some(goal);
        self
    }

    /// Read the source in `dialect`, in both attempts of the fallback too. Default
    /// [`Dialect::Ts`] ([Dialects](crate#dialects)).
    ///
    /// ```
    /// # fn main() -> tsv_ts::Result<()> {
    /// use tsv_ts::{Dialect, FormatOptions, format, format_with};
    ///
    /// let source = "f(a<b, c>(d))";
    /// let js = FormatOptions::new().dialect(Dialect::Js);
    /// assert_eq!(format_with(source, js)?, "f(a < b, c > d);\n");
    /// assert_eq!(format(source)?, "f(a<b, c>(d));\n");
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub const fn dialect(mut self, dialect: Dialect) -> Self {
        self.reading.dialect = dialect;
        self
    }
}

/// [`format()`] under `options`: the goal it parses at, and the dialect it reads.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// use tsv_ts::{FormatOptions, Goal, format_with};
///
/// assert_eq!(format_with("with (a) b", FormatOptions::new().goal(Goal::Script))?, "with (a) b;\n");
/// assert!(format_with("with (a) b", FormatOptions::new().goal(Goal::Module)).is_err());
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores and doc arena, each kept for the next call while it
/// holds at most 1 MiB and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error at the options' goal, or under both goals when none is named (the one
/// [Goals](crate#goals) picks).
pub fn format_with(source: &str, options: FormatOptions) -> Result<String> {
    format_as(source, options.reading)
}

fn format_as(source: &str, reading: Reading) -> Result<String> {
    ast::with_one_shot_stores(source.len(), |stores| {
        with_one_shot_doc_arena(|arena| {
            format_in(source, reading, stores, move |folded| {
                OneShotDocArena::get(arena, folded)
            })
        })
    })
}

/// The one format path, shared by the one-shot functions and [`Formatter`]: fold, parse into
/// `stores`, then print into the doc arena `doc_arena` hands over once the parse has
/// succeeded (handed the folded text, so a fresh one is sized to it and a failed parse never
/// builds one). Nothing borrowed from the stores or the doc arena escapes: the result is
/// owned.
pub(crate) fn format_in<D: std::borrow::Borrow<DocArena>>(
    source: &str,
    reading: Reading,
    stores: &mut AstStores,
    doc_arena: impl FnOnce(&str) -> D,
) -> Result<String> {
    // The format path's line-terminator fold, ahead of the parse — see
    // `tsv_lang::printing::normalize_carriage_returns` for why it belongs here and not on
    // the finished string. `parse` deliberately does NOT do this: its offsets are a
    // drop-in contract over the author's own bytes.
    let folded = tsv_lang::printing::normalize_carriage_returns(source);
    let program = parse_folded_into(&folded, reading, stores)?;
    let doc_arena = doc_arena(folded.text());
    let parsed = __private::parsed_ref(&program, stores);
    Ok(format_folded_in(parsed, &folded, doc_arena.borrow()))
}

/// The shared body of `__private::format_ast_in` and `format_folded_in`: the one place the
/// intent-preserving format merges its comments, registers them and hands the printer its
/// table.
fn format_document_in(
    parsed: ParsedTsRef<'_>,
    source: &str,
    line_breaks: LineBreaks<'_>,
    arena: &DocArena,
) -> String {
    // The printer's comment VIEW: a byte-adjacent indentable pair is one comment (the rule,
    // and why it is a view rather than a parse, is `tsv_lang::merge_nestled_block_comments`).
    let comments = tsv_lang::merge_nestled_block_comments(
        source,
        parsed.view.comments(parsed.program.comments),
    );
    // The print-once comment ledger's expectation for this document (diagnostic; see
    // `tsv_lang::comment_ledger`) — the MERGED list, which is the one the printers emit. A
    // Svelte host registers its own `Root.comments`, so an embedded `<script>` never
    // reaches here.
    #[cfg(feature = "_internal_comment_check")]
    tsv_lang::comment_ledger::register_parsed(source, &comments);
    format_program_in(parsed, source, &comments, line_breaks, arena, false)
}

/// The shared body of every format: given the document's line verdict (the arena-parked
/// table behind it is filled only if a line question falls back to it — one warm table
/// across a multi-file driver's files instead of a fresh Vec per file), build the printer,
/// render, park the table. `canonical` switches the printer into canonical mode after
/// construction — the build takes the real table (comment classification needs it) and
/// `set_canonical` then erases only the *layout* table, so blank-line / expansion reads
/// collapse while classification keeps the real lines.
fn format_program_in(
    parsed: ParsedTsRef<'_>,
    source: &str,
    comments: &[ast::Comment],
    line_breaks: LineBreaks<'_>,
    arena: &DocArena,
    canonical: bool,
) -> String {
    // The intent-preserving entry points read lines off `source` with `\n` alone, so they
    // take CR-folded text; the canonical reprint erases those reads and is exempt.
    debug_assert!(
        canonical || !source.contains('\r'),
        "a format entry point takes CR-folded text (`tsv_lang::printing::normalize_carriage_returns`)"
    );
    let inputs = PrinterInputs::for_document(
        source,
        comments,
        parsed.view,
        line_breaks.table(),
        parsed.program.dialect,
    );
    // This printer IS the document — a break after any doc it builds is its own, so an
    // emitter may defer a `//` to the end of a line.
    let mut printer = make_printer(arena, &inputs, EmbedContext::line_owning());
    if canonical {
        printer.set_canonical();
    }
    printer.print_program(parsed.program);
    let output = printer.into_string();
    arena.park_line_breaks_scratch(line_breaks.into_scratch());
    output
}

/// How [`parse_to_json_with`] parses and what its wire carries.
///
/// The default is [`parse_to_json`]'s: [`Goal::Module`], [`Dialect::Ts`], the span-only wire.
/// The example's `locations` requires the `locations` feature.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// # #[cfg(feature = "locations")]
/// # {
/// use tsv_ts::{Goal, JsonOptions, parse_to_json_with};
///
/// let options = JsonOptions::new().goal(Goal::Script).locations(true);
/// let json = parse_to_json_with("with (a) b;", options)?;
/// assert!(json.contains(r#""sourceType":"script""#));
/// assert!(json.contains(r#""loc":"#));
/// # }
/// # Ok(())
/// # }
/// ```
#[cfg(feature = "json")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct JsonOptions {
    goal: Goal,
    dialect: Dialect,
    #[cfg(feature = "locations")]
    locations: bool,
}

#[cfg(feature = "json")]
impl JsonOptions {
    /// The default options: [`Goal::Module`], [`Dialect::Ts`], the span-only wire.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            goal: Goal::Module,
            dialect: Dialect::Ts,
            #[cfg(feature = "locations")]
            locations: false,
        }
    }

    /// Parse at exactly `goal`, with no retry (see [Goals](crate#goals)). Default
    /// [`Goal::Module`].
    #[must_use]
    pub const fn goal(mut self, goal: Goal) -> Self {
        self.goal = goal;
        self
    }

    /// Read the source in `dialect`. Default [`Dialect::Ts`]
    /// ([Dialects](crate#dialects)).
    #[must_use]
    pub const fn dialect(mut self, dialect: Dialect) -> Self {
        self.dialect = dialect;
        self
    }

    /// Add a `loc` to every node: the line (1-based) and column (0-based, UTF-16 code
    /// units) of its own `start` / `end`, under ECMAScript's line terminators (LF, CR, CRLF,
    /// U+2028, U+2029), which are acorn's. `tsv parse --locations` writes it. Default
    /// `false`, the span-only wire. Requires the `locations` feature.
    #[cfg(feature = "locations")]
    #[must_use]
    pub const fn locations(mut self, locations: bool) -> Self {
        self.locations = locations;
        self
    }
}

// Options are plain data a caller may build once and share across threads; pin that so a
// field added later cannot take it away unnoticed.
const _: () = {
    const fn assert_send_sync_static<T: Send + Sync + 'static>() {}
    assert_send_sync_static::<FormatOptions>();
    assert_send_sync_static::<StripOptions>();
    assert_send_sync_static::<ImportsOptions>();
    #[cfg(feature = "json")]
    assert_send_sync_static::<JsonOptions>();
};

/// Parse `source` as a module and return its wire JSON AST: compact JSON in the
/// acorn-typescript shape, every node's `start` / `end` a UTF-16 offset and no `loc`.
///
/// The span-only wire every binding ships and `tsv parse` writes by default. Line and
/// column are a pure function of those offsets plus the source, so a consumer holding the
/// source loses nothing; `JsonOptions::locations` (the `locations` feature) adds them. The
/// source is read as written — no line-terminator fold — so the offsets index the caller's
/// own text.
///
/// The goal is [`Goal::Module`], with no retry (see [Goals](crate#goals));
/// [`parse_to_json_with`] names another.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// let json = tsv_ts::parse_to_json("let x;")?;
/// assert!(json.starts_with(r#"{"type":"Program","start":0,"end":6,"#));
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error at the module goal.
#[cfg(feature = "json")]
pub fn parse_to_json(source: &str) -> Result<String> {
    parse_to_json_with(source, JsonOptions::new())
}

/// [`parse_to_json`] under `options`: the goal it parses at (exact, no retry), the dialect it
/// reads, and whether the wire carries `loc`.
///
/// ```
/// # fn main() -> tsv_ts::Result<()> {
/// use tsv_ts::{Goal, JsonOptions, parse_to_json_with};
///
/// let json = parse_to_json_with("with (a) b;", JsonOptions::new().goal(Goal::Script))?;
/// assert!(json.contains(r#""sourceType":"script""#));
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// A parse error at the options' goal.
#[cfg(feature = "json")]
pub fn parse_to_json_with(source: &str, options: JsonOptions) -> Result<String> {
    ast::with_one_shot_stores(source.len(), |stores| {
        let reading = Reading {
            goal: Some(options.goal),
            dialect: options.dialect,
        };
        let program = __private::parse_as_into(source, reading, stores)?;
        let parsed = __private::parsed_ref(&program, stores);
        #[cfg(feature = "locations")]
        if options.locations {
            return Ok(wire_string(
                __private::convert_ast_json_bytes_with_locations(parsed, source),
            ));
        }
        Ok(__private::convert_ast_json_string(parsed, source))
    })
}

/// The wire's bytes as the `String` they are: the writer emits source slices and ASCII
/// fragments alone.
#[cfg(feature = "locations")]
#[expect(clippy::expect_used)]
fn wire_string(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("writer emits valid UTF-8 (source slices + ASCII fragments)")
}

/// Build an embedding [`parser::Parser`] at `base_offset`, run `f` over it, then the
/// host's `host_check` over what `f` returned. What `f` returns borrows nothing. It
/// runs through the driver the standalone parse takes too
/// (`parser::parse_retrying_acorn_followers`), so a failed parse that gave a
/// type-argument list up to tsc's comparison is run once more reading acorn-typescript's
/// lists — which is why `f` is `Fn`. A host refusal fails the parse it judged, so a
/// head the host refuses under tsc's comparison is re-read the same way; an entry point
/// whose host refuses nothing passes `|_, _| Ok(())`. Where both readings fail, the
/// re-read's error is the one reported: Svelte reads every embedded text as
/// acorn-typescript does, so that error lands where Svelte's does.
///
/// An error leaves here positioned in the host document and context-free. Its point is
/// the host's to take: `source` is a slice of that document, so a context taken over it
/// would read a host-absolute position against the wrong text and clamp it to a
/// plausible-but-wrong point. The host fills it over the whole document instead.
///
/// Every `pub` function over this takes its `host_check` as a `&dyn Fn`: `Parser` is generic,
/// so a function another crate instantiates compiles the whole parser again there.
fn with_embedding_parser<T>(
    source: &str,
    base_offset: usize,
    host: __private::IslandHost,
    stores: &mut AstStores,
    f: impl Fn(&mut parser::Parser<'_, false>) -> std::result::Result<T, Error>,
    host_check: impl Fn(AstView<'_>, &T) -> std::result::Result<(), Error>,
) -> Result<T> {
    parser::parse_retrying_acorn_followers(
        source,
        base_offset,
        host,
        Goal::Module,
        stores,
        true,
        f,
        host_check,
    )
}

/// Run `build` on the doc-only printer a whole `<script>` program prints through: its own
/// island-local comments in the merged view, the host's `source` and `line_table`, and the
/// program's span start as the document start the format-ignore placement floor reads
/// (`Printer::program_start`) — the environment `build_program_doc` documents.
fn with_program_printer<R>(
    arena: &DocArena,
    program: &Program,
    view: AstView<'_>,
    source: &str,
    line_table: LineTable<'_>,
    embed: EmbedContext,
    build: impl FnOnce(&mut printer::Printer<'_>) -> R,
) -> R {
    let comments = tsv_lang::merge_nestled_block_comments(source, view.comments(program.comments));
    let inputs = PrinterInputs::for_document(source, &comments, view, line_table, program.dialect);
    let mut printer = make_doc_printer(arena, &inputs, embed);
    printer.program_start = program.span.start;
    build(&mut printer)
}

/// Printer buffer-population sampling for `tsv_debug buffer_sizes`. Behind the
/// `_internal_buffer_stats` feature (off in production builds).
#[cfg(feature = "_internal_buffer_stats")]
#[doc(hidden)]
pub use printer::buffer_stats::{
    BufferInlineCapacities, BufferStats, inline_capacities, set_buffer_stats, take_buffer_stats,
};

/// Drive the raw lexer over `source` and return a deterministic, line-per-token
/// dump (`<kind> <start>..<end> [decoded=…]`, terminated by `Eof` or `ERROR …`).
///
/// The differential gate for lexer changes: two lexer implementations are
/// token-identical iff this string matches for every corpus file. It exercises
/// the **context-free** `next_token` dispatch only —
/// the parser-driven `read_regex_literal` / `continue_template_from_brace` paths
/// aren't reached by a raw `next_token` loop (a `/` lexes as division, a `}` as a
/// brace), so those stay gated by the AST/format byte-identity suites. Behind the
/// `_internal_debug_lex` feature (off in production builds); used by `tsv_debug lex_diff`.
#[cfg(feature = "_internal_debug_lex")]
#[doc(hidden)]
pub fn debug_token_stream(source: &str) -> String {
    use crate::lexer::{Lexer, TokenKind};
    use std::fmt::Write as _;

    let mut lexer = Lexer::at_offset(source, 0);
    let mut out = String::new();
    loop {
        match lexer.next_token() {
            Ok(token) => {
                let _ = write!(out, "{:?} {}..{}", token.kind, token.start, token.end);
                if let Some(decoded) = lexer.decoded_str() {
                    let _ = write!(out, " decoded={decoded:?}");
                }
                out.push('\n');
                if matches!(token.kind, TokenKind::Eof) {
                    break;
                }
            }
            Err(err) => {
                let _ = writeln!(out, "ERROR {err:?}");
                break;
            }
        }
    }
    out
}

/// The **reserved** control-flow and declaration keywords the lexer recognizes —
/// the 38 words that head a statement or declaration, as distinct from the
/// type-name and literal keywords the lexer also lexes. Behind the `_internal_debug_lex`
/// feature (off in production builds), like `debug_token_stream`.
///
/// This is the independent oracle for `tsv_debug`'s `SHAPE_KEYWORDS` drift guard.
/// A shape key keeps a keyword verbatim but abstracts an ordinary identifier to
/// `IDENT`, so `return⟨⟩` and `IDENT⟨⟩` name different bugs. A reserved word that
/// is missing from `SHAPE_KEYWORDS` degrades to `IDENT` and silently merges its
/// bug into the generic-identifier entry — a quiet failure nothing else notices.
/// The guard test asserts every word returned here is present in that table.
///
/// The set is the lexer's full keyword table (52 words) minus the 14 that are
/// *not* control-flow/declaration reserved words: the 4 literals
/// (`true`/`false`/`null`/`undefined`), the 9 primitive type-name keywords
/// (`number`/`string`/`boolean`/`any`/`never`/`unknown`/`object`/`symbol`/`bigint`),
/// and `debugger`. `void` stays in the set — it is the `void` unary operator, not
/// a type name.
#[cfg(feature = "_internal_debug_lex")]
#[doc(hidden)]
pub fn reserved_words() -> &'static [&'static str] {
    &[
        "const",
        "let",
        "var",
        "void",
        "new",
        "instanceof",
        "in",
        "return",
        "if",
        "else",
        "for",
        "while",
        "do",
        "switch",
        "case",
        "default",
        "break",
        "continue",
        "try",
        "catch",
        "finally",
        "throw",
        "function",
        "class",
        "enum",
        "typeof",
        "delete",
        "async",
        "await",
        "this",
        "super",
        "extends",
        "export",
        "import",
        "from",
        "as",
        "satisfies",
        "yield",
    ]
}
