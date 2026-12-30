//! Ignore-directive honoring audit — the mechanized discovery of unhonored
//! `// prettier-ignore` / `format-ignore` positions.
//!
//! ## Why this exists
//!
//! Recognition of the ignore directive is centralized and correct
//! (`tsv_lang::is_format_ignore_directive`), but **consumption is a per-node opt-in the printer
//! makes at each position**, at scattered sites. A construct whose printer position is in that
//! set is emitted raw; any position NOT in it silently *reformats* an ignored construct, breaking
//! the drop-in `prettier-ignore` contract. This audit replaces a hand-kept guess-list of
//! *suspected* positions with a computed ledger, the same way `comments:audit` (the print-once
//! ledger) structurally guards the per-site `owned_by_node` comment model rather than trusting
//! each site by inspection.
//!
//! ## The invariant (per injected directive)
//!
//! For a node preceded by an ignore directive, the node's original source slice must appear
//! **verbatim** in the output (modulo the directive's own line). Since a seed file is a format
//! fixed point, every node is already canonical — so honoring and reformatting would be
//! indistinguishable. To make the difference observable, the node's interior whitespace is
//! **perturbed** (every structural space doubled): a doubled space can only be removed by
//! reformatting, never by preservation. So:
//!
//! - **honored** → the perturbed slice survives verbatim → it is a substring of the output.
//! - **not honored** → the perturbation collapses → the slice is NOT a substring = an
//!   [`IgnoreKind::Unhonored`] finding at that node's AST position.
//!
//! ## The six graded checks (per injected directive)
//!
//! 1. **Honoring** ([`IgnoreKind::Unhonored`]) — the original check above: the perturbed slice
//!    must survive the format verbatim.
//! 2. **Second-pass stability** ([`IgnoreKind::Unstable`]) — the accepted output is formatted
//!    once more and must be byte-identical: the mechanical guard on the relocation-transient
//!    class (a directive honored on pass 1 that an emitter relocates into a placement pass 2
//!    reads as inert — the annotation-head `␣⟨⟩//` transient's shape).
//! 3. **Scope / sibling control** ([`IgnoreKind::Overfrozen`]) — the same injection with every
//!    structural space OUTSIDE the node also doubled (in-region, exclusion-free) must format
//!    byte-identically to the primary output. A surviving doubled space outside the node means
//!    the freeze over-extends — the check that keeps over-freezing from reading as
//!    "honored".
//! 4. **Trailing inertness** ([`IgnoreKind::TrailingFrozen`]) — the directive appended to the
//!    END of the preceding line instead must not freeze the node: the decided placement
//!    floor (a directive freezes what follows it only when it is alone on its line — one
//!    trailing an opening `{`/`[`/`(`/`<` is inert, and one trailing the statement above
//!    freezes that statement).
//! 5. **Output reparse** ([`IgnoreKind::Unreparseable`]) — the accepted output must still
//!    parse. A freeze that drops a paren pair the position requires, or welds the frozen
//!    slice's `;` onto a trailing `//`, produces a dead document that no as-authored gate
//!    can reach; a bare parse per accepted injection (no wire) is what grades it. Runs
//!    per-candidate like honoring — the freeze's damage is the same at a narrower node.
//! 6. **Trailing honoring** ([`IgnoreKind::TrailingUnhonored`]) — at a statement of a
//!    statement list that ends its line, the directive appended to that line instead must
//!    freeze it, and the output must be a format fixed point (else
//!    [`IgnoreKind::Unstable`]).
//!
//! The companion checks (2–4, 6) run only on the **span-maximal node beginning on each line**: the
//! directive is inserted above the whole line, so it binds to the OUTERMOST construct beginning
//! there (a statement-head directive ignores the whole statement, in both tools), and a narrower
//! same-line candidate would grade that decided wider freeze as a finding. The honoring check
//! stays per-candidate.
//!
//! [`IgnoreKind::Panic`] (the injected directive crashed the formatter — production WASM is
//! `panic = "abort"`, so a crash is a DoS) is NEVER pinnable and always fails the gate; the
//! graded kinds are the ratcheted position ledger. The honoring check is a deliberately
//! **cheaper single-format check** than `blank_audit`'s F1 battery (a full F1 battery over an
//! injection sweep was measured at >40x the baseline CPU — disqualifying against the whole
//! `npm run check` budget): one format per injection, one substring test. The companion
//! checks add at most five more formats per injection — still far under an F1 battery, and
//! the whole audit stays in the `npm run check` budget.
//!
//! ## The finding key — AST position, not a token shape
//!
//! Unlike `gap_audit` / `blank_audit` (which key by [`site_shape`](crate::audit::sites::site_shape), a flat token key), this audit
//! keys by the node's **AST position** — `{enclosing-node-type}.{child-field}`, e.g.
//! `TSUnionType.types`, `TSTupleType.elementTypes`, `Program.body`. Honoring is a per-*position*
//! property (a position either has the printer opt-in or it doesn't), so the ledger is a ledger of
//! **positions**. A position that honors (check 1) can still appear via a companion-check
//! finding — `TRAILING_FROZEN` / `TRAILING_UNHONORED` / `OVERFROZEN` / `UNSTABLE` / `UNREPARSEABLE` at the same shape —
//! so "covered" means passing every graded check; the ledger names every `(kind, position)`
//! pair that fails one.
//!
//! ## Design
//!
//! Pure Rust, no sidecar, no new deps — the `fuzz` / `gap_audit` / `blank_audit` direction. Sites
//! come from a walk of the wire AST tree keyed to `code_regions` (the spans the AST says are JS),
//! so the perturbation lands only in JS. Each candidate node must (a) lie fully inside a JS region,
//! (b) **lead its own line** (modulo a single leading operator from `LINE_LEAD_OPERATORS` — a
//! `|`/`&` union/intersection separator or a conditional's `?`/`:` — so the directive binds to it),
//! and (c) have at least one **perturbable** structural space (a space
//! outside a string/template/comment/regex-literal interior). A node with none is skipped: it
//! reformats to itself, so honoring is untestable and uninteresting.
//!
//! ## Scope — what a green run does NOT prove
//!
//! - **JS positions only.** The TS/JS `//` directive is injected into `code_regions` — standalone
//!   `.ts`/`.svelte.ts` (whole file) and a `.svelte` component's `<script>` / `{expr}` slots. CSS
//!   (`/* prettier-ignore */`) and Svelte template markup (`<!-- prettier-ignore -->`) use different
//!   directive spellings and are a deliberate follow-up (CSS/Svelte parity), the same CSS deferral
//!   `blank_audit` makes.
//! - **Whitespace-reformatting positions only.** The perturbation is space-doubling, so a position
//!   whose only reformatting is non-whitespace (quote normalization, paren strip) is invisible to
//!   this audit. Curated fixtures backstop specific such positions.
//! - **Only format fixed points are injected into.** A seed that isn't idempotent / doesn't reparse
//!   as authored is reported once and skipped (over `tests/fixtures` these are the variant /
//!   unformatted fixture files by design; the real yield is external corpora).
//! - **A seed already bearing an ignore directive is skipped** whole (coarse substring exemption) —
//!   an injected directive interacting with a pre-existing one is fragile, and the confirmed gaps
//!   are reached through the many directive-free fixtures regardless.
//! - **Union/Intersection candidate nodes are skipped** (paren-transparently, and through a
//!   zero-prefix `TSTypeAnnotation` wrapper whose span coincides with its child's — `is_composite_type`):
//!   at a single-child head, an own-line directive before a composite freezes only the FIRST member
//!   by decided semantics (Rule A; prettier's `types[0]` redirect agrees), so the whole-node
//!   substring check is the wrong expectation there, and the member-level positions carry those
//!   placements. A single-child position's ledger line therefore measures only its non-composite
//!   sites — a closed line means those sites honor, not that composite-valued ones were exercised.
//!   The skip keys on the candidate's own type, not its position, so a union-typed LIST member
//!   (where the printer does freeze the whole member) also goes untested here — that narrower loss
//!   is accepted and carried by the member-freeze fixtures. The skipped span still feeds the
//!   line-maximality map, so the union's own first member (sharing its line) doesn't run the
//!   companion checks against a narrower span than the decided item-level freeze.
//! - **A statement whose declaration's decorators precede it is skipped** — the decorator-first
//!   export (`@dec⏎export class C {}`, `@dec⏎export declare class C {}`). The own-line gap before
//!   `export` is inside the decorated declaration, where a directive freezes nothing in prettier or
//!   tsv (the decorator→declaration position cataloged as inert by agreement), so an unfrozen
//!   statement there is decided behavior, not a missed opt-in.

