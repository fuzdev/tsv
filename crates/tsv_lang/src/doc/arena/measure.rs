//! Text and subtree width measurement, and the layout cell's values.
//!
//! # Layout cells
//!
//! Every node carries a **layout cell** beside it in the node store
//! ([`NodeStore`](super::NodeStore)): one `u32` answering both layout questions a doc
//! subtree is asked — *does it force a break*
//! ([`DocArena::will_break`](super::DocArena::will_break), asked by the printers and the
//! render's group arm) and *how wide is it flat* (the
//! `arena_fits` fast path, and the flat write-out's refusal). One `u32` carries both
//! because the two answers are not independent: **a forced break implies no flat width**,
//! by structural induction over the node kinds — each arm of [`node_cell`] and
//! [`fold_cells`] either reports no forced break, or reports one together with an absent
//! flat width. So a cell is exactly one of
//!
//! - [`LAYOUT_BREAKS_FORCED`] — no flat width, and `will_break` is **true**;
//! - [`LAYOUT_BREAKS_SOFT`] — no flat width, `will_break` **false**: a line suffix, a
//!   suffix boundary, a flush-scoped break, an `if_break` whose flat arm breaks, a
//!   format-ignored verbatim slice. Nodes the fits walk must *visit* rather than
//!   summarize, and that force no break on their group;
//! - anything `<=` [`LAYOUT_WIDTH_MAX`] — a break-free flat width, `will_break` false.
//!
//! The ordering is load-bearing: `FORCED > SOFT >` every width, so the fits fast path's
//! test is one unsigned compare (`v <= LAYOUT_WIDTH_MAX`), the flat write-out refuses a
//! doc that is too wide and a doc that breaks with one compare against its budget, and
//! [`fold_cells`] combines children without a branch per child: the greatest child is a
//! sentinel whenever any child is, and is then the answer (`FORCED` outranks `SOFT`, as a
//! forced break anywhere forces the whole); otherwise the answer is the sum.
//!
//! A cell is computed when its node is pushed, from the cells of the children it names
//! (every child exists before its parent and no node is rewritten), so a cell is final
//! from the start and no cell is ever "not computed". Debug builds keep the lazy fill
//! that computed cells by walking a subtree on first ask, as an oracle, and assert the two
//! agree at every push and every read (`DocArena::debug_assert_layout_cell`).
//!
//! Packing as `u32` (vs an 8-byte enum) halves the footprint to one `u32` per doc node,
//! which matters most for the memory-constrained WASM target. A further `u16` narrowing
//! was considered and rejected: it cost instructions on the fits path and raised the WASM
//! high-water, the halved realloc-size sequence fragmenting under talc's binning.
//!
//! ⚠️ **A summed width is clamped to [`LAYOUT_WIDTH_MAX`], and that is a CORRECTNESS
//! requirement, not a nicety.** A width aliasing [`LAYOUT_BREAKS_FORCED`] would make
//! `will_break` answer **true** for a subtree that does not break, which is wrong output.
//! Reaching it needs a ~4 GB-wide break-free flat subtree, so the clamp costs nothing in
//! practice: one `min` per *summing* node, never per child (`saturating_add` is monotone,
//! so clamping the finished sum gives the same answer as clamping every addend). Leaf
//! widths cannot reach it at all — they come from the `u16` text-width slot.

use super::{DocId, DocNode};
use crate::Span;
use crate::config::TAB_WIDTH;
use crate::doc::types::{
    CachedWidth, DocText, LineKind, TEXT_WIDTH_FIRST_LINE_MASK, TEXT_WIDTH_NEWLINE_FLAG,
};
use crate::printing::{next_lf, next_width_relevant, next_width_relevant_in, visual_width_mixed};

/// The debug oracle's "not computed yet" (see the module doc): an unfilled slot of
/// `DocArena::layout_oracle`. Never a cell.
#[cfg(debug_assertions)]
pub(in crate::doc) const LAYOUT_UNKNOWN: u32 = u32::MAX;
/// A layout cell: the subtree forces a break (and has no flat width).
pub(in crate::doc) const LAYOUT_BREAKS_FORCED: u32 = u32::MAX - 1;
/// A layout cell: no flat width, no forced break — the fits walk must visit it.
pub(in crate::doc) const LAYOUT_BREAKS_SOFT: u32 = u32::MAX - 2;
/// The widest flat width a layout cell holds; every sum is clamped to it.
pub(in crate::doc) const LAYOUT_WIDTH_MAX: u32 = u32::MAX - 3;

/// The layout cell of a leaf `Text`, read straight off the node: [`node_cell`]'s `Text`
/// arm, and the one spelling of it — the `source_span_plain` builders, which push a
/// text node without going through `alloc`, call it too, so the rule below is stated
/// once.
///
/// ⚠️ **A format-ignored JavaScript-level verbatim slice is layout-opaque, and
/// that is the opposite verdict from every other newline-bearing text.**
/// prettier's `printIgnored` string is invisible to `willBreak`, so it reports
/// [`LAYOUT_BREAKS_SOFT`] — no single-line width, no forced break — where a
/// line-continuation string, or a frozen Svelte template node (which
/// prettier-plugin-svelte joins with `literalline`), reports
/// [`LAYOUT_BREAKS_FORCED`]. The fits walk still sees the newline through the
/// same width slot.
///
/// ⚠️ **Reading the width slot raw for the verbatim case is deliberate, and it
/// is the third spelling tried.** All three were built and measured on fuz_app
/// (16 execs a side, per-side spread 0.002%, so the gaps are real):
///
/// | shape | Δ instr | `tsv` `.text` |
/// | --- | --- | --- |
/// | this one — raw slot here, `cached_width()` for the rest | 0 | 2,895,621 |
/// | one `Text` arm, `matches!(VerbatimSpan)` on the newline path | +0.023% | 2,895,605 |
/// | this case routed through `cached_width()` too | +0.070% | 2,895,445 |
///
/// The single-seam shapes are the tidier ones and both cost instructions on the
/// layout walk they were measured in, so the duplicate decode stays — it is one test
/// of the ONE flag this type has, and the policy that keeps it at one is on
/// [`pooled_text_width`].
#[inline]
pub(super) fn text_subtree_layout(t: &DocText) -> u32 {
    match t {
        DocText::VerbatimSpan(_, w) => {
            if *w & TEXT_WIDTH_NEWLINE_FLAG == 0 {
                u32::from(*w)
            } else {
                LAYOUT_BREAKS_SOFT
            }
        }
        // A newline-bearing Text (a line-continuation string) breaks the
        // enclosing group, like `MultilineText` — the width cache flags it via
        // `HasNewline`, and under the eager `pooled_text_width` policy that flag
        // is always set at build, so this reads the answer rather than
        // approximating it.
        _ => match t.cached_width() {
            CachedWidth::Width(w) => u32::from(w),
            CachedWidth::HasNewline { .. } => LAYOUT_BREAKS_FORCED,
        },
    }
}

