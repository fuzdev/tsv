//! Tree inspection: reading a built doc without rendering it.

use super::flatten::{FLATTEN_FRAMES, FlattenMode};
use super::measure::{
    LAYOUT_BREAKS_FORCED, LAYOUT_BREAKS_SOFT, line_subtree_layout, soften_forced_break,
    text_subtree_layout,
};
use super::memo::WalkMemo;
use super::{DocArena, DocId, DocNode, LAYOUT_UNKNOWN, LAYOUT_WIDTH_MAX};
use crate::doc::DocBuf;
use crate::hash::FxHashMap;

impl DocArena {
    //
    // Tree inspection
    //

    /// Check if a doc will definitely break (contains hardline or should_break group).
    ///
    /// Memoized per `DocId`: the same subtree is re-checked many times as ancestor
    /// groups test breaking, and the result is fixed once the node exists.
    ///
    /// The body is a warm cache probe over an outlined [`Self::will_break_cold`],
    /// which is the shape the call pattern asks for: an ancestor group re-tests a
    /// subtree far more often than the subtree is first visited, so the common
    /// call reads one already-populated slot. Everything else the uncached path
    /// needs — a `nodes` borrow, a `children` borrow, and the check that extends
    /// the memo to cover `id` — is work the warm call was paying for a branch it
    /// never took, across two cache lines of the arena header, behind the five
    /// callee-saved pushes the resize edge's frame required.
    ///
    /// Worth `instructions:u` **−0.28…−0.35%** across four real corpora (per-side
    /// spread ≤0.001%) for **+5,216 B** of `.text`, on a doc-arena-free
    /// parse+bind control at +0.002%. ⚠️ A pure-CSS corpus moves **−0.090%** on
    /// this change even though the CSS printer never calls `will_break` at all:
    /// that is an incidental codegen shift, and it is the honest floor for
    /// attributing any doc-layer lever.
    #[inline]
    pub fn will_break(&self, id: DocId) -> bool {
        if let Some(&cached) = self.layout_cache.borrow().get(id.index())
            && cached != LAYOUT_UNKNOWN
        {
            return cached == LAYOUT_BREAKS_FORCED;
        }
        self.will_break_cold(id)
    }

    /// The uncached half of [`Self::will_break`]: take the node and child slices,
    /// extend the memo to cover `id`, and compute. Recursion re-enters through
    /// [`Self::subtree_layout_memo`] on the slices, never back through the probe,
    /// so the borrows are taken once per uncached root and not once per node.
    ///
    /// The fill it calls also computes the subtree's flat width, which is the
    /// point: this build-time walk visits 98.9% of the nodes the render-time fits
    /// walk later asks about, so filling both here turns that second traversal
    /// into a cache read.
    #[cold]
    #[inline(never)]
    fn will_break_cold(&self, id: DocId) -> bool {
        let nodes = self.nodes.borrow();
        let children = self.children.borrow();
        let mut cache = self.layout_cache.borrow_mut();
        if cache.len() < nodes.len() {
            cache.resize(nodes.len(), LAYOUT_UNKNOWN);
        }
        Self::subtree_layout_memo(id, &nodes, &children, cache.as_mut_slice())
            == LAYOUT_BREAKS_FORCED
    }

