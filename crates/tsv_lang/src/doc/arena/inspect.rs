//! Tree inspection: reading a built doc without rendering it.

use super::flatten::{FLATTEN_FRAMES, FlattenMode};
use super::measure::{LAYOUT_BREAKS_FORCED, LAYOUT_WIDTH_MAX};
#[cfg(debug_assertions)]
use super::measure::{
    LAYOUT_BREAKS_SOFT, LAYOUT_UNKNOWN, line_subtree_layout, soften_forced_break,
    text_subtree_layout,
};
use super::memo::WalkMemo;
use super::{DocArena, DocId, DocNode};
use crate::doc::DocBuf;
use crate::hash::FxHashMap;

impl DocArena {
    //
    // Tree inspection
    //

    /// Check if a doc will definitely break (contains hardline or should_break group).
    ///
    /// One load: the answer is the node's layout cell, computed when the node was built
    /// (see [`NodeStore`](super::NodeStore)).
    #[inline]
    pub fn will_break(&self, id: DocId) -> bool {
        let cell = self.nodes.borrow().cells[id.index()];
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(id);
        cell == LAYOUT_BREAKS_FORCED
    }

    /// Whether a doc holds no break and is at most `max` columns wide flat — `false` where it
    /// has no flat width (a forced break, or a node only the fits walk can read).
    ///
    /// One load, as [`Self::will_break`]: a printer's cheap test ahead of building a state
    /// only an overflowing doc needs.
    #[inline]
    pub fn flat_width_at_most(&self, id: DocId, max: usize) -> bool {
        let cell = self.nodes.borrow().cells[id.index()];
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(id);
        cell <= LAYOUT_WIDTH_MAX && cell as usize <= max
    }

    /// Debug builds' oracle for the layout cells: assert the cell of `id` equals what the
    /// lazy fill ([`Self::lazy_layout_cell`]) computes for it, bit for bit. Called after
    /// every push and at every read of a cell.
    ///
    /// The two are the same pure function of the children's cells and the node's fields,
    /// spelled two ways: the fill recurses on first ask and short-circuits a `Concat` at
    /// its first forced child, which only leaves later children unfilled — `FORCED`
    /// absorbs whatever follows — and [`fold_cells`](super::measure::fold_cells) folds
    /// every child without a branch. By induction they agree at every node; this checks
    /// it, so a wrong arm or a wrong fold fails on the first doc that reaches it.
    #[cfg(debug_assertions)]
    pub(in crate::doc) fn debug_assert_layout_cell(&self, id: DocId) {
        let store = self.nodes.borrow();
        let children = self.children.borrow();
        let mut oracle = self.layout_oracle.borrow_mut();
        if oracle.len() < store.len() {
            oracle.resize(store.len(), LAYOUT_UNKNOWN);
        }
        let lazy = Self::lazy_layout_cell(id, &store, &children, oracle.as_mut_slice());
        let cell = store.cells[id.index()];
        assert_eq!(
            cell,
            lazy,
            "the layout cell of {id:?} disagrees with the lazy fill: {:?}",
            store[id.index()]
        );
    }

    /// The debug oracle's lazy fill: compute and memoize the layout cell of `id` by
    /// walking its subtree, recursing into children not yet in `memo`
    /// ([`LAYOUT_UNKNOWN`]). Arm for arm the rules [`node_cell`](super::measure::node_cell)
    /// documents, written independently of the eager fold. Since the oracle checks every
    /// node at its push, its children are already in `memo` and the recursion is one
    /// level deep in practice.
    #[cfg(debug_assertions)]
    fn lazy_layout_cell(id: DocId, nodes: &[DocNode], children: &[DocId], memo: &mut [u32]) -> u32 {
        let cached = memo[id.index()];
        if cached != LAYOUT_UNKNOWN {
            return cached;
        }
        let mut child = |id| Self::lazy_layout_cell(id, nodes, children, memo);
        let result: u32 = match &nodes[id.index()] {
            DocNode::Text(t) => text_subtree_layout(t),
            DocNode::MultilineText { .. } | DocNode::BreakParent => LAYOUT_BREAKS_FORCED,
            DocNode::Line(kind) => line_subtree_layout(*kind),
            DocNode::Indent(inner) | DocNode::Dedent(inner) => child(*inner),
            DocNode::AlignRoot { contents, .. }
            | DocNode::Align { contents, .. }
            | DocNode::IndentIfBreak { contents, .. }
            | DocNode::GatedState { contents, .. } => child(*contents),
            DocNode::Group {
                contents,
                should_break,
                ..
            } => {
                if *should_break {
                    LAYOUT_BREAKS_FORCED
                } else {
                    child(*contents)
                }
            }
            DocNode::IfBreak { flat_doc, .. } => soften_forced_break(child(*flat_doc)),
            DocNode::Concat(range) | DocNode::Fill(range) => {
                let mut sum: u32 = 0;
                let mut no_width = false;
                let mut forced = false;
                for &kid in range.resolve(children) {
                    let v = child(kid);
                    if v == LAYOUT_BREAKS_FORCED {
                        forced = true;
                        break;
                    } else if v == LAYOUT_BREAKS_SOFT {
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
            DocNode::WithContext { doc, .. } => child(*doc),
            DocNode::LineSuffix(_)
            | DocNode::LineSuffixBoundary
            | DocNode::EmbedEnd { .. }
            | DocNode::FlushBreak => LAYOUT_BREAKS_SOFT,
            DocNode::FlowProbeEnd => 0,
        };
        memo[id.index()] = result;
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
    /// walk already holds instead of re-borrowing per call.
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
            // deliberately newline-blind, unlike the layout cell: canBreak asks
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
