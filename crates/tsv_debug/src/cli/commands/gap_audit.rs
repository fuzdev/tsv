//! Gap-injection audit — the mechanized form of hunting the dropped-comment class.
//!
//! ## Why this exists
//!
//! One recurring bug class: **a printer that concatenates fixed pieces without scanning
//! the gaps between them silently DROPS any comment an author wrote in a gap.** A header
//! built as `d.text("import.source(")` scans neither of its two dot gaps, so
//! `import./* c */source(x)` loses the comment — no error, no diff, just gone.
//!
//! The print-once ledger ([`comment_ledger`](tsv_lang::comment_ledger)) would catch every one of
//! these. It just
//! never sees them: [`comment_audit`](super::comment_audit) formats each file **as
//! authored**, and a gap only becomes a finding once a comment is actually *in* it. Eight
//! such sites were found BY HAND, and every one was green on every gate — `cargo test`,
//! `comments:audit`, `roundtrip:audit`, the corpus diff — purely because no fixture
//! happened to put a comment in that position. The gates were not wrong; the corpus was
//! silent.
//!
//! This audit closes that hole: for each seed file it injects a comment into **every**
//! candidate gap, one at a time, formats, and runs the ledger over the result.
//!
//! ## Design
//!
//! Pure Rust, no sidecar, no new deps — the [`fuzz`](super::fuzz) /
//! [`comment_audit`](super::comment_audit) direction. Deliberately **targeted, not
//! random**: byte mutation would essentially never synthesize a valid comment in a dot
//! gap, which is the whole point of the class.
//!
//! **Sites are byte offsets, not tokens.** A token-stream enumeration would need a flat
//! Svelte token contract that doesn't exist — and `.svelte` is where this class lives,
//! since TS-only syntax is fixtured as `.svelte` + `lang="ts"` (a TS-only audit reaches 53
//! of 6,689 fixture files). Worse, it would carry exactly the blind spot the class
//! exploits: a punctuator-joined header is a **zero-width** gap, the first thing a
//! "between two tokens" abstraction elides. A byte offset has no such notion, so it cannot
//! miss one.
//!
//! **But an offset must first be somewhere the payload IS a comment**, and tsv's own parser
//! cannot answer that. It is deliberately more permissive than the canonical one, so
//! "tsv accepted it" does not mean "an author could write it": tsv parses
//! `<script lang="ts"/* c */>` — which Svelte rejects outright — lexes the `/* c */` in the
//! tag as a comment, and drops it. Real content loss, but an *over-acceptance* bug, not
//! this class; and `/* … */` is not a comment in Svelte markup under any reading, so
//! injecting one there tests nothing while burying the report in shapes like `IDENT⟨⟩␣`.
//!
//! So sites come from [`code_regions`] — the spans the
//! AST says are JS or CSS — and inside those two existing layers filter for free:
//!
//! - **inside a word** (`fo/* c */o` → `fo o`) — the parser rejects it, so the site is
//!   skipped. Correctly: that gap exists in no real document.
//! - **inside a string literal** (`"fo/* c */o"`) — parses, but the injected text is never
//!   *lexed* as a comment, so the ledger registers nothing and reports nothing.
//!
//! One class those two miss is an offset **inside an existing comment** (`/* c1 ⟨⟩*/`): it
//! parses, lexes, and *does* register — but injecting there mutilates the author's comment
//! rather than probing a gap, and reads as a false drop. That one is not free;
//! [`injection_sites`] excludes it explicitly from
//! the seed's own parsed comment spans, under every mode.
//!
//! And because the ledger asks only "was each comment printed exactly once?" — never "did
//! the layout change?" — an injection that legitimately reflows the file, or even changes
//! the program via ASI (`return// c⏎ x`), cannot produce a false positive. That is why the
//! oracle here is the ledger and not an output diff.
//!
//! **Three detectors ride the one format.** The ledger is the first; the render-time
//! [swallow check](tsv_lang::doc::swallow) is the second, and it answers a question the
//! ledger is **structurally blind** to — "did a `//` eat the content after it on its output
//! line?" A swallowing comment is printed exactly once, so the print-once account balances
//! while a token is silently lost. Arming both on the *same* format call is what makes the
//! second one affordable (no extra format, no extra parse). The third is a **reparse of the
//! output** — "does what the formatter wrote still parse?" — the one question neither the
//! ledger nor the swallow check can ask (a comment relocated into a slot where a line
//! terminator is forbidden is printed exactly once and swallows nothing, and the output is
//! syntactically dead). It costs a bare parse per accepted injection, no wire; see
//! [`Kind::Unreparseable`]. All three kinds are ratcheted alike.
//!
//! ## Scope — what a green run does NOT prove
//!
//! Three limits compose, and none is visible in a `✓`.
//!
//! The audit inherits **the ledger's scope** exactly. That scope now covers both the
//! **detached** comments a format entry registers AND the **AST-node** comments — a Svelte
//! `<!-- … -->` and a CSS in-block `CssBlockChild::Comment`, which the ledger registers by
//! span (see [`comment_ledger`](tsv_lang::comment_ledger)'s module docs). A CSS declaration's
//! *value* comments are
//! still never lexed as `Comment`s at all — outside the model by construction. So this
//! speaks for both comment models — the detached class that bit us eight times and the
//! tree-carried AST-node one — but not for CSS values. CSS also has no line comments, so the
//! `line` and `line_separator` payloads are inert in a `.css` file (harmless: they simply
//! never register).
//!
//! It also inherits **[`code_regions`]' reach**: a gap
//! the region walk doesn't name is a gap never probed. Today that means a `.svelte` file's
//! `<style>` content is unprobed, so a Svelte file containing only a `<style>` block yields
//! **zero sites** — a queued follow-up rather than a scope limit (the ledger guards CSS
//! in-block comments, and a discovery run over the region found real drops), see that
//! function's TODO.
//!
//! And it formats each injected file **once**: an injected comment that makes the output
//! change on the next format is not reported.
//!
//! ## Structure
//!
//! Thin orchestration over the [`audit`](crate::audit) substrate: site enumeration and
//! shape keying live in [`audit::sites`](crate::audit::sites), the panic-safe ledger format
//! and verify verdicts in [`audit::properties`](crate::audit::properties), the snapshot
//! ratchet in [`audit::ratchet`](crate::audit::ratchet), and the reporting envelope +
//! printers in [`audit::report`](crate::audit::report). This module owns the command, the
//! per-file inject loop, the finding aggregation, and the gate/exit decision.
//!
//! ## Attribution — where a bystander finding is filed
//!
//! Every injection perturbs one gap, but the ledger reports each finding by its comment's span
//! in the **formatted input**. When the finding IS the injected comment (`injected`), it is filed
//! at the injection offset and the two coincide. When it is a **bystander** — a
//! pre-existing seed comment the injection knocked out — its span is somewhere else entirely,
//! and after a width flip can be lines away. So a hit carries two seed offsets: the **injection
//! offset** (what [`verify_example`] re-splices to reproduce the drop) and the **attribution
//! offset** (the victim comment's own seed site, [`victim_seed_offset`]-mapped back across the
//! splice). The shape, snippet, canonical sort, and `--by-node` emitter edge all key on the
//! attribution offset — so a dropped bystander points at the emitter that dropped it, not at the
//! perturbation site the payload went in at.

mod by_node;
mod snapshot;
mod verify;

use argh::FromArgs;
use std::collections::{BTreeMap, BTreeSet};

use by_node::{by_node_json_sections, compute_by_node, report_by_node, report_rank, report_since};
use snapshot::{KnownKey, count_kind, is_pinnable, ratchet, snapshot_keys};
use verify::{AnchorProbe, anchor_probe, verify_example, victim_seed_offset};

use crate::audit::examples::{ExampleOrd, ExampleSet};
use crate::audit::node_edge::{NodeEdgeKey, node_edge_key_with_map};
use crate::audit::parallel::{ArmedRun, run_pool};
use crate::audit::properties::{
    Formatted, Pristine, UnverifiedCause, Utf16ToByte, Verdict, VerifyOutcome, VerifySummary,
    ledger_format, pristine_format, tsv_parse_to_value, tsv_parses, unverified_cause_breakdown,
};
use crate::audit::ratchet::{
    GateDiff, print_ratchet_skipped, print_verdict, refuse_narrowed_update, report_unpinned_panics,
};
use crate::audit::report::{
    self, Confidence, Detail, Finding, GapDetail, ReportExample, RunSummary, Severity,
    eprint_capped,
};
use crate::audit::sites::{code_regions, injection_sites, site_shape, snippet};
use crate::audit::tally::merge_shape_map;
use crate::cli::CliError;
use crate::format_source::seed_reading;
use tsv_lang::comment_ledger::CommentFindingKind;

