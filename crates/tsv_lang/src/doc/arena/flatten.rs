//! Line flattening: forcing a doc onto one line, in prettier's two flavours.

use super::memo::WalkMemo;
use super::{ChildRange, DocArena, DocId, DocNode, GateAdmit};
use crate::doc::DocBuf;
use crate::doc::types::{DocContext, LineKind};

/// Which **prettier operation** a line-flattening walk is emulating.
///
/// Two different operations wear one walk, and every behavioral difference between them
/// follows from this choice — so name the operation, not any one of its symptoms:
///
/// | | [`Self::RemoveLines`] | [`Self::Atomize`] |
/// | --- | --- | --- |
/// | emulates | `removeLines` (`document/utilities`) | `printDocToString` at `printWidth: Infinity` |
/// | entry point | [`DocArena::remove_lines`] | [`DocArena::atomize`] |
/// | hard / literal lines, `MultilineText` | kept (prettier's `!doc.hard` gate) | deleted |
/// | `conditional_group` | states kept | collapsed to the least-expanded state |
///
/// The hard-line axis is the dangerous one: deleting a hard line does not relayout
/// anything, it deletes a newline the content **required**, so [`Self::Atomize`] is only
/// sound where the caller has proved none is required.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FlattenMode {
    /// Prettier's `removeLines`: statically flatten breakable lines only.
    RemoveLines,
    /// Force onto one line at any width — what a re-render at infinite width would print.
    Atomize,
}

/// The doc levels [`DocArena::flatten_lines_impl`] walks by recursion, a frame each, before
/// the subtree below is walked by [`DocArena::flatten_lines_loop`]: the common flattened doc
/// is a few levels deep and its recursion is the cheaper walk, while a deeper one costs the
/// stack of this many frames whatever its depth — a doc nests a level per link of some
/// chains (a run of commented `!`), so its depth is bounded only by `SPINE_LIMIT`.
pub(super) const FLATTEN_FRAMES: u32 = 32;

/// What [`DocArena::flatten_build`] reads of one node ([`DocArena::flatten_info`]): its
/// kind and the ids of the children the copy is built from.
enum FlattenInfo {
    /// Copied as itself.
    Keep,
    FlattenedMultilineText(String),
    Line(LineKind),
    Indent(DocId),
    Dedent(DocId),
    AlignRoot(usize, DocId),
    Align(u32, DocId),
    Group {
        contents: DocId,
        expanded_states: ChildRange,
        should_break: bool,
    },
    IfBreakFlat(DocId),
    IndentIfBreakContents(DocId),
    Concat(DocBuf),
    Fill(DocBuf),
    WithContext(DocId, DocContext),
    LineSuffix(DocId),
    BreakParent,
    GatedState(DocId, DocId, GateAdmit),
}

impl FlattenInfo {
    /// Whether the copy takes the original's comment-ledger tag
    /// ([`DocArena::flatten_retag`]): every rebuilt node's does but an atomized group's,
    /// whose copy the atomizing arm hands back untagged.
    #[cfg(feature = "_internal_comment_check")]
    fn retags(&self, mode: FlattenMode) -> bool {
        !(mode == FlattenMode::Atomize && matches!(self, Self::Group { .. }))
    }
}