use argh::FromArgs;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::AssertUnwindSafe;
use std::path::Path;

use serde_json::Value;

use crate::format_source::{format_source, seed_reading};
use tsv_cli::cli::input::{ParserType, SourceReading};
use tsv_lang::comment_ledger;

use crate::audit::examples::{ExampleOrd, ExampleSet};
use crate::audit::node_edge::is_non_structural_key;
use crate::audit::parallel::{ArmedRun, run_pool};
use crate::audit::properties::{
    Pristine, Utf16ToByte, pristine_format, source_has_ignore_directive, tsv_parse_to_value,
    tsv_parses,
};
use crate::audit::ratchet::{
    GateDiff, Ratchet, SnapshotKey, print_ratchet_skipped, print_verdict, refuse_narrowed_update,
    report_unpinned_panics,
};
use crate::audit::report::{
    self, Detail, Finding, IgnoreDetail, ReportExample, RunSummary, Severity, eprint_capped,
};
use crate::audit::sites::{code_regions, regex_literal_spans, snippet, string_and_template_spans};
use crate::audit::tally::{CappedPaths, merge_shape_map};
use crate::cli::CliError;

use super::profile::{is_input_invalid_fixture, resolve_seed_files};

/// Inject a `// prettier-ignore` directive before every JS node and grade five checks: honoring,
/// second-pass stability, freeze scope, trailing inertness, and output reparse (see the module
/// docs).
///
/// For each seed file, at each candidate node position (one at a time), prepends the directive on
/// its own line with the node's interior structural spaces doubled, formats, and grades the four
/// checks; reports every `(kind, position)` that fails one, and every position that crashes the
/// formatter. Pure Rust — no sidecar. Defaults to `tests/fixtures`; the real yield is external
/// corpora. Exits 1 on a new / stale / panic finding shape (a ratchet, like `gap_audit` /
/// `blank_audit`).
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "ignore_audit")]
pub struct IgnoreAuditCommand {
    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// print the full per-shape report even when the ratchet holds. A passing gate is summary-only
    /// by default — the positions it already knows about are noise in `npm run check`
    #[argh(switch)]
    report: bool,

    /// worker threads (default: available parallelism). Each file's whole inject loop stays on one
    /// thread
    #[argh(option)]
    jobs: Option<usize>,

    /// cap the number of seed files (0 = unlimited)
    #[argh(option, default = "0")]
    limit: usize,

    /// rewrite the committed shape snapshot from this run. Only valid on a FULL default run — the
    /// snapshot describes the directive payload over `tests/fixtures` and nothing else, so any
    /// narrowing flag is refused rather than silently pinning a partial set
    #[argh(switch)]
    update: bool,

    /// seed file paths / directories (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

/// The TS/JS directive, on its own line. CSS (`/* prettier-ignore */`) and Svelte template markup
/// (`<!-- prettier-ignore -->`) are a follow-up (see the module docs).
const DIRECTIVE: &str = "// prettier-ignore\n";

/// The operators the printer's break styles put at the START of a broken line, so a node they lead
/// still counts as "leading its line" for the directive to bind to it: union `|`, intersection `&`,
/// and the ternary `?` / `:`. Named and justified together rather than grown ad hoc per construct —
/// the point of the audit is a *computed* position ledger, so this gate must not re-introduce a
/// curated, construct-specific guess. (Member-chain `.` / `?.` are deliberately excluded: they lead
/// a DIFFERENT node — the member's property — which is its own position, not handled here.)
const LINE_LEAD_OPERATORS: [&str; 4] = ["|", "&", "?", ":"];

/// Why an injected directive is a finding. `Panic` is the one absolute break (never pinnable);
/// the rest are the ratcheted position ledger — one per graded check (see the module docs).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum IgnoreKind {
    /// The formatter crashed on the injected directive — NEVER pinnable, always fails the gate.
    Panic,
    /// The ignored node's perturbed source did NOT survive verbatim — the position silently
    /// reformatted an ignored construct (the drop-in `prettier-ignore` contract violation).
    Unhonored,
    /// A directive TRAILING the preceding line (content before it on its line) froze the node
    /// anyway — a violation of the decided inert-placement floor (the misbinding class).
    TrailingFrozen,
    /// A directive TRAILING a statement of a statement list did not freeze it.
    TrailingUnhonored,
    /// MORE than the ignored node was frozen — a doubled structural space OUTSIDE the node
    /// survived the format (the scope check's sibling control).
    Overfrozen,
    /// The injection's accepted output is not a format fixed point — pass 2 changed it (the
    /// freeze-on-pass-1 / inert-on-pass-2 relocation-transient class).
    Unstable,
    /// The injection's accepted output no longer PARSES — the freeze emitted a dead document
    /// (a required paren pair dropped around the frozen slice, a `;` welded onto a trailing
    /// `//`). Graded per-candidate by a bare reparse of the pass-1 output; the one class here
    /// that is content corruption rather than a placement question, and the one no
    /// as-authored gate sees (`roundtrip_audit` never injects a directive).
    Unreparseable,
}

impl IgnoreKind {
    fn label(self) -> &'static str {
        match self {
            Self::Panic => "PANIC",
            Self::Unhonored => "UNHONORED",
            Self::TrailingFrozen => "TRAILING_FROZEN",
            Self::TrailingUnhonored => "TRAILING_UNHONORED",
            Self::Overfrozen => "OVERFROZEN",
            Self::Unstable => "UNSTABLE",
            Self::Unreparseable => "UNREPARSEABLE",
        }
    }

    fn from_label(s: &str) -> Option<Self> {
        [
            Self::Panic,
            Self::Unhonored,
            Self::TrailingFrozen,
            Self::TrailingUnhonored,
            Self::Overfrozen,
            Self::Unstable,
            Self::Unreparseable,
        ]
        .into_iter()
        .find(|k| k.label() == s)
    }
}

/// Whether a shape may be **pinned** into the snapshot — everything but a [`IgnoreKind::Panic`].
///
/// The audit is a **ratchet over a live bug family**: its snapshot pins known bugs whose
/// shrinking is the goal, so every finding but a crash must be pinnable or the gate could not
/// stand in `npm run check`. Only a crash stays absolute.
fn is_pinnable(kind: IgnoreKind) -> bool {
    kind != IgnoreKind::Panic
}

/// How many of `shapes` crash the formatter — kept out of the snapshot, accounted separately.
fn count_panics(shapes: &BTreeMap<(IgnoreKind, String), ShapeAgg>) -> usize {
    shapes
        .keys()
        .filter(|(k, _)| *k == IgnoreKind::Panic)
        .count()
}