/// The layout cell of a `Concat` or `Fill` over `ids`, from the children's cells: a
/// forced break in any child forces the node; otherwise a child with no flat width
/// leaves it none; otherwise the children's widths summed, clamped to
/// [`LAYOUT_WIDTH_MAX`].
///
/// Branch-free over the children — a running max and a saturating sum, the choice made
/// once at the end — which is exact because of the cell ordering (the module doc): the
/// max is a sentinel iff some child is, `FORCED` if any child is, and every cell is a
/// final value (none means "not computed"). The sum is wasted work when the max wins, and
/// cheaper than a data-dependent branch per child. `saturating_add` cannot wrap a width
/// into a sentinel, and the final `min` clamps the sum below them.
#[inline]
pub(super) fn fold_cells(ids: &[DocId], cells: &[u32]) -> u32 {
    let mut max: u32 = 0;
    let mut sum: u32 = 0;
    for &kid in ids {
        let v = cells[kid.index()];
        max = max.max(v);
        sum = sum.saturating_add(v);
    }
    if max >= LAYOUT_BREAKS_SOFT {
        max
    } else {
        sum.min(LAYOUT_WIDTH_MAX)
    }
}

/// The layout cell of any node but a `Concat` or `Fill` ([`fold_cells`] answers those),
/// from the cells of the children it names. A kind reads at most one child, so no arm
/// loops. `inline(always)` because its callers pass a node whose kind is known at the
/// call site, and only inlined does the match fold to that kind's arm (see
/// `DocArena::alloc`).
///
/// - `Text` — [`text_subtree_layout`]; `Line` — [`line_subtree_layout`].
/// - `MultilineText` and `BreakParent` force a break (a `MultilineText` holds hard or
///   literal lines, like the `concat([…, hardline, …])` it replaces).
/// - The forwarders take their contents' cell: `Indent`, `Dedent`, `Align`, `AlignRoot`,
///   `IndentIfBreak`, and `GatedState` (measure-only, transparent to its contents).
/// - `Group` forces a break when pre-broken, without consulting its contents; otherwise
///   its contents' cell. A conditional group's later states never enter: a group's
///   `will_break` reads `contents` (state 0) alone.
/// - `IfBreak` — its flat arm's width, but never a forced break: tsv reads an `if_break` as
///   the *consequence* of a break decision, not its cause, so a forced break in the flat
///   arm is softened ([`soften_forced_break`]). The one kind where the two answers part.
///   ⚠️ This is tsv's reading, not prettier's: prettier's `willBreak` and `propagateBreaks`
///   walk both arms (`traverseDoc`). A printer that puts content prettier keeps outside an
///   `ifBreak` into both arms answers that content's break itself, with `will_break` on the
///   content (the `return`/`throw` and `await` parens do).
/// - `WithContext` — its doc's width plus the context's trailing reserve (clamped); a
///   sentinel passes through.
/// - `LineSuffix`, `LineSuffixBoundary`, `EmbedEnd`, `FlushBreak` are `SOFT`: none
///   occupies a column, but each carries state the fits walk needs (a pending suffix, a
///   pending flush), which a width would hide from it. `SOFT` means "walk it", never "it
///   breaks"; a `FlushBreak` forces only the group its deferred run flushes in, which the
///   fits walk decides.
/// - `FlowProbeEnd` is a render-only sentinel: zero columns.
#[expect(clippy::unreachable)]
#[expect(
    clippy::inline_always,
    reason = "the kind match folds per constructor only when inlined"
)]
#[inline(always)]
pub(super) fn node_cell(node: &DocNode, cells: &[u32]) -> u32 {
    match node {
        DocNode::Text(t) => text_subtree_layout(t),
        DocNode::MultilineText { .. } | DocNode::BreakParent => LAYOUT_BREAKS_FORCED,
        DocNode::Line(kind) => line_subtree_layout(*kind),
        DocNode::Indent(inner) | DocNode::Dedent(inner) => cells[inner.index()],
        DocNode::AlignRoot { contents, .. }
        | DocNode::Align { contents, .. }
        | DocNode::IndentIfBreak { contents, .. }
        | DocNode::GatedState { contents, .. } => cells[contents.index()],
        DocNode::Group {
            contents,
            should_break,
            ..
        } => {
            if *should_break {
                LAYOUT_BREAKS_FORCED
            } else {
                cells[contents.index()]
            }
        }
        DocNode::IfBreak { flat_doc, .. } => soften_forced_break(cells[flat_doc.index()]),
        DocNode::WithContext { doc, context } => {
            let v = cells[doc.index()];
            if v > LAYOUT_WIDTH_MAX {
                v
            } else {
                v.saturating_add(u32::from(context.trailing_reserve()))
                    .min(LAYOUT_WIDTH_MAX)
            }
        }
        DocNode::LineSuffix(_)
        | DocNode::LineSuffixBoundary
        | DocNode::EmbedEnd { .. }
        | DocNode::FlushBreak => LAYOUT_BREAKS_SOFT,
        DocNode::FlowProbeEnd => 0,
        DocNode::Concat(_) | DocNode::Fill(_) => {
            unreachable!("a `Concat` or `Fill` cell is `fold_cells` over its ids")
        }
    }
}

