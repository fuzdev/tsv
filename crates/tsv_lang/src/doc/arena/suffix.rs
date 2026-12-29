//! The static shape of a deferred run still pending at a doc's end, and the walks that read it.

use super::memo::WalkMemo;
use super::{DocArena, DocId, DocNode, GroupId};
use crate::doc::types::{CachedWidth, LineKind};
use crate::hash::FxHashMap;
use smallvec::SmallVec;

/// The static shape of a deferred run still pending at a doc's end
/// ([`DocArena::pending_run_at_end`]), as an [`DocNode::EmbedEnd`] flushes it: every comment
/// behind no `//` glued onto the line (an own-line one loses its break), every comment behind
/// a `//` on a line of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingRun {
    /// Columns the flush puts on the line it starts on — through the first `//`, which
    /// ends that line — saturated one column past [`crate::config::PRINT_WIDTH`]: a fits
    /// question asked within the print width answers as it would for the true width.
    pub width: u16,
    /// The run holds a `//`: flushing it ends a line.
    pub has_line_comment: bool,
    /// The run's last comment is a `//`: the host's closer cannot follow it on its line.
    pub ends_in_line_comment: bool,
    /// No layout can flush the run before the doc's end: no breakable line follows it, in
    /// any `if_break` arm or conditional-group state. `false` — the run reaches the end
    /// only in SOME layouts (a hugged last argument whose list may still break) — is a
    /// verdict only the render can settle.
    pub certain: bool,
}

/// Where the walk stands with respect to a deferred run.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum RunQueue {
    /// Nothing is queued, or every queued run met a flush point.
    #[default]
    Empty,
    /// A run is queued and no layout has flushed it since.
    Pending,
    /// A run is queued, and some layout may have flushed it already: a breakable line
    /// passed, or an `if_break` arm or a conditional-group state flushes it.
    MaybeFlushed,
    /// A run is queued, and the only line that could have flushed it stood behind a
    /// [`DocNode::FlushBreak`]. That node breaks a line through the fits check of a group
    /// holding both, so the line still prints flat in a group opened behind the node:
    /// [`DocArena::pending_run_at_end`] reads the run as flushed,
    /// [`DocArena::may_hold_run_at_end`] as held.
    AssumedFlushed,
}

/// The shape of the run the walk is reading — a [`PendingRun`] short of `certain`, which
/// is not walk state: the walk's join decides it, from the queue, only at the root.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct RunShape {
    /// Columns on the run's first line, saturated at [`RUN_WIDTH_CAP`].
    width: u16,
    has_line_comment: bool,
    ends_in_line_comment: bool,
}

/// Where a run's first-line width saturates, one column past the print width.
///
/// A render's fits walk starts from a remaining width of at most its print width (the
/// render takes the column off it, saturating at zero) and only ever subtracts. So once a
/// run is wider than the print width, the [`DocNode::EmbedEnd`] that charges it leaves the
/// walk negative whatever the true width, and the walk answers "does not fit" either way.
/// Two askers sit outside that argument. One is the flat-measure render, whose width is
/// unbounded: no width a run can reach makes it overflow, capped or not. The other is a
/// fits walk started wider than [`crate::config::PRINT_WIDTH`] — `arena_fits` asked for
/// such a width, or a render under a wider test `RenderConfig` — which no printer does.
///
/// The cap is what bounds [`DocArena::pending_run_at_end`]'s memo per node. Alternatives
/// that queue runs of different widths ahead of a shared subtree reach it in at most this
/// many widths, not one per subset sum of their widths.
pub(super) const RUN_WIDTH_CAP: u16 = crate::config::PRINT_WIDTH as u16 + 1;

impl RunShape {
    /// Add `columns` to the first line's width.
    fn widen(&mut self, columns: u16) {
        self.width = self.width.saturating_add(columns).min(RUN_WIDTH_CAP);
    }
}