/// The command that re-pins the snapshot — quoted by the ratchet's read-failure message.
const REPIN_HINT: &str = "npm run ignore:audit:update";

/// The `#`-comment header the snapshot file opens with — machine-generated, do NOT hand-edit.
const SNAPSHOT_HEADER: &str = "# Generated by `npm run ignore:audit:update` — do NOT hand-edit.\n\
     #\n\
     # Every line is a KNOWN FINDING at an AST position (`{parent}.{field}`), one line per\n\
     # graded check an injected `// prettier-ignore` fails there:\n\
     #\n\
     #   UNHONORED       — an own-line directive is NOT honored: the formatter reformats the\n\
     #                     ignored node instead of emitting it verbatim (the drop-in contract\n\
     #                     violation).\n\
     #   TRAILING_FROZEN — a directive TRAILING the preceding line (content before it on its\n\
     #                     line) freezes the node anyway, violating the decided inert-placement\n\
     #                     floor.\n\
     #   TRAILING_UNHONORED — a directive TRAILING a statement of a statement list does not\n\
     #                     freeze it.\n\
     #   OVERFROZEN      — MORE than the ignored node is frozen: a doubled structural space\n\
     #                     outside the node survives the format (over-freezing otherwise reads\n\
     #                     as \"honored\").\n\
     #   UNSTABLE        — the injection's output is not a format fixed point: pass 2 changes\n\
     #                     it (the freeze-on-pass-1 / inert-on-pass-2 relocation class).\n\
     #   UNREPARSEABLE   — the injection's output no longer PARSES: the freeze emitted a dead\n\
     #                     document (a required paren pair dropped around the frozen slice, a\n\
     #                     `;` welded onto a trailing `//`). Content corruption, not placement.\n\
     #\n\
     # The gate fails on a line that is NOT here (a newly-discovered finding), on a line here\n\
     # that no longer fires (a stale entry — delete it when you fix the position), and on any\n\
     # PANIC (never listed; that invariant is absolute).\n\
     #\n\
     # Counts are deliberately not pinned: they churn with every ordinary fixture PR. Positions\n\
     # ARE pinned.\n\
     #\n\
     # Not every pinned line is queued work — this file is NOT a burn-down list. The head\n\
     # families (list items, value heads, paren / assignment / statement / declaration heads)\n\
     # are closed, and the remaining UNHONORED positions are predominantly expression-INTERIOR\n\
     # — a directive written mid-expression, rare in authoring and a position where prettier's\n\
     # own behavior is emergent rather than designed — held under a standing SANCTION rather\n\
     # than queued for opt-ins; the pin keeps the set from growing. Lines outside that class\n\
     # (the UNSTABLE relocation transients, a few non-interior positions) remain ordinary\n\
     # known bugs.\n\
     #\n\
     # Format: KIND<TAB>POSITION\n";

/// The ratchet over this audit's colocated snapshot — the one `npm run check` gates on —
/// carrying its header + re-pin hint.
fn ratchet() -> Ratchet {
    Ratchet::colocated("ignore_audit_known.txt", SNAPSHOT_HEADER, REPIN_HINT)
}

/// One snapshot line: `KIND<TAB>POSITION`.
///
/// [`IgnoreKind`] leads the key, so its derived [`Ord`] matches the `shapes` map's order — the
/// snapshot renders in exactly that order, a stable minimal-diff file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct IgnoreKey {
    kind: IgnoreKind,
    shape: String,
}

impl SnapshotKey for IgnoreKey {
    fn to_line(&self) -> String {
        format!("{}\t{}", self.kind.label(), self.shape)
    }

    fn from_line(line: &str) -> Option<Self> {
        let mut cols = line.split('\t');
        let kind = IgnoreKind::from_label(cols.next()?)?;
        let shape = cols.next()?.to_string();
        Some(Self { kind, shape })
    }

    fn is_pinnable(&self) -> bool {
        is_pinnable(self.kind)
    }
}

/// The graded shapes as [`IgnoreKey`]s — the set the [`Ratchet`] sees (includes the unpinnable
/// `PANIC` ones; the ratchet splits those off via [`SnapshotKey::is_pinnable`]).
fn snapshot_keys(shapes: &BTreeMap<(IgnoreKind, String), ShapeAgg>) -> BTreeSet<IgnoreKey> {
    shapes
        .keys()
        .map(|(kind, shape)| IgnoreKey {
            kind: *kind,
            shape: shape.clone(),
        })
        .collect()
}

/// One reproducible instance of a position — kept as the single smallest by `(path, offset)`
/// (an [`ExampleSet`] at `N = 1`), so the chosen example is thread-count independent.
#[derive(Clone)]
struct Example {
    path: String,
    /// The byte offset in the seed the node begins at — the injection point.
    offset: usize,
    node_type: String,
    snippet: String,
}

impl ExampleOrd for Example {
    fn sort_key(&self) -> (&str, usize) {
        (&self.path, self.offset)
    }
}

/// Everything a position accumulates. Counts stay exact; only the single smallest example is kept.
#[derive(Default)]
struct ShapeAgg {
    count: usize,
    /// Distinct seed files the position fired in.
    files: BTreeSet<String>,
    /// The smallest example by `(path, offset)`.
    examples: ExampleSet<Example, 1>,
}

/// One thread's slice of the work.
#[derive(Default)]
struct Tally {
    shapes: BTreeMap<(IgnoreKind, String), ShapeAgg>,
    candidates: usize,
    injections: usize,
    honored: usize,
    /// Injections at an UNHONORED position — the ratcheted findings, counted for the summary line
    /// (only the UNHONORED-kind entries of `shapes` sum to this).
    unhonored: usize,
    /// Honoring/scope/trailing mutants that did not parse/format — the offset named no valid
    /// directive position. (An accepted output that fails to re-parse is graded UNREPARSEABLE,
    /// never counted here.)
    rejected: usize,
    /// Second-pass stability checks run (= span-maximal primary injections that formatted AND
    /// reparsed — a dead output is filed UNREPARSEABLE and takes no second pass).
    stability_checks: usize,
    unstable: usize,
    /// Primary injections whose accepted output no longer parses (per candidate, like honoring).
    unreparseable: usize,
    /// Scope (sibling-control) checks run — span-maximal primary-accepted injections with at
    /// least one doubleable structural space outside the node.
    sibling_checks: usize,
    overfrozen: usize,
    /// Trailing-inertness injections attempted (the placement-eligible subset of the span-maximal
    /// injections).
    trailing_injections: usize,
    trailing_frozen: usize,
    /// Trailing-honoring injections attempted (the statements of a statement list that end a
    /// line).
    trailing_honor_injections: usize,
    trailing_unhonored: usize,
    files_done: usize,
    parse_skipped: usize,
    /// Files that could not be read — never injected into.
    read_errors: usize,
    /// Files not a clean format fixed point AS AUTHORED (or already directive-bearing) — reported
    /// and skipped, exact count + bounded path sample. Over `tests/fixtures` these are the
    /// variant / unformatted / format-ignore files.
    not_clean: CappedPaths,
}

impl Tally {
    fn record(&mut self, kind: IgnoreKind, cand: &Candidate, path: &str, source: &str) {
        let example = Example {
            path: path.to_string(),
            offset: cand.start,
            node_type: cand.node_type.clone(),
            snippet: snippet(source, cand.start),
        };
        let e = self.shapes.entry((kind, cand.shape.clone())).or_default();
        e.count += 1;
        e.files.insert(path.to_string());
        e.examples.offer(example);
    }