/// The layout cell of a `Line`: a hard or literal line forces a break; a flat `Normal`
/// line is one column (a space), a flat `Soft` line none.
#[inline]
pub(super) fn line_subtree_layout(kind: LineKind) -> u32 {
    match kind {
        LineKind::Hard | LineKind::Literal => LAYOUT_BREAKS_FORCED,
        LineKind::Soft => 0,
        LineKind::Normal => 1,
    }
}

/// Downgrade a forced break to a soft one, keeping every other cell value.
///
/// The one place the two packed questions diverge: an `if_break`'s flat width is
/// its flat arm's, but its forced-break verdict is `false` whatever that arm
/// holds — so a [`LAYOUT_BREAKS_FORCED`] coming up from `flat_doc` must lose the
/// break half and keep the "no flat width" half.
#[inline]
pub(super) fn soften_forced_break(v: u32) -> u32 {
    if v == LAYOUT_BREAKS_FORCED {
        LAYOUT_BREAKS_SOFT
    } else {
        v
    }
}

/// A measured width, clamped below [`TEXT_WIDTH_NEWLINE_FLAG`] — the one spelling
/// of the clamp every width producer goes through, for a single-line width and
/// for the first-line width a newline-bearing text carries under the flag alike.
///
/// Unlike the `u32` layout cell (where aliasing needs a ~4 GB subtree, and the
/// sum is clamped), a `u16` alias is **reachable** — a single-line
/// non-ASCII text of 32,768 columns — and `as u16` alone would be wrong twice
/// over: 32,768 sets [`TEXT_WIDTH_NEWLINE_FLAG`] (fits would treat the line as
/// ending inside the text, after charging a first line of zero) and 65,536 or
/// more wraps (a huge text cached as narrow → "always fits").
///
/// Clamping is verdict-preserving: every fits comparison is against a print width
/// orders of magnitude below the clamp, so "32,767" and the true width answer
/// identically. The same holds for the other consumer, `render_text`'s column
/// advance — the column only feeds threshold comparisons (the print width) far
/// below the clamp, and resets at each newline.
#[inline]
pub(super) const fn clamp_text_width(w: usize) -> u16 {
    if w >= TEXT_WIDTH_FIRST_LINE_MASK as usize {
        TEXT_WIDTH_FIRST_LINE_MASK
    } else {
        w as u16
    }
}

/// The slot of a newline-bearing text: [`TEXT_WIDTH_NEWLINE_FLAG`] over its
/// first line's clamped width.
#[inline]
const fn newline_text_width(first_line_width: usize) -> u16 {
    TEXT_WIDTH_NEWLINE_FLAG | clamp_text_width(first_line_width)
}

/// The eager width-cache policy for doc text, and it has **no exceptions**:
/// pool-stored text ([`DocText::Pooled`], `MultilineText` first lines),
/// verbatim source slices ([`DocArena::source_span`](super::DocArena::source_span), identifier names
/// included), and `text()` statics (amortized through the arena's static cache
/// — measured once per unique string, not per node) **always** cache a real
/// width or the flagged first-line width at build. So every width query (the fits
/// walk, `render_text`'s column advance) answers from the node alone, the fits
/// path never borrows the pool, and render's per-text byte scan is skipped. A
/// newline-bearing text caches its **first** line's width under the flag
/// ([`newline_text_width`]) — the one thing the fits walk charges of it.
///
/// ⭐ Identifier names look like the obvious exception — high-frequency and
/// newline-free — and they are the **wrong** one: a name span is ~15% of all
/// doc nodes, and deferring its width did not avoid the scan, it only moved it
/// into the two hottest functions on the board — `render_text`'s column advance
/// (which every emitted name reaches) and the fits path's own on-demand measure.
/// Measuring eagerly instead, in a small builder function, costs one scan and
/// retires both: `instructions:u` −1.20 / −1.14 / −1.11 / −1.02% on TS-heavy
/// corpora and −0.81% on pure Svelte, with pure CSS — which emits no name spans
/// — an exact **−0.000%** null, and `.text` −1,136 B. ⚠️ The ~+1.1% price tag a
/// name deferral used to carry never described this policy: it was measured over
/// a *bundle* — names together with `text()` statics and the since-deleted
/// interner's symbols — before the static cache
/// amortized one half of it and before both the build-time and on-demand
/// measures were unified onto this one. Re-take a width-policy
/// number against the current pair of measures; do not inherit one.
///
/// ⭐ With no exception left the policy is **total**, and that is a structural
/// property, not just a fast one: a width query cannot need the document source,
/// so the whole fits walk answers from `nodes` + the width slot. The deferral
/// mechanism it retired — a `TEXT_WIDTH_NOT_COMPUTED` sentinel, an on-demand
/// measure in `arena_fits`'s `text_flat_width`, a re-scan arm in `render_text` —
/// is deleted rather than kept unreached; re-introducing a deferral means
/// re-introducing the `source` threading it forces on every fits caller.
///
/// The measured width is clamped below the flag by
/// [`clamp_text_width`], which carries that argument.
///
/// ⚠️ **This is the SLICE form, and it is now the minority one.** A text that is
/// a span of the document goes through [`source_span_width`] instead — 98% of the
/// width measures in a format run — because a span can read its host's words where
/// a slice has none to read. What follows is the argument both share; the span
/// form's own doc carries what is different about it.
///
/// ⭐ **The width of a plain ASCII line IS its byte count, so the measure is a
/// SEARCH, not a sum.** One [`crate::printing::next_width_relevant`] pass asks
/// for the first byte that could make the answer anything else — a `\t`, a `\n`,
/// or a non-ASCII byte — and finding none *is* the measurement: `s.len()`, with
/// nothing accumulated along the way. That is what retired the three shapes this
/// function used to hold at once (a per-byte width sum under a length gate, then
/// `contains('\n')` + `is_ascii` + a tab count, three passes over the same
/// bytes): the sum cost **13 instructions a byte** and every caller of it threw
/// the sum away, and the searcher trio cost about ten more per byte on top of
/// an out-of-line call. The scan is **~1.9 instructions a byte** and 98.97% of
/// slices never leave it.
///
/// ⚠️ The `\t` / `\n` / non-ASCII class is not decoration and is not free to
/// narrow: drop `\t` and every tabbed text measures one column short per tab,
/// which changes a fits verdict and nothing else — invisible to the fixtures and
/// to any size of format or wire diff. The class is spelled once
/// (`printing::is_width_relevant`) for the word loop's tail, and
/// [`pooled_text_width_cold`] re-asks it per hit.
///
/// Answers identically to probing `contains('\n')` and then
/// [`crate::printing::visual_width`]: on an all-ASCII slice the width is
/// `len + tabs * (TAB_WIDTH - 1)`, which is exactly that function's ASCII fast
/// path; a `\n` anywhere yields the flag the `contains` probe would have, over
/// the width of the text before it; and the first non-ASCII byte hands the
/// **whole** slice to the grapheme walk, with a `\n` sitting *after* that byte
/// still found first.
///
/// ⚠️ It mirrors that **ASCII fast path**, where a control character counts as
/// one column — deliberately *not* `printing::ascii_char_width`, which counts it
/// as zero and which only the grapheme-walking path uses (see
/// `visual_width_mixed`). The two disagree on purpose; a walk that reached
/// for the "obvious" shared helper would silently change every width holding a
/// control byte. The exhaustive equivalence test grades this arm with `\x00`,
/// `\x1b` and `\x7f` precisely because no corpus does.
#[inline]
pub(super) fn pooled_text_width(s: &str) -> u16 {
    let bytes = s.as_bytes();
    let first = next_width_relevant(bytes, 0);
    if first == bytes.len() {
        return clamp_text_width(bytes.len());
    }
    pooled_text_width_cold(s, first)
}