/// The state [`DocArena::pending_run_at_end`]'s walk threads in emission order — and,
/// with the node, its memo key: the derived `Hash` and `Eq` read every field, so a field
/// added here keys the memo without another edit.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) struct SuffixWalk {
    queue: RunQueue,
    /// A [`DocNode::FlushBreak`] was passed: the next soft or normal line is read as
    /// breaking ([`RunQueue::AssumedFlushed`]).
    flush_armed: bool,
    /// The pending run's shape so far.
    run: RunShape,
    /// The run's first line is complete (a `//` ended it): later widths are not on it.
    width_done: bool,
}

impl SuffixWalk {
    /// A run is queued, reading a line behind a [`DocNode::FlushBreak`] as breaking.
    fn pending(self) -> bool {
        matches!(self.queue, RunQueue::Pending | RunQueue::MaybeFlushed)
    }

    /// Nothing ahead of here reaches what follows: the walk goes on as from a doc's start.
    /// The shape of a run already flushed does not count, since the next run opens its own.
    fn is_clean(self) -> bool {
        self.queue == RunQueue::Empty && !self.flush_armed
    }

    /// Join the outcomes of two alternative layouts from one starting state.
    fn either(a: Self, b: Self) -> Self {
        match (a.pending(), b.pending()) {
            (true, true) if a.queue == RunQueue::Pending && b.queue == RunQueue::Pending => a,
            (true, _) => Self {
                queue: RunQueue::MaybeFlushed,
                ..a
            },
            (false, true) => Self {
                queue: RunQueue::MaybeFlushed,
                ..b
            },
            (false, false) => Self {
                queue: if a.queue == RunQueue::Empty {
                    b.queue
                } else {
                    a.queue
                },
                ..a
            },
        }
    }
}

/// What [`DocArena::may_end_on_comment_text`]'s walk has seen last, ordered so that two
/// alternative layouts join by `max`: toward [`Self::Comment`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum LastLeaf {
    /// No printed leaf yet.
    Nothing,
    /// Code.
    Code,
    /// A comment, in at least one layout.
    Comment,
}

/// What one doc does to the [`LastLeaf`] reading in front of it — the walk's per-node
/// transfer, `state ↦ max(found, if passes { state } else { Nothing })`.
///
/// Every node's effect has this form: a printed leaf replaces the state, a node that
/// prints none passes it through, and an alternative's join is `max` of the two results.
/// So the effect is a function of the node alone, and a shared subtree's is read once
/// (the walk's memo), however many parents reach it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LastLeafStep {
    /// The last leaf the doc prints, worst over its layouts.
    found: LastLeaf,
    /// Some layout of the doc prints no leaf: the reading ahead of it shows through.
    passes: bool,
}

impl LastLeafStep {
    /// A doc that prints no leaf.
    const PASS: Self = Self {
        found: LastLeaf::Nothing,
        passes: true,
    };

    /// A doc that always ends on a leaf of class `found`.
    const fn leaf(found: LastLeaf) -> Self {
        Self {
            found,
            passes: false,
        }
    }

    /// `self`, then `next`, in print order.
    fn then(self, next: Self) -> Self {
        Self {
            found: if next.passes {
                next.found.max(self.found)
            } else {
                next.found
            },
            passes: self.passes && next.passes,
        }
    }

    /// Join two alternative layouts read from one starting state.
    fn either(self, other: Self) -> Self {
        Self {
            found: self.found.max(other.found),
            passes: self.passes || other.passes,
        }
    }
}

/// The arena storage [`DocArena::pending_run_at_end`] reads.
pub(super) struct WalkStore<'a> {
    pub(super) nodes: &'a [DocNode],
    pub(super) children: &'a [DocId],
    pub(super) pool: &'a str,
    pub(super) source: &'a str,
    /// The docs a walk has already read from its root, with where each ended
    /// (`DocArena.run_ends`).
    pub(super) run_ends: &'a FxHashMap<DocId, SuffixWalk>,
}

