//! Structural and convenience doc builders (groups, indents, flow probes, keyed groups, joins).

use super::prelude::{
    PRELUDE_BREAK_PARENT, PRELUDE_FLOW_PROBE_END, PRELUDE_FLUSH_BREAK, PRELUDE_LINE_SUFFIX_BOUNDARY,
};
use super::{ChildRange, DocArena, DocId, DocNode, GateAdmit, GroupId};
use crate::config::TAB_WIDTH;
use crate::doc::DocBuf;
use crate::doc::types::{DocContext, Mode};

impl DocArena {
    //
    // Structural builders
    //

    /// Create a group (try to fit on one line, break all if doesn't fit).
    pub fn group(&self, doc: DocId) -> DocId {
        self.alloc(DocNode::Group {
            contents: doc,
            expanded_states: ChildRange::EMPTY,
            keyed: false,
            should_break: false,
        })
    }

    /// Create a group that forces break mode during rendering.
    pub fn group_break(&self, doc: DocId) -> DocId {
        self.alloc(DocNode::Group {
            contents: doc,
            expanded_states: ChildRange::EMPTY,
            keyed: false,
            should_break: true,
        })
    }

    /// Create a keyed group — prettier's `group(…, { id })` — and return its id, whose
    /// [`GroupId::doc`] is the node to place in the tree. Readers built with the id
    /// ([`Self::if_break_with_id`], [`Self::indent_if_break`]) read the mode THIS group
    /// resolved to, whatever other keyed groups render between the two.
    pub fn group_with_id(&self, doc: DocId) -> GroupId {
        self.group_with_id_break(doc, false)
    }

    /// [`Self::group_with_id`] whose break mode is decided by the caller rather than by
    /// fit — prettier's `group(…, { id, shouldBreak })`. The id and the forced break go
    /// together whenever some other doc reads the decision through
    /// [`Self::indent_if_break`]: a caller that emitted [`Self::group_break`] instead would
    /// break the group but leave the reader unable to see it.
    pub fn group_with_id_break(&self, doc: DocId, should_break: bool) -> GroupId {
        GroupId::of(self.alloc(DocNode::Group {
            contents: doc,
            expanded_states: ChildRange::EMPTY,
            keyed: true,
            should_break,
        }))
    }

    /// Create a conditional group that tries multiple alternative layouts.
    ///
    /// `states[0]` is tried first (stored as `contents`), `states[1..]` stored in `expanded_states`.
    /// A non-final state may be gated ([`DocNode::GatedState`]), the first included; a
    /// measure-only one ([`Self::measure_only_state`]) is final.
    pub fn conditional_group(&self, states: &[DocId]) -> DocId {
        assert!(
            !states.is_empty(),
            "conditional_group requires at least one state"
        );
        let first = states[0];
        // A measure-only state is final, never first: the render would refuse the first
        // state outright. Checked in debug builds only, off the render path.
        #[cfg(debug_assertions)]
        assert!(
            !matches!(
                &*self.get(first),
                DocNode::GatedState {
                    admit: GateAdmit::Never,
                    ..
                }
            ),
            "conditional_group: a measure-only state cannot be first"
        );
        let expanded = self.alloc_children(&states[1..]);
        self.alloc(DocNode::Group {
            contents: first,
            expanded_states: expanded,
            keyed: false,
            should_break: false,
        })
    }

    /// Create a conditional-group state admitted only while `probe` cannot fit
    /// flat on a fresh line one indent level deeper than the enclosing
    /// conditional group — see [`DocNode::GatedState`].
    pub fn gated_state(&self, probe: DocId, contents: DocId) -> DocId {
        self.gated_state_admitting(probe, contents, GateAdmit::ProbeOverflows)
    }

    /// Create a conditional-group state admitted only while `probe` cannot fit flat on a
    /// fresh line at the enclosing conditional group's OWN indent level, completed by the
    /// group's rest commands — see [`GateAdmit::OwnLineOverflows`].
    pub fn gated_state_when_own_line_overflows(&self, probe: DocId, contents: DocId) -> DocId {
        self.gated_state_admitting(probe, contents, GateAdmit::OwnLineOverflows)
    }