use super::profile::{is_input_invalid_fixture, resolve_seed_files};

/// Inject a comment into every gap and assert the print-once ledger still holds.
///
/// For each seed file, injects each payload at each candidate byte offset (one at a time),
/// formats, and reports every comment the format DROPPED or DOUBLE-PRINTED. Pure Rust — no
/// sidecar. Defaults to `tests/fixtures`; the real yield is external corpora. Exits 1 on any
/// finding.
#[derive(FromArgs, Debug)]
#[argh(subcommand, name = "gap_audit")]
#[expect(clippy::struct_excessive_bools)] // independent CLI flags
pub struct GapAuditCommand {
    /// emit JSON
    #[argh(switch)]
    json: bool,

    /// print the full per-shape report even when the ratchet holds. A passing gate is
    /// summary-only by default — the several hundred shapes it already knows about are noise in
    /// `npm run check`. Any run with something to act on reports regardless
    #[argh(switch)]
    report: bool,

    /// after the run, also print a COARSE by-(node, edge) rollup of the finding shapes: a
    /// ranked emitter work-list keyed on the enclosing AST node + child-role edge, folding
    /// the several hundred fine token shapes into the few dozen printer clusters. A report-only
    /// view — it never changes the ratchet grade or the exit code
    #[argh(switch)]
    by_node: bool,

    /// print the top-N by-(node, edge) clusters as a paste-ready MARKDOWN table — the
    /// ranked emitter work-list, fattest-first, kept current without a hand-transcribe.
    /// Report-only (implies the record-time keying `--by-node` uses); never touches the
    /// ratchet grade or the exit code
    #[argh(switch)]
    rank: bool,

    /// path to a prior `gap_audit --json` output; print the DELTA against it — the per-cluster
    /// ranking diff (`(CallExpression, arguments→$) 2861 → 2790 (−71)`), the per-shape
    /// (kind, shape) → (count, payloads) diff (which catches a change newly reaching an
    /// ALREADY-KNOWN shape, invisible to the ratchet), and the seed-eligibility deltas.
    /// Report-only (implies record-time keying)
    #[argh(option)]
    since: Option<String>,

    /// with `--rank`, how many clusters the markdown table shows (default 12). A `--since` diff
    /// always lists every changed cluster, so `--top` does not bound it
    #[argh(option, default = "12")]
    top: usize,

    /// inject at EVERY char boundary, including positions strictly inside a WORD.
    /// A diagnostic, not a stricter mode: it relaxes only the word-interior filter,
    /// and the extra shapes are artifacts of splitting a word (`desc/* c */ribe`),
    /// not gap bugs. Comment interiors stay excluded under every mode (see
    /// `injection_sites`)
    #[argh(switch)]
    all_bytes: bool,

    /// only inject this payload (block | line | line_separator | jsdoc_cast | annotation |
    /// multiline | own_line_block); default: all of them
    #[argh(option)]
    payload: Option<String>,

    /// worker threads (default: available parallelism). Each file's whole inject
    /// loop stays on one thread — the ledger is thread-local
    #[argh(option)]
    jobs: Option<usize>,

    /// cap the number of seed files (0 = unlimited)
    #[argh(option, default = "0")]
    limit: usize,

    /// rewrite the committed shape snapshot from this run. Only valid on a FULL default
    /// run — the snapshot describes every payload over `tests/fixtures` and nothing else,
    /// so any narrowing flag is refused rather than silently pinning a partial set
    #[argh(switch)]
    update: bool,

    /// seed file paths / directories (default: tests/fixtures)
    #[argh(positional)]
    paths: Vec<String>,
}

/// One injected comment shape.
///
/// Each drives a **distinct path** through the ownership model (root `CLAUDE.md` §Comment
/// Handling), so a drop can live on one and not the others — which is the whole reason the
/// payload set is plural rather than just a block comment.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Payload {
    /// A plain glued block comment — `owned_by_node`, printed by the innermost node its
    /// token begins rather than by the enclosing gap.
    Block,
    /// A line comment — never owned (`owned ⇒ is_block`), and rides the `line_suffix`
    /// hoist-to-EOL path instead.
    Line,
    /// A line comment ended by U+2028 LINE SEPARATOR — the same comment to the lexer, and a
    /// different one to any scan of the source text that ends a `//` at `\n` alone: that scan
    /// reads the code behind the comment as comment text, and misses the token it was sent
    /// for. U+2029 has no payload of its own: the scans test the two as one class, and the
    /// fixtures hold both.
    LineSeparator,
    /// A JSDoc type cast — one of the **two** remaining content checks besides the
    /// format-ignore directives (`is_jsdoc_type_cast_comment`), which governs paren
    /// retention by building a `CommentBoundPair` node that prints the comment itself (and,
    /// read in place, keeps the printer's `export default` edge from taking a cast for a
    /// left-spine run).
    JsdocCast,
    /// A bundler annotation — owned exactly like any other glued block comment (no sniff
    /// for ownership; the other remaining content check, `tsv_lang::is_tree_shaking_annotation`,
    /// only keeps the printer from claiming a left-spine region that holds one). Called out
    /// because losing one is silently *semantic*: the marked call stops being droppable.
    Annotation,
    /// A multi-line block comment — sets `Comment::multiline`, the precomputed flag every
    /// multi-line-block expansion gate reads.
    Multiline,
    /// A single-line block comment alone on its line. The gap that prints a type's leading
    /// comments takes over the ones inside stripped parens where one of them forces a break,
    /// which no block payload above does and a `//` does by its own rule: a position that
    /// takes over the comment and then prints only what stands ahead of the parens drops
    /// this one alone (`(p: (⏎/* c */⏎A) & B)`).
    OwnLineBlock,
}

impl Payload {
    const ALL: [Payload; 7] = [
        Self::Block,
        Self::Line,
        Self::LineSeparator,
        Self::JsdocCast,
        Self::Annotation,
        Self::Multiline,
        Self::OwnLineBlock,
    ];

    /// The exact text injected.
    fn text(self) -> &'static str {
        match self {
            // A trailing newline, so the payload comments out only itself and not the
            // rest of the author's line — `x// c⏎ + 1` is a line comment in a gap, while
            // `x// c + 1` is a line comment that ate an operand.
            Self::Line => "// c\n",
            // Long enough to matter to a scan that falls back to a POSITION in the gap (its
            // midpoint, say): a comment shorter than the token behind it can land on the
            // right side of a wrong answer.
            Self::LineSeparator => "// comment\u{2028}",
            Self::Block => "/* c */",
            Self::JsdocCast => "/** @type {T} */",
            Self::Annotation => "/* @__PURE__ */",
            Self::Multiline => "/* a\nb */",
            Self::OwnLineBlock => "\n/* c */\n",
        }
    }

    /// Where the comment starts in [`Self::text`]: past the newline that puts it on its own
    /// line, `0` for every other payload.
    fn comment_start(self) -> usize {
        match self {
            Self::OwnLineBlock => 1,
            Self::Line
            | Self::LineSeparator
            | Self::Block
            | Self::JsdocCast
            | Self::Annotation
            | Self::Multiline => 0,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Line => "line",
            Self::LineSeparator => "line_separator",
            Self::JsdocCast => "jsdoc_cast",
            Self::Annotation => "annotation",
            Self::Multiline => "multiline",
            Self::OwnLineBlock => "own_line_block",
        }
    }

    fn from_label(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.label() == s)
    }
}