impl WalkStore<'_> {
    /// The state a run is in after `id`, read from `state` — memoized per `(id, state)`,
    /// since an `if_break`'s arms and a conditional group's states each start from one
    /// state and may share a subtree.
    pub(super) fn suffix_walk(
        &self,
        id: DocId,
        mut state: SuffixWalk,
        memo: &mut WalkMemo<(DocId, SuffixWalk), SuffixWalk>,
    ) -> SuffixWalk {
        crate::fanout_probe::walk();
        let key = (id, state);
        if let Some(known) = memo.visit(key) {
            return known;
        }
        if state.is_clean()
            && let Some(&end) = self.run_ends.get(&id)
        {
            return memo.record(key, end);
        }
        match &self.nodes[id.index()] {
            DocNode::LineSuffix(inner) => {
                if !state.pending() {
                    state.run = RunShape::default();
                    state.width_done = false;
                }
                state.queue = RunQueue::Pending;
                self.suffix_payload(*inner, &mut state);
            }
            DocNode::Line(LineKind::Hard | LineKind::Literal)
            | DocNode::MultilineText { .. }
            | DocNode::LineSuffixBoundary => {
                state.queue = RunQueue::Empty;
                state.flush_armed = false;
            }
            DocNode::Line(LineKind::Soft | LineKind::Normal) => {
                if state.flush_armed {
                    if state.pending() {
                        state.queue = RunQueue::AssumedFlushed;
                    }
                    state.flush_armed = false;
                } else if state.pending() {
                    state.queue = RunQueue::MaybeFlushed;
                }
            }
            DocNode::FlushBreak => state.flush_armed = true,
            DocNode::Indent(inner) | DocNode::Dedent(inner) => {
                state = self.suffix_walk(*inner, state, memo);
            }
            DocNode::AlignRoot { contents, .. }
            | DocNode::Align { contents, .. }
            | DocNode::IndentIfBreak { contents, .. }
            | DocNode::GatedState { contents, .. } => {
                state = self.suffix_walk(*contents, state, memo);
            }
            DocNode::Group {
                contents,
                expanded_states,
                ..
            } => {
                let start = state;
                state = self.suffix_walk(*contents, start, memo);
                for &alt in expanded_states.resolve(self.children) {
                    state = SuffixWalk::either(state, self.suffix_walk(alt, start, memo));
                }
            }
            DocNode::WithContext { doc, .. } => {
                state = self.suffix_walk(*doc, state, memo);
            }
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                ..
            } => {
                let broken = self.suffix_walk(*break_doc, state, memo);
                let flat = self.suffix_walk(*flat_doc, state, memo);
                state = SuffixWalk::either(flat, broken);
            }
            DocNode::Concat(range) | DocNode::Fill(range) => {
                for &kid in range.resolve(self.children) {
                    state = self.suffix_walk(kid, state, memo);
                }
            }
            DocNode::Text(_)
            | DocNode::EmbedEnd { .. }
            | DocNode::BreakParent
            | DocNode::FlowProbeEnd => {}
        }
        memo.record(key, state)
    }

    /// What `id` does to the last-leaf reading in front of it ([`LastLeafStep`]) —
    /// memoized per node, since the step is a function of the node alone.
    fn last_leaf(&self, id: DocId, memo: &mut WalkMemo<DocId, LastLeafStep>) -> LastLeafStep {
        crate::fanout_probe::walk();
        if let Some(known) = memo.visit(id) {
            return known;
        }
        let step = match &self.nodes[id.index()] {
            DocNode::Text(t) => {
                let text = crate::doc::types::resolve_text(t, Some(self.source), self.pool);
                let text = text.trim_start();
                if text.is_empty() {
                    LastLeafStep::PASS
                } else if text.starts_with("/*") || text.starts_with("//") {
                    LastLeafStep::leaf(LastLeaf::Comment)
                } else {
                    LastLeafStep::leaf(LastLeaf::Code)
                }
            }
            DocNode::MultilineText { .. } => LastLeafStep::leaf(LastLeaf::Comment),
            DocNode::Indent(inner) | DocNode::Dedent(inner) => self.last_leaf(*inner, memo),
            DocNode::AlignRoot { contents, .. }
            | DocNode::Align { contents, .. }
            | DocNode::IndentIfBreak { contents, .. }
            | DocNode::GatedState { contents, .. } => self.last_leaf(*contents, memo),
            DocNode::Group {
                contents,
                expanded_states,
                ..
            } => {
                let mut out = self.last_leaf(*contents, memo);
                for &alt in expanded_states.resolve(self.children) {
                    out = out.either(self.last_leaf(alt, memo));
                }
                out
            }
            DocNode::WithContext { doc, .. } => self.last_leaf(*doc, memo),
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                ..
            } => self
                .last_leaf(*break_doc, memo)
                .either(self.last_leaf(*flat_doc, memo)),
            DocNode::Concat(range) | DocNode::Fill(range) => {
                let mut out = LastLeafStep::PASS;
                for &kid in range.resolve(self.children) {
                    out = out.then(self.last_leaf(kid, memo));
                }
                out
            }
            DocNode::LineSuffix(_)
            | DocNode::Line(_)
            | DocNode::LineSuffixBoundary
            | DocNode::EmbedEnd { .. }
            | DocNode::BreakParent
            | DocNode::FlushBreak
            | DocNode::FlowProbeEnd => LastLeafStep::PASS,
        };
        memo.record(id, step)
    }

    /// Read one suffix payload into the run: its leaves in order, a leading break dropped
    /// (with a space in its place) when the payload glues — nothing, or no `//`, ahead of it.
    fn suffix_payload(&self, id: DocId, state: &mut SuffixWalk) {
        let glues = !state.run.ends_in_line_comment;
        let mut leaves: SmallVec<[DocId; 8]> = SmallVec::new();
        self.leaves(id, &mut leaves);
        let mut opening = true;
        for leaf in leaves {
            match &self.nodes[leaf.index()] {
                DocNode::Line(_) => {
                    if !(opening && glues) {
                        state.width_done = true;
                    }
                }
                DocNode::Text(t) => {
                    let text = crate::doc::types::resolve_text(t, Some(self.source), self.pool);
                    if text.is_empty() {
                        continue;
                    }
                    if opening && glues && !state.width_done && !text.starts_with(' ') {
                        // The glued comment's separator, standing in for its dropped break.
                        state.run.widen(1);
                    }
                    opening = false;
                    let is_line = text.starts_with("//");
                    if !state.width_done {
                        let w = match t.cached_width() {
                            CachedWidth::Width(w) => w,
                            CachedWidth::HasNewline { first_width } => first_width,
                        };
                        state.run.widen(w);
                    }
                    if !text.trim().is_empty() {
                        state.run.ends_in_line_comment = is_line;
                    }
                    if is_line {
                        state.run.has_line_comment = true;
                        state.width_done = true;
                    }
                }
                _ => {
                    opening = false;
                    state.run.ends_in_line_comment = false;
                    state.width_done = true;
                }
            }
        }
    }

    /// The emitted leaves of a suffix payload, in order.
    fn leaves(&self, id: DocId, out: &mut SmallVec<[DocId; 8]>) {
        crate::fanout_probe::walk();
        match &self.nodes[id.index()] {
            DocNode::Concat(range) | DocNode::Fill(range) => {
                for &kid in range.resolve(self.children) {
                    self.leaves(kid, out);
                }
            }
            DocNode::Indent(inner) | DocNode::Dedent(inner) => self.leaves(*inner, out),
            DocNode::AlignRoot { contents, .. }
            | DocNode::Align { contents, .. }
            | DocNode::Group { contents, .. } => self.leaves(*contents, out),
            DocNode::BreakParent | DocNode::FlushBreak | DocNode::FlowProbeEnd => {}
            _ => out.push(id),
        }
    }
}

