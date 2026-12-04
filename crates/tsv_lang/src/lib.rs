//! Support crate for tsv's language crates — [`tsv_ts`](https://docs.rs/tsv_ts),
//! [`tsv_css`](https://docs.rs/tsv_css) and [`tsv_svelte`](https://docs.rs/tsv_svelte).
//! Depend on one of those, not on this one.
//!
//! **No stability promise outside the items they re-export:** [`Error`], [`ErrorKind`],
//! [`ErrorReport`], [`Result`], [`WirePoint`], [`Span`], and the sized-stack pair
//! [`STACK_SIZE`] and [`run_with_stack`].
//! Everything else here — the wire coordinates, the doc IR, the printing
//! helpers, the wire-JSON writer, the comment scans, the depth limits, every item hidden from these docs — and the
//! underscored features (`_json`, `_locations`, `_tape`, `_tape_literals`, `_internal_*`) are tsv's own plumbing for its sibling crates, which pin each other
//! exactly; they change in any release, outside semver.
//!
//! Part of [tsv](https://github.com/fuzdev/tsv).

#![warn(missing_docs)]

// A map of the source, most of it hidden:
// - `Span` - a byte range in a source: what the public API reports (an error's range, an
//   import record's positions) and what every internal tree node carries
// - `WireCoordinates` / `WirePoint` - a language's position coordinates (its line rule
//   and how it counts a leading BOM), and one position in them
// - `WireTables` / `WirePositions` - what a wire writer emits positions from (the
//   byte→UTF-16 map, and the line table under the `_locations` feature);
//   `LocationMapper` - the line/column view a `loc` emitter reads from them
// - `Error` - error types and result aliases
// - `STACK_SIZE` / `run_with_stack` - the stack the parsers and printers are sized for,
//   and a way to run on one
// - `DepthBudget` / `NESTING_LIMIT` / `SPINE_LIMIT` - the parsers' depth limits
// - `OutputBuffer` - shared printer output utilities
// - `PRINT_WIDTH` / `TAB_WIDTH` / `INDENT` - hardcoded formatter settings, and
//   `EmbedContext` / `LayoutMode` / `RootChain` - the per-input embedding state
// - `Comment` - shared comment type
// - `census` - opt-in perf census counters (`_internal_census` feature)
// - `comment_ledger` - print-once comment ledger (`_internal_comment_check` feature)
// - `fanout_probe` - opt-in work counters for the fanout audit (`_internal_fanout_check` feature)
// - `ast_census_probe` - opt-in parser allocation-demand counters (`_internal_ast_census` feature)
// - `phase_timing` - opt-in render timing for `tsv_debug profile` (`_internal_phase_timing` feature)
// - `doc` - document builder primitives for prettier-compatible formatting
// - `printing` - shared printing utilities for printers
// - `source_scan` - trivia-aware source scanning between AST nodes
// - `estimated_json_capacity` - pre-size heuristic for the wire-JSON output buffer
// - `JsonWriter` - shared wire-JSON emission substrate (`_json` feature)
// - `FxHasher` / `FxHashMap` / `FxHashSet` - dep-free multiply-xor hasher for the
//   side tables
// - `store` - contiguous typed stores, their handles and the list-building scratch stack
// - `packed` - `PackedF64`, an `f64` at 4-byte alignment for the AST enums that hold one
// - `swar` - word-at-a-time byte-search kernels shared by the line scans, the
//   wire-JSON escape prescan, and the lexers' token-body scans
// - `tape` - the binary parse wire's types, constants and generated schema tables
//   (`_tape` feature)
// - `value_runs` - the `value_runs!` declaration of a language crate's stores of the
//   lists built by value, and the field shapes a store set's tests read