/// Why a site is a finding. `Dropped`/`DoublePrinted` mirror the ledger; `Panic` is this
/// audit's own (a comment in a gap must never crash the formatter).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    Dropped,
    DoublePrinted,
    /// A `//` line comment that swallows following content on the same output line —
    /// [`swallow`](tsv_lang::doc::swallow)'s render-time finding, not the ledger's.
    ///
    /// The ledger is **structurally blind** to this class: a swallowing comment is printed
    /// exactly once, so the print-once account balances and `comments:audit` reads CLEAN
    /// while the swallowed token is silently lost. Arming the swallow check on the ledger's
    /// existing format is what closes it — a second *detector* on one format, not a second
    /// format (the reason this is affordable where a full `f1_check` was not).
    ///
    /// **Graded like the ledger kinds** ([`snapshot_keys`]) — it was
    /// staged report-only only while the swallow check was armed on `tsv_ts`'s emitters alone,
    /// since a shape set half the printers could not produce is an artifact of the instrument,
    /// not of the formatter. Every `tsv_svelte` comment emitter now tags its whole span too, so
    /// the arm is whole and the class pins like any other known bug.
    ///
    /// It differs from the ledger kinds on one axis: there is **no verify pass**. A swallow is
    /// read straight off the rendered output (like `blank_audit`'s F1/reparse kinds), and the
    /// verify oracle — the multiset of comment *contents* — answers the ledger's question, not
    /// this one, so every swallow shape would file a bogus `UNCONFIRMED`.
    Swallow,
    /// The formatter's own output no longer parses — read straight off the output by a bare
    /// reparse ([`tsv_parses`]), the same grammar a second format would run.
    ///
    /// The class the other two detectors are **structurally blind** to: the injected comment
    /// is printed exactly once (the ledger balances) and eats nothing on its line (no
    /// swallow), yet the document is dead — a multi-line block relocated across a stripped
    /// paren into a `[no LineTerminator here]` slot (`yield (/* a⏎b */x)` → `yield /* a⏎b */ x`),
    /// a comment welded into another (`/* a /* t */⏎b */`, unterminated), a `;` placed where
    /// the enclosing grammar admits none. Every standing gate formats a document AS AUTHORED,
    /// so an output made unreparseable by an *injected* comment is graded nowhere else — and
    /// the write path has no guard (the CLI writes whatever the printer returns), so on a
    /// real file this is silent content corruption of the highest tier.
    ///
    /// Pinned and graded like the ledger kinds. **Self-verified** by re-running the reparse on
    /// the re-spliced example (a directly observable property, so the verdict is exact); no
    /// anchor probe (the probe asks whether a leading space rescues a *drop*).
    /// It has no bystander axis — the property belongs to the whole output, so every finding
    /// keys at its injection site.
    Unreparseable,
    Panic,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Dropped => "DROPPED",
            Self::DoublePrinted => "DOUBLE-PRINTED",
            Self::Swallow => "SWALLOW",
            Self::Unreparseable => "UNREPARSEABLE",
            Self::Panic => "PANIC",
        }
    }

    fn from_label(s: &str) -> Option<Self> {
        [
            Self::Dropped,
            Self::DoublePrinted,
            Self::Swallow,
            Self::Unreparseable,
            Self::Panic,
        ]
        .into_iter()
        .find(|k| k.label() == s)
    }

    /// The compact label the by-node views use for a cluster's kind-composition cell, where
    /// the full [`Self::label`] would blow the column out.
    fn short_label(self) -> &'static str {
        match self {
            Self::Dropped => "drop",
            Self::DoublePrinted => "dbl",
            Self::Swallow => "swal",
            Self::Unreparseable => "unrep",
            Self::Panic => "panic",
        }
    }
}

/// One reproducible instance of a shape — everything needed to re-create the finding by
/// hand, and nothing else.
///
/// Kept as a unit rather than as loose `example_*` fields on [`ShapeAgg`], because they are
/// only meaningful together: [`Self::payload`] at [`Self::injection_offset`] in [`Self::path`] is a
/// *triple*, and mixing one shape's offset with another's payload reproduces nothing.
#[derive(Clone)]
struct Example {
    /// The payload that produced **this** example. Distinct from [`ShapeAgg::payloads`],
    /// which is the union over every hit: re-injecting some other payload of the union at
    /// this offset need not fire, or even parse.
    payload: &'static str,
    path: String,
    /// The byte offset in the seed the payload was **injected** at — the splice
    /// [`verify_example`] must reproduce. Equals [`Self::attribution_offset`] for an injected
    /// hit; for a bystander it is the perturbation site, a different position.
    injection_offset: usize,
    /// The byte offset the finding is **attributed** to: the victim comment's own site for a
    /// bystander (mapped back across the splice by [`victim_seed_offset`]), the injection site
    /// for the injected comment. The shape, snippet, by-node edge, and canonical sort all key
    /// on this — so a dropped bystander points at the emitter that dropped it, not at wherever
    /// the payload happened to go in.
    attribution_offset: usize,
    snippet: String,
    /// The offending comment's text — the injected payload only when [`Self::injected`].
    text: String,
    /// Whether the offending comment is the injected one rather than a bystander the
    /// injection knocked out.
    injected: bool,
    /// The `BlockOnly`-filtered builder call sites that skipped this comment during the
    /// format (`file:line:column`) — the ledger's skip-∧-dropped join
    /// ([`tsv_lang::comment_ledger::CommentFinding::skip_sites`]), naming the builder
    /// whose gate broke the line-comment routing promise. Empty for panics, swallows,
    /// and drops no filtered builder saw.
    skip_sites: Vec<String>,
}

impl ExampleOrd for Example {
    /// The **attribution** offset (not the injection offset) is the sort key, so the canonical
    /// example is the finding's own smallest *victim* site — the meaningful, shape-consistent
    /// locus. Two examples can tie on `(path, attribution_offset)` while differing in injection
    /// offset (two injections dropping the same victim); the [`ExampleSet`]'s first-seen
    /// tie-break keeps that deterministic across `--jobs`.
    fn sort_key(&self) -> (&str, usize) {
        (&self.path, self.attribution_offset)
    }
}

/// How many examples per shape the [`ShapeAgg`] keeps and the verify pass re-checks.
///
/// One example gives a single Confirmed/Unconfirmed bit, which cannot tell "uniformly an
/// instrument gap" (every example unconfirmed) from "a mixed real drop" (some confirmed) —
/// the distinction a shape's triage turns on. Keeping the N *smallest* by
/// [`ExampleOrd::sort_key`] samples the shape while staying bounded in memory and cheap to
/// verify (each example is two extra formats, run once per shape — not per site). Five is
/// enough to separate all-vs-none-vs-mixed without inflating the verify pass.
const VERIFY_EXAMPLES: usize = 5;

/// Everything a shape accumulates. Counts stay exact; only the [`VERIFY_EXAMPLES`] smallest
/// examples are kept, so a corpus that fires a bug a million times still reports in bounded
/// memory.
struct ShapeAgg {
    count: usize,
    /// Which payloads reach this shape — a drop on `line` but not `block` is a different
    /// bug from one on both, so this is part of the ratchet key.
    payloads: BTreeSet<&'static str>,
    /// Hits where the offending comment is a **bystander** — a comment the author already
    /// had, knocked out by an injection elsewhere. Tracked apart from the total because it
    /// is the scarier half: an existing comment vanishing because someone added another one
    /// nearby.
    bystander_hits: usize,
    /// Distinct seed files the shape fired in — separates "one weird fixture" from
    /// "everything with a dot in it". Bounded by the corpus, and shapes are few.
    files: BTreeSet<String>,
    /// The [`VERIFY_EXAMPLES`] smallest examples by [`ExampleOrd::sort_key`] — `canonical()`
    /// is the smallest one every report shows.
    examples: ExampleSet<Example, VERIFY_EXAMPLES>,
    /// The in-run self-verification outcome — `None` until the verify pass runs.
    verify: Option<VerifyOutcome>,
}

/// One thread's slice of the work.
#[derive(Default)]
struct Tally {
    shapes: BTreeMap<(Kind, String), ShapeAgg>,
    sites: usize,
    injections: usize,
    accepted: usize,
    files_done: usize,
    parse_skipped: usize,
    /// Files that could not be read — never injected into.
    read_errors: usize,
    /// Bystander findings whose victim span could not be mapped back to seed coordinates
    /// across the splice (out of range / mid-`char`) — keyed on the injection offset as a
    /// fallback. Expected to be zero; a nonzero count means a reflow the linear span-shift
    /// can't place (see [`victim_seed_offset`]), surfaced rather than silently mis-keyed.
    victim_map_fallbacks: usize,
    /// Exact per-`(node, edge)` hit tallies, accumulated at record time. Empty on a plain gate
    /// run (keying off); the `--by-node` / `--json` rollup reads it directly, no re-parse.
    node_edge_hits: BTreeMap<NodeEdgeKey, NodeClusterAccum>,
    /// Hits that were keyed (`key_by_node` on) but whose attribution offset resolved to no node
    /// — the UNRESOLVED tail. Stays zero on a gate run, since keying is off there.
    node_edge_unresolved: usize,
    /// Files already non-clean before injection — reported, never injected into (see
    /// [`audit_file`]).
    dirty_files: Vec<String>,
}