impl DocArena {
    /// Force a doc onto **one line at any width** — every line flattened, hard ones
    /// included.
    ///
    /// Not prettier's `removeLines` (that is [`Self::remove_lines`], which keeps hard
    /// lines and cannot promise one line). Prettier gets here by re-rendering the doc at
    /// `printWidth: Infinity` and substituting the resulting string
    /// (`template-literal.js`); this achieves the same as a doc transform, which is why it
    /// is named for that contract rather than for the line-flattening mechanism.
    ///
    /// **Emulating a re-render, not a stronger `removeLines`** — the difference is
    /// load-bearing at every node where "what would infinite width print?" and "what does
    /// flattening this node yield?" disagree. A `conditional_group` is such a node: at
    /// infinite width its least-expanded state always fits and wins, so this **collapses
    /// it to that state**. Prettier's `removeLines` instead keeps the states (its `mapDoc`
    /// re-derives `contents = expandedStates[0]`), which [`Self::remove_lines`] mirrors —
    /// tsv's `contents` *is* `state[0]`, so recursing both is the same thing. Keeping the
    /// states here was a bug: render found none fitting at the real width, fell back to
    /// the most-expanded one, and printed its already-flattened separators as literal
    /// spaces (`xs.map( (i) => fn(i) )`).
    ///
    /// The invariant that falls out, and that the tests assert: **the result renders
    /// identically at every width.**
    ///
    /// **Only sound where the content provably has no required newline.** Deleting a hard
    /// line does not relayout anything — it deletes a newline the content demanded, fusing
    /// whatever sat on either side (`/* a⏎b */` → `/* ab */`, gluing `a` to `b`). Its one
    /// caller, the template-interpolation atomizer, first routes any interpolation whose doc
    /// will break, or whose source spans lines (an interior `//` or multi-line comment among
    /// them), down a *different* branch, so nothing that must break can reach here. A
    /// single-line block comment can reach it, and carries no newline.
    ///
    /// Folding the two into one function under prettier's name is how a multi-line comment
    /// in a flattened arrow signature gets its newline deleted. Two questions, two names.
    ///
    /// The result is marked atomized (`DocArena.atomized`), and a later call takes a marked
    /// subtree as it stands, so atomizing a doc that holds earlier results costs only its
    /// own new nodes.
    pub fn atomize(&self, id: DocId) -> DocId {
        let flat = self.flatten_lines_impl(
            id,
            FlattenMode::Atomize,
            &mut WalkMemo::new(),
            FLATTEN_FRAMES,
        );
        let i = flat.index();
        let mut marks = self.atomized.borrow_mut();
        if marks.len() <= i / 64 {
            marks.resize(i / 64 + 1, 0);
        }
        marks[i / 64] |= 1 << (i % 64);
        flat
    }

    /// Whether `id` is a doc an [`Self::atomize`] call returned, so atomizes to itself.
    #[inline]
    pub(super) fn is_atomized(&self, id: DocId) -> bool {
        let i = id.index();
        self.atomized
            .borrow()
            .get(i / 64)
            .is_some_and(|word| word & (1 << (i % 64)) != 0)
    }

    /// [`Self::remove_lines`] and [`Self::atomize`]'s walk, memoized per node within one
    /// call: a node's flattened copy is a function of the node and the call's `mode`, and
    /// render reads a doc by its nodes, never their ids' positions, so a subtree shared
    /// in the input stays shared in the copy (a copied group is never keyed).
    ///
    /// Recursive while `frames` doc levels of it are left to spend ([`FLATTEN_FRAMES`]
    /// from the entry points); below them the subtree is walked by
    /// [`Self::flatten_lines_loop`], so a doc's depth costs a bounded stack.
    pub(super) fn flatten_lines_impl(
        &self,
        id: DocId,
        mode: FlattenMode,
        memo: &mut WalkMemo<DocId, DocId>,
        frames: u32,
    ) -> DocId {
        if frames == 0 {
            return self.flatten_lines_loop(id, mode, memo);
        }
        crate::fanout_probe::walk();
        if mode == FlattenMode::Atomize && self.is_atomized(id) {
            return id;
        }
        if let Some(known) = memo.visit(id) {
            return known;
        }
        let info = self.flatten_info(id, mode);
        #[cfg(feature = "_internal_comment_check")]
        let retags = info.retags(mode);
        let new_id = self.flatten_build(id, info, mode, &mut |kid| {
            self.flatten_lines_impl(kid, mode, memo, frames - 1)
        });
        #[cfg(feature = "_internal_comment_check")]
        self.flatten_retag(id, new_id, retags);
        memo.record(id, new_id)
    }