    /// A [`DocNode::GatedState`] probe standing for the line `doc` heads
    /// `extra_indents` levels deeper than the state's own fresh line, and ending
    /// where `doc`'s first line does.
    ///
    /// The gate measures its probe one indent level deeper than the group,
    /// completed by the group's rest commands. Two things a state's real line
    /// can differ in from that: it sits deeper (a member chain's broken-out
    /// argument is two levels below the chain), and it ENDS where the rest
    /// commands would continue it (a broken-out argument's line stops before
    /// the `)` and `;` the rest supply). The prefix is `TAB_WIDTH` columns per
    /// level — exactly a tab's width, which is all an indent level is — and the
    /// trailing hard line ends the fits walk there, fitting, so no rest command
    /// is charged. Measured only: no walk but the gate's admission reads a
    /// probe, so neither the padding nor the hard line ever renders.
    pub fn line_probe(&self, extra_indents: usize, doc: DocId) -> DocId {
        const PAD: &str = "        ";
        let width = TAB_WIDTH * extra_indents;
        assert!(
            width <= PAD.len(),
            "line_probe: {extra_indents} extra indents"
        );
        let line = [self.text(&PAD[..width]), doc, self.hardline()];
        self.concat(if width == 0 { &line[1..] } else { &line })
    }

    /// Create a conditional-group state admitted only while `probe` FITS flat on a
    /// fresh line one indent level deeper than the enclosing conditional group —
    /// see [`DocNode::GatedState`].
    pub fn gated_state_when_fits(&self, probe: DocId, contents: DocId) -> DocId {
        self.gated_state_admitting(probe, contents, GateAdmit::ProbeFits)
    }

    /// Create a conditional group's FINAL state that only an enclosing look-ahead
    /// reads: the render never prints it, taking the state before it when no
    /// earlier state fits — see [`GateAdmit::Never`]. The group needs at least two
    /// other states.
    pub fn measure_only_state(&self, contents: DocId) -> DocId {
        self.gated_state_admitting(contents, contents, GateAdmit::Never)
    }

    pub(super) fn gated_state_admitting(
        &self,
        probe: DocId,
        contents: DocId,
        admit: GateAdmit,
    ) -> DocId {
        self.alloc(DocNode::GatedState {
            probe,
            contents,
            admit,
        })
    }

    /// Increase indentation for nested doc.
    pub fn indent(&self, doc: DocId) -> DocId {
        self.alloc(DocNode::Indent(doc))
    }

    /// Decrease indentation for doc.
    pub fn dedent(&self, doc: DocId) -> DocId {
        self.alloc(DocNode::Dedent(doc))
    }

    /// Reset `doc` to an absolute whole-tab indentation level (the
    /// template-literal root reset — see [`DocNode::AlignRoot`]).
    pub fn align_root(&self, n: usize, doc: DocId) -> DocId {
        self.alloc(DocNode::AlignRoot { n, contents: doc })
    }

    /// Offset `doc` by a sub-tab alignment of `n` literal spaces — Prettier's
    /// numeric `align(n, …)`. Under `useTabs` this renders as spaces at a
    /// trailing (line-ending) position and rounds up to a whole tab when a
    /// further `indent` is stacked on it — see [`DocNode::Align`].
    pub fn align(&self, n: u32, doc: DocId) -> DocId {
        self.alloc(DocNode::Align { n, contents: doc })
    }

    /// Conditional rendering based on parent group breaking.
    pub fn if_break(&self, break_doc: DocId, flat_doc: DocId) -> DocId {
        self.alloc(DocNode::IfBreak {
            break_doc,
            flat_doc,
            group_id: None,
        })
    }