/// One finding at one site, before aggregation into its [`ShapeAgg`].
struct Hit<'a> {
    kind: Kind,
    payload: Payload,
    path: &'a str,
    /// The seed source — the shape and snippet are derived from it, so the caller never
    /// computes them for a site that turns out not to fire.
    source: &'a str,
    /// The byte offset in `source` the payload was **injected** at — the splice the verify
    /// pass reproduces.
    injection_offset: usize,
    /// The byte offset in `source` the finding is **attributed** to: the victim's own site for
    /// a bystander (mapped back across the splice), the injection site for the injected
    /// comment. The shape and snippet key on this.
    attribution_offset: usize,
    /// The offending comment's text, which is the *injected* payload only when
    /// [`Self::injected`] holds.
    text: String,
    /// The ledger's skip-∧-dropped join for this comment — see [`Example::skip_sites`].
    skip_sites: Vec<String>,
    /// Whether the offending comment is the injected one rather than a bystander.
    injected: bool,
    /// The `(node, edge)` this hit's [`Self::attribution_offset`] keys to — computed at record
    /// time in [`audit_file`] against the seed's wire, exactly (never a post-hoc approximation).
    /// `None` means either keying was off (the plain gate run, which reads no rollup) OR keying
    /// ran and the offset resolved to no node; [`Tally::record`] tells the two apart via its
    /// `key_by_node` argument.
    node_edge: Option<NodeEdgeKey>,
}

/// One `(node, edge)` cluster's exact accumulation over the hits keyed to it at record time.
///
/// Replaces the post-hoc canonical approximation: every hit folds into the cluster its own
/// attribution offset keys to, so [`Self::hits`] is an exact per-site tally, not a whole-shape
/// count attributed to one canonical example.
#[derive(Default)]
struct NodeClusterAccum {
    /// Exact number of hits keyed to this cluster.
    hits: usize,
    /// The distinct site shapes that landed here — sorted, so `.iter().next()` is the smallest.
    shapes: BTreeSet<String>,
    /// The distinct **gaps** that landed here — `(path, gap_run_start)`, deduping the
    /// per-offset hits within one whitespace run. Raw hit counts are whitespace-biased:
    /// an N-wide run yields ~N injectable offsets while a glued gap yields exactly one
    /// (measured ~3.7×, 98.3 vs 26.3 hits/shape), so ranking on hits systematically
    /// deprioritizes glued gaps — where the owned-claim and fused-`text()` families live.
    /// The ranking sorts on this; hits stay reported beside it.
    gaps: BTreeSet<(String, usize)>,
    /// Exact per-[`Kind`] hit tallies — the kind-composition column. A gap-ranked #1 cluster
    /// can be all SWALLOW (zero ledger-kind presence), which changes what a slice against it
    /// yields — silent-corruption fixes rather than ratchet-line retirement — so the views
    /// say it up front instead of leaving it to be rediscovered per slice.
    kind_hits: BTreeMap<Kind, usize>,
}

/// The start of the ASCII-whitespace run containing `offset` — the `(path, gap)` dedup key
/// behind [`NodeClusterAccum::gaps`]. Every injectable offset within one inter-token
/// whitespace run normalizes to the run's first byte; a glued offset (no preceding
/// whitespace) is its own key. A comment inside a gap splits the run — two keys for one
/// inter-token gap — a small residual accepted for the scan's simplicity (the alternative
/// re-derives token boundaries the site enumeration already paid for).
fn gap_run_start(source: &str, offset: usize) -> usize {
    let bytes = source.as_bytes();
    let mut i = offset.min(bytes.len());
    while i > 0 && matches!(bytes[i - 1], b' ' | b'\t' | b'\r' | b'\n') {
        i -= 1;
    }
    i
}

impl Tally {
    /// Record one finding. `key_by_node` states whether this run keys hits to `(node, edge)`
    /// clusters (the `--by-node` / `--json` rollup consumers) — it is the ONLY thing that lets
    /// `record` tell an unresolved offset (keying on, `hit.node_edge` is `None`) apart from a
    /// plain gate run (keying off, every `node_edge` is `None`, and no rollup is ever read).
    fn record(&mut self, hit: Hit<'_>, key_by_node: bool) {
        // Both the shape and the snippet key on the ATTRIBUTION offset — the victim's own site
        // for a bystander — so a bystander drop is filed under the emitter that dropped it,
        // never the perturbation site the payload went in at.
        let shape = site_shape(hit.source, hit.attribution_offset);
        // Fold this hit into its `(node, edge)` cluster EXACTLY — keyed on its own attribution
        // offset (already computed in `audit_file`), so a shape spanning several structural
        // contexts splits across them per hit rather than landing wholly on one canonical
        // example's cluster.
        match &hit.node_edge {
            Some(key) => {
                let c = self.node_edge_hits.entry(key.clone()).or_default();
                c.hits += 1;
                c.shapes.insert(shape.clone());
                c.gaps.insert((
                    hit.path.to_string(),
                    gap_run_start(hit.source, hit.attribution_offset),
                ));
                *c.kind_hits.entry(hit.kind).or_insert(0) += 1;
            }
            // Keyed, but the offset resolved to no node — the UNRESOLVED tail. Counted only when
            // keying ran, so a gate run (keying off, every `node_edge` `None`) stays at zero.
            None if key_by_node => self.node_edge_unresolved += 1,
            None => {}
        }
        let candidate = Example {
            payload: hit.payload.label(),
            path: hit.path.to_string(),
            injection_offset: hit.injection_offset,
            attribution_offset: hit.attribution_offset,
            snippet: snippet(hit.source, hit.attribution_offset),
            text: hit.text,
            injected: hit.injected,
            skip_sites: hit.skip_sites,
        };
        let e = self
            .shapes
            .entry((hit.kind, shape))
            .or_insert_with(|| ShapeAgg {
                count: 0,
                payloads: BTreeSet::new(),
                bystander_hits: 0,
                files: BTreeSet::new(),
                examples: ExampleSet::default(),
                verify: None,
            });
        e.count += 1;
        if !hit.injected {
            e.bystander_hits += 1;
        }
        e.payloads.insert(hit.payload.label());
        e.files.insert(hit.path.to_string());
        e.examples.offer(candidate);
    }

    fn merge(&mut self, other: Tally) {
        self.sites += other.sites;
        self.injections += other.injections;
        self.accepted += other.accepted;
        self.files_done += other.files_done;
        self.parse_skipped += other.parse_skipped;
        self.read_errors += other.read_errors;
        self.victim_map_fallbacks += other.victim_map_fallbacks;
        self.node_edge_unresolved += other.node_edge_unresolved;
        merge_shape_map(&mut self.node_edge_hits, other.node_edge_hits, |c, v| {
            c.hits += v.hits;
            c.shapes.extend(v.shapes);
            c.gaps.extend(v.gaps);
            for (kind, n) in v.kind_hits {
                *c.kind_hits.entry(kind).or_insert(0) += n;
            }
        });
        self.dirty_files.extend(other.dirty_files);
        merge_shape_map(&mut self.shapes, other.shapes, |e, v| {
            e.count += v.count;
            e.bystander_hits += v.bystander_hits;
            e.payloads.extend(v.payloads);
            e.files.extend(v.files);
            // Keep the N smallest across both, NOT whoever merged first — see
            // `ExampleSet::merge`. Workers take disjoint files, so the two example
            // sets never share a path (no cross-tally ties).
            e.examples.merge(v.examples);
        });
    }
}

/// Key a seed byte `offset` to its `(node, edge)` cluster using the file's prebuilt wire + map.
///
/// `None` when keying is off for this run (`node_map` is `None`) or the offset resolves to no
/// node — [`Tally::record`]'s `key_by_node` argument tells the two apart for the unresolved tally.
fn key_node_edge(
    node_map: Option<&(serde_json::Value, Utf16ToByte)>,
    offset: usize,
) -> Option<NodeEdgeKey> {
    node_map.and_then(|(wire, map)| node_edge_key_with_map(wire, map, offset))
}