    /// Split into an inline probe over an outlined recursive fill: the same
    /// subtree is re-checked far more often than it is first computed, so the
    /// warm path is a load + compare at the call site instead of a full call.
    ///
    /// The probe answers **three** questions before it will call in, in this
    /// order — and the order is the whole point:
    ///
    /// 1. a warm cache slot, which is the common case and stays first;
    /// 2. a leaf `Text`, whose answer is a field of the node
    ///    ([`text_subtree_layout`]) and which is 22% of a real corpus's nodes;
    /// 3. a kind that answers from the node alone (`MultilineText`, `Line`, a
    ///    pre-broken `Group`) or forwards ONE child's value verbatim (`Indent`,
    ///    `Dedent`, `Align`, `AlignRoot`, a plain `Group`) — a third of every
    ///    first visit between them.
    ///
    /// Only the miss path runs 2 and 3, so the hot path is unchanged, and they
    /// keep those kinds out of [`Self::subtree_layout_fill`]'s `#[cold]` frame
    /// entirely. See that function's `#[cold]` note for what the frame costs.
    ///
    /// ⭐ **The peel set is a contiguous run of discriminants adjacent to
    /// `Text`'s, and that is not a coincidence — it is what makes the residual
    /// path free.** `DocText`'s four sub-tags own `DocNode` tags 0..=3
    /// (the niche), and question 3's kinds are the tags immediately above them, so
    /// two tests are `tag < 4` and one further unsigned compare; a `Concat` —
    /// 64% of what still reaches the fill — falls through both on direct,
    /// well-predicted branches. An earlier shape peeled `IndentIfBreak` and
    /// `GatedState` too, whose tags sit above a hole, and LLVM lowered the
    /// resulting set to a jump table: the fall-through then paid an INDIRECT
    /// jump on every container, and the whole lever measured **−0.173%** where
    /// this one measures **−0.377%**.
    ///
    /// ⚠️ **`inline(always)`, not `inline`, and the difference is the whole
    /// lever.** With the peel added, plain `#[inline]` was declined: LLVM
    /// outlined the probe (it appears on a board as a 4.29% symbol of its own)
    /// and every one of its ~1.6 M calls — the warm ones included — paid a real
    /// call, for `instructions:u` **+2.085%**. Forcing it back inline turns the
    /// same source into a win. The attribute alone, without the peel, rebuilds
    /// `.text` **byte-identical**, so it is buying inlining that was already
    /// happening at the smaller body — not a layout draw.
    ///
    /// Returns the packed cell (see [`LAYOUT_UNKNOWN`]) — never
    /// [`LAYOUT_UNKNOWN`] itself.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(in crate::doc) fn subtree_layout_memo(
        id: DocId,
        nodes: &[DocNode],
        children: &[DocId],
        cache: &mut [u32],
    ) -> u32 {
        let slot = id.index();
        let cached = cache[slot];
        if cached != LAYOUT_UNKNOWN {
            return cached;
        }
        let node = &nodes[slot];
        // A leaf `Text`'s answer is one field of the node it is already about to
        // load, so on a miss it is cheaper to give it here than to enter
        // `Self::subtree_layout_fill` — whose `#[cold]` frame spills six
        // callee-saved registers for the container arms a leaf never reaches.
        // `Text` is 22% of a real corpus's nodes and this probe is the walk's
        // own recursion, so the miss path takes it once per such node.
        if let DocNode::Text(t) = node {
            let result = text_subtree_layout(t);
            cache[slot] = result;
            return result;
        }
        // The same argument, one kind-group along: every arm below answers from
        // the node alone or forwards ONE child's value verbatim, so entering the
        // `#[cold]` frame for it buys the prologue and nothing else.
        let child = match node {
            DocNode::MultilineText { .. } => {
                cache[slot] = LAYOUT_BREAKS_FORCED;
                return LAYOUT_BREAKS_FORCED;
            }
            DocNode::Line(kind) => {
                let result = line_subtree_layout(*kind);
                cache[slot] = result;
                return result;
            }
            DocNode::Indent(inner) | DocNode::Dedent(inner) => *inner,
            DocNode::AlignRoot { contents, .. } | DocNode::Align { contents, .. } => *contents,
            DocNode::Group {
                contents,
                should_break,
                ..
            } => {
                if *should_break {
                    cache[slot] = LAYOUT_BREAKS_FORCED;
                    return LAYOUT_BREAKS_FORCED;
                }
                *contents
            }
            _ => return Self::subtree_layout_fill(id, nodes, children, cache),
        };
        let result = Self::subtree_layout_forwarded(child, nodes, children, cache);
        cache[slot] = result;
        result
    }

    /// The answer for a node reached as a forwarding node's child — this probe
    /// with its own forwarding peel removed, so the recursion is one level deep
    /// rather than a loop.
    ///
    /// That is the whole shape of the peel above: a pass-through chain is one
    /// node deep 81% of the time and two 19%, and three 0.02%, so a deeper tail
    /// goes back through [`Self::subtree_layout_fill`] — whose forwarding arms
    /// re-enter the probe — rather than costing every call site a loop and a
    /// backfill.
    ///
    /// ⚠️ **A second peel level is measured and loses, at every set size — the
    /// one-level shape is the answer, not a first instalment.** The population is
    /// real: 18.6% of chains are two deep, and 38,216 of a real corpus's 537,315
    /// calls into the fill forward one child and do nothing else. But capturing
    /// them costs a second kind test on the ~68% of calls that reach a container,
    /// and that tax exceeds the frames it saves — `instructions:u` **+0.13…
    /// +0.21%** repeating the whole peel set, **+0.07…+0.13%** narrowed to
    /// `Indent`/`Dedent` alone. Half the wide set's cost is a lowering effect:
    /// inlined into [`Self::subtree_layout_fill`] the probe is compiled in that
    /// function's `#[cold]`, size-optimized world, where the set becomes a **jump
    /// table** instead of the compare chain it forms elsewhere, so every
    /// container fall-through pays an indirect jump (nine new tables, one per
    /// inlined site). The narrow set is a compare chain, adds no table, and still
    /// loses. The deeper peel is worth −0.10…−0.14% with that attribute removed
    /// — which is not an available shape, for the reason its own note gives.
    ///
    /// ⚠️ **`inline(always)`, and the tell that it is needed is that `.text`
    /// SHRANK without it.** Under plain `#[inline]` this body is outlined and
    /// the binary loses 160 bytes — the peel's call sites collapsing into one
    /// copy — which is the same signature, in miniature, as the caller's own
    /// note above. Forced in, the build is `.text` **byte-identical** to the
    /// one-function spelling this was factored out of, so the split is
    /// presentation only and ships on that spelling's measurements.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    fn subtree_layout_forwarded(
        child: DocId,
        nodes: &[DocNode],
        children: &[DocId],
        cache: &mut [u32],
    ) -> u32 {
        let slot = child.index();
        let cached = cache[slot];
        if cached != LAYOUT_UNKNOWN {
            return cached;
        }
        if let DocNode::Text(t) = &nodes[slot] {
            let result = text_subtree_layout(t);
            cache[slot] = result;
            return result;
        }
        Self::subtree_layout_fill(child, nodes, children, cache)
    }

    /// The cold half of [`Self::subtree_layout_memo`]: compute and cache a
    /// subtree's layout facts — whether it forces a break, and if not, its
    /// break-free flat width. Runs at most once per node, and recursion goes
    /// back through the inline probe, so warm children never re-enter here.
    ///
    /// ⚠️ **Nine of the arms below are unreachable through that probe**, which
    /// peels them: `Text`, `MultilineText`, `Line`, `Indent`, `Dedent`,
    /// `Align`, `AlignRoot` and both halves of `Group`. They are kept, and must
    /// stay in sync with the peel, because the fits walk's own probe
    /// (`arena_fits`'s `flat_width_memo`) calls this function **directly** —
    /// it is a second entry point, not a second caller of the memo. Where an
    /// arm is more than a constant it is factored into one emitter the peel
    /// also calls ([`text_subtree_layout`], [`line_subtree_layout`]); the rest
    /// are one token each, and duplicating a token is cheaper than a call.
    ///
    /// ⭐ **This is the fusion of what were two identical traversals.** The
    /// forced-break question is asked at BUILD (45 printer call sites, through
    /// [`Self::will_break`]) and the flat-width question at RENDER (the
    /// `arena_fits` fast path), and both walked the whole subtree with the same
    /// per-kind dispatch — 144.9% of node-visits between them against a 75.9%
    /// union, since 98.9% of the flat widths render asks for sit on a node the
    /// build walk already visited. Answering both in one pass makes the render
    /// walk a cache read. It is only expressible because **every arm below either
    /// reports no forced break, or reports one together with an absent width** —
    /// the induction the packed cell's encoding rests on.
    ///
    /// The two questions disagree in exactly one direction, and
    /// [`LAYOUT_BREAKS_SOFT`] is that direction: a node with no flat width that
    /// forces no break. Read the arms as answering "what does this subtree do to
    /// a line?", where `BREAKS_SOFT` means "the fits walk has to look at me".
    ///
    /// ⚠️ **`#[cold]` is a claim about the call, not about the total, and it is
    /// emphatically the right one.** This function carries ~6–8% self on a
    /// real-corpus board — "once per node" is a small share of *calls* and a
    /// large share of *time* — and `#[cold]` puts it under size-optimized
    /// codegen, visibly so: it spills and immediately reloads four argument
    /// registers around the `Concat` / `Fill` arm's recursion. Dropping the
    /// attribute removes exactly that — this body and two of its callers shrink,
    /// 103 bytes between them, with no symbol outlined — and measures
    /// `instructions:u` **+0.332%** on real corpora. The callers lose far more
    /// from the un-hinted branch than the body saves, since the probe in
    /// [`Self::subtree_layout_memo`] is inlined at every call site and wants this
    /// call laid out away from its warm path. Measured against the current call
    /// mix, which is half the original calls and now 96% `Concat` — exactly the
    /// recursive arm the attribute was chosen for. Don't re-try without a new
    /// idea.
    #[cold]
    #[inline(never)]
    pub(in crate::doc) fn subtree_layout_fill(
        id: DocId,
        nodes: &[DocNode],
        children: &[DocId],
        cache: &mut [u32],
    ) -> u32 {
        crate::fanout_probe::walk();
        let result: u32 = match &nodes[id.index()] {
            // Reached only from the fits walk's own probe (`arena_fits`'s
            // `flat_width_memo`); `Self::subtree_layout_memo` answers a leaf
            // `Text` without calling in at all. Both defer to the one emitter,
            // whose doc carries the verbatim-vs-newline rule and its measured
            // spellings.
            DocNode::Text(t) => text_subtree_layout(t),
            // Contains hardlines → always breaks (like the `concat([…, hardline, …])` it replaces).
            DocNode::MultilineText { .. } => LAYOUT_BREAKS_FORCED,
            DocNode::Line(kind) => line_subtree_layout(*kind),
            DocNode::Indent(inner) | DocNode::Dedent(inner) => {
                Self::subtree_layout_memo(*inner, nodes, children, cache)
            }
            DocNode::AlignRoot { contents, .. } | DocNode::Align { contents, .. } => {
                Self::subtree_layout_memo(*contents, nodes, children, cache)
            }
            DocNode::IndentIfBreak { contents, .. } => {
                Self::subtree_layout_memo(*contents, nodes, children, cache)
            }
            // A pre-broken group breaks and has no flat width, without consulting
            // `contents` — the short-circuit both questions took separately.
            DocNode::Group {
                contents,
                should_break,
                ..
            } => {
                if *should_break {
                    LAYOUT_BREAKS_FORCED
                } else {
                    Self::subtree_layout_memo(*contents, nodes, children, cache)
                }
            }
            // The one arm where the two questions genuinely part: an `if_break`
            // never forces a break (its break arm is the *consequence* of one),
            // but its flat width is its flat arm's — so a forced break inside
            // `flat_doc` must be softened, not propagated.
            DocNode::IfBreak { flat_doc, .. } => {
                soften_forced_break(Self::subtree_layout_memo(*flat_doc, nodes, children, cache))
            }
            DocNode::Concat(range) | DocNode::Fill(range) => {
                let mut sum: u32 = 0;
                let mut no_width = false;
                let mut forced = false;
                for &kid in range.resolve(children) {
                    let v = Self::subtree_layout_memo(kid, nodes, children, cache);
                    if v == LAYOUT_BREAKS_FORCED {
                        // Both answers are settled: a forced break in a child
                        // forces the parent and leaves it no flat width. This is
                        // the `any()` short-circuit the break walk always had.
                        forced = true;
                        break;
                    } else if v == LAYOUT_BREAKS_SOFT {
                        // The width is settled (there is none) but the break
                        // verdict is not — a later child may still force one, so
                        // the scan continues. That is what the break walk did
                        // anyway; only the width walk used to stop here.
                        no_width = true;
                    } else {
                        sum = sum.saturating_add(v);
                    }
                }
                if forced {
                    LAYOUT_BREAKS_FORCED
                } else if no_width {
                    LAYOUT_BREAKS_SOFT
                } else {
                    sum.min(LAYOUT_WIDTH_MAX)
                }
            }
            DocNode::WithContext { doc, context } => {
                let v = Self::subtree_layout_memo(*doc, nodes, children, cache);
                if v > LAYOUT_WIDTH_MAX {
                    v
                } else {
                    v.saturating_add(u32::from(context.trailing_reserve()))
                        .min(LAYOUT_WIDTH_MAX)
                }
            }
            // Neither occupies a column, but both carry the `has_line_suffix` state
            // the fits walk needs (a boundary with a suffix pending doesn't fit), and
            // a memoized width would hide them from it. SOFT means "walk it", never
            // "it breaks" — the walk's own arms charge them 0 columns.
            DocNode::LineSuffix(_) | DocNode::LineSuffixBoundary | DocNode::EmbedEnd { .. } => {
                LAYOUT_BREAKS_SOFT
            }
            DocNode::BreakParent => LAYOUT_BREAKS_FORCED,
            // Forces only the group its deferred run flushes in — decided by the
            // fits walk's pending-flush state, not by this subtree query, so a
            // containing group is NOT unconditionally broken. Carries the pending
            // state the walk needs, so it is SOFT rather than a width.
            DocNode::FlushBreak => LAYOUT_BREAKS_SOFT,
            // Render-only sentinel; zero columns, no layout effect.
            DocNode::FlowProbeEnd => 0,
            // Transparent to contents (the probe is measure-only). As a
            // conditional-group state this is never asked through the group —
            // a Group's `will_break` reads `contents` (state 0) alone, and a
            // fill's items are not states.
            DocNode::GatedState { contents, .. } => {
                Self::subtree_layout_memo(*contents, nodes, children, cache)
            }
        };
        cache[id.index()] = result;
        result
    }

    /// Check if a doc can break (contains any line elements) — Prettier's `canBreak`.
    ///
    /// The dual of [`Self::will_break`]: `will_break` asks whether a doc *must* break,
    /// this asks whether it *can*. Prettier's assignment `chooseLayout` reads it off the
    /// printed left-hand side (`canBreakLeftDoc`) to decide whether an unbreakable
    /// right-hand side — a template literal, a boolean, a number — may stay welded to the
    /// operator, or must fall through to `fluid` so the break lands after the operator
    /// instead of inside the assignment target.
    ///
    /// The root is answered inline ahead of the walk: on a real corpus nine asks in ten
    /// are a plain identifier target — a leaf `Text`, which cannot break — so the common
    /// case is one tag load behind the first borrow, and only a composite root takes the
    /// second borrow and the outlined recursion.
    #[inline]
    pub fn can_break(&self, id: DocId) -> bool {
        let nodes = self.nodes.borrow();
        if matches!(nodes[id.index()], DocNode::Text(_)) {
            return false;
        }
        let children = self.children.borrow();
        Self::can_break_inner(id, &nodes, &children)
    }

    /// The slice-threaded body of [`Self::can_break`] — `pub(in crate::doc)` so the
    /// `arena_fits` walk's pending-flush veto asks it through the slices the
    /// walk already holds instead of re-borrowing per call (the threading
    /// idiom of [`Self::subtree_layout_fill`]).
    pub(in crate::doc) fn can_break_inner(
        id: DocId,
        nodes: &[DocNode],
        children: &[DocId],
    ) -> bool {
        Self::can_break_walk(id, nodes, children, &mut WalkMemo::new())
    }

    /// [`Self::can_break_inner`]'s walk, memoized per node ([`WalkMemo`]): the answer is a
    /// function of the node alone, and a shared subtree is reached once per path to it.
    fn can_break_walk(
        id: DocId,
        nodes: &[DocNode],
        children: &[DocId],
        memo: &mut WalkMemo<DocId, bool>,
    ) -> bool {
        crate::fanout_probe::walk();
        if let Some(known) = memo.visit(id) {
            return known;
        }
        let answer = match &nodes[id.index()] {
            DocNode::Line(_) => true,
            DocNode::FlowProbeEnd => false,
            DocNode::Indent(inner) | DocNode::Dedent(inner) => {
                Self::can_break_walk(*inner, nodes, children, memo)
            }
            DocNode::AlignRoot { contents, .. } | DocNode::Align { contents, .. } => {
                Self::can_break_walk(*contents, nodes, children, memo)
            }
            DocNode::IndentIfBreak { contents, .. } => {
                Self::can_break_walk(*contents, nodes, children, memo)
            }
            DocNode::Group {
                contents,
                expanded_states,
                ..
            } => {
                Self::can_break_walk(*contents, nodes, children, memo)
                    || (!expanded_states.is_empty()
                        && expanded_states
                            .resolve(children)
                            .iter()
                            .any(|&kid| Self::can_break_walk(kid, nodes, children, memo)))
            }
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                ..
            } => {
                Self::can_break_walk(*break_doc, nodes, children, memo)
                    || Self::can_break_walk(*flat_doc, nodes, children, memo)
            }
            DocNode::Concat(range) | DocNode::Fill(range) => range
                .resolve(children)
                .iter()
                .any(|&kid| Self::can_break_walk(kid, nodes, children, memo)),
            DocNode::WithContext { doc, .. } => Self::can_break_walk(*doc, nodes, children, memo),
            DocNode::LineSuffix(inner) => Self::can_break_walk(*inner, nodes, children, memo),
            // Transparent to contents (the probe is measure-only).
            DocNode::GatedState { contents, .. } => {
                Self::can_break_walk(*contents, nodes, children, memo)
            }
            DocNode::MultilineText { .. } => true,
            // deliberately newline-blind, unlike `subtree_layout_fill`: canBreak asks
            // "is there a breakable `line` in here?", and a Text's embedded newline
            // (line-continuation string, verbatim slice) is content, not a break point
            DocNode::Text(_) | DocNode::LineSuffixBoundary | DocNode::EmbedEnd { .. } => false,
            DocNode::BreakParent => true,
            // No line of its own; whether a line follows is positional, which a
            // subtree query cannot see.
            DocNode::FlushBreak => false,
        };
        memo.record(id, answer)
    }

    /// Statically flatten a doc's **soft and normal** lines.
    /// Creates new nodes; old nodes remain in the arena (they're just unused).
    ///
    /// **A hard line is deliberately left alone** — prettier's `removeLinesFn`
    /// (`src/document/utilities/index.js`) gates on `!doc.hard` and says why: *"Hard lines
    /// should still output because there's too great of a chance of breaking existing
    /// assumptions otherwise."* Removing one doesn't relayout the doc, it **deletes a
    /// newline the content required**, and the content on either side fuses. A multi-line
    /// block comment in a flattened arrow signature is the case that bit us: `/* a⏎b */`
    /// came out `/* ab */`, silently gluing `a` to `b` (fixture
    /// `typescript/expressions/calls/arrow_array_return_multiline_comment`).
    ///
    /// [`DocNode::MultilineText`] is left alone for the same reason: its `\n`s *are* hard
    /// lines — the render arm emits each as a context-indented hardline — merely
    /// pre-joined into one pooled body. Flattening it is removing hard lines by another
    /// name.
    ///
    /// So this cannot promise a single line, and never could: a caller flattening a doc
    /// that contains a hard line gets a shorter doc, not a one-line one. That is prettier's
    /// contract too — `expandLastArg` flattens the signature so *breakable* params can't
    /// break, not to overrule content that must break. A caller that genuinely needs
    /// one line no matter what wants [`Self::atomize`] — a different question,
    /// and now a different name.
    pub fn remove_lines(&self, id: DocId) -> DocId {
        self.flatten_lines_impl(
            id,
            FlattenMode::RemoveLines,
            &mut WalkMemo::new(),
            FLATTEN_FRAMES,
        )
    }

    /// `root` with every occurrence of the node `target` replaced by `replacement` — a
    /// copy of the PATH from `root` down to each occurrence, every subtree off it shared.
    ///
    /// For a layout that needs a second form of a doc differing in one built piece (an
    /// enclosing conditional group's fallback state), without building the rest twice.
    /// `root` itself when `target` does not occur under it. `None` when a path to it
    /// crosses a KEYED group — a copied keyed group is a new [`GroupId`](super::GroupId), so a reader keyed
    /// on the original would read a group that never renders — or a CONDITIONAL group,
    /// whose states a builder chose from the doc as built (a member chain's one-line state,
    /// admitted because nothing in it would break): the copy would keep a choice the
    /// swapped piece made wrong. The caller keeps its one form.
    pub fn replace_subdoc(&self, root: DocId, target: DocId, replacement: DocId) -> Option<DocId> {
        let mut memo = FxHashMap::default();
        match self.replace_subdoc_walk(root, target, replacement, &mut memo) {
            Ok(copy) => Some(copy.unwrap_or(root)),
            Err(()) => None,
        }
    }

    /// [`Self::replace_subdoc`]'s walk: `Ok(Some(copy))` when `id`'s subtree holds
    /// `target`, `Ok(None)` when it does not (the caller shares `id`), `Err(())` when a
    /// path to it crosses a keyed group. Memoized, since a doc is a DAG.
    ///
    /// A node **older** than `target` is answered without a look: the arena is append-only
    /// and a node can only name ids that already exist when it is allocated ([`Self::alloc`]
    /// is the one writer, a [`DocId`] is minted only by it or for the prelude, and
    /// [`Self::reset`] runs between documents), so every child is older than its parent and
    /// no subtree rooted below `target` can contain it. That subtree's answer is `Ok(None)`
    /// — the walk errs only on a path that holds `target` — and pruning it also skips its
    /// memo entries, which nothing else reads.
    fn replace_subdoc_walk(
        &self,
        id: DocId,
        target: DocId,
        replacement: DocId,
        memo: &mut FxHashMap<DocId, Option<DocId>>,
    ) -> Result<Option<DocId>, ()> {
        crate::fanout_probe::walk();
        if id == target {
            return Ok(Some(replacement));
        }
        if id.0 < target.0 {
            return Ok(None);
        }
        if let Some(&known) = memo.get(&id) {
            return Ok(known);
        }
        let node = self.nodes.borrow()[id.index()].clone();
        let mut walk = |child: DocId| -> Result<(DocId, bool), ()> {
            debug_assert!(child.0 < id.0, "a doc node names only older nodes");
            Ok(
                match self.replace_subdoc_walk(child, target, replacement, memo)? {
                    Some(copy) => (copy, true),
                    None => (child, false),
                },
            )
        };
        let copy = match node {
            DocNode::Text(_)
            | DocNode::MultilineText { .. }
            | DocNode::Line(_)
            | DocNode::LineSuffixBoundary
            | DocNode::EmbedEnd { .. }
            | DocNode::BreakParent
            | DocNode::FlushBreak
            | DocNode::FlowProbeEnd => None,
            DocNode::Indent(inner) => match walk(inner)? {
                (copy, true) => Some(DocNode::Indent(copy)),
                _ => None,
            },
            DocNode::Dedent(inner) => match walk(inner)? {
                (copy, true) => Some(DocNode::Dedent(copy)),
                _ => None,
            },
            DocNode::LineSuffix(inner) => match walk(inner)? {
                (copy, true) => Some(DocNode::LineSuffix(copy)),
                _ => None,
            },
            DocNode::AlignRoot { n, contents } => match walk(contents)? {
                (copy, true) => Some(DocNode::AlignRoot { n, contents: copy }),
                _ => None,
            },
            DocNode::Align { n, contents } => match walk(contents)? {
                (copy, true) => Some(DocNode::Align { n, contents: copy }),
                _ => None,
            },
            DocNode::WithContext { doc, context } => match walk(doc)? {
                (copy, true) => Some(DocNode::WithContext { doc: copy, context }),
                _ => None,
            },
            DocNode::IndentIfBreak { contents, group_id } => match walk(contents)? {
                (copy, true) => Some(DocNode::IndentIfBreak {
                    contents: copy,
                    group_id,
                }),
                _ => None,
            },
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                group_id,
            } => {
                let (break_copy, break_changed) = walk(break_doc)?;
                let (flat_copy, flat_changed) = walk(flat_doc)?;
                (break_changed || flat_changed).then_some(DocNode::IfBreak {
                    break_doc: break_copy,
                    flat_doc: flat_copy,
                    group_id,
                })
            }
            DocNode::GatedState {
                probe,
                contents,
                admit,
            } => {
                let (probe_copy, probe_changed) = walk(probe)?;
                let (contents_copy, contents_changed) = walk(contents)?;
                (probe_changed || contents_changed).then_some(DocNode::GatedState {
                    probe: probe_copy,
                    contents: contents_copy,
                    admit,
                })
            }
            DocNode::Concat(range) | DocNode::Fill(range) => {
                let kids: DocBuf = range
                    .resolve(&self.children.borrow())
                    .iter()
                    .copied()
                    .collect();
                let mut changed = false;
                let mut copies = DocBuf::new();
                for kid in kids {
                    let (copy, kid_changed) = walk(kid)?;
                    changed |= kid_changed;
                    copies.push(copy);
                }
                changed.then(|| {
                    let range = self.alloc_children(&copies);
                    if matches!(node, DocNode::Concat(_)) {
                        DocNode::Concat(range)
                    } else {
                        DocNode::Fill(range)
                    }
                })
            }
            DocNode::Group {
                contents,
                expanded_states,
                keyed,
                should_break,
            } => {
                let states: DocBuf = expanded_states
                    .resolve(&self.children.borrow())
                    .iter()
                    .copied()
                    .collect();
                let (contents_copy, mut changed) = walk(contents)?;
                let mut state_copies = DocBuf::new();
                for state in states {
                    let (copy, state_changed) = walk(state)?;
                    changed |= state_changed;
                    state_copies.push(copy);
                }
                // A conditional group's states were chosen and ordered at build time from
                // the doc it holds (a member chain's one-line and expanded forms, picked by
                // whether the one-line form will break): a copy with a piece swapped keeps
                // that choice, so its render can admit a state the swapped piece made
                // wrong. Declined like a keyed group.
                if changed && (keyed || !state_copies.is_empty()) {
                    return Err(());
                }
                changed.then(|| DocNode::Group {
                    contents: contents_copy,
                    expanded_states: self.alloc_children(&state_copies),
                    keyed,
                    should_break,
                })
            }
        };
        let result = copy.map(|node| self.alloc(node));
        memo.insert(id, result);
        Ok(result)
    }
}
