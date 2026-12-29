//! The visit-counting memo a doc walk outside the renderer starts once it has gone long.

use crate::hash::FxHashMap;

/// Visits a doc walk outside the renderer takes before it starts its memo.
///
/// The doc is a DAG — a conditional group's states and an `if_break`'s arms share
/// subtrees — so a walk that reads every alternative revisits a shared subtree once per
/// path to it, which nesting compounds exponentially. On real code these walks are
/// short (a handful of nodes a call), so a call starts unmemoized and allocates nothing;
/// one that outlives this many visits memoizes the rest of its walk, which bounds it by
/// the (node, key) pairs it can reach — the nodes alone for a walk keyed on the node, the
/// nodes times the states that reach each for `suffix_walk`, a constant per node
/// ([`RUN_WIDTH_CAP`](super::suffix::RUN_WIDTH_CAP) widths times the state's flags). Unit tests memoize from the first
/// visit unless they ask for this threshold (`test_memo_after`), so the memo answers
/// every test that reaches a walk.
const WALK_MEMO_AFTER: u32 = 256;

/// The threshold a [`WalkMemo::new`] starts from: [`WALK_MEMO_AFTER`], or under test the
/// one `test_memo_after::with` names (zero by default).
#[cfg(not(test))]
#[inline]
const fn walk_memo_after() -> u32 {
    WALK_MEMO_AFTER
}

#[cfg(test)]
fn walk_memo_after() -> u32 {
    test_memo_after::get()
}

/// The walk-memo threshold unit tests run at: per thread, zero (memoize from the first
/// visit) unless a test sets it to exercise the production switch-over.
#[cfg(test)]
pub(super) mod test_memo_after {
    use std::cell::Cell;

    thread_local! {
        static AFTER: Cell<u32> = const { Cell::new(0) };
    }

    pub(super) fn get() -> u32 {
        AFTER.with(Cell::get)
    }

    /// Run `f` with every walk memo starting after `visits`, then restore the threshold.
    pub(in crate::doc) fn with<R>(visits: u32, f: impl FnOnce() -> R) -> R {
        let prev = AFTER.with(|a| a.replace(visits));
        let out = f();
        AFTER.with(|a| a.set(prev));
        out
    }
}

/// The per-call memo of a doc walk: `key → value` for a walk whose answer at a node is a
/// function of the key alone (the node, plus any state threaded into it). Nodes are
/// immutable once allocated and one call reads one source, so an entry never goes stale
/// within the call that wrote it. Unallocated until the walk has taken
/// [`WALK_MEMO_AFTER`] visits — until then a visit is one counter test, the memo's whole
/// cost on the short calls real code makes — and an answer computed before then is simply
/// not stored.
pub(super) struct WalkMemo<K, V> {
    /// Visits left before the memo starts; zero once it has.
    unmemoized: u32,
    map: Option<FxHashMap<K, V>>,
}

impl<K: Copy + Eq + std::hash::Hash, V: Copy> WalkMemo<K, V> {
    #[inline]
    pub(super) fn new() -> Self {
        Self::starting_after(walk_memo_after())
    }

    /// A memo that starts once the walk has taken `visits` visits.
    #[inline]
    const fn starting_after(visits: u32) -> Self {
        Self {
            unmemoized: visits,
            map: None,
        }
    }

    /// Count one visit to `key` and return its memoized value, if any.
    #[inline]
    pub(super) fn visit(&mut self, key: K) -> Option<V> {
        if self.unmemoized != 0 {
            self.unmemoized -= 1;
            return None;
        }
        self.memoized_get(key)
    }

    /// Store `value` as `key`'s answer (once the memo has started) and return it.
    #[inline]
    pub(super) fn record(&mut self, key: K, value: V) -> V {
        if self.unmemoized == 0 {
            self.memoized_insert(key, value);
        }
        value
    }

    #[cold]
    #[inline(never)]
    fn memoized_get(&mut self, key: K) -> Option<V> {
        self.map
            .get_or_insert_with(FxHashMap::default)
            .get(&key)
            .copied()
    }