/// Audit one file: verify it is clean **as authored**, then inject at every site.
///
/// The pristine check is load-bearing, not a formality. A file that already drops a comment
/// would re-report that same drop at every one of its thousands of sites, drowning the
/// signal — so such a file is reported once and skipped. Over `tests/fixtures` this never
/// fires (`comments:audit` gates it green); over a real corpus it is the honest split
/// between "you already knew" and "the injection found it".
fn audit_file(
    path: &std::path::Path,
    payloads: &[Payload],
    all_bytes: bool,
    key_by_node: bool,
    tally: &mut Tally,
) {
    let display = path.to_string_lossy().into_owned();
    // Intentionally-invalid fixtures don't parse — nothing to inject into.
    if is_input_invalid_fixture(path) {
        return;
    }
    let Ok(source) = std::fs::read_to_string(path) else {
        tally.read_errors += 1;
        return;
    };
    let reading = seed_reading(&display);

    let comment_spans = match pristine_format(&source, reading) {
        Pristine::Skip { dirty: false } => {
            tally.parse_skipped += 1;
            return;
        }
        Pristine::Skip { dirty: true } => {
            tally.dirty_files.push(display);
            return;
        }
        // The carried pristine output goes unused here: gap grades by the ledger, never
        // against the pristine text.
        Pristine::Clean { comment_spans, .. } => comment_spans,
    };
    tally.files_done += 1;

    // Only a rollup consumer (`--by-node` / `--json`) keys hits to `(node, edge)`. When it does,
    // parse the seed's wire and build the UTF-16→byte map ONCE per file, reused across every hit;
    // the plain gate run sets `key_by_node = false` and pays nothing here. (For Svelte,
    // `code_regions` re-parses internally — a second parse on a report-only run is deliberate,
    // sub-1%.) A parse failure leaves this `None`, so every hit keys unresolved.
    let node_map: Option<(serde_json::Value, Utf16ToByte)> = key_by_node
        .then(|| tsv_parse_to_value(&source, reading).map(|wire| (wire, Utf16ToByte::new(&source))))
        .flatten();

    let regions = code_regions(&source, reading);
    let sites = injection_sites(&source, &regions, &comment_spans, all_bytes);
    tally.sites += sites.len();

    let mut injected_src = String::with_capacity(source.len() + 24);
    for &payload in payloads {
        let text = payload.text();
        for &offset in &sites {
            injected_src.clear();
            injected_src.push_str(&source[..offset]);
            injected_src.push_str(text);
            injected_src.push_str(&source[offset..]);
            tally.injections += 1;

            // A finding read off the OUTPUT (a panic, a dead output, a swallow) has no
            // bystander axis — the property belongs to the whole result, not to a registered
            // comment — so it keys at the injection site: injection == attribution.
            let site_hit = |kind: Kind, text: String| Hit {
                kind,
                payload,
                path: &display,
                source: &source,
                injection_offset: offset,
                attribution_offset: offset,
                text,
                skip_sites: Vec::new(),
                injected: true,
                node_edge: key_node_edge(node_map.as_ref(), offset),
            };

            let findings = match ledger_format(&injected_src, reading) {
                Formatted::Panicked => {
                    tally.record(site_hit(Kind::Panic, text.to_string()), key_by_node);
                    continue;
                }
                // The injection isn't a legal comment here — the offset names no gap.
                Formatted::Rejected => continue,
                Formatted::Ok {
                    findings,
                    swallows,
                    output,
                    ..
                } => {
                    // The output must still parse. A bare parse, no wire: the one extra cost
                    // per accepted injection (see `Kind::Unreparseable`).
                    if !tsv_parses(&output, reading) {
                        tally.record(site_hit(Kind::Unreparseable, text.to_string()), key_by_node);
                    }
                    // A swallow is observed directly on the rendered output (the ledger's
                    // victim-span logic below has no analogue: the swallow tracker reports a
                    // property of an output line, not of a registered comment).
                    for report in swallows {
                        tally.record(site_hit(Kind::Swallow, report.comment), key_by_node);
                    }
                    findings
                }
            };
            tally.accepted += 1;
            for f in findings {
                // The injected comment starts at its own offset in the payload; anything else is
                // a bystander the injection knocked out. A bystander's finding span is in the
                // INJECTED source's coordinates, so map it back across the splice to the seed —
                // that seed offset is where the victim comment actually lived, and is what the
                // shape / snippet / by-node must key on (not the perturbation site).
                let victim_start = f.span.start as usize;
                let injected = victim_start == offset + payload.comment_start();
                let attribution_offset = if injected {
                    offset
                } else {
                    // This maps `f.span` back as host-absolute over `source`. Sound because a
                    // finding's span is in the coordinate space of the document it was
                    // registered against, and every island of a Svelte host — the top-level
                    // sections and the `<script>` / `<style>` elements nested in markup alike —
                    // parses against the host source and registers under the host's key.
                    match victim_seed_offset(&source, offset, text.len(), victim_start) {
                        Some(seed_offset) => seed_offset,
                        None => {
                            tally.victim_map_fallbacks += 1;
                            offset
                        }
                    }
                };
                tally.record(
                    Hit {
                        kind: match f.kind {
                            CommentFindingKind::Dropped => Kind::Dropped,
                            CommentFindingKind::DoublePrinted => Kind::DoublePrinted,
                        },
                        payload,
                        path: &display,
                        source: &source,
                        injection_offset: offset,
                        attribution_offset,
                        text: f.text,
                        skip_sites: f.skip_sites,
                        injected,
                        // Key on the ATTRIBUTION offset — the victim's own site for a bystander,
                        // the injection site otherwise — so the cluster is the emitter that
                        // dropped the comment, matching the shape/snippet keying above.
                        node_edge: key_node_edge(node_map.as_ref(), attribution_offset),
                    },
                    key_by_node,
                );
            }
        }
    }
}