/// [`pooled_text_width`] for a span of `source` — the form 98% of the width measures in a
/// format run take, and the one that can answer a short text in a single word test.
///
/// ⭐ **A span is a region of a much longer buffer, so the scan has eight bytes to read
/// wherever the span itself does not.** [`pooled_text_width`] hands its scan a *slice*,
/// where a text under eight bytes has no word to form and falls to a scalar class test at
/// **9 instructions a byte** — and 61% of the spans measured here are that short (390,799
/// of 640,428 on a 1,666-file TypeScript corpus; only **72** of them sit within eight
/// bytes of the document's end, where a word genuinely is not readable).
/// [`next_width_relevant_in`] reads the host's word and ignores what falls past the span.
///
/// ⭐ **And the width question wants BYTES, not a `&str`.** `Span::text` is a `str`
/// index, so it pays [`str::is_char_boundary`] at both ends — two loads and four compares
/// the measurement never asked for — and the slice it returns is then read as
/// `as_bytes()` anyway. The `&str` is materialized only on the cold arm, which needs it
/// for the grapheme walk.
///
/// ⚠️ **That does not weaken the boundary check on any span with content in it**, because
/// a non-empty span that splits a multi-byte character always *contains* a byte at or
/// above `0x80` and so always reaches the cold arm: if `end` is not a boundary the
/// character's lead byte lies at or after `start`, and if `start` is not a boundary it is
/// itself a continuation byte; either way the class scan hits it and the cold arm's
/// `span.text` panics exactly where it always did. The one case that changes is a
/// **degenerate empty span at a non-boundary offset**, which now measures 0 instead of
/// panicking here — and still panics at render, where `render_text` re-slices the same
/// span out of the same document.
///
/// ⚠️ **`#[inline(always)]` is load-bearing and is a MEASURED choice, not a hint.** Left
/// to itself LLVM outlines this and folds `source_span`'s allocation into its 38 callers
/// — the opposite split from the one the `str`-slicing shape got, where measure and
/// allocation were one outlined function. That split costs **+0.301%** of a TypeScript
/// format run (~10 instructions of call and marshalling per span, measured as its own
/// variant), which is more than the scan it was paying for.
///
/// ⚠️ Both attributes here and on [`DocArena::source_span`](super::DocArena::source_span) describe a **threshold**, so a
/// toolchain bump can move them: re-check that `source_span` is still one outlined symbol
/// (`objdump -C | grep 'DocArena::source_span>:'`) before trusting a width-path number
/// taken after one.
#[expect(clippy::inline_always)]
#[inline(always)]
pub(super) fn source_span_width(span: Span, source: &str) -> u16 {
    let bytes = source.as_bytes();
    let start = span.start as usize;
    let end = span.end as usize;
    if start > end || end > bytes.len() {
        // A malformed span: hand it to the `str` index so it fails where it always did.
        return source_span_width_invalid(span, source);
    }
    let first = next_width_relevant_in(bytes, start, end);
    if first == end {
        return clamp_text_width(end - start);
    }
    source_span_width_cold(span, source, first - start)
}

/// The arm [`source_span_width`]'s scan hands a span to once it finds a byte the width
/// depends on — **1.0%** of the spans a format run measures. It is the first point that
/// needs the text as a `str`, so this is where the slice (and its char-boundary check)
/// is taken.
#[cold]
#[inline(never)]
fn source_span_width_cold(span: Span, source: &str, first: usize) -> u16 {
    pooled_text_width_cold(span.text(source), first)
}

/// A span outside its document, or inverted — where `span.text`'s `str` index is
/// what raises the panic, before the width is ever asked for. Spelled as a delegation
/// rather than an `unreachable!` so it stays correct if the guard above is ever
/// loosened, and outlined so the arm never widens [`source_span_width`] past what LLVM
/// will fold back into its caller (the width measure and the node allocation are one
/// function in the emitted code, as they were when the measure took the `str` slice).
#[cold]
#[inline(never)]
fn source_span_width_invalid(span: Span, source: &str) -> u16 {
    pooled_text_width(span.text(source))
}