impl DocArena {
    /// The end of an embedded document ([`DocNode::EmbedEnd`]): a pending
    /// [`Self::line_suffix`] flushes here and ends the line, since past this point the line
    /// is the host's.
    ///
    /// `run` is the pending run's static shape ([`Self::pending_run_at_end`]); `None` — a
    /// run the static reading did not see — measures as a zero-width run that breaks.
    /// `dedent_closer` puts the break that ends the run one level out from the node's own
    /// indent: the closer that follows sits outside an indent the value is in.
    ///
    /// The returned id names the node ([`GroupId::doc`] is the doc to place) and keys what
    /// the render found there: an [`Self::if_break_with_id`] on it takes its break arm
    /// exactly when a run flushed at this node — when the value, as rendered, ends on a
    /// comment (a host's terminator that must stand between a comment and its closer).
    pub fn embed_end(&self, run: Option<PendingRun>, dedent_closer: bool) -> GroupId {
        let (run_width, run_breaks) = run.map_or((0, true), |r| (r.width, r.has_line_comment));
        GroupId::of(self.alloc(DocNode::EmbedEnd {
            run_width,
            run_breaks,
            dedent_closer,
        }))
    }

    /// Whether `id`'s last printed leaf can be a COMMENT — a text that opens `/*` or `//`,
    /// or a multi-line text (a block comment's reprint) — in some layout, as opposed to
    /// code. Deferred runs ([`DocNode::LineSuffix`]) are not leaves here: where they flush
    /// is [`Self::pending_run_at_end`]'s question. A static reading, conservative toward
    /// "yes": each alternative (an `if_break` arm, a conditional group's state) is read,
    /// and one ending on a comment answers for all. Each node's effect on the reading is read
    /// once a call ([`LastLeafStep`]), however many alternatives share it.
    pub fn may_end_on_comment_text(&self, id: DocId, source: &str) -> bool {
        let nodes = self.nodes.borrow();
        let children = self.children.borrow();
        let pool = self.text_pool.borrow();
        let run_ends = self.run_ends.borrow();
        let store = WalkStore {
            nodes: &nodes,
            children: &children,
            pool: &pool,
            source,
            run_ends: &run_ends,
        };
        // the reading ahead of `id` is `Nothing`, so only what `id` itself prints answers
        store.last_leaf(id, &mut WalkMemo::new()).found == LastLeaf::Comment
    }

