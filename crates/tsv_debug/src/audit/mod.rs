//! The **audit substrate** — the reusable machinery an audit command builds on.
//!
//! A tsv audit takes a corpus of sources, checks a property of each, and grades
//! the findings against a policy. The pieces that recur across audits live here so
//! a new audit instantiates them rather than copying them:
//!
//! - [`ratchet`] — the "every line is a known bug, the file shrinking is the goal"
//!   snapshot gate (the shape a large, churny finding set needs instead of a count).
//! - [`census`] — the raw-text comment-trivia scanners behind the comment census
//!   (`census_audit`): per-language extraction that never consults the parser's
//!   own comment carrying, so parse-time drops are visible.
//! - [`sweep`] — the pristine-format corpus loop the as-authored audits
//!   (`razor_audit`, `fabrication_audit`, `census_audit`, `width_audit`,
//!   `swallow_audit`, `comment_audit`) share: skip/read/format bookkeeping with a
//!   per-file visitor, and the human + `--json` report tails for it. Runs on
//!   [`parallel`]'s pool, like the injection audits.
//! - [`parallel`] — the stride-chunked worker pool the injection audits and the
//!   pristine sweep run on, and the `_internal_comment_check`-gated arming bracket the
//!   ledger-driven ones wrap it in.
//! - [`vacuity`] — the two-layer guard that refuses to grade nothing: the
//!   scope-free floor every corpus-walking audit calls on its own denominator,
//!   and the default-corpus pin above it.
//! - [`panic_hook`] — the suppressed-default-hook bracket every corpus walk that
//!   formats under `catch_unwind` installs, so N crashing files do not print N
//!   backtraces over the report.
//! - [`shape`] — the markup arm of the line-shape alphabet those snapshots key
//!   on, shared so two ratchets cannot drift into meaning different things by
//!   the same key.
//! - [`excerpt`] — the report side of the same coin: which source line an offset
//!   sits on, and where two outputs first disagree. Not a key — see its docs on
//!   why an excerpt and a snapshot key pull in opposite directions.
//! - [`repro`] — the byte-exact repro directory a mutation audit writes for a
//!   finding (`base` / `variant` / `ftry` / `ftry2` + a note), so the two
//!   authoring-independence audits' `--dump-dir` output is one shape by
//!   construction rather than by having been copied.
//! - [`examples`] — the bounded, `--jobs`-deterministic example set every audit's
//!   per-shape aggregate keeps its reproducers in.
//! - [`tally`] — run-level tally primitives (the capped path-sample bucket the
//!   injection audits' skipped files, the sweep's panicking inputs and the two
//!   mutation audits' base-non-idempotent seeds share).
//! - [`node_edge`] — the wire-tree walker keying an injection offset to its
//!   enclosing AST node + child-role edge, the coarse companion to `sites`'
//!   file-independent shape keying.
//! - [`sites`] — site enumeration + file-independent shape keying for the
//!   gap-injection and blank-injection audits.
//! - [`properties`] — the per-input property layer: the panic-safe ledger format
//!   and verify verdicts, plus the shared parse-to-wire / reparse-skeleton
//!   primitives.
//! - [`report`] — the shared reporting envelope (`{severity, confidence, site,
//!   example, detail}`) and the human / JSON printers.
//!
//! `gap_audit`, `blank_audit`, and `ignore_audit` are the consumers of the whole
//! substrate; [`ratchet`] additionally serves `fabrication_audit`, `census_audit`,
//! `width_audit`, `build_fanout_audit`, `compile_corpus_compare --ratchet` and the strip
//! fixture gate ([`crate::strip_fixtures`]), which drive no ledger. The
//! modules are written generic where a second consumer would actually reuse them,
//! and no further.

// Always compiled: `properties` hosts the reparse primitives the `roundtrip_audit`
// / `fuzz` commands share, which are not behind `_internal_comment_check`. (Its ledger /
// verify layer is internally feature-gated.)
pub(crate) mod properties;

// The census scanners are NOT gated: `census_audit` lexes comment trivia off raw
// text (its independence from the parser's comment carrying is the whole point),
// so it drives no ledger and must exist in a default build.
pub(crate) mod census;

// The ratchet is NOT gated: `compile_corpus_compare --ratchet` (the validation-suite
// gate) drives no comment ledger, so it must exist in a default build. It is pure
// generic snapshot plumbing with no ledger dependency of its own.
pub(crate) mod ratchet;

// The pristine-format sweep is NOT gated: four of its six consumers
// (`fabrication_audit`, `census_audit`, `width_audit`, `razor_audit`) drive no
// instrumentation seam and exist in a default build; `swallow_audit` and
// `comment_audit` drain theirs through `sweep_pristine_armed`.
pub(crate) mod sweep;

// The vacuity guard is NOT gated, and reaches further than the sweep: nine of its
// callers (`canonicalize`, `binding`, `neutrality`, `roundtrip`, `authoring`,
// `paren`, `render`, `fuzz`, `variant`) drive no sweep, and several exist in a
// default build.
pub(crate) mod vacuity;

// The panic-hook brackets are NOT gated: `sweep` installs the suppressing one in a
// default build, and `ArmedRun` (gated, in `parallel`) holds the same one — one
// definition, so the two corpus-walk shapes cannot drift into silencing panics
// differently. The capturing one serves the fuzzers, which report each panic's text.
pub(crate) mod panic_hook;

// The capped path sample is NOT gated: `sweep`'s panic bucket is one, and that
// bucket is what makes suppressing the hook lossless rather than silencing.
pub(crate) mod tally;

// The line-shape alphabet is NOT gated, for the same reason and the same
// consumers — it is pure text keying with no seam of its own.
pub(crate) mod shape;

// The report-side excerpting is NOT gated either, and its consumers are wider than the
// ratchets': `authoring_audit`, `paren_audit`, `razor_audit` and `lex_diff` all exist in a
// default build.
pub(crate) mod excerpt;

// The repro writer is NOT gated, for the same reason: `authoring_audit` and `paren_audit`
// both exist in a default build.
pub(crate) mod repro;

// The worker pool is NOT gated: the pristine sweep runs on it, and four of the sweep's
// audits (`razor_audit`, `census_audit`, `width_audit`, `fabrication_audit`, through
// [`sweep`]) drive no instrumentation seam and exist in a default build. Only the
// module's `ArmedRun` — which arms `tsv_lang::comment_ledger` — carries the gate,
// on the item rather than here.
pub(crate) mod parallel;

// The injection machinery is only reachable through `gap_audit` / `blank_audit`,
// both themselves behind the `_internal_comment_check` feature (they arm
// `tsv_lang::comment_ledger`), so gate these too — otherwise they read as dead
// code in a default build.
#[cfg(feature = "_internal_comment_check")]
pub(crate) mod examples;
#[cfg(feature = "_internal_comment_check")]
pub(crate) mod node_edge;
#[cfg(feature = "_internal_comment_check")]
pub(crate) mod report;
#[cfg(feature = "_internal_comment_check")]
pub(crate) mod sites;