    /// [`Self::flatten_lines_impl`]'s walk of the subtree under `root` without recursing:
    /// a post-order loop over an explicit stack, which visits, flattens and allocates in
    /// the recursion's order — each node's children in order, each copy after its
    /// children's — so its copy, its node ids and the memo's entries are the recursion's.
    #[cold]
    #[inline(never)]
    fn flatten_lines_loop(
        &self,
        root: DocId,
        mode: FlattenMode,
        memo: &mut WalkMemo<DocId, DocId>,
    ) -> DocId {
        /// A node to visit, or a visited node to copy once its children are: its info,
        /// and where its children's copies start on the result stack.
        enum Step {
            Enter(DocId),
            Exit(DocId, FlattenInfo, usize),
        }
        let mut steps = vec![Step::Enter(root)];
        // the copies of the visited nodes not yet taken by their parent, in visit order
        let mut copies: Vec<DocId> = Vec::new();
        let mut kids = DocBuf::new();
        while let Some(step) = steps.pop() {
            match step {
                Step::Enter(id) => {
                    crate::fanout_probe::walk();
                    if mode == FlattenMode::Atomize && self.is_atomized(id) {
                        copies.push(id);
                        continue;
                    }
                    if let Some(known) = memo.visit(id) {
                        copies.push(known);
                        continue;
                    }
                    let info = self.flatten_info(id, mode);
                    kids.clear();
                    self.flatten_children(&info, mode, &mut kids);
                    steps.push(Step::Exit(id, info, copies.len()));
                    steps.extend(kids.iter().rev().map(|&kid| Step::Enter(kid)));
                }
                Step::Exit(id, info, first) => {
                    #[cfg(feature = "_internal_comment_check")]
                    let retags = info.retags(mode);
                    let mut next = first;
                    let new_id = self.flatten_build(id, info, mode, &mut |_| {
                        let copy = copies[next];
                        next += 1;
                        copy
                    });
                    debug_assert_eq!(
                        next,
                        copies.len(),
                        "the copy took every child the loop flattened"
                    );
                    copies.truncate(first);
                    #[cfg(feature = "_internal_comment_check")]
                    self.flatten_retag(id, new_id, retags);
                    copies.push(memo.record(id, new_id));
                }
            }
        }
        debug_assert_eq!(copies.len(), 1, "the root's copy is the loop's one result");
        copies[0]
    }

    /// What [`Self::flatten_build`] reads of node `id`, taken while the arena is borrowed —
    /// released before the build allocates, since `alloc()` needs `borrow_mut()`.
    #[inline]
    fn flatten_info(&self, id: DocId, mode: FlattenMode) -> FlattenInfo {
        let nodes = self.nodes.borrow();
        match &nodes[id.index()] {
            DocNode::Text(_)
            | DocNode::LineSuffixBoundary
            | DocNode::EmbedEnd { .. }
            | DocNode::FlowProbeEnd => FlattenInfo::Keep,
            // `MultilineText`'s `\n`s are hard lines pre-joined into one body, so it
            // follows `mode` for the same reason a `Line(Hard)` does — see `remove_lines`.
            DocNode::MultilineText { span, .. } => match mode {
                FlattenMode::RemoveLines => FlattenInfo::Keep,
                FlattenMode::Atomize => {
                    let pool = self.text_pool.borrow();
                    FlattenInfo::FlattenedMultilineText(span.slice(&pool).replace('\n', ""))
                }
            },
            DocNode::Line(kind) => FlattenInfo::Line(*kind),
            DocNode::Indent(inner) => FlattenInfo::Indent(*inner),
            DocNode::Dedent(inner) => FlattenInfo::Dedent(*inner),
            DocNode::AlignRoot { n, contents } => FlattenInfo::AlignRoot(*n, *contents),
            DocNode::Align { n, contents } => FlattenInfo::Align(*n, *contents),
            // A copied group is a new instance, so it is never keyed: at every caller a
            // keyed group's readers sit in the same flattened subtree as the group (a
            // chain's heads and its body indent / callee `)`, a head group and its
            // dangle), and flatten away below — to the flat arm / the bare contents —
            // so nothing is left to key on the copy.
            DocNode::Group {
                contents,
                expanded_states,
                should_break,
                ..
            } => FlattenInfo::Group {
                contents: *contents,
                expanded_states: *expanded_states,
                should_break: *should_break,
            },
            DocNode::IfBreak { flat_doc, .. } => FlattenInfo::IfBreakFlat(*flat_doc),
            DocNode::IndentIfBreak { contents, .. } => {
                FlattenInfo::IndentIfBreakContents(*contents)
            }
            DocNode::Concat(range) => {
                let children = self.children.borrow();
                FlattenInfo::Concat(DocBuf::from_slice(range.resolve(&children)))
            }
            DocNode::Fill(range) => {
                let children = self.children.borrow();
                FlattenInfo::Fill(DocBuf::from_slice(range.resolve(&children)))
            }
            DocNode::WithContext { doc, context } => {
                FlattenInfo::WithContext(*doc, context.clone())
            }
            DocNode::LineSuffix(inner) => FlattenInfo::LineSuffix(*inner),
            // Both are pure layout-forcing markers with no content: flattening
            // drops them the same way (`FlattenInfo::BreakParent` → `empty()`).
            DocNode::BreakParent | DocNode::FlushBreak => FlattenInfo::BreakParent,
            DocNode::GatedState {
                probe,
                contents,
                admit,
            } => FlattenInfo::GatedState(*probe, *contents, *admit),
        }
    }