    /// Conditional rendering based on whether one specific group broke.
    ///
    /// Unlike `if_break`, which keys on the immediately enclosing group, this
    /// keys on the resolved mode of the group `group_id` names — so it can sit
    /// outside the group it reacts to (e.g. a block-tag head's `}` after its head
    /// group). During `fits()` the keyed group is treated as unresolved (flat), so
    /// trailing text after the conditional is still counted toward the group's own
    /// break decision (the `}` stays in the head's width).
    pub fn if_break_with_id(&self, break_doc: DocId, flat_doc: DocId, group_id: GroupId) -> DocId {
        self.alloc(DocNode::IfBreak {
            break_doc,
            flat_doc,
            group_id: Some(group_id),
        })
    }

    /// Conditionally indent based on whether the group `group_id` names broke.
    pub fn indent_if_break(&self, doc: DocId, group_id: GroupId) -> DocId {
        self.alloc(DocNode::IndentIfBreak {
            contents: doc,
            group_id,
        })
    }

    /// Concatenate multiple docs into a sequence.
    ///
    /// Short-circuits the degenerate cases so no `Concat` node is allocated for
    /// them: an empty slice returns `empty()` (a `Concat` with no children emits
    /// nothing, exactly like `empty()`), and a single element returns that
    /// element's `DocId` directly — `concat([x])` renders exactly as `x`, since
    /// every consumer of `Concat` only resolves and iterates its child range, so
    /// wrapping one child changes no output, `fits()` result, or break decision.
    /// These two shapes are ~7% of all doc nodes on real corpora (single-child
    /// alone ~6%), so collapsing them at this chokepoint cuts build allocation,
    /// arena memory, and the render/`fits`/memo traversal that scans every node.
    ///
    /// Nested-`Concat` splicing (copying a `Concat` part's children inline —
    /// associativity makes it output-identical) was prototyped and measured a
    /// net instruction regression (+0.2–0.5% on 4 of 6 corpora): the per-part
    /// node-kind check runs on every child slot while the savings accrue only
    /// on nested nodes, and inner concats average ~6 children, so the children
    /// vec grew +78%. Don't re-attempt without a new idea.
    ///
    /// ⚠️ **The head is `inline(always)` and the two allocating arms are
    /// `inline(never)`, and the split is what makes that affordable.** This is
    /// the doc builders' widest chokepoint — over 1,200 call sites, most of
    /// them a literal array — so a call here is a stack array written, a
    /// length passed, a length re-dispatched, and five callee-saved registers
    /// spilled for cold edges the hot path never takes. Forcing the *whole*
    /// body in erases all of that and measures `instructions:u` **−0.89%** on
    /// `fuz_app`, but it copies the allocation and its grow/borrow edges to
    /// every site: **+349 KB of `.text` (+12.1%)**. Keeping the head alone
    /// inline costs **+9.7 KB** of `.text` and **+13.7 KB** of the `format`
    /// WASM bundle — the `parse` bundle is byte-identical, since it links no
    /// doc builder at all.
    ///
    /// ⚠️ **The split stands on `.text`, not on instructions.** An
    /// `instructions:u` win of −0.40…−0.50% measured before the static-node
    /// cache was sized against its collision draw (see [`STATIC_CACHE_SLOTS`](super::STATIC_CACHE_SLOTS))
    /// sits inside a 0.4–0.6% per-exec lottery of exactly that magnitude.
    /// Measured on the fixed instrument, against the un-split spelling built four times
    /// over, the split reads **+0.108% instructions** — the opposite sign — for **−167 KB**
    /// of `.text`. The
    /// un-split body is small enough that LLVM folds it whole at the
    /// literal-array sites and constant-folds the dispatch, which is where its
    /// instructions go and why its i-cache footprint explodes. **The split
    /// stands on the 167 KB**, not on the instruction count, which reads it
    /// backwards.
    ///
    /// ⚠️ The same measurement also recorded **−1.29% cycles / −1.2% wall**, and
    /// that half does *not* stand: those four builds a side were perturbed by a
    /// constant in [`Self::text`]'s slot hash, which leaves code layout
    /// untouched, so both groups sampled one layout apiece and the figure is a
    /// layout draw of the size the effect was claimed to be. Re-measured with a
    /// layout-sampling group it would be worth having; until then treat this
    /// chokepoint as **cycles-unmeasured**. See `specialize_short_len!`'s ladder
    /// note and `docs/performance_method.md` §Reading `cycles:u`.
    ///
    /// The two-child arm earns its own entry point because a child range holds
    /// exactly two ids in 65% of calls (see [`Self::alloc_children`]): taking
    /// them by value makes the folded call site a register handoff with no
    /// array to materialize.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    #[cfg_attr(feature = "_internal_census", track_caller)]
    pub fn concat(&self, docs: &[DocId]) -> DocId {
        #[cfg(feature = "_internal_census")]
        crate::census::site(core::panic::Location::caller(), docs.len());
        match docs {
            [single] => *single,
            [a, b] => self.concat_pair(*a, *b),
            _ => self.concat_other(docs),
        }
    }