/// The arm [`pooled_text_width`]'s scan hands a slice to once it finds a byte the
/// width depends on — a `\t`, a `\n`, or a non-ASCII one. `first` is that byte's
/// index, so the scan is never restarted from zero.
///
/// **`#[cold]` is right here and was not right for what this replaced.** The arm
/// it grew out of was entered by every slice past a 32-byte length gate — a
/// normal input, and the gate's doc said so — where this one is entered only by a
/// slice that actually holds one of those three bytes: **1.03% of calls** on a
/// 1,666-file TypeScript corpus (6,624 of 642,179 — 1,414 short slices holding a
/// tab, 4,330 holding a non-ASCII byte, 880 long ASCII ones holding a tab), and
/// the `\n` case is **1 call in 642,179**. The premise the old refusal rested on is gone with the gate.
///
/// The tab arm keeps scanning rather than falling to a count: only 2,294 of the
/// 642,179 calls hold a tab at all (0.36%), so the loop it re-enters is expected
/// to run once.
/// The non-ASCII arm must still answer the newline question first — a `\n` after
/// the first non-ASCII byte outranks the width — and it hands
/// `visual_width_mixed` the **whole** slice (or, under a newline, the whole first
/// line), since a grapheme cluster can begin on the ASCII byte before the one
/// that fired.
///
/// A newline found by the `\n` arm has only ASCII and tabs before it (every
/// non-ASCII byte is width-relevant and would have been reached first), so the
/// first line's width is its byte count plus the tabs counted so far.
#[cold]
#[inline(never)]
fn pooled_text_width_cold(s: &str, first: usize) -> u16 {
    let bytes = s.as_bytes();
    let mut i = first;
    let mut tabs = 0usize;
    loop {
        match bytes[i] {
            b'\n' => return newline_text_width(i + tabs * (TAB_WIDTH - 1)),
            b'\t' => tabs += 1,
            _ => {
                let lf = next_lf(bytes, i);
                return if lf != bytes.len() {
                    newline_text_width(visual_width_mixed(&s[..lf], TAB_WIDTH))
                } else {
                    clamp_text_width(visual_width_mixed(s, TAB_WIDTH))
                };
            }
        }
        i = next_width_relevant(bytes, i + 1);
        if i == bytes.len() {
            return clamp_text_width(bytes.len() + tabs * (TAB_WIDTH - 1));
        }
    }
}

#[cfg(test)]
mod pooled_text_width_tests {
    use super::pooled_text_width;
    use crate::config::TAB_WIDTH;
    use crate::doc::types::{TEXT_WIDTH_FIRST_LINE_MASK, TEXT_WIDTH_NEWLINE_FLAG};
    use crate::printing::visual_width;

    /// The width, spelled out independently of [`pooled_text_width`]: probe for a
    /// newline, then measure. This is the oracle — the fused single-pass scan must
    /// agree with it on every input.
    ///
    /// It has to be graded here because **no corpus can grade it**. A width only
    /// changes the output once it crosses the print width, so an arithmetic slip
    /// on a rare byte (a tab, a control char) leaves every formatted file
    /// byte-identical and sails through the fixtures and any size of format/wire
    /// diff. Verified: a one-column error in the tab arm is invisible to all of
    /// them and caught only here.
    fn reference(s: &str) -> u16 {
        let clamp = |w: usize| w.min(TEXT_WIDTH_FIRST_LINE_MASK as usize) as u16;
        match s.split_once('\n') {
            Some((first, _)) => TEXT_WIDTH_NEWLINE_FLAG | clamp(visual_width(first, TAB_WIDTH)),
            None => clamp(visual_width(s, TAB_WIDTH)),
        }
    }

    fn assert_agrees(s: &str) {
        assert_eq!(
            pooled_text_width(s),
            reference(s),
            "pooled_text_width disagrees with the reference on {s:?}"
        );
    }

    #[test]
    fn agrees_on_exhaustive_short_strings() {
        // Every string of length 0-3 over an alphabet spanning each arm of the
        // scan: plain ASCII, the two special ASCII bytes, a control char, DEL,
        // and multi-byte UTF-8 (2-, 3- and 4-byte, plus a combining mark and a
        // ZWJ — the clusters that can cross an ASCII boundary).
        let alphabet = [
            "a", "Z", "0", "-", " ", "\t", "\n", "\r", "\x00", "\x1b", "\x7f", "é", "中", "🎉",
            "\u{0301}", "\u{200d}", "\u{fe0f}", "\u{00a0}",
        ];
        assert_agrees("");
        for a in alphabet {
            assert_agrees(a);
            for b in alphabet {
                assert_agrees(&format!("{a}{b}"));
                for c in alphabet {
                    assert_agrees(&format!("{a}{b}{c}"));
                }
            }
        }
    }

    #[test]
    fn agrees_on_realistic_and_boundary_inputs() {
        for s in [
            "color",
            "--custom-property",
            "rgb(12 34 56 / 0.5)",
            "\tindented",
            "a\tb\tc",
            "line one\nline two",
            // A newline positioned AFTER the first non-ASCII byte: the fast
            // path bails to the cold arm mid-scan, which must still find it.
            "é\nafter",
            "中\ttab-after-multibyte",
            // A combining mark on an ASCII base — the cluster starts on the
            // byte the fast path already counted, so the cold arm has to
            // re-measure the whole slice, not the remainder.
            "e\u{0301}x",
            "\u{200d}",
            "1\u{fe0f}\u{20e3}",
            "👨\u{200d}👩\u{200d}👧",
        ] {
            assert_agrees(s);
        }
    }

    #[test]
    fn agrees_at_the_clamp_boundary() {
        // A single-line text wider than the flag must clamp, not set
        // TEXT_WIDTH_NEWLINE_FLAG or wrap; a first line that wide clamps under
        // the flag the same way.
        for len in [
            TEXT_WIDTH_NEWLINE_FLAG as usize - 2,
            TEXT_WIDTH_NEWLINE_FLAG as usize - 1,
            TEXT_WIDTH_NEWLINE_FLAG as usize,
            TEXT_WIDTH_NEWLINE_FLAG as usize + 5,
            u16::MAX as usize + 5,
        ] {
            let ascii = "a".repeat(len);
            assert_agrees(&ascii);
            assert_eq!(pooled_text_width(&ascii) & TEXT_WIDTH_NEWLINE_FLAG, 0);
            // Tabs multiply the width, so a far shorter run also clamps.
            let tabs = "\t".repeat(len);
            assert_agrees(&tabs);
            let first_line = format!("{ascii}\nb");
            assert_agrees(&first_line);
            assert!(pooled_text_width(&first_line) & TEXT_WIDTH_NEWLINE_FLAG != 0);
        }
    }