    /// Bump the graded kind's summary counter and record the finding — the paired bookkeeping
    /// every check performs, centralized so the kind→counter mapping can't drift per call site
    /// (the exhaustive match forces an update when a kind is added).
    fn count_and_record(&mut self, kind: IgnoreKind, cand: &Candidate, path: &str, source: &str) {
        match kind {
            IgnoreKind::Unhonored => self.unhonored += 1,
            IgnoreKind::TrailingFrozen => self.trailing_frozen += 1,
            IgnoreKind::TrailingUnhonored => self.trailing_unhonored += 1,
            IgnoreKind::Overfrozen => self.overfrozen += 1,
            IgnoreKind::Unstable => self.unstable += 1,
            IgnoreKind::Unreparseable => self.unreparseable += 1,
            // A panic has no paired counter — the shape map alone carries it (unpinnable class),
            // so recording is the whole bookkeeping. Call sites use `record` directly for it.
            IgnoreKind::Panic => {}
        }
        self.record(kind, cand, path, source);
    }

    fn record_not_clean(&mut self, display: String) {
        self.not_clean.push(display);
    }

    fn merge(&mut self, other: Tally) {
        self.candidates += other.candidates;
        self.injections += other.injections;
        self.honored += other.honored;
        self.unhonored += other.unhonored;
        self.rejected += other.rejected;
        self.stability_checks += other.stability_checks;
        self.unstable += other.unstable;
        self.unreparseable += other.unreparseable;
        self.sibling_checks += other.sibling_checks;
        self.overfrozen += other.overfrozen;
        self.trailing_injections += other.trailing_injections;
        self.trailing_frozen += other.trailing_frozen;
        self.trailing_honor_injections += other.trailing_honor_injections;
        self.trailing_unhonored += other.trailing_unhonored;
        self.files_done += other.files_done;
        self.parse_skipped += other.parse_skipped;
        self.read_errors += other.read_errors;
        self.not_clean.merge(other.not_clean);
        merge_shape_map(&mut self.shapes, other.shapes, |e, v| {
            e.count += v.count;
            e.files.extend(v.files);
            e.examples.merge(v.examples);
        });
    }
}

/// A candidate node position: a JS node that leads its line and can be perturbed.
struct Candidate {
    /// Byte span of the node in the seed source.
    start: usize,
    end: usize,
    /// Byte offset of the start of the node's line — where the directive line is inserted.
    line_start: usize,
    /// The AST position key: `{parent-type}.{child-field}`.
    shape: String,
    /// The node's own type (for the example / triage; not part of the ratchet key).
    node_type: String,
}

/// Whether byte offset `p` falls inside any span in `spans` (sorted or not).
fn in_any_span(p: usize, spans: &[(usize, usize)]) -> bool {
    spans.iter().any(|&(a, b)| a <= p && p < b)
}

/// Whether a wire node is a `TSUnionType`/`TSIntersectionType`, looking through two kinds of
/// shell:
///
/// - a `TSParenthesizedType` — the directive binding is paren-transparent, so a parenthesized
///   composite declines injection the same way a bare one does;
/// - a **zero-prefix** `TSTypeAnnotation`, one whose span COINCIDES with its child's. Such a
///   wrapper contributes no token of its own, so it *is* the composite (the type-predicate
///   `x is A | B` shape, where the wrapper starts at the union). Contrast the ordinary `: T`
///   annotation, whose span starts at the `:`: that one is a real candidate, since the
///   decided semantics freeze it whole — operators and all — rather than applying the member
///   rules (`docs/conformance_prettier_ignore.md` §Format-ignore directive, "On annotation heads").
fn is_composite_type(node: &Value) -> bool {
    let mut cur = node;
    loop {
        let inner = match cur.get("type").and_then(Value::as_str) {
            Some("TSParenthesizedType") => cur.get("typeAnnotation"),
            Some("TSTypeAnnotation") => cur
                .get("typeAnnotation")
                .filter(|child| covers_same_range(cur, child)),
            Some("TSUnionType" | "TSIntersectionType") => return true,
            _ => return false,
        };
        match inner {
            Some(inner) => cur = inner,
            None => return false,
        }
    }
}