    /// [`Self::concat`] over parts produced one at a time — a chain group's node docs,
    /// a flattened child list, a first doc ahead of its rest. Three quarters of the
    /// buffers the printers assembled for a `concat` held one or two parts (a census
    /// over real TypeScript: of 894 K buffer-built concats a pass, 674 K were one- or
    /// two-part), and a one-part concat IS its part — so the first three parts are
    /// pulled before any buffer exists: none → `empty()`, one → itself, two →
    /// [`Self::concat_pair`], and only a third opens a [`DocBuf`] for the rest.
    ///
    /// Parts are pulled in order, so an iterator that builds docs as it goes allocates
    /// exactly as the `collect` it replaces did — the doc tree is the same node for node.
    #[inline]
    pub fn concat_iter(&self, parts: impl IntoIterator<Item = DocId>) -> DocId {
        let mut parts = parts.into_iter();
        let Some(a) = parts.next() else {
            return self.empty();
        };
        let Some(b) = parts.next() else {
            return a;
        };
        let Some(c) = parts.next() else {
            return self.concat_pair(a, b);
        };
        self.concat_from_three(a, b, c, &mut parts)
    }

    /// [`Self::concat_iter`]'s three-or-more arm, out of line and over a `dyn` iterator
    /// so every `concat_iter` instantiation shares one body: the buffer, its spill and
    /// the `extend` stay out of the callers' frames, and only the pull of the first
    /// three parts is inlined. The rest is still pulled in order.
    #[inline(never)]
    fn concat_from_three(
        &self,
        a: DocId,
        b: DocId,
        c: DocId,
        rest: &mut dyn Iterator<Item = DocId>,
    ) -> DocId {
        let mut buf = DocBuf::new();
        buf.push(a);
        buf.push(b);
        buf.push(c);
        buf.extend(rest);
        self.concat_other(&buf)
    }

    /// [`Self::concat`]'s two-child arm, taking its children by value so the
    /// inlined head is a register handoff rather than a stack array.
    ///
    /// ⚠️ **The `inline(never)` is a guard, not a measured win — keep it
    /// anyway.** Dropping it is `.text`-neutral to the byte: the cost model
    /// declines to fold this body in on its own, the same refusal that left
    /// `concat` out of line to begin with. But "the head is forced in *because*
    /// the arms are not" is the whole design, the guard is free, and the
    /// failure mode if that refusal ever changes is the +349 KB build the
    /// head's doc describes. Same for [`Self::concat_other`].
    #[inline(never)]
    fn concat_pair(&self, a: DocId, b: DocId) -> DocId {
        let range = self.alloc_children(&[a, b]);
        self.alloc_ranged(DocNode::Concat(range), &[a, b])
    }

    /// [`Self::concat`]'s remaining arms — the empty short-circuit and three or
    /// more children — kept out of line so a call site pays only the head.
    #[inline(never)]
    fn concat_other(&self, docs: &[DocId]) -> DocId {
        if docs.is_empty() {
            return self.empty();
        }
        let range = self.alloc_children(docs);
        self.alloc_ranged(DocNode::Concat(range), docs)
    }

    /// Create a fill doc for greedy line packing.
    #[cfg_attr(feature = "_internal_census", track_caller)]
    pub fn fill(&self, parts: &[DocId]) -> DocId {
        #[cfg(feature = "_internal_census")]
        crate::census::site(core::panic::Location::caller(), parts.len());
        let range = self.alloc_children(parts);
        self.alloc_ranged(DocNode::Fill(range), parts)
    }