    /// The children [`Self::flatten_build`] asks the copies of for `info`, in the order it
    /// asks — what [`Self::flatten_lines_loop`] flattens ahead of the build.
    fn flatten_children(&self, info: &FlattenInfo, mode: FlattenMode, out: &mut DocBuf) {
        match info {
            FlattenInfo::Keep
            | FlattenInfo::FlattenedMultilineText(_)
            | FlattenInfo::Line(_)
            | FlattenInfo::BreakParent => {}
            FlattenInfo::Indent(inner)
            | FlattenInfo::Dedent(inner)
            | FlattenInfo::AlignRoot(_, inner)
            | FlattenInfo::Align(_, inner)
            | FlattenInfo::IfBreakFlat(inner)
            | FlattenInfo::IndentIfBreakContents(inner)
            | FlattenInfo::WithContext(inner, _)
            | FlattenInfo::LineSuffix(inner) => out.push(*inner),
            FlattenInfo::Group {
                contents,
                expanded_states,
                should_break,
            } => {
                out.push(*contents);
                if mode == FlattenMode::RemoveLines && !should_break {
                    let children = self.children.borrow();
                    out.extend_from_slice(expanded_states.resolve(&children));
                }
            }
            FlattenInfo::Concat(kids) | FlattenInfo::Fill(kids) => out.extend_from_slice(kids),
            FlattenInfo::GatedState(probe, contents, _) => {
                out.push(*probe);
                out.push(*contents);
            }
        }
    }