/// Whether two wire nodes cover exactly the same source range (both offsets in the wire's own
/// UTF-16 space, so no mapping is needed to compare them).
fn covers_same_range(a: &Value, b: &Value) -> bool {
    let range = |n: &Value| Some((n.get("start")?.as_u64()?, n.get("end")?.as_u64()?));
    match (range(a), range(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// The node's slice with every **structural** space (a `' '` outside `exclusions`) doubled, or
/// `None` when there is nothing to double — a no-op perturbation would make honoring untestable
/// (the slice survives both honoring and reformatting), a masked miss, so such a node is skipped.
fn perturb(
    source: &str,
    start: usize,
    end: usize,
    exclusions: &[(usize, usize)],
) -> Option<String> {
    let slice = &source[start..end];
    let mut out = String::with_capacity(slice.len() + 8);
    let mut changed = false;
    for (rel, ch) in slice.char_indices() {
        out.push(ch);
        if ch == ' ' && !in_any_span(start + rel, exclusions) {
            out.push(' ');
            changed = true;
        }
    }
    changed.then_some(out)
}

/// The outcome of one panic-safe format of a mutant.
enum FormatOutcome {
    /// The formatter crashed — an [`IgnoreKind::Panic`] wherever it happens.
    Panicked,
    /// The mutant did not parse/format — the offset named no valid directive position.
    Rejected,
    Output(String),
}

/// Format `mutant` panic-safely, draining any comment-ledger state the format left (armed
/// globally) so it can't grow unbounded.
fn format_checked(mutant: &str, reading: SourceReading) -> FormatOutcome {
    let formatted = std::panic::catch_unwind(AssertUnwindSafe(|| format_source(mutant, reading)));
    let _ = comment_ledger::take_comment_ledger();
    match formatted {
        Err(_) => FormatOutcome::Panicked,
        Ok(Err(_)) => FormatOutcome::Rejected,
        Ok(Ok(output)) => FormatOutcome::Output(output),
    }
}

/// The read-only inputs the mutant builders share — bundled so the two identically-typed span
/// slices can't be transposed at a call site (the same argument-budget move as [`Walk`]).
struct MutantCtx<'a> {
    source: &'a str,
    /// JS code regions — a space outside them is markup, never doubled.
    regions: &'a [(usize, usize)],
    /// String/template/comment/regex interiors — content, never doubled, never an append point.
    exclusions: &'a [(usize, usize)],
}

/// Append `ctx.source[from..to]` to `out`, doubling every structural space — a `' '` inside a JS
/// region and outside the exclusions — and reporting via the return whether anything was doubled.
/// The sibling-mutant builder's segment primitive: markup (out-of-region), strings, templates,
/// comments, and regex bodies keep their spaces single.
fn push_doubled(out: &mut String, ctx: &MutantCtx<'_>, from: usize, to: usize) -> bool {
    let mut changed = false;
    for (rel, ch) in ctx.source[from..to].char_indices() {
        out.push(ch);
        let p = from + rel;
        if ch == ' ' && in_any_span(p, ctx.regions) && !in_any_span(p, ctx.exclusions) {
            out.push(' ');
            changed = true;
        }
    }
    changed
}

/// The scope-check (sibling-control) mutant: the primary injection with every structural space
/// OUTSIDE the candidate node ALSO doubled. If the freeze is scoped exactly to the node, every
/// outside doubling normalizes and the output is byte-identical to the primary injection's; a
/// surviving doubled space means the freeze over-extends ([`IgnoreKind::Overfrozen`]). `None`
/// when nothing outside the node is doubleable (the check would be vacuous — the comparison
/// holds trivially).
fn sibling_mutant(
    ctx: &MutantCtx<'_>,
    cand: &Candidate,
    perturbed: &str,
    indent: &str,
) -> Option<String> {
    let mut out = String::with_capacity(ctx.source.len() * 2 + DIRECTIVE.len() + 16);
    let mut changed = push_doubled(&mut out, ctx, 0, cand.line_start);
    out.push_str(indent);
    out.push_str(DIRECTIVE);
    changed |= push_doubled(&mut out, ctx, cand.line_start, cand.start);
    out.push_str(perturbed);
    changed |= push_doubled(&mut out, ctx, cand.end, ctx.source.len());
    changed.then_some(out)
}

/// The trailing-inertness mutant: the directive appended to the END of the line preceding the
/// candidate (` // prettier-ignore`), a placement the decided floor classifies as INERT for the
/// node below it — a directive freezes what follows it only when it is alone on its line (one
/// trailing an opening `{`/`[`/`(`/`<` is inert, one trailing a statement freezes that
/// statement; docs/directives.md §Placement). The perturbed node must therefore NOT survive — if it does,
/// the position misbinds a trailing directive ([`IgnoreKind::TrailingFrozen`]). `None` when
/// the placement is ineligible:
///
/// - no preceding line, or a blank one (the directive would be own-line — the primary check's
///   placement class, not this one's);
/// - the preceding line is not wholly inside one JS region (appending `//` into markup or a
///   `<script>` tag line would not lex as a JS comment);
/// - an exclusion span covers the append point — inside a string/template/comment. A line
///   comment's span ends exactly at EOL, so appending there would extend that comment's text,
///   not create a directive; the `<= ce` below catches it. (A block comment or string ending
///   exactly at EOL is also skipped — over-conservative but safe: a missed test, never a wrong
///   verdict.)
///
/// Assumes LF line endings: the append lands at the byte before the `\n`, which for a CRLF line
/// would strand the `\r` mid-line. Guaranteed by the pristine fixed-point gate — the formatter
/// emits LF only, so a CRLF seed never reaches injection.
fn trailing_mutant(ctx: &MutantCtx<'_>, cand: &Candidate, perturbed: &str) -> Option<String> {
    if cand.line_start == 0 {
        return None;
    }
    let source = ctx.source;
    let eol = cand.line_start - 1;
    let prev_line_start = source[..eol].rfind('\n').map_or(0, |i| i + 1);
    // A blank preceding line would make the appended directive own-line, not trailing.
    if source[prev_line_start..eol].trim().is_empty() {
        return None;
    }
    if !ctx
        .regions
        .iter()
        .any(|&(a, b)| a <= prev_line_start && eol < b)
    {
        return None;
    }
    if ctx
        .exclusions
        .iter()
        .any(|&(cs, ce)| cs <= eol && eol <= ce)
    {
        return None;
    }
    let mut out = String::with_capacity(source.len() + DIRECTIVE.len() + 16);
    out.push_str(&source[..eol]);
    out.push(' ');
    out.push_str(DIRECTIVE.trim_end());
    out.push_str(&source[eol..cand.start]);
    out.push_str(perturbed);
    out.push_str(&source[cand.end..]);
    Some(out)
}

/// Whether an AST position holds the statements of a statement list — the positions a trailing
/// directive freezes.
fn is_statement_list_position(position: &str) -> bool {
    matches!(
        position,
        "Program.body"
            | "BlockStatement.body"
            | "StaticBlock.body"
            | "TSModuleBlock.body"
            | "SwitchCase.consequent"
    )
}

/// The trailing-honoring mutant: the directive appended to the candidate's own last line. `None`
/// unless the candidate is a statement of a statement list whose end ends its line.
fn trailing_honor_mutant(ctx: &MutantCtx<'_>, cand: &Candidate, perturbed: &str) -> Option<String> {
    if !is_statement_list_position(&cand.shape)
        || !ctx.source[cand.end..].starts_with('\n')
        || !ctx
            .regions
            .iter()
            .any(|&(a, b)| a <= cand.start && cand.end < b)
    {
        return None;
    }
    let mut out = String::with_capacity(ctx.source.len() * 2 + DIRECTIVE.len() + 16);
    out.push_str(&ctx.source[..cand.start]);
    out.push_str(perturbed);
    out.push(' ');
    out.push_str(DIRECTIVE.trim_end());
    out.push_str(&ctx.source[cand.end..]);
    Some(out)
}

/// The per-file walk context — bundles the read-only lookups and the growing candidate list so the
/// recursive walk stays within the argument budget.
struct Walk<'a> {
    map: &'a Utf16ToByte,
    source: &'a str,
    regions: &'a [(usize, usize)],
    out: Vec<Candidate>,
    /// `(line_start, end)` of composite (Union/Intersection) nodes that passed every candidate
    /// filter but were skipped by the composite rule — kept so the line-maximality map (see
    /// [`audit_file`]) still knows the outermost node beginning on their line: a directive above
    /// a union-valued list item binds to the ITEM (the printer freezes the whole member), so the
    /// item's first member — which begins on the same line — must not run the companion checks
    /// against its own narrower span.
    skipped_composites: Vec<(usize, usize)>,
}

impl Walk<'_> {
    /// Walk the wire tree collecting every candidate node keyed to its `{parent}.{field}` position.
    ///
    /// `parent` carries the enclosing typed node's type and the field the current subtree hangs off,
    /// so a typed node found under it is a candidate at that position. Descending into a typed node
    /// resets `parent` for its own children; an array or untyped container passes `parent` through
    /// (an array element sits at the same position as the array).
    fn collect(&mut self, node: &Value, parent: Option<(&str, &str)>) {
        match node {
            Value::Object(obj) => {
                if let Some(nt) = obj.get("type").and_then(Value::as_str) {
                    if let Some((pt, field)) = parent {
                        self.consider(node, nt, pt, field);
                    }
                    for (k, v) in obj {
                        if is_non_structural_key(k) {
                            continue;
                        }
                        self.collect(v, Some((nt, k)));
                    }
                } else {
                    // An untyped container (e.g. a Svelte spanless wrapper) — recurse through it,
                    // keeping the position of whatever encloses it.
                    for v in obj.values() {
                        self.collect(v, parent);
                    }
                }
            }
            Value::Array(items) => {
                for v in items {
                    self.collect(v, parent);
                }
            }
            _ => {}
        }
    }

    /// Whether a typed `node` at position `{pt}.{field}` is an injectable candidate: inside a JS
    /// region and leading its own line (modulo a single leading [`LINE_LEAD_OPERATORS`] operator,
    /// so the directive binds to it).
    fn consider(&mut self, node: &Value, nt: &str, pt: &str, field: &str) {
        let Some((s, e)) = self.map.node_byte_span(node) else {
            return;
        };
        if e <= s || e > self.source.len() {
            return;
        }
        // Trim trailing whitespace to match `raw_source_range` (some wire spans over-extend past
        // the node into the next line's indentation), so an honored node's verbatim slice matches.
        let e = s + self.source[s..e].trim_end().len();
        if e <= s {
            return;
        }
        // The node's whole span must sit inside a JS region (so a TS `//` directive is the right one).
        if !self.regions.iter().any(|&(a, b)| a <= s && e <= b) {
            return;
        }
        // Lead-its-line: everything on the node's line before it is indentation, optionally one
        // leading break operator (`LINE_LEAD_OPERATORS`). Otherwise the directive binds to a sibling.
        let line_start = self.source[..s].rfind('\n').map_or(0, |i| i + 1);
        let stripped = self.source[line_start..s].trim();
        if !(stripped.is_empty() || LINE_LEAD_OPERATORS.contains(&stripped)) {
            return;
        }
        // A (paren-transparently) Union/Intersection candidate is skipped: at a
        // single-child head, the decided semantics for an own-line directive before a
        // composite are the MEMBER rules — Rule A freezes only the FIRST member
        // (prettier's own `types[0]` redirect agrees) — so this audit's whole-node
        // substring check is the wrong expectation there by design (a zero-prefix
        // `TSTypeAnnotation` wrapper counts as the composite it coincides with; see
        // `is_composite_type`), and the
        // member-level positions (`TSUnionType.types`, `TSIntersectionType.types`)
        // already carry those placements. Without the skip, every single-child
        // position whose fixture sites hold union-valued children (annotation, alias
        // RHS, …) would stay pinned forever on decided behavior. The skip is keyed on
        // the candidate's own type, not its position, so it ALSO drops a union-typed
        // LIST member (a `[A | B, c]` tuple element) — there the printer freezes the
        // whole member (the deliberate Rule-A list-item scope; a cataloged divergence
        // from prettier's `types[0]` redirect), so the whole-node check WOULD have
        // been right, but the honoring signal rides on the member-freeze fixtures
        // instead. The skipped span still feeds the span-maximality map so the
        // union's own first member doesn't run companion checks against a narrower
        // span than the decided item-level freeze.
        if is_composite_type(node) {
            self.skipped_composites.push((line_start, e));
            return;
        }
        // A statement whose declaration's decorators are written BEFORE the statement itself — a
        // decorator-first `@dec⏎export class C {}` or `@dec⏎export declare class C {}`, where the
        // export's span starts at `export` — is skipped: the gap in front of the statement is
        // inside the decorated declaration, and a directive there is inert in prettier and tsv
        // alike (the cataloged decorator→declaration agreement), so honoring is the wrong
        // expectation.
        if node
            .get("declaration")
            .and_then(|decl| decl.get("decorators"))
            .and_then(Value::as_array)
            .and_then(|decorators| decorators.first())
            .and_then(|decorator| self.map.node_byte_span(decorator))
            .is_some_and(|(decorator_start, _)| decorator_start < s)
        {
            return;
        }
        self.out.push(Candidate {
            start: s,
            end: e,
            line_start,
            shape: format!("{pt}.{field}"),
            node_type: nt.to_string(),
        });
    }
}