    /// Wrap a doc with rendering context.
    ///
    /// ⚠️ A `DocContext` reaches the RENDERER only through a `Fill`: `WithContext`'s render arm
    /// dispatches to the fill loop and otherwise just descends, dropping the context. The debug
    /// tripwire below holds the two flags that are purely render-side to that channel — see
    /// [`Self::as_fill`], which is how a builder satisfies it for a run that isn't already a fill.
    ///
    /// The other flags are deliberately exempt, because they are read at BUILD time off whatever
    /// shape they mark: [`DocContext::glued_lead`] and [`DocContext::glued_atom`] mark an element
    /// doc for the welded walk ([`Self::welded_entry`]). Asserting on those would fire on correct
    /// code.
    pub fn with_context(&self, doc: DocId, context: DocContext) -> DocId {
        #[cfg(debug_assertions)]
        debug_assert!(
            !context.break_before_wide_flow()
                || matches!(self.nodes.borrow()[doc.index()], DocNode::Fill(_)),
            "render-side DocContext flag on a non-Fill doc — the renderer will drop it silently \
             (wrap with DocArena::as_fill)"
        );
        self.alloc(DocNode::WithContext { doc, context })
    }

    /// Content to print at the end of the current line.
    pub fn line_suffix(&self, doc: DocId) -> DocId {
        self.alloc(DocNode::LineSuffix(doc))
    }

    /// Force pending LineSuffix content to be flushed — a prelude singleton
    /// (stateless, like [`Self::line`]: one shared node per document, at a fixed id).
    #[inline]
    pub fn line_suffix_boundary(&self) -> DocId {
        DocId(PRELUDE_LINE_SUFFIX_BOUNDARY)
    }

    /// Force parent group to break — a prelude singleton (stateless, like
    /// [`Self::line`]: one shared node per document, at a fixed id).
    #[inline]
    pub fn break_parent(&self) -> DocId {
        DocId(PRELUDE_BREAK_PARENT)
    }

    /// Flush-scoped break for a deferred trailing run ([`DocNode::FlushBreak`]):
    /// force only the nearest enclosing group with a line opportunity AFTER this
    /// point — where the pending [`Self::line_suffix`] actually flushes — leaving
    /// groups that close before it free to stay flat. Emit it right after the
    /// `line_suffix` it scopes. A prelude singleton (stateless, like
    /// [`Self::break_parent`]).
    #[inline]
    pub fn flush_break(&self) -> DocId {
        DocId(PRELUDE_FLUSH_BREAK)
    }

    /// The [`DocNode::FlowProbeEnd`] sentinel, a prelude singleton — pushed only by the render loop
    /// behind a [`DocContext::flow_break_probe`]-flagged subtree or a
    /// [`Self::closer_line_probe`], never by a printer.
    pub(in crate::doc) fn flow_probe_end_node(&self) -> DocId {
        DocId(PRELUDE_FLOW_PROBE_END)
    }

    /// Wrap `doc` so that the render records whether it broke onto a last line whose first
    /// character is a closing delimiter (`)`, `]`, `}`) at this node's own indent.
    ///
    /// The probe reads the line's text and not what printed it, so a `)` that opens the last
    /// line of a template literal or of a comment answers yes as a call's own does. A caller
    /// that wants the closer to be the doc's wraps a doc that ends on one.
    ///
    /// Returns the doc to place and the id its answer is recorded under: an
    /// [`Self::if_break_with_id`] on the id, placed after the doc, takes its break arm exactly
    /// when the answer is yes. The question is asked of the rendered line because no static reading of
    /// `doc` answers it: a member chain's last `)` sits at the base indent while the chain
    /// keeps its calls on one line, and one level in once each call takes its own.
    ///
    /// Measurement walks through the wrapper and reads the conditional as flat, so the probe
    /// moves no layout decision of `doc`'s.
    ///
    /// The id names a node between the probe and `doc`, allocated for it alone, since `doc` may
    /// be a keyed group that records a mode of its own. It isn't the probe's node because the
    /// render loop would have to keep that node's id live to open the probe, which costs every
    /// document instructions, the ones without a probe included.
    pub fn closer_line_probe(&self, doc: DocId) -> (DocId, GroupId) {
        let key = self.with_context(doc, DocContext::default());
        let probe = self.with_context(key, DocContext::default().with_closer_line_probe(true));
        (probe, GroupId::of(key))
    }