    /// Whether `id`'s subtree holds a [`DocNode::LineSuffix`] — a deferred run that may
    /// still be pending when the subtree ends. A plain walk, for a caller that has already
    /// established the subtree holds a comment at all.
    ///
    /// The answer is reachability, so a node already expanded need not be again: past
    /// [`WALK_MEMO_AFTER`](super::memo::WALK_MEMO_AFTER) visits the walk keeps the nodes it has expanded and skips them,
    /// which bounds it by the nodes it can reach however much of the doc is shared.
    pub fn holds_line_suffix(&self, id: DocId) -> bool {
        let nodes = self.nodes.borrow();
        let children = self.children.borrow();
        let mut stack: SmallVec<[DocId; 16]> = SmallVec::new();
        let mut expanded: WalkMemo<DocId, ()> = WalkMemo::new();
        stack.push(id);
        while let Some(id) = stack.pop() {
            crate::fanout_probe::walk();
            if expanded.visit(id).is_some() {
                continue;
            }
            expanded.record(id, ());
            match &nodes[id.index()] {
                DocNode::LineSuffix(_) => return true,
                DocNode::Indent(inner) | DocNode::Dedent(inner) => stack.push(*inner),
                DocNode::AlignRoot { contents, .. }
                | DocNode::Align { contents, .. }
                | DocNode::IndentIfBreak { contents, .. } => stack.push(*contents),
                DocNode::GatedState { contents, .. } => stack.push(*contents),
                DocNode::Group {
                    contents,
                    expanded_states,
                    ..
                } => {
                    stack.push(*contents);
                    stack.extend_from_slice(expanded_states.resolve(&children));
                }
                DocNode::IfBreak {
                    break_doc,
                    flat_doc,
                    ..
                } => {
                    stack.push(*break_doc);
                    stack.push(*flat_doc);
                }
                DocNode::Concat(range) | DocNode::Fill(range) => {
                    stack.extend_from_slice(range.resolve(&children));
                }
                DocNode::WithContext { doc, .. } => stack.push(*doc),
                DocNode::Text(_)
                | DocNode::MultilineText { .. }
                | DocNode::Line(_)
                | DocNode::LineSuffixBoundary
                | DocNode::EmbedEnd { .. }
                | DocNode::BreakParent
                | DocNode::FlushBreak
                | DocNode::FlowProbeEnd => {}
            }
        }
        false
    }