/// Audit one file: verify it is a clean fixed point AS AUTHORED, then inject a directive before
/// every candidate node and assert the perturbed node survives verbatim.
fn audit_file(path: &Path, tally: &mut Tally) {
    let display = path.to_string_lossy().into_owned();
    if is_input_invalid_fixture(path) {
        return;
    }
    let Ok(source) = std::fs::read_to_string(path) else {
        tally.read_errors += 1;
        return;
    };
    let reading = seed_reading(&display);
    // CSS uses a different directive spelling — a deliberate follow-up (see the module docs).
    if reading.parser == ParserType::Css {
        return;
    }
    // A seed already bearing an ignore directive is exempt (injected + pre-existing interaction).
    if source_has_ignore_directive(&source) {
        return;
    }

    // Pristine 1/2 — ledger-clean, and capture the seed's own comment spans (a comment interior is
    // excluded from perturbation: a formatter preserves comment text, so a doubled space there
    // would survive reformatting and read as a false "honored").
    let (comment_spans, pristine_output) = match pristine_format(&source, reading) {
        Pristine::Skip { dirty: false } => {
            tally.parse_skipped += 1;
            return;
        }
        Pristine::Skip { dirty: true } => {
            tally.record_not_clean(display);
            return;
        }
        Pristine::Clean {
            comment_spans,
            output,
        } => (comment_spans, output),
    };
    // Pristine 2/2 — a TRUE fixed point AS AUTHORED (`format(source) == source`, read off the
    // output the pristine format above already computed — no second format). Stricter than
    // `f1_check`'s "idempotent after the first pass", which every `unformatted_*` variant fixture
    // also satisfies: the audit needs the node's canonical form to BE its source form, so honoring
    // (the perturbed slice survives verbatim) and reformatting (the perturbation collapses) are
    // cleanly distinguishable — a non-canonical seed muddies that. Being a fixed point also proves
    // the source reparses and that formatting corrupts nothing (output == input).
    if pristine_output != source {
        tally.record_not_clean(display);
        return;
    }

    let Some(wire) = tsv_parse_to_value(&source, reading) else {
        tally.record_not_clean(display);
        return;
    };
    let map = Utf16ToByte::new(&source);

    // Perturbation exclusions: the seed's comment interiors PLUS its string / template interiors
    // (a doubled space there is content, preserved by both honoring and reformatting).
    let mut exclusions: Vec<(usize, usize)> = comment_spans
        .iter()
        .map(|s| (s.start as usize, s.end as usize))
        .collect();
    exclusions.extend(
        string_and_template_spans(&source, &wire)
            .iter()
            .map(|s| (s.start as usize, s.end as usize)),
    );
    // Regex bodies too: a regex's spaces are pattern CONTENT, preserved by any formatter, so a
    // doubled space there survives reformatting and reads as a false "preserved" (masking a real
    // miss in the honoring check, or a false OVERFROZEN in the scope check).
    exclusions.extend(
        regex_literal_spans(&source, &wire)
            .iter()
            .map(|s| (s.start as usize, s.end as usize)),
    );

    let regions = code_regions(&source, reading);
    let mut walk = Walk {
        map: &map,
        source: &source,
        regions: &regions,
        out: Vec::new(),
        skipped_composites: Vec::new(),
    };
    walk.collect(&wire, None);
    let candidates = walk.out;
    tally.candidates += candidates.len();
    tally.files_done += 1;

    let maximal = maximal_by_line(&candidates, &walk.skipped_composites);
    let ctx = MutantCtx {
        source: &source,
        regions: &regions,
        exclusions: &exclusions,
    };

    let mut mutant = String::with_capacity(source.len() + DIRECTIVE.len() + 16);
    for (cand_index, cand) in candidates.iter().enumerate() {
        // The perturbed node — skip a node with no structural space (untestable, see `perturb`).
        let Some(perturbed) = perturb(&source, cand.start, cand.end, &exclusions) else {
            continue;
        };
        tally.injections += 1;

        // Build the mutant: the directive on its own line above the node's line (at the node's
        // indent, which `source[line_start..start]` already carries), then the perturbed node.
        let indent_end = source[cand.line_start..cand.start]
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(cand.start - cand.line_start);
        let indent = &source[cand.line_start..cand.line_start + indent_end];
        mutant.clear();
        mutant.push_str(&source[..cand.line_start]);
        mutant.push_str(indent);
        mutant.push_str(DIRECTIVE);
        mutant.push_str(&source[cand.line_start..cand.start]);
        mutant.push_str(&perturbed);
        mutant.push_str(&source[cand.end..]);

        // Check 1 — honoring (panic-safe: production WASM is panic=abort).
        let primary_output = match format_checked(&mutant, reading) {
            FormatOutcome::Panicked => {
                tally.record(IgnoreKind::Panic, cand, &display, &source);
                // A crashing injection gets no companion checks — fix the crash first.
                continue;
            }
            FormatOutcome::Rejected => {
                tally.rejected += 1;
                None
            }
            FormatOutcome::Output(output) => {
                if output.contains(&perturbed) {
                    tally.honored += 1;
                } else {
                    tally.count_and_record(IgnoreKind::Unhonored, cand, &display, &source);
                }
                // Check 5 — output reparse, per candidate (a dead output is a dead output at
                // any width of freeze). A bare parse, no wire; the one extra cost per
                // accepted injection.
                let reparses = tsv_parses(&output, reading);
                if !reparses {
                    tally.count_and_record(IgnoreKind::Unreparseable, cand, &display, &source);
                }
                Some((output, reparses))
            }
        };

        if !maximal[cand_index] {
            continue;
        }

        if let Some((primary_output, primary_reparses)) = &primary_output {
            // Check 2 — second-pass stability: the accepted output must be a fixed point. Asked
            // only of an output that reparses: a dead one is already filed UNREPARSEABLE, and a
            // second format of it could only re-file the same finding under a placement name.
            if *primary_reparses {
                tally.stability_checks += 1;
                match format_checked(primary_output, reading) {
                    FormatOutcome::Panicked => {
                        tally.record(IgnoreKind::Panic, cand, &display, &source);
                    }
                    FormatOutcome::Output(ref second) if second == primary_output => {}
                    // A differing second pass — or a rejection, which the reparse above
                    // makes unreachable (same grammar) but is still not a fixed point.
                    _ => tally.count_and_record(IgnoreKind::Unstable, cand, &display, &source),
                }
            }

            // Check 3 — scope (sibling control): doubling OUTSIDE the node must all normalize.
            if let Some(sibling) = sibling_mutant(&ctx, cand, &perturbed, indent) {
                tally.sibling_checks += 1;
                match format_checked(&sibling, reading) {
                    FormatOutcome::Panicked => {
                        tally.record(IgnoreKind::Panic, cand, &display, &source);
                    }
                    FormatOutcome::Rejected => tally.rejected += 1,
                    FormatOutcome::Output(output) => {
                        if output != *primary_output {
                            tally.count_and_record(IgnoreKind::Overfrozen, cand, &display, &source);
                        }
                    }
                }
            }
        }

        // Check 4 — trailing inertness: a directive trailing the line above must not freeze
        // the node.
        if let Some(trailing) = trailing_mutant(&ctx, cand, &perturbed) {
            tally.trailing_injections += 1;
            match format_checked(&trailing, reading) {
                FormatOutcome::Panicked => tally.record(IgnoreKind::Panic, cand, &display, &source),
                FormatOutcome::Rejected => tally.rejected += 1,
                FormatOutcome::Output(output) => {
                    if output.contains(&perturbed) {
                        tally.count_and_record(IgnoreKind::TrailingFrozen, cand, &display, &source);
                    }
                }
            }
        }

        // Check 6 — trailing honoring: a directive trailing a listed statement freezes it, in
        // an output that is a fixed point.
        if let Some(trailing) = trailing_honor_mutant(&ctx, cand, &perturbed) {
            tally.trailing_honor_injections += 1;
            match format_checked(&trailing, reading) {
                FormatOutcome::Panicked => tally.record(IgnoreKind::Panic, cand, &display, &source),
                FormatOutcome::Rejected => tally.rejected += 1,
                FormatOutcome::Output(output) if !output.contains(&perturbed) => {
                    tally.count_and_record(IgnoreKind::TrailingUnhonored, cand, &display, &source);
                }
                FormatOutcome::Output(output) => match format_checked(&output, reading) {
                    FormatOutcome::Panicked => {
                        tally.record(IgnoreKind::Panic, cand, &display, &source);
                    }
                    FormatOutcome::Output(ref second) if *second == output => {}
                    _ => tally.count_and_record(IgnoreKind::Unstable, cand, &display, &source),
                },
            }
        }
    }
}