    /// Open a flow probe: snapshot the output length at the probed subtree's start. `key` is
    /// the node a [`Self::closer_line_probe`] answers under, `None` for a
    /// [`DocContext::flow_break_probe`].
    pub(in crate::doc) fn flow_probe_begin(&self, output_len: usize, key: Option<DocId>) {
        self.flow_probe.borrow_mut().open.push((output_len, key));
    }

    /// Whether the innermost open probe is a [`Self::closer_line_probe`].
    pub(in crate::doc) fn flow_probe_is_keyed(&self) -> bool {
        matches!(self.flow_probe.borrow().open.last(), Some((_, Some(_))))
    }

    /// Close the innermost flow probe, recording whether its subtree emitted a newline — for a
    /// [`Self::closer_line_probe`], under its key, whether it did and `closer_led` holds of
    /// the output's last line.
    pub(in crate::doc) fn flow_probe_finish(
        &self,
        output: &str,
        closer_led: impl FnOnce() -> bool,
    ) {
        let Some((start, key)) = self.flow_probe.borrow_mut().open.pop() else {
            return;
        };
        let broke = output.as_bytes()[start.min(output.len())..].contains(&b'\n');
        if let Some(node) = key {
            let mode = if broke && closer_led() {
                Mode::Break
            } else {
                Mode::Flat
            };
            self.record_keyed_group(node, mode);
            return;
        }
        self.flow_probe_broke.set(broke);
        #[cfg(debug_assertions)]
        self.flow_probe_fresh.set(true);
    }

    /// The most recently completed flow probe's answer, consumed by the paired
    /// [`DocContext::hold_line_after_broken_flow`] fill — whose command immediately follows
    /// its probe's sentinel, which is what keeps the answer fresh by construction. Debug
    /// builds assert exactly that: a read with no fresh answer (see
    /// [`Self::flow_probe_fresh`]) is a hold flag some builder set without pairing it.
    pub(in crate::doc) fn flow_probe_consume(&self) -> bool {
        #[cfg(debug_assertions)]
        {
            debug_assert!(
                self.flow_probe_fresh.get(),
                "hold_line_after_broken_flow read with no fresh flow-probe answer — \
                 the fill is not positionally paired with a flow_break_probe predecessor"
            );
            self.flow_probe_fresh.set(false);
        }
        self.flow_probe_broke.get()
    }

    /// Start a top-level render's keyed-group map empty, as prettier's `printDocToString`
    /// starts from an empty `groupModeMap`. Only the top-level render calls this; the
    /// sub-renders nested in it (fill items, line-suffix flushes) share its map. Top-level
    /// renders on one arena cannot nest (see `render_doc_iterative`), so clearing on
    /// entry is the whole lifecycle — whatever a previous render left, a panicked one
    /// included, is gone before anything reads it.
    #[inline]
    pub(in crate::doc) fn clear_keyed_groups(&self) {
        self.keyed_group_modes.borrow_mut().clear();
    }

    /// Record the mode the keyed group at `group` resolved to — prettier's
    /// `groupModeMap[doc.id] = mode`, keyed on the group instance. Appended, never
    /// overwritten in place: [`Self::keyed_group_broke`] reads the newest entry for an id,
    /// so a group rendered twice reads its latest resolution.
    #[inline]
    pub(in crate::doc) fn record_keyed_group(&self, group: DocId, mode: Mode) {
        self.keyed_group_modes
            .borrow_mut()
            .push((group, mode == Mode::Break));
    }