    #[cold]
    #[inline(never)]
    fn memoized_insert(&mut self, key: K, value: V) {
        self.map
            .get_or_insert_with(FxHashMap::default)
            .insert(key, value);
    }
}

#[cfg(test)]
mod walk_memo_tests {
    //! The doc walks outside the renderer memoize what they read of a shared subtree
    //! ([`super::WalkMemo`], which unit tests start from the first visit, and again at the
    //! production threshold). A memo is exact only if a node's answer cannot depend on how
    //! the walk reached it, so each walk is graded on a generated family of docs built
    //! twice: once as a DAG, every repeated subtree one node reached through several
    //! parents, and once as a tree, every use its own copy, where no memo entry is ever
    //! read back. The two must answer alike. `may_end_on_comment_text` reads a per-node
    //! transfer instead of threading its state, so it is also graded against the
    //! state-threading walk it replaced.
    use super::super::flatten::{FLATTEN_FRAMES, FlattenMode};
    use super::super::suffix::{LastLeaf, RUN_WIDTH_CAP, SuffixWalk, WalkStore};
    use super::super::{DocArena, DocId, DocNode, PendingRun};
    use super::{WALK_MEMO_AFTER, WalkMemo, test_memo_after};
    use crate::config::PRINT_WIDTH;
    use crate::doc::{Mode, arena_fits, arena_print_doc};
    use crate::hash::FxHashMap;