/// Which candidates are span-maximal on their line — the ones the companion checks run on.
///
/// The companion checks (stability / scope / trailing) run only on the SPAN-MAXIMAL node
/// beginning on each LINE: the directive is inserted above the whole line, so it binds to the
/// OUTERMOST construct beginning there (a statement-head directive ignores the whole statement,
/// in both tools; an alias-head directive above `| {a} … extends U ? 1 : 2` freezes the whole
/// conditional the union checks) — a narrower candidate sharing the line (a nested same-start
/// node, or a first member after a lead operator) would grade that decided wider freeze as a
/// finding (scope) or duplicate the outer result under a nested key (stability / trailing). The
/// honoring check stays per-candidate — a nested slice surviving inside the wider freeze is
/// exactly what "honored" means there. Skipped composites participate so a union-valued list
/// item's first member defers to the item-level freeze scope. Ties keep the first-collected
/// candidate (the walk visits parents before children, so the outer position keys the companion
/// findings).
fn maximal_by_line(candidates: &[Candidate], skipped_composites: &[(usize, usize)]) -> Vec<bool> {
    let mut maximal = vec![false; candidates.len()];
    let mut best: BTreeMap<usize, (usize, Option<usize>)> = BTreeMap::new();
    for (i, c) in candidates.iter().enumerate() {
        let e = best.entry(c.line_start).or_insert((c.end, Some(i)));
        if c.end > e.0 {
            *e = (c.end, Some(i));
        }
    }
    for &(line_start, e) in skipped_composites {
        let entry = best.entry(line_start).or_insert((e, None));
        if e > entry.0 {
            *entry = (e, None);
        }
    }
    for (_, (_, i)) in best {
        if let Some(i) = i {
            maximal[i] = true;
        }
    }
    maximal
}