    #[test]
    fn agrees_on_long_ascii_runs() {
        // The length range where the replaced shape's SIMD scans were at their
        // best — the word-at-a-time scan must still agree there.
        for len in [31, 32, 33, 63, 64, 65, 127, 128, 256, 1000] {
            assert_agrees(&"x".repeat(len));
            assert_agrees(&format!("{}\t{}", "x".repeat(len / 2), "y".repeat(len / 2)));
            assert_agrees(&format!("{}\n{}", "x".repeat(len / 2), "y".repeat(len / 2)));
            assert_agrees(&format!("{}é{}", "x".repeat(len / 2), "y".repeat(len / 2)));
        }
    }

    /// Every class byte at every alignment of a scan whose stride is **eight**.
    ///
    /// The exhaustive test above tops out at three characters, so it never entered
    /// a word loop at all — and a word loop's failure modes are all positional: a
    /// hit in the last lane, a hit one byte past the final whole word, a class byte
    /// that only the scalar tail can see, a borrow crossing a lane. The lengths run
    /// past three whole words and the special byte visits **every** index in each,
    /// which is the only shape that grades the tail against the word loop and both
    /// against the oracle.
    #[test]
    fn agrees_with_a_class_byte_at_every_alignment() {
        // One representative per arm of the scan, plus the bytes adjacent to the
        // needles in value order (0x09 / 0x0a are the needles; 0x0b and 0x7f must
        // NOT fire, 0x80 must).
        let specials = [
            "\t", "\n", "\r", "\x0b", "\x00", "\x7f", "\u{80}", "é", "中", "🎉", "\u{0301}",
        ];
        for len in 0..=40usize {
            for special in specials {
                for at in 0..=len {
                    let mut v = String::with_capacity(len + 4);
                    v.push_str(&"x".repeat(at));
                    v.push_str(special);
                    v.push_str(&"y".repeat(len - at));
                    assert_agrees(&v);
                }
            }
        }
    }

    /// Two class bytes in one slice, at every pair of alignments across a word
    /// boundary — the shape that grades the *resume*: the special arm re-enters the
    /// scan at `i + 1` after a tab, and a second hit in the same word (or in the
    /// scalar tail after a hit in the last word) is where an off-by-one lives.
    #[test]
    fn agrees_with_two_class_bytes_at_every_alignment() {
        for len in 0..=20usize {
            for (a, b) in [
                ("\t", "\t"),
                ("\t", "\n"),
                ("\n", "\t"),
                ("\t", "é"),
                ("é", "\t"),
                ("é", "\n"),
                ("\t", "🎉"),
            ] {
                for i in 0..=len {
                    for j in i..=len {
                        let mut v = String::new();
                        v.push_str(&"x".repeat(i));
                        v.push_str(a);
                        v.push_str(&"y".repeat(j - i));
                        v.push_str(b);
                        v.push_str(&"z".repeat(len - j));
                        assert_agrees(&v);
                    }
                }
            }
        }
    }
}

/// [`source_span_width`] must answer exactly what [`pooled_text_width`] answers for the
/// same text — and the two reach it differently, so only a differential says so.
///
/// **The span form reads bytes it must not believe**, which is a failure surface the
/// slice form does not have and no corpus can be trusted to cover: the word loop reads
/// eight bytes of the *document* at every step, so a `\n` sitting one byte past the span
/// (the single most common neighbour an identifier has) is in the register when the
/// verdict is taken. Believing it turns a plain name's width into a flagged first-line width,
/// which changes a fits verdict and nothing else — no fixture, no format diff, no wire
/// diff can see it. So the neighbour is enumerated here rather than sampled: every class
/// byte at every distance past the span's end, at every alignment of the span's start.
#[cfg(test)]
mod source_span_width_tests {
    use super::{clamp_text_width, pooled_text_width, source_span_width};
    use crate::span::Span;

    /// One representative per arm of the class, plus two bytes adjacent to the needles
    /// in value order (`0x0b` and `0x7f` must NOT fire, `0x80` must).
    const SPECIALS: [&str; 8] = ["\t", "\n", "\x0b", "\x7f", "\u{80}", "é", "中", "🎉"];

    #[track_caller]
    fn assert_agrees(host: &str, start: usize, end: usize) {
        let span = Span::new(start as u32, end as u32);
        assert_eq!(
            source_span_width(span, host),
            pooled_text_width(&host[start..end]),
            "source_span_width disagrees on {:?} of {host:?}",
            &host[start..end],
        );
    }

    /// The neighbour test: a class byte just past the span, which the word read sees and
    /// the answer must not. Every distance past the end from 0 (inside — a control, so
    /// the width really does change) through 8 (a whole word away), at every start
    /// alignment, so the byte visits every lane of the read.
    #[test]
    fn ignores_a_class_byte_past_the_span_end() {
        for special in SPECIALS {
            for align in 0..9usize {
                for len in 0..=17usize {
                    for gap in 0..=8usize {
                        let host = format!(
                            "{}{}{}{}{}",
                            "a".repeat(align),
                            "x".repeat(len),
                            "b".repeat(gap),
                            special,
                            "c".repeat(9),
                        );
                        assert_agrees(&host, align, align + len);
                    }
                }
            }
        }
    }

    /// [`DocArena::source_span_plain`](super::super::DocArena::source_span_plain) does not measure at all, so its claim is an
    /// EQUATION and this is where it is checked: wherever the span holds no
    /// width-relevant byte, the measured width and the clamped byte length must be the
    /// same number. Walked at every length and every start alignment, with a class byte
    /// on each side of the span so the equation is not read off an all-`x` document.
    #[test]
    fn the_plain_width_equals_the_measured_one_wherever_the_claim_holds() {
        for special in SPECIALS {
            for align in 0..9usize {
                for len in 0..=17usize {
                    let host = format!(
                        "{special}{}{}{}{special}",
                        "a".repeat(align),
                        "x".repeat(len),
                        "c".repeat(9),
                    );
                    let start = special.len() + align;
                    let span = Span::new(start as u32, (start + len) as u32);
                    assert_eq!(
                        source_span_width(span, &host),
                        clamp_text_width(len),
                        "the plain width disagrees with the measured one on {:?}",
                        &host[start..start + len],
                    );
                }
            }
        }
    }