    /// A deterministic hash of the generator's seed and a node's path.
    fn mix(seed: u64, path: u64) -> u64 {
        let mut z = seed
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .wrapping_add(path)
            .wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A leaf of every kind the walks tell apart: code, comments (inline, multi-line,
    /// deferred), the four line kinds, a flush break, a boundary, nothing. The deferred
    /// runs vary in every way the suffix walk's state records — a `//` or a block, glued or
    /// spaced, a break or a non-text leaf ending the first line, and the width — so two
    /// arms ahead of one shared subtree reach it in states differing in any one field.
    fn leaf(a: &DocArena, pick: u64) -> DocId {
        let wide = |n: u64| "e".repeat(1 + (n % 7) as usize);
        let block = |n: u64| a.text_pooled(&format!("/* {} */", wide(n)));
        let line_comment = |n: u64| a.text_pooled(&format!("// {}", wide(n)));
        let tail = pick >> 5;
        match pick % 18 {
            0 => a.text("a"),
            1 => a.text("/* c */"),
            2 => a.line_suffix(line_comment(tail)),
            3 => a.line_suffix(a.concat(&[a.text(" "), block(tail)])),
            4 => a.line(),
            5 => a.softline(),
            6 => a.hardline(),
            7 => a.flush_break(),
            8 => a.line_suffix_boundary(),
            9 => a.multiline_text("/* f\ng */"),
            10 => a.line_suffix(block(tail)),
            11 => a.line_suffix(a.concat(&[a.line(), block(tail)])),
            12 => a.line_suffix(a.concat(&[line_comment(tail), a.line(), block(tail >> 3)])),
            13 => a.line_suffix(a.concat(&[block(tail), a.if_break(a.text("x"), a.text("y"))])),
            14 => a.line_suffix(a.concat(&[block(tail), a.line(), block(tail >> 3)])),
            15 => a.line_suffix(a.concat(&[block(tail), line_comment(tail >> 3)])),
            16 => a.line_suffix(a.text(" ")),
            _ => a.empty(),
        }
    }

    /// The doc at `path`, `depth` levels deep. Each level uses its child doc twice; with
    /// `shared` the child is built once and both uses name it, without it each use is a
    /// copy built from the same path, so the two forms print and read alike.
    fn build(a: &DocArena, seed: u64, path: u64, depth: u32, shared: bool) -> DocId {
        let h = mix(seed, path);
        if depth == 0 {
            return leaf(a, h);
        }
        let child = |a: &DocArena| build(a, seed, path * 4 + 1, depth - 1, shared);
        let first = child(a);
        let second = if shared { first } else { child(a) };
        let l1 = leaf(a, h >> 8);
        let l2 = leaf(a, h >> 20);
        match (h >> 32) % 6 {
            0 => a.conditional_group(&[a.concat(&[l1, first]), a.concat(&[second, l2])]),
            1 => a.if_break(a.concat(&[first, l1]), a.concat(&[l2, second])),
            2 => a.group(a.concat(&[l1, first, l2, second])),
            3 => a.concat(&[first, l1, second]),
            4 => a.indent(a.if_break(first, second)),
            _ => a.conditional_group(&[first, a.concat(&[l1, second, l2])]),
        }
    }

    /// The state-threading walk `may_end_on_comment_text` took before its transfer form.
    fn last_leaf_reference(a: &DocArena, id: DocId, state: LastLeaf) -> LastLeaf {
        let node = a.get(id).clone();
        match node {
            DocNode::Text(t) => {
                let pool = a.text_pool.borrow();
                let text = crate::doc::types::resolve_text(&t, Some(""), &pool);
                let text = text.trim_start();
                if text.is_empty() {
                    state
                } else if text.starts_with("/*") || text.starts_with("//") {
                    LastLeaf::Comment
                } else {
                    LastLeaf::Code
                }
            }
            DocNode::MultilineText { .. } => LastLeaf::Comment,
            DocNode::Indent(inner) | DocNode::Dedent(inner) => last_leaf_reference(a, inner, state),
            DocNode::AlignRoot { contents, .. }
            | DocNode::Align { contents, .. }
            | DocNode::IndentIfBreak { contents, .. }
            | DocNode::GatedState { contents, .. } => last_leaf_reference(a, contents, state),
            DocNode::Group {
                contents,
                expanded_states,
                ..
            } => {
                let alts: Vec<DocId> = expanded_states.resolve(&a.borrow_children()).to_vec();
                let mut out = last_leaf_reference(a, contents, state);
                for alt in alts {
                    out = out.max(last_leaf_reference(a, alt, state));
                }
                out
            }
            DocNode::WithContext { doc, .. } => last_leaf_reference(a, doc, state),
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                ..
            } => last_leaf_reference(a, break_doc, state)
                .max(last_leaf_reference(a, flat_doc, state)),
            DocNode::Concat(range) | DocNode::Fill(range) => {
                let kids: Vec<DocId> = range.resolve(&a.borrow_children()).to_vec();
                kids.into_iter()
                    .fold(state, |state, kid| last_leaf_reference(a, kid, state))
            }
            _ => state,
        }
    }

    fn render(a: &DocArena, doc: DocId) -> String {
        arena_print_doc(a, doc)
    }

    /// Every seed of the family, at every depth up to `max_depth`, as `(dag, tree)` — once
    /// with every walk memoized from its first visit, and once at the production threshold
    /// ([`WALK_MEMO_AFTER`]) over docs deep enough to cross it, so a memo that starts
    /// mid-walk is graded too: entries computed before it started, recorded after.
    fn for_each_pair(max_depth: u32, mut check: impl FnMut(&DocArena, DocId, DocId, &str)) {
        for (after, max_depth) in [(0, max_depth), (WALK_MEMO_AFTER, max_depth + 3)] {
            test_memo_after::with(after, || {
                for seed in 0..300 {
                    for depth in 1..=max_depth {
                        let a = DocArena::new();
                        let dag = build(&a, seed, 0, depth, true);
                        let tree = build(&a, seed, 0, depth, false);
                        let case = format!("memo after {after}, seed {seed}, depth {depth}");
                        check(&a, dag, tree, &case);
                    }
                }
            });
        }
    }

    #[test]
    fn holds_line_suffix_answers_a_shared_subtree_as_its_copies() {
        for_each_pair(6, |a, dag, tree, case| {
            assert_eq!(
                a.holds_line_suffix(dag),
                a.holds_line_suffix(tree),
                "{case}"
            );
        });
    }

    #[test]
    fn can_break_answers_a_shared_subtree_as_its_copies() {
        for_each_pair(6, |a, dag, tree, case| {
            assert_eq!(a.can_break(dag), a.can_break(tree), "{case}");
        });
    }

    #[test]
    fn pending_run_at_end_answers_a_shared_subtree_as_its_copies() {
        let mut pending = 0;
        for_each_pair(6, |a, dag, tree, case| {
            let run = a.pending_run_at_end(dag, "");
            pending += usize::from(run.is_some());
            assert_eq!(run, a.pending_run_at_end(tree, ""), "{case}");
            let held = a.may_hold_run_at_end(dag, "");
            assert_eq!(held, a.may_hold_run_at_end(tree, ""), "{case}");
            assert!(
                held || run.is_none(),
                "a pending run reads as not held: {case}"
            );
        });
        assert!(
            pending > 0,
            "the family leaves no run pending: it grades nothing"
        );
    }

    /// A doc already asked about answers a later walk that enters it with nothing pending,
    /// and no other: behind a queued run or an armed flush the walk reads it again. Either
    /// way the later answer is the one a walk that never asked gives.
    #[test]
    fn pending_run_at_end_over_an_asked_doc_answers_as_unasked() {
        let mut differ = 0;
        for_each_pair(6, |a, dag, _, case| {
            let suffix = a.line_suffix(a.text("/* ahead */"));
            let clean = a.concat(&[a.text("x"), dag, a.text("y")]);
            let behind_run = a.concat(&[suffix, dag]);
            let armed = a.concat(&[a.flush_break(), dag]);
            let outers = [clean, behind_run, armed];
            let ask = |doc| {
                (
                    a.pending_run_at_end(doc, ""),
                    a.may_hold_run_at_end(doc, ""),
                )
            };
            let unasked = outers.map(|outer| {
                a.run_ends.borrow_mut().clear();
                ask(outer)
            });
            for (outer, unasked) in outers.into_iter().zip(unasked) {
                a.run_ends.borrow_mut().clear();
                let inner = ask(dag);
                differ += usize::from(inner != unasked);
                assert_eq!(ask(outer), unasked, "{case}");
            }
        });
        assert!(differ > 0, "no outer walk ends other than its inner doc");
    }

    /// A line behind a `FlushBreak` prints flat in a group opened behind it, so the run is
    /// still queued at the doc's end; in the group that holds the node it breaks. The held
    /// question answers for both, the pending one reads the line as breaking in either.
    #[test]
    fn a_run_behind_a_flush_break_is_held_until_a_hard_line_or_a_boundary() {
        let a = DocArena::new();
        let queued = a.concat(&[a.text("a"), a.line_suffix(a.text(" // c")), a.flush_break()]);
        let marked = |doc| render(&a, a.concat(&[doc, a.text(" /* d */"), a.hardline()]));

        let opened_behind = a.concat(&[queued, a.group(a.concat(&[a.line(), a.text("b")]))]);
        assert_eq!(marked(opened_behind).trim_end(), "a b /* d */ // c");
        let holding = a.group(a.concat(&[queued, a.line(), a.text("b")]));
        assert_eq!(marked(holding).trim_end(), "a // c\nb /* d */");
        for doc in [opened_behind, holding] {
            assert_eq!(a.pending_run_at_end(doc, ""), None);
            assert!(a.may_hold_run_at_end(doc, ""));
        }

        let flushed = a.concat(&[queued, a.hardline(), a.text("b")]);
        assert!(!a.may_hold_run_at_end(flushed, ""));
        let bounded = a.concat(&[queued, a.softline(), a.line_suffix_boundary(), a.text(")")]);
        assert!(!a.may_hold_run_at_end(bounded, ""));
    }

    /// The held question's promise, over the generated family: where it answers `false`, a
    /// comment printed behind the doc never comes out ahead of a run the doc deferred — in a
    /// host that breaks, in one that may stay flat, and with the line already part full.
    #[test]
    fn a_doc_read_as_not_held_prints_every_deferred_run_ahead_of_what_follows() {
        let mut graded = 0;
        for_each_pair(5, |a, dag, _, case| {
            if a.may_hold_run_at_end(dag, "") || !a.holds_line_suffix(dag) {
                return;
            }
            graded += 1;
            let mark = a.text("@");
            let broken = a.concat(&[dag, mark, a.hardline()]);
            let flat = a.group(a.concat(&[a.softline(), dag, mark, a.softline()]));
            let part_full = a.concat(&[
                a.text_pooled(&"x".repeat(PRINT_WIDTH - 6)),
                a.group(a.concat(&[dag, mark, a.softline()])),
            ]);
            for host in [broken, flat, part_full] {
                let out = render(a, host);
                let behind = out.split_once('@').map_or("", |(_, behind)| behind);
                assert!(!behind.contains('/'), "{case}: {out:?}");
            }
        });
        assert!(
            graded > 0,
            "the family holds back a run in every doc: it grades nothing"
        );
    }

    #[test]
    fn reset_clears_the_run_ends() {
        let mut a = DocArena::new();
        let held = a.line_suffix(a.text("/* c */"));
        assert!(a.pending_run_at_end(held, "").is_some());
        a.reset();
        assert!(a.run_ends.borrow().is_empty());
    }

    /// Alternatives that each queue a block of a different width ahead of a shared
    /// subtree reach it in one state per subset sum of those widths: `x = if_break(
    /// suffix(/*…*/) x, x)`, nested, the `i`th block `2^i` wide. The saturated width keeps
    /// the states per node within [`RUN_WIDTH_CAP`]'s, and the answer is the copies'.
    #[test]
    fn pending_run_at_end_states_per_node_stay_within_the_width_cap() {
        let nest = |a: &DocArena, depth: u32, shared: bool| {
            fn level(a: &DocArena, i: u32, shared: bool) -> DocId {
                if i == 0 {
                    return a.text("a");
                }
                let x = level(a, i - 1, shared);
                let y = if shared { x } else { level(a, i - 1, shared) };
                let block = a.text_pooled(&format!("/*{}*/", "x".repeat(1 << (i - 1))));
                a.if_break(a.concat(&[a.line_suffix(block), x]), y)
            }
            level(a, depth, shared)
        };
        let depth = 16;
        let a = DocArena::new();
        let dag = nest(&a, depth, true);
        let nodes = a.nodes.borrow().len();
        let tree = nest(&a, depth, false);
        assert_eq!(
            a.pending_run_at_end(dag, ""),
            a.pending_run_at_end(tree, "")
        );
        let (nodes_ref, children, pool) =
            (a.nodes.borrow(), a.children.borrow(), a.text_pool.borrow());
        let store = WalkStore {
            nodes: &nodes_ref,
            children: &children,
            pool: &pool,
            source: "",
            run_ends: &FxHashMap::default(),
        };
        let mut memo = WalkMemo::starting_after(0);
        store.suffix_walk(dag, SuffixWalk::default(), &mut memo);
        let entries = memo.map.map_or(0, |m| m.len());
        assert!(
            entries <= nodes * (usize::from(RUN_WIDTH_CAP) + 1),
            "{entries} memo entries over {nodes} nodes"
        );
    }

    /// The saturated width answers every fits question the true width does, for any
    /// remaining width up to the print width, in either mode, breaking run or not.
    #[test]
    fn a_run_wider_than_the_cap_fits_as_the_cap() {
        let a = DocArena::new();
        let run = |width: u16, has_line_comment: bool| {
            let end = a.embed_end(
                Some(PendingRun {
                    width,
                    has_line_comment,
                    ends_in_line_comment: has_line_comment,
                    certain: true,
                }),
                false,
            );
            a.concat(&[a.line_suffix(a.text("/* c */")), end.doc(), a.text("tail")])
        };
        for has_line_comment in [false, true] {
            let capped = run(RUN_WIDTH_CAP, has_line_comment);
            for wider in [RUN_WIDTH_CAP + 1, RUN_WIDTH_CAP + 50, u16::MAX] {
                let true_width = run(wider, has_line_comment);
                for width in 0..=PRINT_WIDTH {
                    for mode in [Mode::Flat, Mode::Break] {
                        assert_eq!(
                            arena_fits(&a, capped, width, mode),
                            arena_fits(&a, true_width, width, mode),
                            "{wider} columns, {width} remaining, {mode:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn may_end_on_comment_text_answers_a_shared_subtree_as_its_copies_and_as_the_threaded_walk() {
        let mut comments = 0;
        for_each_pair(6, |a, dag, tree, case| {
            let answer = a.may_end_on_comment_text(dag, "");
            comments += usize::from(answer);
            assert_eq!(answer, a.may_end_on_comment_text(tree, ""), "{case}");
            let reference = last_leaf_reference(a, tree, LastLeaf::Nothing) == LastLeaf::Comment;
            assert_eq!(answer, reference, "{case}");
        });
        assert!(
            comments > 0,
            "the family never ends on a comment: it grades nothing"
        );
    }

    #[test]
    fn flattening_a_shared_subtree_prints_as_flattening_its_copies() {
        for_each_pair(5, |a, dag, tree, case| {
            assert_eq!(
                render(a, a.remove_lines(dag)),
                render(a, a.remove_lines(tree)),
                "remove_lines, {case}"
            );
            assert_eq!(
                render(a, a.atomize(dag)),
                render(a, a.atomize(tree)),
                "atomize, {case}"
            );
        });
    }

    /// An atomized doc atomizes to itself, so a later `atomize` takes it as it stands, and
    /// a doc atomized over an earlier result prints as atomizing the original at once.
    #[test]
    fn atomizing_an_atomized_subtree_takes_it_as_it_stands() {
        for_each_pair(5, |a, dag, tree, case| {
            let inner = a.atomize(tree);
            assert_eq!(a.atomize(inner), inner, "{case}: the result is marked");
            // the copy the mark skips prints as the doc it would copy
            let marks = a.atomized.take();
            let copy = a.atomize(inner);
            *a.atomized.borrow_mut() = marks;
            assert_eq!(render(a, copy), render(a, inner), "{case}");
            let level = |doc| a.concat(&[a.text("${"), doc, a.text("}")]);
            assert_eq!(
                render(a, a.atomize(level(inner))),
                render(a, a.atomize(level(dag))),
                "{case}"
            );
        });
    }

    #[test]
    fn reset_clears_the_atomized_marks() {
        let mut a = DocArena::new();
        let flat = a.atomize(a.group(a.concat(&[a.text("a"), a.line(), a.text("b")])));
        assert!(a.is_atomized(flat));
        a.reset();
        assert!(!a.is_atomized(flat));
    }

    #[test]
    fn flattening_a_shared_subtree_shares_its_copy() {
        let a = DocArena::new();
        let shared = a.group(a.concat(&[a.text("a"), a.line(), a.text("b")]));
        let doc = a.if_break(
            a.concat(&[shared, a.text(","), shared]),
            a.concat(&[shared, shared]),
        );
        let flat = a.remove_lines(doc);
        let DocNode::Concat(range) = a.get(flat).clone() else {
            panic!("the flat arm of an `if_break` flattens to its concat");
        };
        let kids = range.resolve(&a.borrow_children()).to_vec();
        assert_eq!(kids.len(), 2);
        assert_eq!(kids[0], kids[1], "one flattened copy, named twice");
        assert_eq!(render(&a, flat), "a ba b");
    }

    /// Every node and child list `a` holds, in allocation order — what two arenas built
    /// alike must agree on when two walks are to have built the same copy.
    fn arena_dump(a: &DocArena) -> String {
        format!("{:?}\n{:?}", a.nodes.borrow(), a.children.borrow())
    }

    /// The flattening loop ([`DocArena::flatten_lines_loop`]) builds the recursion's copy:
    /// on two arenas built alike, a walk entering the loop at once (no frames), one
    /// switching to it mid-walk, and the recursion return the same node and allocate the
    /// same nodes and child lists, in the same order, in both modes — the DAG and the tree form, with the memo answering from
    /// the first visit and from the production threshold.
    #[test]
    fn flattening_in_the_loop_allocates_the_recursions_copy() {
        for (after, max_depth) in [(0, 5), (WALK_MEMO_AFTER, 8)] {
            test_memo_after::with(after, || {
                for seed in 0..300 {
                    for depth in 1..=max_depth {
                        for shared in [true, false] {
                            for mode in [FlattenMode::RemoveLines, FlattenMode::Atomize] {
                                let copy = |frames: u32| {
                                    let a = DocArena::new();
                                    let doc = build(&a, seed, 0, depth, shared);
                                    let flat = a.flatten_lines_impl(
                                        doc,
                                        mode,
                                        &mut WalkMemo::new(),
                                        frames,
                                    );
                                    (flat, arena_dump(&a), render(&a, flat))
                                };
                                let recursion = copy(FLATTEN_FRAMES);
                                for frames in [0, 1, 2] {
                                    assert_eq!(
                                        copy(frames),
                                        recursion,
                                        "{mode:?}, {frames} frames, memo after {after}, \
                                         seed {seed}, depth {depth}, shared {shared}"
                                    );
                                }
                            }
                        }
                    }
                }
            });
        }
    }

    /// The same over a doc holding every node kind the walk copies — the kinds the
    /// generated family leaves out among them (a fill, an align, a dedent, a context, a
    /// gated state, an `indent_if_break`, a multi-line text, a break marker), each over a
    /// shared subtree.
    #[test]
    fn flattening_in_the_loop_copies_every_kind_as_the_recursion_does() {
        let copy = |mode: FlattenMode, frames: u32| {
            let a = DocArena::new();
            let shared = a.group(a.concat(&[a.text("a"), a.line(), a.text("b")]));
            let keyed = a.group_with_id(a.concat(&[shared, a.softline()]));
            let kinds = [
                a.fill(&[shared, a.line(), a.text("c"), a.softline(), shared]),
                a.align(2, a.concat(&[a.hardline(), shared])),
                a.align_root(0, shared),
                a.dedent(a.concat(&[shared, a.literalline()])),
                a.with_context(shared, super::super::DocContext::default()),
                a.conditional_group(&[
                    shared,
                    a.gated_state(a.concat(&[shared, a.line()]), shared),
                ]),
                keyed.doc(),
                a.indent_if_break(shared, keyed),
                a.line_suffix(a.concat(&[a.text(" "), shared])),
                a.multiline_text("/* a\n b */"),
                a.concat(&[a.break_parent(), a.flush_break(), a.line_suffix_boundary()]),
                a.if_break(a.text("x"), shared),
                // a broken group holding states, which `remove_lines` keeps as they are:
                // no constructor builds one, so the walk must not visit them either
                a.alloc(DocNode::Group {
                    contents: shared,
                    expanded_states: a.alloc_children(&[a.concat(&[shared, a.line()])]),
                    keyed: false,
                    should_break: true,
                }),
            ];
            let doc = a.group_break(a.concat(&kinds));
            let flat = a.flatten_lines_impl(doc, mode, &mut WalkMemo::new(), frames);
            (flat, arena_dump(&a), render(&a, flat))
        };
        for mode in [FlattenMode::RemoveLines, FlattenMode::Atomize] {
            for frames in [0, 1, 2, 3] {
                assert_eq!(
                    copy(mode, frames),
                    copy(mode, FLATTEN_FRAMES),
                    "{mode:?}, {frames} frames"
                );
            }
        }
    }

    /// The loop counts the recursion's doc-walk visits ([`crate::fanout_probe::walk`]):
    /// one per node entered, a memo hit included, whichever walk enters it.
    #[cfg(feature = "_internal_fanout_check")]
    #[test]
    fn flattening_in_the_loop_counts_the_recursions_walks() {
        use crate::fanout_probe::{Budget, arm, disarm};
        let walks = |mode: FlattenMode, frames: u32| {
            let a = DocArena::new();
            let shared = a.group(a.concat(&[a.text("a"), a.line(), a.text("b")]));
            let mut doc = a.concat(&[shared, a.softline(), shared]);
            for _ in 0..4 {
                doc = a.indent(a.concat(&[doc, a.line(), shared]));
            }
            arm(Budget {
                builds: u64::MAX,
                walks: u64::MAX,
                scans: u64::MAX,
                predicates: u64::MAX,
                nodes: u64::MAX,
            });
            a.flatten_lines_impl(doc, mode, &mut WalkMemo::new(), frames);
            disarm().walks
        };
        for mode in [FlattenMode::RemoveLines, FlattenMode::Atomize] {
            let recursion = walks(mode, FLATTEN_FRAMES);
            assert!(recursion > 0, "{mode:?}: the walk counted its visits");
            for frames in [0, 1, 2, 3] {
                assert_eq!(walks(mode, frames), recursion, "{mode:?}, {frames} frames");
            }
        }
    }

    /// A subtree shared in the input stays shared in the copy below the frames the
    /// recursion spends, where the loop walks it: one copy, named twice.
    #[test]
    fn flattening_past_the_recursion_shares_a_shared_subtrees_copy() {
        let a = DocArena::new();
        let shared = a.group(a.concat(&[a.text("a"), a.line(), a.text("b")]));
        let mut doc = a.if_break(
            a.concat(&[shared, a.text(","), shared]),
            a.concat(&[shared, shared]),
        );
        for _ in 0..FLATTEN_FRAMES * 2 {
            doc = a.indent(doc);
        }
        for mode in [FlattenMode::RemoveLines, FlattenMode::Atomize] {
            let mut flat = a.flatten_lines_impl(doc, mode, &mut WalkMemo::new(), FLATTEN_FRAMES);
            for _ in 0..FLATTEN_FRAMES * 2 {
                let DocNode::Indent(inner) = a.get(flat).clone() else {
                    panic!("an indent flattens to an indent");
                };
                flat = inner;
            }
            let DocNode::Concat(range) = a.get(flat).clone() else {
                panic!("the flat arm of an `if_break` flattens to its concat");
            };
            let kids = range.resolve(&a.borrow_children()).to_vec();
            assert_eq!(kids.len(), 2);
            assert_eq!(
                kids[0], kids[1],
                "{mode:?}: one flattened copy, named twice"
            );
            assert_eq!(render(&a, flat), "a ba b", "{mode:?}");
        }
    }

    /// A doc nested far deeper than [`FLATTEN_FRAMES`] flattens on a small stack: past
    /// them its levels cost heap, not a frame each. The copy keeps every text and no line.
    #[test]
    fn a_deep_doc_flattens_without_a_frame_per_level() {
        const LEVELS: usize = 100_000;
        let leaves = std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(|| {
                let a = DocArena::new();
                let mut doc = a.text("a");
                for _ in 0..LEVELS {
                    doc = a.group(a.concat(&[a.text("!"), a.line(), doc]));
                }
                [a.remove_lines(doc), a.atomize(doc)].map(|flat| {
                    // the copy's leaves, by kind, walked without recursing
                    let (mut texts, mut lines) = (0, 0);
                    let mut stack = vec![flat];
                    while let Some(id) = stack.pop() {
                        match a.get(id).clone() {
                            DocNode::Text(_) => texts += 1,
                            DocNode::Line(_) => lines += 1,
                            DocNode::Group { contents, .. } => stack.push(contents),
                            DocNode::Concat(range) => {
                                stack.extend_from_slice(range.resolve(&a.borrow_children()));
                            }
                            other => panic!("a group, a concat or a leaf, not {other:?}"),
                        }
                    }
                    (texts, lines)
                })
            })
            .expect("spawn")
            .join()
            .expect("the flatten ran");
        // each level's `line` is a space in the copy, a text of its own
        assert_eq!(leaves, [(LEVELS * 2 + 1, 0); 2]);
    }
}