    /// Whether the group `id` names broke, in the current render. A group not yet
    /// resolved in this render reads as flat.
    #[inline]
    pub(in crate::doc) fn keyed_group_broke(&self, id: GroupId) -> bool {
        let group = id.doc();
        self.keyed_group_modes
            .borrow()
            .iter()
            .rev()
            .find(|&&(entry, _)| entry == group)
            .is_some_and(|&(_, broke)| broke)
    }

    //
    // Convenience builders
    //

    /// Build a doc from items with a static string separator between them.
    ///
    /// Delegates to [`Self::join_doc`]: `text()` interns per document, so one
    /// upfront call yields the same shared separator node a per-gap `text()`
    /// would (a 0/1-item list "wastes" only the intern probe — the node
    /// almost always already exists for hot separators like `","`).
    pub fn join(&self, docs: impl IntoIterator<Item = DocId>, separator: &'static str) -> DocId {
        self.join_doc(docs, self.text(separator))
    }

    /// Build a doc from items with a Doc separator between them.
    ///
    /// Since DocId is Copy, no cloning needed for the separator.
    pub fn join_doc(&self, docs: impl IntoIterator<Item = DocId>, separator: DocId) -> DocId {
        let iter = docs.into_iter();
        let (lower, _) = iter.size_hint();
        // Shared inline buffer (N=8): the joined parts (2n-1 for n items) stay off the
        // heap for the common small list, matching the three printers' DocBuf sweep.
        // Call sites join arg/param/specifier lists (≥1 item), so the buffer is never
        // the always-empty no-op the SmallVec sweep warns about.
        let mut parts = DocBuf::with_capacity(lower.saturating_mul(2).saturating_sub(1));
        for (i, doc) in iter.enumerate() {
            if i > 0 {
                parts.push(separator); // Copy, no clone needed!
            }
            parts.push(doc);
        }
        // `concat` short-circuits empty → `empty()` and single → the element.
        self.concat(&parts)
    }

    /// Wrap a doc in parentheses.
    ///
    /// The three wrappers spell their delimiters in place rather than through a shared
    /// `wrap(open, inner, close)`: that helper stayed outlined, so the literals reached
    /// [`Self::text`] as runtime arguments and paid the prelude match at every call.
    #[inline]
    pub fn parens(&self, inner: DocId) -> DocId {
        self.concat(&[self.text("("), inner, self.text(")")])
    }

    /// Wrap a doc in square brackets.
    #[inline]
    pub fn brackets(&self, inner: DocId) -> DocId {
        self.concat(&[self.text("["), inner, self.text("]")])
    }

    /// Wrap a doc in curly braces.
    #[inline]
    pub fn braces(&self, inner: DocId) -> DocId {
        self.concat(&[self.text("{"), inner, self.text("}")])
    }

    /// Indent with leading line break.
    #[inline]
    pub fn indent_line(&self, inner: DocId) -> DocId {
        let l = self.line();
        self.indent(self.concat(&[l, inner]))
    }

    /// Indent with leading softline.
    #[inline]
    pub fn indent_softline(&self, inner: DocId) -> DocId {
        let sl = self.softline();
        self.indent(self.concat(&[sl, inner]))
    }

    /// Indent with leading hardline — the always-broken sibling of
    /// [`Self::indent_softline`].
    ///
    /// The shape every exploded container hangs its contents with: a body block's `{`,
    /// a declaration body, a broken argument or element list. Named here because it was
    /// hand-spelled at ~50 sites across the language printers, where the nesting hid
    /// which of the three `indent_*` forms a given container had actually chosen.
    #[inline]
    pub fn indent_hardline(&self, inner: DocId) -> DocId {
        let hl = self.hardline();
        self.indent(self.concat(&[hl, inner]))
    }

    /// Comma followed by line break.
    #[inline]
    pub fn comma_line(&self) -> DocId {
        self.concat(&[self.text(","), self.line()])
    }

    /// Comma followed by hardline.
    #[inline]
    pub fn comma_hardline(&self) -> DocId {
        self.concat(&[self.text(","), self.hardline()])
    }
}