    /// The flattened copy of node `id`, read as `info`, its children's copies taken from
    /// `flatten` in [`Self::flatten_children`]'s order — by recursion
    /// ([`Self::flatten_lines_impl`]) or from the loop's result stack
    /// ([`Self::flatten_lines_loop`]). Out of line over a `dyn` closure, so the two walks
    /// share one body.
    #[inline(never)]
    fn flatten_build(
        &self,
        id: DocId,
        info: FlattenInfo,
        mode: FlattenMode,
        flatten: &mut dyn FnMut(DocId) -> DocId,
    ) -> DocId {
        match info {
            FlattenInfo::Keep => id,
            FlattenInfo::FlattenedMultilineText(flat) => self.text_pooled(&flat),
            FlattenInfo::Line(kind) => match kind {
                LineKind::Normal => self.text(" "),
                LineKind::Soft => self.empty(),
                // Prettier's `!doc.hard` gate: a hard line passes through untouched, because
                // removing one deletes a required newline rather than relayouting anything.
                // Only `atomize`, whose content provably has no required newline,
                // drops them.
                LineKind::Hard | LineKind::Literal => match mode {
                    FlattenMode::RemoveLines => id,
                    FlattenMode::Atomize => self.empty(),
                },
            },
            FlattenInfo::Indent(inner) => {
                let new_inner = flatten(inner);
                self.indent(new_inner)
            }
            FlattenInfo::Dedent(inner) => {
                let new_inner = flatten(inner);
                self.dedent(new_inner)
            }
            FlattenInfo::AlignRoot(n, contents) => {
                let new_contents = flatten(contents);
                self.align_root(n, new_contents)
            }
            FlattenInfo::Align(n, contents) => {
                let new_contents = flatten(contents);
                self.align(n, new_contents)
            }
            FlattenInfo::Group {
                contents,
                expanded_states,
                should_break,
            } => {
                let flat_contents = flatten(contents);
                if mode == FlattenMode::Atomize {
                    // Atomize: emulate prettier's re-render at `printWidth: Infinity`, where a
                    // conditional group's *least*-expanded state always fits and is chosen. So
                    // the expanded states are dead here — drop them.
                    //
                    // Recursing into them instead (as the `remove_lines` arm below does) is a
                    // bug: the states keep their `line` docs, which this transform has just
                    // flattened to spaces / nothing. Render then finds no state fits at the
                    // real width, falls back to the most-expanded one, and emits its separators
                    // as literal spaces — `xs.map( (i) => fn(i) )` — or, when that state's
                    // separator was a `softline`, deletes a required one: `(i) =>fn(i)`.
                    return self.alloc(DocNode::Group {
                        contents: flat_contents,
                        expanded_states: ChildRange::EMPTY,
                        keyed: false,
                        should_break,
                    });
                }
                if should_break {
                    self.alloc(DocNode::Group {
                        contents: flat_contents,
                        expanded_states, // Keep as-is
                        keyed: false,
                        should_break,
                    })
                } else {
                    let flat_states = if expanded_states.is_empty() {
                        ChildRange::EMPTY
                    } else {
                        let kids = {
                            let children = self.children.borrow();
                            DocBuf::from_slice(expanded_states.resolve(&children))
                        };
                        let new_kids: DocBuf = kids.into_iter().map(&mut *flatten).collect();
                        self.alloc_children(&new_kids)
                    };
                    self.alloc(DocNode::Group {
                        contents: flat_contents,
                        expanded_states: flat_states,
                        keyed: false,
                        should_break,
                    })
                }
            }
            FlattenInfo::IfBreakFlat(flat_doc) => flatten(flat_doc),
            FlattenInfo::IndentIfBreakContents(contents) => flatten(contents),
            FlattenInfo::Concat(kids) => {
                // A flattened `softline` is `empty()`; a concat carries no empty child,
                // since every later walk would visit it for nothing.
                let empty = self.empty();
                self.concat_iter(
                    kids.into_iter()
                        .map(&mut *flatten)
                        .filter(|&kid| kid != empty),
                )
            }
            FlattenInfo::Fill(kids) => {
                // Fill becomes regular concat when flattened — and, as a concat, carries
                // no empty child either (a flattened softline separator). The parity a
                // `Fill` keeps between its items and separators is gone with the fill.
                let empty = self.empty();
                self.concat_iter(
                    kids.into_iter()
                        .map(&mut *flatten)
                        .filter(|&kid| kid != empty),
                )
            }
            FlattenInfo::WithContext(doc, context) => {
                let new_doc = flatten(doc);
                self.with_context(new_doc, context)
            }
            FlattenInfo::LineSuffix(inner) => {
                let new_inner = flatten(inner);
                self.line_suffix(new_inner)
            }
            FlattenInfo::BreakParent => self.empty(),
            // Rebuild both halves, keeping the gate: under `remove_lines` (which
            // keeps conditional-group states) the state must stay gated; under
            // `atomize` the node is unreachable through a group (states dropped)
            // and the rebuild is inert.
            FlattenInfo::GatedState(probe, contents, admit) => {
                let new_probe = flatten(probe);
                let new_contents = flatten(contents);
                self.gated_state_admitting(new_probe, new_contents, admit)
            }
        }
    }

    /// Rebuilding the tree strands a comment doc's ledger tag on the discarded original
    /// (a re-allocated node gets a fresh `DocId`), so the renderer never records the emit
    /// and the — verbatim-printed — comment reads as DROPPED. Carry the tag onto each
    /// rebuilt node. Every node of the walk routes through here, so a tagged comment
    /// anywhere in the subtree is covered. `_internal_comment_check`-only — production output is
    /// byte-identical.
    #[cfg(feature = "_internal_comment_check")]
    fn flatten_retag(&self, id: DocId, new_id: DocId, retags: bool) {
        if retags && new_id != id {
            self.retag_comment_doc(new_id, id);
        }
    }
}