impl GapAuditCommand {
    /// The flags in effect that make this run something other than the one the snapshot
    /// describes: every payload, at every non-word site, over all of `tests/fixtures`.
    ///
    /// Empty ⇒ the run is both gradable against the snapshot and pinnable into it. Anything
    /// else reaches a different shape set — a subset for `--limit` / `--payload` / a path,
    /// a superset for `--all-bytes` — which is neither. One list, two uses (the `--update`
    /// refusal and the gate skip), so the two can't drift apart into disagreeing about what
    /// a full run is.
    fn narrowing_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if !self.paths.is_empty() {
            flags.push("<paths>");
        }
        if self.limit > 0 {
            flags.push("--limit");
        }
        if self.payload.is_some() {
            flags.push("--payload");
        }
        if self.all_bytes {
            flags.push("--all-bytes");
        }
        flags
    }

    pub(crate) fn run(self) -> Result<(), CliError> {
        let payloads: Vec<Payload> = match &self.payload {
            None => Payload::ALL.to_vec(),
            Some(s) => match Payload::from_label(s) {
                Some(p) => vec![p],
                None => {
                    eprintln!(
                        "Error: unknown --payload {s:?} (expected one of: {})",
                        Payload::ALL
                            .iter()
                            .map(|p| p.label())
                            .collect::<Vec<_>>()
                            .join(" | ")
                    );
                    return Err(CliError::Failed);
                }
            },
        };

        let default_paths = self.paths.is_empty();
        let narrowed = self.narrowing_flags();
        refuse_narrowed_update(
            self.update,
            &narrowed,
            &format!("all {} payloads over tests/fixtures", Payload::ALL.len()),
            "SUBSET (or, for --all-bytes, a superset)",
        )?;
        let files = resolve_seed_files(&self.paths, self.limit)?;

        // Swallow armed too, on the SAME format the ledger rides — no extra format, no extra
        // parse. See `Kind::Swallow` for why the ledger cannot see this class.
        let armed = ArmedRun::arm(true);

        let all_bytes = self.all_bytes;
        // Key each hit to its `(node, edge)` at record time only when a rollup consumer will read
        // it — the same condition as `compute_by_node` below, so a graded gate run pays nothing.
        // `--rank` (the markdown table) and `--since` (the ranking diff) are two more such consumers.
        let key_by_node = self.json || self.by_node || self.rank || self.since.is_some();
        // Stride-chunked worker pool (see `audit::parallel::run_pool`); a worker panic outside the
        // per-injection catch fails the run rather than silently dropping a tally.
        let mut total = run_pool(
            &files,
            self.jobs,
            |path, tally| audit_file(path, &payloads, all_bytes, key_by_node, tally),
            Tally::merge,
        )?;

        // A bystander whose victim span couldn't be placed back in seed coordinates was keyed
        // on its injection offset instead — expected to be zero, so surface it rather than let
        // it silently pollute a shape.
        if total.victim_map_fallbacks > 0 {
            eprintln!(
                "warning: {} bystander finding(s) could not map a victim span back across the \
                 splice and fell back to injection-offset keying — a reflow the linear \
                 span-shift can't place (see `victim_seed_offset`). Expected zero.",
                total.victim_map_fallbacks
            );
        }

        // Grade first — a cheap snapshot read + set-diff with no formatting — so the verify pass
        // below (up to `VERIFY_EXAMPLES` formats per shape) runs only when its confidence verdict
        // is actually consumed. Safe to compute inside the still-armed-ledger / suppressed-panic
        // window: grade touches neither, reading only the snapshot file and the shape set. The
        // `!self.update` guard keeps grade behind the `--update` early-return, so `gaps:audit:update` still regenerates a missing snapshot
        // instead of failing to read it. Reused for the report/exit decision below.
        let graded = if !self.update && default_paths && narrowed.is_empty() {
            Some(ratchet().grade(&snapshot_keys(&total.shapes))?)
        } else {
            None
        };
        // The verify verdict is read only by `--update` (spends it), `--json`/`--report` (print
        // it), and the per-shape report a non-holding / narrowed / off-corpus gate takes. The
        // quiet passing gate (`holds && !report && !json`) calls `print_summary`, which ignores
        // confidence — so the whole pass, thousands of discarded formats on every green CI run,
        // is skipped there.
        let need_verify = self.update
            || self.json
            || self.report
            || !graded.as_ref().is_some_and(GateDiff::holds);

        // Self-verify each shape's kept examples against the output (cheap: up to
        // `VERIFY_EXAMPLES` per shape, not per site — a few thousand formats against
        // millions). Single-threaded and after the join, so it can't interleave with a
        // worker's thread-local ledger. Each example uses its own file's parser, since a
        // shape can fire across `.svelte` / `.ts` / `.css` alike.
        if need_verify {
            let outcomes: Vec<((Kind, String), VerifyOutcome)> = total
                .shapes
                .iter()
                // The verify pass's oracle is the multiset of comment CONTENTS, which answers
                // the ledger's question ("was a comment lost?") and not the swallow check's
                // ("did a `//` eat a following token?"). A swallowed token is not a comment, so
                // the multiset is unchanged and every swallow shape would file a bogus
                // UNCONFIRMED. It needs no verify anyway: a swallow is observed directly on the
                // rendered output, like `blank_audit`'s F1/reparse kinds.
                .filter(|((kind, _), _)| *kind != Kind::Swallow)
                .map(|((kind, shape), agg)| ((*kind, shape.clone()), verify_shape(*kind, agg)))
                .collect();
            for (key, outcome) in outcomes {
                if let Some(agg) = total.shapes.get_mut(&key) {
                    agg.verify = Some(outcome);
                }
            }
        }

        // Disarm here, not at scope end — the verify pass above is the audit's last format.
        drop(armed);

        if self.update {
            // Read the pre-write snapshot so the yield line can distinguish RETIRED (a bug a
            // slice actually fixed, so its line is gone) from RE-PINNED (an unchanged known bug)
            // — a split `git diff --stat` on the snapshot can't show. Guarded on existence so a
            // first-ever/absent-file re-pin regenerates cleanly (the whole point of `--update`),
            // without `parse_known`'s read-failure message. `unwrap_or_default()` also absorbs a
            // corrupt-but-present file: the yield line then reads every shape as `+added` — a
            // cosmetic degradation of a report line, never the gate, since `write` overwrites the
            // file on the next line regardless.
            let previous: BTreeSet<KnownKey> = if ratchet().path().exists() {
                ratchet().parse_known().unwrap_or_default()
            } else {
                BTreeSet::new()
            };
            // `--update` prints no JSON document, so its write line stays on stdout beside the
            // yield lines below rather than splitting off to stderr under `--json`.
            let pinned = ratchet().write_pinned(&snapshot_keys(&total.shapes), "shape", false)?;
            // Yield line: RETIRED = pinned before, gone now (the slice's win); ADDED = pinned now,
            // absent before (a newly-reached or regressed shape). RE-PINNED (the intersection) is
            // silent — it's the unchanged bulk. `net` is the file's change in size.
            let retired = previous.difference(&pinned).count();
            let added = pinned.difference(&previous).count();
            let net = added as isize - retired as isize;
            println!("  yield: gaps −{retired} +{added} (net {net:+})");
            // Break the total out by what it costs: SWALLOW is lost CODE where the two ledger
            // kinds are lost COMMENTS, and the write line above says only "shape(s)". Printed
            // at the pin because that is when the split is decided, not merely reported.
            let swallows = count_kind(&total.shapes, Kind::Swallow);
            if swallows > 0 {
                println!(
                    "  of {} pinned, {swallows} are SWALLOW — a `//` eating the content after \
                     it, i.e. lost CODE",
                    pinned.len()
                );
            }
            let unreparseable = count_kind(&total.shapes, Kind::Unreparseable);
            if unreparseable > 0 {
                println!(
                    "  of {} pinned, {unreparseable} are UNREPARSEABLE — the formatter's own \
                     output no longer parses, i.e. a DEAD document",
                    pinned.len()
                );
            }
            // Spend the verify pass rather than discarding it. Pinning is the moment several
            // hundred claims get frozen, so it is exactly when it's worth saying which ones the
            // audit could not reproduce — and WHY, per cause. A WARNING, not a refusal: an
            // unconfirmed shape is still a real finding, and the verdict describes the shape's
            // sampled examples rather than the shape, so refusing on it would both block
            // `--update` and flip with which fixture happens to sort first.
            let unconfirmed = count_by_summary(&total.shapes, VerifySummary::Unconfirmed);
            let partial = count_by_summary(&total.shapes, VerifySummary::Partial);
            let (causes, output_bug_shapes) = verify_cause_totals(&total.shapes);
            if unconfirmed > 0 || partial > 0 {
                println!(
                    "  ⚠ verify: {unconfirmed} shape(s) UNCONFIRMED (no kept example \
                     reproduced) and {partial} PARTIAL (some did); unconfirmed examples by \
                     cause: {} — see docs/gap_audit.md.",
                    unverified_cause_breakdown(&causes)
                );
            }
            if output_bug_shapes > 0 {
                println!(
                    "  ⚠ {output_bug_shapes} shape(s) carry an OUTPUT-UNPARSEABLE / \
                     OUTPUT-PANICKED example — the formatter's own output fails a re-format. \
                     A REAL corruption class no other gate sees (`roundtrip_audit` formats \
                     files as authored, never an injected input); triage these first."
                );
            }
            return report_unpinned_panics(
                count_kind(&total.shapes, Kind::Panic),
                "shape",
                "a comment in a gap",
            );
        }

        // `graded` was computed above (before the verify pass) so the pass could be skipped when
        // its verdict is unused; only a run that is actually graded can be quiet — a narrowed or
        // off-corpus run has no verdict to be quiet about, so it always reports.
        let (summary, findings) = build_report(&total, &payloads);
        // The by-node rollup is report-only and reads the EXACT per-site tallies already
        // accumulated at record time (no file I/O, no parse) — so compute it only when a consumer
        // needs it: `--json` folds it in (per-slice tooling reads it to ask "did my fix move the
        // cluster?"), and the human `--by-node` view renders it as text. Gated on the same
        // `key_by_node` that armed the record-time keying, so the tallies it reads are complete.
        let rollup = key_by_node.then(|| compute_by_node(&total));
        if self.json {
            let extra = rollup.as_ref().map_or_default(by_node_json_sections);
            report::print_json(&summary, &findings, &extra);
        } else if graded.as_ref().is_some_and(GateDiff::holds) && !self.report {
            // Nothing to act on: every shape is one the snapshot already pins, so the
            // per-shape report is thousands of lines of noise in `npm run check`.
            report::print_summary(&summary, &findings);
        } else {
            report::print_report(&summary, &findings);
        }

        // The human by-node views — printed on every path (default or narrowed), after the report
        // and before the exit decision, so they never perturb the grade or exit.
        if let Some(rollup) = &rollup {
            if self.by_node {
                report_by_node(rollup, self.json);
            }
            if self.rank {
                report_rank(rollup, self.top, self.json);
            }
            if let Some(since_path) = &self.since {
                report_since(rollup, &total, since_path, self.json);
            }
        }

        // The swallow class gates like the rest, but it is the only CODE-loss kind here and the
        // summary line speaks of dropped comments — so name its share, or a `✓` over a snapshot
        // holding hundreds of them reads as "no swallows".
        let swallows = count_kind(&total.shapes, Kind::Swallow);
        if swallows > 0 {
            eprintln!(
                "\n○ of those, {swallows} SWALLOW shape(s) — a `//` comment swallowing following \
                 content on its output line, i.e. lost CODE. The print-once ledger is blind to \
                 this class (the comment IS printed once), so these are invisible to \
                 `comments:audit`. See docs/gap_audit.md."
            );
        }
        // Same for the reparse class: the only kind here where the whole OUTPUT is dead, and
        // the one no as-authored gate can reach.
        let unreparseable = count_kind(&total.shapes, Kind::Unreparseable);
        if unreparseable > 0 {
            eprintln!(
                "\n○ of those, {unreparseable} UNREPARSEABLE shape(s) — the formatter's own output \
                 no longer parses (a comment relocated into a slot the grammar forbids, a weld, \
                 a misplaced `;`). Invisible to the ledger, the swallow check and every \
                 as-authored gate; on a real file it is silent corruption. See docs/gap_audit.md."
            );
        }

        // Off the default corpus the snapshot doesn't apply — every finding is news.
        if !default_paths {
            return if total.shapes.is_empty() {
                Ok(())
            } else {
                Err(CliError::Failed)
            };
        }
        // A narrowed default run reaches only part of the snapshot's shape set (or, under
        // --all-bytes, more than it), so grading it would report every shape the narrowing
        // simply didn't reach as a stale entry — a wall of noise that says nothing about
        // the code. These flags are diagnostics; report and stop rather than fail on the
        // narrowing itself.
        if !narrowed.is_empty() {
            print_ratchet_skipped(&narrowed);
            return Ok(());
        }
        match &graded {
            Some(diff) => self.report_gate(diff, &total),
            // Unreachable: `graded` is Some exactly when default-pathed and un-narrowed,
            // which the two returns above have just established.
            None => Ok(()),
        }
    }

    /// Report a [`GateDiff`] and turn it into an exit status. See [`ratchet`] for
    /// why the key is the shape and not the count.
    fn report_gate(&self, diff: &GateDiff<KnownKey>, total: &Tally) -> Result<(), CliError> {
        let GateDiff { new, stale, .. } = diff;

        // Panics are graded on their own, never against the snapshot: `is_pinnable` keeps
        // them out of both sides of the diff, so without this arm a crash would fail
        // nothing at all.
        let panics: Vec<_> = total
            .shapes
            .iter()
            .filter(|((kind, _), _)| *kind == Kind::Panic)
            .collect();
        if !panics.is_empty() {
            eprintln!(
                "\n✗ {} shape(s) CRASH the formatter — a comment in a gap must never panic \
                 it. Not pinnable and not a ratchet entry: fix the crash.",
                panics.len()
            );
            eprint_capped(panics.iter(), |((_, shape), agg)| {
                let ex = agg.examples.canonical();
                // A panic hit is always the injected comment (injection == attribution), so this
                // "inject … at" line names the injection offset that reproduces the crash.
                format!(
                    "    {shape:<20} e.g. inject {} at {}:{}",
                    ex.payload, ex.path, ex.injection_offset
                )
            });
        }

        let shape_line = |k: &KnownKey| {
            format!(
                "    {:<14} {:<20} [{}]",
                k.kind.label(),
                k.shape,
                k.payloads
            )
        };
        if !new.is_empty() {
            eprintln!(
                "\n✗ {} NEW finding shape(s) — a comment in one of these gaps is dropped, \
                 double-printed, swallows the content after it, or leaves an output that no \
                 longer parses, and the snapshot has never seen it:",
                new.len()
            );
            eprint_capped(new.iter(), shape_line);
            eprintln!(
                "  Fix the drop, or — if it is genuinely pre-existing and merely newly \
                 REACHED by a fixture — re-run `npm run gaps:audit:update`."
            );
        }
        if !stale.is_empty() {
            eprintln!(
                "\n✗ {} STALE snapshot entry/entries — these no longer fire. If you fixed \
                 them, drop the lines (`npm run gaps:audit:update`):",
                stale.len()
            );
            eprint_capped(stale.iter(), shape_line);
        }

        if diff.holds() {
            // Under `--json`, stdout is the report and nothing else — a trailing status line
            // makes it unparseable. Logs go to stderr (the `corpus:compare --json` contract).
            let msg = format!(
                "\n✓ ratchet holds — every finding shape is a known bug ({} pinned); no new \
                 gap drops a comment, swallows the content after one, or kills the output",
                diff.known
            );
            print_verdict(self.json, &msg);
            Ok(())
        } else {
            Err(CliError::Failed)
        }
    }
}