    /// The deferred run that may still be PENDING when `id` ends, for a host that lays out
    /// what follows by the run's shape — `None` when every [`DocNode::LineSuffix`] in it is
    /// read as flushed first.
    ///
    /// A static reading of the render's flush points, in emission order: a hard line (and a
    /// multi-line text, which is hard lines) and a [`DocNode::LineSuffixBoundary`] flush the
    /// run; a soft or normal line behind a [`DocNode::FlushBreak`] is read as flushing it,
    /// and any other line, being width-dependent, as not. An `if_break`'s two arms and a
    /// conditional group's states are each read, and joined: a run pending in any of them is
    /// pending, and `certain` only when pending in all. The run's shape is read as an
    /// [`DocNode::EmbedEnd`] flushes it — each comment behind no `//` glued onto the line
    /// (see [`PendingRun`]) — which is also how a host lays out the same comments written
    /// after its value, the reason a host asks.
    ///
    /// ⚠️ **`None` does not promise an empty queue.** A line behind a `FlushBreak` breaks when
    /// its own group holds the node, whose fits check then fails there. In a group opened
    /// behind the node the check starts afresh, and the line can print flat with the run still
    /// queued (`(b, a) * y` with `a`'s `//` floated past the `)`). A caller that prints a
    /// comment behind `id`, which would come out ahead of the queued run, asks
    /// [`Self::may_hold_run_at_end`].
    pub fn pending_run_at_end(&self, id: DocId, source: &str) -> Option<PendingRun> {
        let state = self.run_end(id, source);
        let RunShape {
            width,
            has_line_comment,
            ends_in_line_comment,
        } = state.run;
        state.pending().then_some(PendingRun {
            width,
            has_line_comment,
            ends_in_line_comment,
            certain: state.queue == RunQueue::Pending,
        })
    }

    /// Whether some layout of `id` may end with a deferred run still queued: a comment printed
    /// behind `id` would then come out ahead of the run. Answers `false` only when each
    /// [`DocNode::LineSuffix`] in `id` is followed, in every layout, by a hard line, a
    /// multi-line text or a [`DocNode::LineSuffixBoundary`], which flush the queue whatever
    /// the width. Every soft or normal line is read as able to print flat, one behind a
    /// [`DocNode::FlushBreak`] too ([`Self::pending_run_at_end`] reads that one as breaking),
    /// so `true` includes docs that hold nothing when they print.
    pub fn may_hold_run_at_end(&self, id: DocId, source: &str) -> bool {
        self.run_end(id, source).queue != RunQueue::Empty
    }

    /// Where the suffix walk ends over `id`, from a doc's start. A subtree the alternatives
    /// share is read once a call per state the walk reaches it in, and a doc an earlier call
    /// was asked about is not read again.
    fn run_end(&self, id: DocId, source: &str) -> SuffixWalk {
        let state = {
            let nodes = self.nodes.borrow();
            let children = self.children.borrow();
            let pool = self.text_pool.borrow();
            let run_ends = self.run_ends.borrow();
            let store = WalkStore {
                nodes: &nodes,
                children: &children,
                pool: &pool,
                source,
                run_ends: &run_ends,
            };
            store.suffix_walk(id, SuffixWalk::default(), &mut WalkMemo::new())
        };
        self.run_ends.borrow_mut().insert(id, state);
        state
    }
}