impl IgnoreAuditCommand {
    /// The flags that make this run reach a shape set OTHER than the one the snapshot describes.
    fn narrowing_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if !self.paths.is_empty() {
            flags.push("<paths>");
        }
        if self.limit > 0 {
            flags.push("--limit");
        }
        flags
    }

    pub(crate) fn run(self) -> Result<(), CliError> {
        let default_paths = self.paths.is_empty();
        let narrowed = self.narrowing_flags();
        refuse_narrowed_update(
            self.update,
            &narrowed,
            "the directive payload over tests/fixtures",
            "SUBSET",
        )?;
        let files = resolve_seed_files(&self.paths, self.limit)?;

        // Armed so `pristine_format`'s dirty check works; this audit reads no ledger findings.
        let armed = ArmedRun::arm(false);
        let total = run_pool(&files, self.jobs, audit_file, Tally::merge)?;
        drop(armed);

        if self.update {
            // `--update` prints no JSON document, so the write line stays on stdout beside the
            // report lines below rather than splitting off to stderr under `--json`.
            ratchet().write_pinned(&snapshot_keys(&total.shapes), "position", false)?;
            print_companions(&total);
            report_not_clean(&total, false, true);
            return report_unpinned_panics(
                count_panics(&total.shapes),
                "position",
                "an injected directive",
            );
        }

        // Grade only on the full default corpus — the snapshot describes exactly that.
        let graded = if default_paths && narrowed.is_empty() {
            Some(ratchet().grade(&snapshot_keys(&total.shapes))?)
        } else {
            None
        };

        let (summary, findings) = build_report(&total);
        if self.json {
            report::print_json(&summary, &findings, &companion_extras(&total));
        } else if graded.as_ref().is_some_and(GateDiff::holds) && !self.report {
            // A passing gate is summary-only — the pinned positions are noise in `npm run check`.
            report::print_summary(&summary, &findings);
        } else {
            report::print_report(&summary, &findings);
        }
        if !self.json {
            print_companions(&total);
        }
        report_not_clean(&total, self.json, self.report || !default_paths);

        // Off the default corpus the snapshot doesn't apply — every finding is news.
        if !default_paths {
            return if total.shapes.is_empty() {
                Ok(())
            } else {
                Err(CliError::Failed)
            };
        }
        if !narrowed.is_empty() {
            print_ratchet_skipped(&narrowed);
            return Ok(());
        }
        match &graded {
            Some(diff) => self.report_gate(diff, &total),
            None => Ok(()),
        }
    }

    /// Report a [`GateDiff`] and turn it into an exit status.
    fn report_gate(&self, diff: &GateDiff<IgnoreKey>, total: &Tally) -> Result<(), CliError> {
        let panics: Vec<_> = total
            .shapes
            .iter()
            .filter(|((k, _), _)| *k == IgnoreKind::Panic)
            .collect();
        if !panics.is_empty() {
            eprintln!(
                "\n✗ {} position(s) CRASH the formatter on an injected directive — not pinnable \
                 and not a ratchet entry: fix the crash.",
                panics.len()
            );
            eprint_capped(panics.iter(), |((_, shape), agg)| {
                let ex = agg.examples.canonical();
                format!("    {shape:<28} e.g. {}:{}", ex.path, ex.offset)
            });
        }
        let position_line = |k: &IgnoreKey| format!("    {:<12} {}", k.kind.label(), k.shape);
        if !diff.new.is_empty() {
            eprintln!(
                "\n✗ {} NEW finding(s) — a `// prettier-ignore` here fails a graded check \
                 (honoring / stability / scope / trailing inertness) the snapshot has never \
                 seen it fail:",
                diff.new.len()
            );
            eprint_capped(diff.new.iter(), position_line);
            eprintln!(
                "  Fix the position (printer opt-in for UNHONORED, the misbinding for \
                 TRAILING_FROZEN, scope narrowing for OVERFROZEN, the relocation transient for \
                 UNSTABLE), or — if it is genuinely pre-existing and merely newly REACHED by a \
                 fixture — re-run `{REPIN_HINT}`."
            );
        }
        if !diff.stale.is_empty() {
            eprintln!(
                "\n✗ {} STALE snapshot entry/entries — these position/check pairs no longer \
                 fire. Drop the lines (`{REPIN_HINT}`):",
                diff.stale.len()
            );
            eprint_capped(diff.stale.iter(), position_line);
        }
        if diff.holds() {
            print_verdict(
                self.json,
                &format!(
                    "\n✓ ratchet holds — every finding is a known gap ({} pinned); no directive \
                     position newly fails a graded check",
                    diff.known
                ),
            );
            Ok(())
        } else {
            Err(CliError::Failed)
        }
    }
}

/// Translate a run's [`Tally`] into the shared reporting envelope (the `audit::report` printers —
/// worst-first ordering + a `--json` shape uniform with `gap_audit` / `blank_audit`). Every kind
/// maps on: `PANIC` is `GateFailing` (absolute); every graded kind (`UNHONORED` /
/// `TRAILING_FROZEN` / `TRAILING_UNHONORED` / `OVERFROZEN` / `UNSTABLE` / `UNREPARSEABLE`) is `Informational` (the
/// ratchet decides fatality). There is no report-only class, so every finding is `gated`.
fn build_report(total: &Tally) -> (RunSummary, Vec<Finding>) {
    let summary = RunSummary {
        audit: "ignore_audit",
        files_done: total.files_done,
        // The envelope's "sites" is this audit's candidate node positions; "accepted" is the
        // injections that formatted (honored + unhonored), the analog of blank's non-rejected set.
        sites: total.candidates,
        injections: total.injections,
        accepted: total.honored + total.unhonored,
        parse_skipped: total.parse_skipped,
        read_errors: total.read_errors,
        // ignore_audit reports its own not-clean bucket (with paths) via `report_not_clean`; the
        // envelope's dirty-file notice (a `comments:audit` overlap) is unused here.
        dirty_files: Vec::new(),
        payload_labels: vec!["prettier-ignore"],
    };
    let findings = total
        .shapes
        .iter()
        .map(|((kind, shape), agg)| {
            let ex = agg.examples.canonical();
            Finding {
                audit: "ignore_audit",
                severity: if *kind == IgnoreKind::Panic {
                    Severity::GateFailing
                } else {
                    Severity::Informational
                },
                confidence: None,
                site: shape.clone(),
                example: ReportExample {
                    payload: "prettier-ignore",
                    path: ex.path.clone(),
                    injection_offset: ex.offset,
                    attribution_offset: ex.offset,
                    snippet: ex.snippet.clone(),
                    text: "// prettier-ignore".to_string(),
                    injected: true,
                    skip_sites: Vec::new(),
                },
                verdict_string: String::new(),
                detail: Detail::Ignore(IgnoreDetail {
                    kind_label: kind.label(),
                    count: agg.count,
                    files: agg.files.len(),
                    node_type: ex.node_type.clone(),
                }),
            }
        })
        .collect();
    (summary, findings)
}

/// The companion-check counters as `--json` extras — the shared envelope's summary carries only
/// the primary-injection counts.
fn companion_extras(total: &Tally) -> serde_json::Map<String, Value> {
    let mut extras = serde_json::Map::new();
    extras.insert("stability_checks".into(), total.stability_checks.into());
    extras.insert("unstable".into(), total.unstable.into());
    extras.insert("unreparseable".into(), total.unreparseable.into());
    extras.insert("sibling_checks".into(), total.sibling_checks.into());
    extras.insert("overfrozen".into(), total.overfrozen.into());
    extras.insert(
        "trailing_injections".into(),
        total.trailing_injections.into(),
    );
    extras.insert("trailing_frozen".into(), total.trailing_frozen.into());
    extras.insert(
        "trailing_honor_injections".into(),
        total.trailing_honor_injections.into(),
    );
    extras.insert("trailing_unhonored".into(), total.trailing_unhonored.into());
    extras.insert("rejected".into(), total.rejected.into());
    extras
}

/// One line of companion-check accounting under the envelope summary (human output only — the
/// `--json` shape carries the same counts via [`companion_extras`]).
fn print_companions(total: &Tally) {
    println!(
        "○ companion checks — second-pass {}/{} unstable · scope {}/{} overfrozen · trailing \
         {}/{} frozen · trailing statement {}/{} unhonored · reparse {} unreparseable",
        total.unstable,
        total.stability_checks,
        total.overfrozen,
        total.sibling_checks,
        total.trailing_frozen,
        total.trailing_injections,
        total.trailing_unhonored,
        total.trailing_honor_injections,
        total.unreparseable
    );
}

/// Print the "skipped — not a clean fixed point as authored" bucket. The COUNT always prints (a
/// coverage fact a graded gate must not silently drop); the sampled PATHS print only when
/// `show_paths` — over `tests/fixtures` the skips are the expected `unformatted_*` variants (pure
/// noise in `npm run check`), but over a real corpus (an explicit path / `--report`) they are the
/// triage list, matching `blank_audit`'s `report_not_clean`.
fn report_not_clean(total: &Tally, json: bool, show_paths: bool) {
    if total.not_clean.is_empty() {
        return;
    }
    let paths = if show_paths {
        format!(":\n{}", total.not_clean.sample_lines("    ").join("\n"))
    } else {
        String::new()
    };
    print_verdict(
        json,
        &format!(
            "\n○ {} file(s) skipped — not a clean format fixed point AS AUTHORED (or already \
             directive-bearing). Over tests/fixtures this is expected (variant / unformatted / \
             format-ignore fixtures); over a real-code corpus each wants triage{paths}",
            total.not_clean.count()
        ),
    );
}