/// How many pinnable shapes carry the given verify [`VerifySummary`] — `Unconfirmed` (no
/// kept example reproduced) or `Partial` (some did). An unverified shape (`None`) matches
/// neither.
fn count_by_summary(shapes: &BTreeMap<(Kind, String), ShapeAgg>, want: VerifySummary) -> usize {
    shapes
        .iter()
        .filter(|((kind, _), agg)| {
            is_pinnable(*kind) && agg.verify.map(VerifyOutcome::summary) == Some(want)
        })
        .count()
}

/// Verify one shape's kept examples into its [`VerifyOutcome`]: each example's
/// [`verify_example`] verdict (a declined confirmation tallying under its [`UnverifiedCause`]),
/// and the [`anchor_probe`] over the confirmed side only — an unconfirmed example has no drop
/// for a space to rescue, and a panic shape's crash is its own answer.
fn verify_shape(kind: Kind, agg: &ShapeAgg) -> VerifyOutcome {
    let mut outcome = VerifyOutcome {
        total: agg.examples.len(),
        ..VerifyOutcome::default()
    };
    for ex in agg.examples.iter() {
        let reading = seed_reading(&ex.path);
        match verify_example(ex, kind, reading) {
            Verdict::Confirmed => {
                outcome.confirmed += 1;
                // The probe asks whether a leading space rescues a DROP; a panic's crash and an
                // unreparseable output are their own answers.
                if !matches!(kind, Kind::Panic | Kind::Unreparseable) {
                    match anchor_probe(ex, reading) {
                        AnchorProbe::Rescued => {
                            outcome.anchor_probed += 1;
                            outcome.anchor_rescued += 1;
                        }
                        AnchorProbe::StillFires => outcome.anchor_probed += 1,
                        AnchorProbe::Inconclusive => {}
                    }
                }
            }
            Verdict::Unconfirmed(cause) => {
                outcome.unconfirmed_causes[cause.index()] += 1;
            }
        }
    }
    outcome
}

/// Sum the verify pass's per-cause tallies across every verified shape, and count the shapes
/// carrying at least one **output-side real-bug** example (`OUTPUT-UNPARSEABLE` /
/// `OUTPUT-PANICKED` — the formatter's own output failing a re-format), which every summary
/// path reports on its own line rather than letting it hide inside "unconfirmed".
fn verify_cause_totals(
    shapes: &BTreeMap<(Kind, String), ShapeAgg>,
) -> ([usize; UnverifiedCause::COUNT], usize) {
    let mut totals = [0usize; UnverifiedCause::COUNT];
    let mut output_bug_shapes = 0;
    for agg in shapes.values() {
        if let Some(v) = agg.verify {
            for cause in UnverifiedCause::ALL {
                totals[cause.index()] += v.cause_count(cause);
            }
            if v.output_bug_examples() > 0 {
                output_bug_shapes += 1;
            }
        }
    }
    (totals, output_bug_shapes)
}

/// Translate a run's [`Tally`] into the shared reporting envelope: the run totals and one
/// [`Finding`] per shape, in the `shapes` map's `(Kind, shape)` order (so the printers'
/// stable count-sort preserves the `(Kind, shape)` tie-break).
fn build_report(total: &Tally, payloads: &[Payload]) -> (RunSummary, Vec<Finding>) {
    let summary = RunSummary {
        audit: "gap_audit",
        files_done: total.files_done,
        sites: total.sites,
        injections: total.injections,
        accepted: total.accepted,
        parse_skipped: total.parse_skipped,
        read_errors: total.read_errors,
        dirty_files: total.dirty_files.clone(),
        payload_labels: payloads.iter().map(|p| p.label()).collect(),
    };
    let findings = total
        .shapes
        .iter()
        .map(|((kind, shape), agg)| {
            let ex = agg.examples.canonical();
            Finding {
                audit: "gap_audit",
                severity: severity_of(*kind),
                confidence: agg.verify.map(|v| confidence_of(v.summary())),
                site: shape.clone(),
                verdict_string: agg.verify.map_or_default(VerifyOutcome::report_label),
                example: ReportExample {
                    payload: ex.payload,
                    path: ex.path.clone(),
                    injection_offset: ex.injection_offset,
                    attribution_offset: ex.attribution_offset,
                    snippet: ex.snippet.clone(),
                    text: ex.text.clone(),
                    injected: ex.injected,
                    skip_sites: ex.skip_sites.clone(),
                },
                detail: Detail::Gap(GapDetail {
                    kind_label: kind.label(),
                    count: agg.count,
                    files: agg.files.len(),
                    payloads: agg.payloads.iter().copied().collect(),
                    bystander_hits: agg.bystander_hits,
                    verify_confirmed: agg.verify.map(|v| v.confirmed),
                    verify_total: agg.verify.map(|v| v.total),
                    verify_unconfirmed_causes: agg
                        .verify
                        .map_or_default(VerifyOutcome::nonzero_causes),
                    verify_output_bug_examples: agg
                        .verify
                        .map_or(0, VerifyOutcome::output_bug_examples),
                    verify_anchor: agg.verify.map(|v| (v.anchor_rescued, v.anchor_probed)),
                }),
            }
        })
        .collect();
    (summary, findings)
}