#[cfg(feature = "_internal_ast_census")]
#[doc(hidden)]
pub mod ast_census_probe;
#[doc(hidden)]
pub mod census;
mod comment;
#[cfg(feature = "_internal_comment_check")]
#[doc(hidden)]
pub mod comment_ledger;
mod config;
mod depth;
#[doc(hidden)]
// A hidden module renders nowhere public, so its links to private items are maintainer
// navigation (`docs:audit` documents private items); only the public-only docs.rs build
// fires the lint, which `docs:audit:docsrs` denies everywhere else.
#[expect(rustdoc::private_intra_doc_links)]
pub mod doc;
mod error;
mod escapes;
#[doc(hidden)]
pub mod fanout_probe;
mod hash;
#[cfg(feature = "_json")]
mod json_writer;
mod location;
mod output;
#[doc(hidden)]
pub mod packed;
#[doc(hidden)]
pub mod phase_timing;
#[doc(hidden)]
// See `doc` above.
#[expect(rustdoc::private_intra_doc_links)]
pub mod printing;
mod sizing;
#[doc(hidden)]
// See `doc` above.
#[expect(rustdoc::private_intra_doc_links)]
pub mod source_scan;
mod span;
mod stack;
#[doc(hidden)]
pub mod store;
#[doc(hidden)]
// See `doc` above.
#[expect(rustdoc::private_intra_doc_links)]
pub mod swar;
#[cfg(feature = "_tape")]
#[doc(hidden)]
pub mod tape;
#[doc(hidden)]
pub mod value_runs;
mod whitespace;
#[cfg(feature = "_json")]
mod wire_sink;

#[doc(hidden)]
pub use comment::{
    ClassifiedComments, Comment, CommentFreeWindow, CommentPosition, GapTrail, GapTrailScan,
    classify_comment, comments_in_source_after_comment, comments_in_source_from,
    comments_in_source_range, comments_on_page_from, comments_on_page_in_range,
    comments_to_emit_from, comments_to_emit_in_range, directive_alone_on_line,
    find_first_comment_from, has_comments_on_page_from, has_comments_on_page_in_range,
    has_comments_to_emit_from, has_comments_to_emit_in_range, has_line_comments_from,
    has_line_comments_in_range, has_line_spanning_comments_to_emit_from,
    has_line_spanning_comments_to_emit_in_range, has_multiline_block_comments_on_page_from,
    has_multiline_block_comments_on_page_in_range, is_format_ignore_directive,
    is_format_ignore_range_end, is_format_ignore_range_start, is_honored_format_ignore,
    is_indentable_block, is_region_end_marker, is_tree_shaking_annotation,
    merge_nestled_block_comments, nestled_run_start, owned_leading_comment_at,
    range_too_narrow_for_a_comment,
};
#[doc(hidden)]
pub use config::{EmbedContext, INDENT, LayoutMode, PRINT_WIDTH, RootChain, TAB_WIDTH};
#[doc(hidden)]
pub use depth::{
    DepthBudget, DepthLimit, NESTING_FLOOR, NESTING_LIMIT, NESTING_SPINE_WEIGHT, SPINE_LIMIT,
    SpineCount,
};
pub use error::{Error, ErrorKind, ErrorReport, Result};
#[doc(hidden)]
pub use hash::{FxHashMap, FxHashSet, FxHasher};
#[cfg(feature = "_json")]
#[doc(hidden)]
pub use json_writer::{JsonWriter, SpanHalf, SpanWords, StageRun, write_array, write_or_null};
pub use location::WirePoint;
#[doc(hidden)]
pub use location::{
    BOM, LocationMapper, Position, Wire, WirePositions, WireTables, leading_bom_len,
};
#[doc(hidden)]
pub use location::{LeadingBom, LineRule, WireCoordinates};
#[doc(hidden)]
pub use output::{OutputBuffer, write_indent};
#[doc(hidden)]
pub use sizing::estimated_json_capacity;
pub use span::Span;
pub use stack::{STACK_SIZE, run_with_stack};
#[doc(hidden)]
pub use whitespace::{
    is_js_whitespace, stop_byte_may_be_js_whitespace, trim_end_js_whitespace, trim_js_whitespace,
    trim_start_js_whitespace,
};
#[cfg(feature = "_json")]
#[doc(hidden)]
pub use wire_sink::WireSink;