    /// The mirror, and the one that makes the equation above a TEST rather than a
    /// tautology: with a class byte inside the span the two answers must DIFFER, so a
    /// caller that claims `plain_ascii` over such a span is claiming something false.
    ///
    /// Restricted to the members of the class — [`SPECIALS`] deliberately also carries
    /// two neighbours in value order (`0x0b`, `0x7f`) that are one column each, and a
    /// span holding one of those really does measure its own length.
    #[test]
    fn the_plain_width_differs_wherever_the_claim_fails() {
        for special in SPECIALS {
            if !special.bytes().any(crate::printing::is_width_relevant) {
                continue;
            }
            for align in 0..9usize {
                for len in 1..=17usize {
                    for at in 0..len {
                        let host = format!(
                            "{}{}{special}{}{}",
                            "a".repeat(align),
                            "x".repeat(at),
                            "y".repeat(len - 1 - at),
                            "zzzzzzzzzzzz",
                        );
                        let end = align + at + special.len() + (len - 1 - at);
                        let span = Span::new(align as u32, end as u32);
                        assert_ne!(
                            source_span_width(span, &host),
                            clamp_text_width(end - align),
                            "the plain width would have been right on {:?}",
                            &host[align..end],
                        );
                    }
                }
            }
        }
    }

    /// A class byte INSIDE the span, at every alignment — the mirror of the above, and
    /// the case a too-eager `end` clamp would break.
    #[test]
    fn finds_a_class_byte_inside_the_span_at_every_alignment() {
        for special in SPECIALS {
            for align in 0..9usize {
                for len in 1..=17usize {
                    for at in 0..len {
                        let host = format!(
                            "{}{}{}{}{}",
                            "a".repeat(align),
                            "x".repeat(at),
                            special,
                            "y".repeat(len - 1 - at),
                            "zzzzzzzzzzzz",
                        );
                        let end = align + at + special.len() + (len - 1 - at);
                        assert_agrees(&host, align, end);
                    }
                }
            }
        }
    }

    /// A span ending at (or within eight bytes of) the document's end — the one place no
    /// word is readable and the scalar class test still runs. `72` spans a 1,666-file
    /// TypeScript run land here, so it is rare and must still be exact.
    #[test]
    fn agrees_within_a_word_of_the_documents_end() {
        for special in SPECIALS {
            for tail in 0..9usize {
                for len in 0..=12usize {
                    let host = format!("{}{}{}", "x".repeat(len), special, "y".repeat(tail));
                    let host_len = host.len();
                    // Every span that reaches into the last word, including the empty
                    // one at the very end.
                    for start in 0..=len {
                        assert_agrees(&host, start, host_len);
                        assert_agrees(&host, start, len);
                    }
                }
            }
        }
    }

    /// Spans long enough to run several whole words, so the loop's advance is graded
    /// against the slice form and not only its first read.
    #[test]
    fn agrees_on_multi_word_spans() {
        let host = format!(
            "{}\t{}é{}\n{}",
            "x".repeat(40),
            "y".repeat(40),
            "z".repeat(40),
            "w".repeat(40),
        );
        let host_len = host.len();
        for start in 0..host_len {
            if !host.is_char_boundary(start) {
                continue;
            }
            for end in [start, start + 1, start + 7, start + 8, start + 33, host_len] {
                if end <= host_len && host.is_char_boundary(end) {
                    assert_agrees(&host, start, end);
                }
            }
        }
    }

    /// A non-empty span that splits a multi-byte character panics exactly where the `str`
    /// index always did — it always contains a byte at or above `0x80`, so it reaches the
    /// cold arm and its `span.text`. Both ends are graded: a split `end` (the lead
    /// byte is inside) and a split `start` (the start is itself a continuation byte).
    #[test]
    fn a_span_off_a_char_boundary_still_panics() {
        for span in [Span::new(0, 1), Span::new(1, 3)] {
            let caught = std::panic::catch_unwind(|| {
                source_span_width(span, "é_padding_padding_padding");
            });
            assert!(caught.is_err(), "{span:?} should still panic");
        }
    }

    /// A span past the document's end fails at the same `str` index it always did.
    #[test]
    #[should_panic(expected = "out of bounds")]
    fn a_span_past_the_documents_end_still_panics() {
        source_span_width(Span::new(1, 99), "short");
    }
}

#[cfg(test)]
mod layout_cell_tests {
    //! The layout cell's fold, kind by kind, over hand-written child cells — including
    //! the values no buildable doc reaches, a sum at the clamp above all. Beside these,
    //! debug builds grade every cell of every doc any test builds against the lazy fill
    //! (`DocArena::debug_assert_layout_cell`); these name the sentinel paths one by one,
    //! so a wrong arm fails here by name and not only as an oracle mismatch.
    use super::super::{ChildRange, DocArena, DocId, DocNode};
    use super::{
        LAYOUT_BREAKS_FORCED, LAYOUT_BREAKS_SOFT, LAYOUT_WIDTH_MAX, fold_cells, node_cell,
    };
    use crate::Span;
    use crate::doc::types::{DocContext, LineKind};

    const FORCED: u32 = LAYOUT_BREAKS_FORCED;
    const SOFT: u32 = LAYOUT_BREAKS_SOFT;
    const MAX: u32 = LAYOUT_WIDTH_MAX;

    /// [`fold_cells`] over children whose cells are `cells`, in order.
    fn fold(cells: &[u32]) -> u32 {
        let ids: Vec<DocId> = (0..cells.len() as u32).map(DocId).collect();
        fold_cells(&ids, cells)
    }

    #[test]
    fn a_forced_child_absorbs_every_other() {
        assert_eq!(fold(&[3, FORCED, 4]), FORCED);
        assert_eq!(fold(&[FORCED, SOFT]), FORCED);
        assert_eq!(fold(&[SOFT, FORCED]), FORCED);
        assert_eq!(fold(&[MAX, FORCED, MAX]), FORCED);
        assert_eq!(fold(&[FORCED]), FORCED);
    }