/// A finding's [`Severity`]: a `PANIC` is an absolute break (gate-failing on its own); every
/// other kind — drop, double-print, swallow, unreparseable — is informational, its fatality
/// decided by the ratchet.
fn severity_of(kind: Kind) -> Severity {
    match kind {
        Kind::Panic => Severity::GateFailing,
        Kind::Dropped | Kind::DoublePrinted | Kind::Swallow | Kind::Unreparseable => {
            Severity::Informational
        }
    }
}

/// Map the verify pass's [`VerifySummary`] onto the envelope's [`Confidence`] axis.
fn confidence_of(summary: VerifySummary) -> Confidence {
    match summary {
        VerifySummary::Clean => Confidence::Confirmed,
        VerifySummary::Partial => Confidence::Partial,
        VerifySummary::Unconfirmed => Confidence::Unconfirmed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A full default run, as a baseline for the narrowing cases below.
    fn full_run() -> GapAuditCommand {
        GapAuditCommand {
            json: false,
            report: false,
            by_node: false,
            rank: false,
            since: None,
            top: 12,
            all_bytes: false,
            payload: None,
            jobs: None,
            limit: 0,
            update: false,
            paths: Vec::new(),
        }
    }

    /// Every flag that changes which shapes a run reaches must be named here, because this
    /// one list decides both whether `--update` may write the snapshot and whether the gate
    /// may grade against it. A flag missing from it silently pins (or grades) a shape set
    /// that isn't the one the snapshot means — `--limit 30 --payload block --update` wrote
    /// an EMPTY snapshot over 717 pinned bugs and reported success.
    #[test]
    fn every_narrowing_flag_disqualifies_a_run() {
        assert!(
            full_run().narrowing_flags().is_empty(),
            "the default run is the one the snapshot describes"
        );

        // Each flag must disqualify a run ON ITS OWN — spelled out rather than looped, so
        // a flag dropped from `narrowing_flags` fails as its own named assertion.
        let paths = GapAuditCommand {
            paths: vec!["src".to_string()],
            ..full_run()
        };
        assert_eq!(paths.narrowing_flags(), vec!["<paths>"]);

        let limit = GapAuditCommand {
            limit: 30,
            ..full_run()
        };
        assert_eq!(limit.narrowing_flags(), vec!["--limit"]);

        let payload = GapAuditCommand {
            payload: Some("block".to_string()),
            ..full_run()
        };
        assert_eq!(payload.narrowing_flags(), vec!["--payload"]);

        // A superset, not a subset — but equally not the pinned set.
        let all_bytes = GapAuditCommand {
            all_bytes: true,
            ..full_run()
        };
        assert_eq!(all_bytes.narrowing_flags(), vec!["--all-bytes"]);

        // `--json` / `--report` / `--by-node` / `--rank` / `--since` / `--jobs` change how a run
        // is REPORTED and scheduled, never which sites it reaches, so they must not disqualify one
        // — a gate you can't run under --json, with the by-node/rank views, a ranking diff, or on a
        // fixed thread count, would just get bypassed.
        let reporting_only = GapAuditCommand {
            json: true,
            report: true,
            by_node: true,
            rank: true,
            since: Some("baseline.json".to_string()),
            jobs: Some(1),
            ..full_run()
        };
        assert!(
            reporting_only.narrowing_flags().is_empty(),
            "--json / --report / --by-node / --rank / --since / --jobs don't change the shape set"
        );

        // They compose, so the error message can name every offender at once.
        let both = GapAuditCommand {
            limit: 30,
            payload: Some("block".to_string()),
            ..full_run()
        };
        assert_eq!(both.narrowing_flags(), vec!["--limit", "--payload"]);
    }

    /// An [`Example`] at `(path, offset)`, only the fields [`Example::sort_key`] reads matter.
    fn mk_example(path: &str, offset: usize) -> Example {
        Example {
            payload: "block",
            path: path.to_string(),
            injection_offset: offset,
            attribution_offset: offset,
            snippet: String::new(),
            text: "/* c */".to_string(),
            injected: true,
            skip_sites: Vec::new(),
        }
    }

    fn empty_agg() -> ShapeAgg {
        ShapeAgg {
            count: 0,
            payloads: BTreeSet::new(),
            bystander_hits: 0,
            files: BTreeSet::new(),
            examples: ExampleSet::default(),
            verify: None,
        }
    }

    /// Merging two tallies keeps the `VERIFY_EXAMPLES` smallest across both. Workers take
    /// disjoint files, so the two example sets never share a path — the merged min-N is
    /// determined purely by the global `(path, offset)` set, independent of merge order.
    /// (The offer-level semantics — N-smallest, first-seen ties — are the substrate's,
    /// pinned by [`crate::audit::examples`]'s own tests; this pins the `Tally::merge`
    /// wiring and the `VERIFY_EXAMPLES` cap on top of them.)
    #[test]
    fn merge_keeps_the_n_smallest_examples_across_tallies() {
        let key = (Kind::Dropped, "IDENT⟨⟩.".to_string());
        let mut a = Tally::default();
        let mut b = Tally::default();
        {
            let mut agg = empty_agg();
            for off in [0, 2, 4, 6, 8] {
                agg.examples.offer(mk_example("a.svelte", off));
            }
            a.shapes.insert(key.clone(), agg);
        }
        {
            let mut agg = empty_agg();
            for off in [1, 3, 5, 7, 9] {
                agg.examples.offer(mk_example("b.svelte", off));
            }
            b.shapes.insert(key.clone(), agg);
        }
        a.merge(b);
        // `a.svelte` sorts before `b.svelte`, so the five smallest `(path, offset)` keys are
        // all of a's — a deterministic result no thread count changes.
        let got: Vec<(&str, usize)> = a.shapes[&key]
            .examples
            .iter()
            .map(|e| (e.path.as_str(), e.attribution_offset))
            .collect();
        assert_eq!(
            got,
            vec![
                ("a.svelte", 0),
                ("a.svelte", 2),
                ("a.svelte", 4),
                ("a.svelte", 6),
                ("a.svelte", 8),
            ]
        );
    }

    /// A bystander hit keys on the VICTIM's site, not the perturbation site. Record two hits
    /// from one injection over `import.x = y.z`: the injected comment (attribution == injection
    /// at the `import.` dot) and a bystander whose victim sits at the `y.z` dot — a DIFFERENT
    /// shape. The bystander must be filed under the victim site's shape, carrying its own
    /// attribution offset while the injection offset survives for reproduction. The corpus
    /// can't grade this: a `record` that keyed on `injection_offset` would land the bystander
    /// under `import⟨⟩.` and the gate would still be green (a shape it already pins).
    #[test]
    fn record_keys_a_bystander_on_the_victim_site() {
        let src = "import.x = y.z";
        let import_dot = src.find(".x").expect("first dot"); // offset 6
        let member_dot = src.rfind(".z").expect("second dot"); // offset 12
        assert_eq!(site_shape(src, import_dot), "import⟨⟩.");
        assert_eq!(site_shape(src, member_dot), "IDENT⟨⟩.");

        let mut tally = Tally::default();
        // Keying off here (`node_edge: None`, `key_by_node: false`): this test is about site-shape
        // keying, not the `(node, edge)` rollup.
        // The injected comment: attribution == injection at the `import.` dot.
        tally.record(
            Hit {
                kind: Kind::Dropped,
                payload: Payload::Block,
                path: "p.ts",
                source: src,
                injection_offset: import_dot,
                attribution_offset: import_dot,
                text: "/* c */".to_string(),
                skip_sites: Vec::new(),
                injected: true,
                node_edge: None,
            },
            false,
        );
        // A bystander the SAME injection knocked out, whose victim lived at the `y.z` dot.
        tally.record(
            Hit {
                kind: Kind::Dropped,
                payload: Payload::Block,
                path: "p.ts",
                source: src,
                injection_offset: import_dot,
                attribution_offset: member_dot,
                text: "/* pre-existing */".to_string(),
                skip_sites: Vec::new(),
                injected: false,
                node_edge: None,
            },
            false,
        );

        assert!(
            tally
                .shapes
                .contains_key(&(Kind::Dropped, "import⟨⟩.".to_string())),
            "the injected hit keys on the injection site"
        );
        let victim = tally
            .shapes
            .get(&(Kind::Dropped, "IDENT⟨⟩.".to_string()))
            .expect("the bystander keys on the VICTIM site, not the injection site");
        assert_eq!(victim.bystander_hits, 1, "recorded as a bystander");
        assert_eq!(
            victim.examples.canonical().attribution_offset,
            member_dot,
            "the attribution offset is the victim's own site"
        );
        assert_eq!(
            victim.examples.canonical().injection_offset,
            import_dot,
            "the injection offset survives for reproduction"
        );
    }
}