    #[test]
    fn a_soft_child_leaves_no_width_and_forces_nothing() {
        assert_eq!(fold(&[3, SOFT, 4]), SOFT);
        assert_eq!(fold(&[SOFT]), SOFT);
        assert_eq!(fold(&[MAX, SOFT]), SOFT);
        assert_eq!(fold(&[SOFT, SOFT, 0]), SOFT);
    }

    #[test]
    fn widths_sum_and_the_sum_clamps_below_the_sentinels() {
        assert_eq!(fold(&[]), 0);
        assert_eq!(fold(&[0]), 0);
        assert_eq!(fold(&[2, 0, 5]), 7);
        assert_eq!(fold(&[MAX - 7, 7]), MAX);
        // One past the clamp would be `SOFT` itself, and three past it `u32::MAX`: a
        // width must never read as a sentinel.
        assert_eq!(fold(&[MAX - 1, 2]), MAX);
        assert_eq!(fold(&[MAX, 1]), MAX);
        assert_eq!(fold(&[MAX, 5]), MAX);
        // Past `u32::MAX`, where an unsaturated add wraps to a small width.
        assert_eq!(fold(&[MAX, MAX, MAX]), MAX);
        assert_eq!(fold(&[MAX, 10]), MAX);
    }

    #[test]
    fn an_if_break_softens_a_forced_flat_arm_and_ignores_its_break_arm() {
        let if_break = DocNode::IfBreak {
            break_doc: DocId(0),
            flat_doc: DocId(1),
            group_id: None,
        };
        assert_eq!(node_cell(&if_break, &[7, FORCED]), SOFT);
        assert_eq!(node_cell(&if_break, &[FORCED, 7]), 7);
        assert_eq!(node_cell(&if_break, &[0, SOFT]), SOFT);
        assert_eq!(node_cell(&if_break, &[FORCED, MAX]), MAX);
    }

    #[test]
    fn a_context_adds_its_reserve_to_a_width_and_passes_a_sentinel() {
        let with = |reserve| DocNode::WithContext {
            doc: DocId(0),
            context: DocContext::reserving(reserve),
        };
        assert_eq!(node_cell(&with(3), &[10]), 13);
        assert_eq!(node_cell(&with(0), &[10]), 10);
        assert_eq!(node_cell(&with(3), &[MAX]), MAX);
        assert_eq!(node_cell(&with(3), &[MAX - 1]), MAX);
        assert_eq!(node_cell(&with(3), &[FORCED]), FORCED);
        assert_eq!(node_cell(&with(3), &[SOFT]), SOFT);
    }

    #[test]
    fn a_group_forwards_its_contents_unless_pre_broken() {
        let group = |should_break| DocNode::Group {
            contents: DocId(0),
            expanded_states: ChildRange::EMPTY,
            keyed: false,
            should_break,
        };
        assert_eq!(node_cell(&group(false), &[5]), 5);
        assert_eq!(node_cell(&group(false), &[SOFT]), SOFT);
        assert_eq!(node_cell(&group(false), &[FORCED]), FORCED);
        assert_eq!(node_cell(&group(true), &[5]), FORCED);
        assert_eq!(node_cell(&group(true), &[SOFT]), FORCED);
    }

    /// The cells the builders write, read back through both readers — `will_break` and
    /// the node store — on docs that take each path, the oracle checking each push.
    #[test]
    fn built_docs_carry_their_cells() {
        let a = DocArena::new();
        let cell = |id: DocId| a.borrow_node_store().cells[id.index()];
        let flat = a.concat(&[a.text("ab"), a.line(), a.text("c")]);
        assert_eq!(cell(flat), 4);
        assert!(!a.will_break(flat));
        let forced = a.concat(&[a.text("ab"), a.hardline(), a.text("c")]);
        assert_eq!(cell(forced), FORCED);
        assert!(a.will_break(forced));
        assert!(a.will_break(a.group(forced)));
        let suffixed = a.concat(&[a.text("ab"), a.line_suffix(a.text("// c"))]);
        assert_eq!(cell(suffixed), SOFT);
        assert!(!a.will_break(suffixed));
        let softened = a.if_break(a.text("x"), forced);
        assert_eq!(cell(softened), SOFT);
        assert!(!a.will_break(softened));
        assert_eq!(cell(a.group_break(a.text("ab"))), FORCED);
        let reserving = a.with_context(flat, DocContext::reserving(2));
        assert_eq!(cell(reserving), 6);
        assert_eq!(cell(a.fill(&[a.text("a"), a.line(), a.text("b")])), 3);
        // A pair, built through the ranged push's two-child path.
        assert_eq!(cell(a.concat(&[a.text("ab"), a.text("cd")])), 4);
        // The leaf rules the oracle shares with the eager path (`text_subtree_layout`,
        // `line_subtree_layout`), so only a stated value can catch a wrong one: a text
        // holding a newline forces a break, a format-ignored verbatim one does not.
        let source = "a\nb";
        assert_eq!(cell(a.text_pooled("c\nd")), FORCED);
        assert_eq!(cell(a.source_span(Span::new(0, 3), source)), FORCED);
        assert_eq!(cell(a.verbatim_source_span(Span::new(0, 3), source)), SOFT);
        assert_eq!(cell(a.verbatim_source_span(Span::new(0, 1), source)), 1);
        assert_eq!(node_cell(&DocNode::Line(LineKind::Normal), &[]), 1);
        assert_eq!(node_cell(&DocNode::Line(LineKind::Soft), &[]), 0);
        assert_eq!(node_cell(&DocNode::Line(LineKind::Hard), &[]), FORCED);
        assert_eq!(node_cell(&DocNode::Line(LineKind::Literal), &[]), FORCED);
        // The prelude's seeded cells.
        assert_eq!(cell(a.literalline()), FORCED);
        assert_eq!(cell(a.empty()), 0);
        assert_eq!(cell(a.line()), 1);
        assert_eq!(cell(a.softline()), 0);
        assert_eq!(cell(a.hardline()), FORCED);
        assert_eq!(cell(a.break_parent()), FORCED);
        assert_eq!(cell(a.line_suffix_boundary()), SOFT);
        assert_eq!(cell(a.flush_break()), SOFT);
    }
}
