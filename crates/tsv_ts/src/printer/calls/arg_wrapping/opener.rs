// What a layout state opens with (a callee and `(`, or a chain's own paren), and the state ladders built on it.

use super::assumed_hug::{
    AssumedHugDoc, AssumedHugStates, UnforcedHugDocs, member_gated_contents, member_refused,
};
use smallvec::{SmallVec, smallvec};
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::{DocArena, DocId};

/// Wrap arguments in a groupable call expression: `callee(args)`
/// Uses soft breaks so the call can collapse to a single line if it fits.
///
/// The callee spelling of [`ArgOpener::wrap_soft`], kept as a free function because the
/// plain-call and `new` printers hold a bare callee doc rather than an opener.
#[inline]
pub(in crate::printer::calls) fn wrap_call_with_soft_breaks(
    d: &DocArena,
    callee: DocId,
    args: DocId,
) -> DocId {
    ArgOpener::callee(d, callee).wrap_soft(d, args)
}

/// The callee spelling of [`ArgOpener::wrap_hard_broken`], kept as a free function for the
/// same reason [`wrap_call_with_soft_breaks`] is: the plain-call and `new` printers hold a
/// bare callee doc rather than an opener.
///
/// Every caller goes through THIS rather than a paren-line-less spelling, since a `(`-line
/// comment run is always a possibility here and dropping it on the floor is content loss.
#[inline]
pub(in crate::printer::calls) fn wrap_call_with_hard_breaks_paren_line(
    d: &DocArena,
    callee: DocId,
    paren_line: &[DocId],
    args: DocId,
) -> DocId {
    ArgOpener::callee(d, callee).wrap_hard_broken(d, paren_line, args)
}

/// What an argument layout opens with, and the callee it follows.
///
/// The printers disagree on exactly one thing here: whether the argument doc carries the
/// callee. The plain-call and `new` printers return a doc that does ([`Self::callee`]); the
/// member chain's callee is a separate group the chain printer places, so its argument doc
/// starts at the paren and the `?.(` optional spelling rides in the opening text
/// ([`Self::chain`]). Every ladder takes one of these rather than being written twice.
///
/// ⚠️ **The callee is outside every state.** Prettier prints a call as
/// `[callee, typeArgs, printCallArguments()]`, and the `conditionalGroup` its argument
/// ladders build covers the arguments alone — so a state is measured from the `(`, wherever
/// the callee left the line. Each layout here builds its states from [`Self::open`] and
/// places the callee once, in front of the whole layout ([`Self::after_callee`]). A callee
/// written into each state instead was measured as part of it: the fits walk then stopped
/// at the callee's first break — a width-broken type-argument list
/// (`calls/type_args_broken_last_arg_hug_long_svelte_divergence`), a multiline tagged template
/// (`calls/tagged_template_callee_multiline_last_arg_long`) — and judged the state on a line
/// the arguments never print on.
#[derive(Clone, Copy)]
pub(in crate::printer::calls) struct ArgOpener {
    /// The whole head the `(` follows — for `new` that includes the keyword and type
    /// arguments. `None` for the member chain, and for a layout built to sit inside another
    /// layout's states ([`Self::args_only`]).
    callee: Option<DocId>,
    /// The opening delimiter: `(`, or the chain's own `(` / `?.(` as the doc the chain built.
    pub(super) open: DocId,
}

impl ArgOpener {
    /// The plain-call and `new` spelling: `callee(`.
    #[inline]
    pub(in crate::printer::calls) fn callee(d: &DocArena, callee: DocId) -> Self {
        Self {
            callee: Some(callee),
            open: d.text("("),
        }
    }

    /// The member chain's spelling: its `(` / `?.(`, with no callee in the doc.
    #[inline]
    pub(in crate::printer::calls) fn chain(prefix: DocId) -> Self {
        Self {
            callee: None,
            open: prefix,
        }
    }

    /// The same opener without its callee — for an argument layout one of the ladders below
    /// takes as a STATE, which must not carry the callee the ladder places outside it.
    #[inline]
    pub(super) fn args_only(self) -> Self {
        Self {
            callee: None,
            open: self.open,
        }
    }

    /// Place `layout` after the callee this opener carries, if any. The callee stays
    /// **outside** whatever `layout` is — its own groups measure themselves, a hardline in
    /// the callee must not force the argument list open, and a state of the layout is
    /// measured from the `(` (see the type's doc).
    #[inline]
    pub(super) fn after_callee(self, d: &DocArena, layout: DocId) -> DocId {
        match self.callee {
            Some(callee) => d.concat(&[callee, layout]),
            None => layout,
        }
    }

    /// A ladder: the states, measured from the `(`, behind the callee.
    #[inline]
    pub(super) fn ladder(self, d: &DocArena, states: &[DocId]) -> DocId {
        self.after_callee(d, d.conditional_group(states))
    }

    /// `(before after)` — a whole argument list on one line, as two already-built halves.
    ///
    /// The one flat-run spelling, which both ladders' first states are: the expand-LAST
    /// family passes its head arguments and the last one ([`Self::inline`]), the
    /// expand-FIRST family the first argument and its tail
    /// ([`Self::expand_first_state`]) — the same run, pivoting at opposite ends. Built for
    /// every call-argument list in the document, so the run stays flat and allocates no
    /// buffer.
    #[inline]
    fn flat(self, d: &DocArena, before: DocId, after: DocId) -> DocId {
        d.concat(&[self.open, before, after, d.text(")")])
    }

    /// `(head_parts last_arg)` — the expand-LAST families' flat state.
    #[inline]
    pub(in crate::printer::calls) fn inline(
        self,
        d: &DocArena,
        head_parts: &[DocId],
        last_arg_doc: DocId,
    ) -> DocId {
        self.flat(d, d.concat(head_parts), last_arg_doc)
    }

    /// The hug state: head arguments inline, the last one broken open
    /// (prettier's `group(lastArg, { shouldBreak: true })`).
    #[inline]
    pub(super) fn hug(self, d: &DocArena, head_parts: &[DocId], last_arg_doc: DocId) -> DocId {
        self.inline(d, head_parts, d.group_break(last_arg_doc))
    }

    /// The LONE argument on its own line, as a ladder's last state, with SOFT lines rather than
    /// [`Self::expand_all_state`]'s forced ones: a one-argument list has no middle state to fall
    /// through to, so this state must still be able to collapse, and it re-measures instead of
    /// rendering broken. It has no group of its own, so it stands only where the ladder sets
    /// its mode; a layout that is the argument list alone is [`Self::wrap_soft`].
    #[inline]
    pub(super) fn break_out_state(self, d: &DocArena, printed: DocId) -> DocId {
        d.concat(&[
            self.open,
            d.indent(d.concat(&[d.softline(), printed])),
            d.softline(),
            d.text(")"),
        ])
    }

    /// The ladder for a LONE huggable argument, in prettier's own shape: flat, hugged with the
    /// argument's own group broken (`group(lastArg, { shouldBreak: true })`), then
    /// `allArgsBrokenOut()`.
    ///
    /// `params_render_flat` folds in the one case with no middle state — prettier renders
    /// that parameter list flat in both hug states, so the hug is bit-for-bit its own flat
    /// state ([`crate::printer::calls::arg_predicates::lone_arg_params_render_flat`]). Answered by the caller
    /// because prettier's gate is `isCallExpression(parent)`: the plain-call and member-chain
    /// spellings ask the predicate, the `new` twin passes `false`.
    ///
    /// ⚠️ **One seam for three printers.** Each of them hand-rolled a bare `callee(arg)` concat
    /// here, and a concat has no state below the hug: an argument with nothing to break inside
    /// it — `{}`, `[]`, `function () {}` — ran past the print width instead of dropping to its
    /// own line (`calls/single_arg_function_expression_long`, `calls/chain_single_arg_hug_long`).
    /// One `printCallArguments` prints all three, so none of them may answer this alone.
    #[inline]
    pub(in crate::printer::calls) fn lone_hug_ladder(
        self,
        d: &DocArena,
        arg_doc: DocId,
        params_render_flat: bool,
    ) -> DocId {
        if params_render_flat {
            self.inline_or_expand_all(d, &[], arg_doc, arg_doc)
        } else {
            self.inline_hug_or_expand_all(d, &[], arg_doc, arg_doc)
        }
    }

    /// Prettier's `allArgsBrokenOut()` as a state.
    ///
    /// Wrapped in `group_break` to force break mode, matching prettier's
    /// `group(contents, { shouldBreak: true })`. Without the group the `line`s would inherit
    /// the enclosing mode and render as spaces wherever that mode is Flat — which a short
    /// chain measured inside assignment layout's `fits()` really is.
    #[inline]
    pub(super) fn expand_all_state(self, d: &DocArena, all_args_broken: DocId) -> DocId {
        d.group_break(d.concat(&[
            self.open,
            d.indent(d.concat(&[d.line(), all_args_broken])),
            d.line(),
            d.text(")"),
        ]))
    }

    /// Prettier's `allArgsBrokenOut()` — every argument on its own line — as the whole layout.
    #[inline]
    pub(in crate::printer::calls) fn expand_all(
        self,
        d: &DocArena,
        all_args_broken: DocId,
    ) -> DocId {
        self.after_callee(d, self.expand_all_state(d, all_args_broken))
    }

    /// Prettier's `if (headArgs.some(willBreak)) return allArgsBrokenOut()`, the one guard
    /// every expand-last ladder opens with — asked once here rather than re-spelled per
    /// arm, which is how the three trees drifted on which arms ask it at all.
    ///
    /// `Some` is the bail; `None` means the caller's ladder still applies. A caller that has
    /// already answered it for an enclosing arm simply gets the same answer again, which
    /// `will_break` is a memoized lookup for.
    #[inline]
    pub(in crate::printer::calls) fn expand_all_if_head_breaks(
        self,
        d: &DocArena,
        head_parts: &[DocId],
        all_args_broken: DocId,
    ) -> Option<DocId> {
        head_parts
            .iter()
            .any(|&id| d.will_break(id))
            .then(|| self.expand_all(d, all_args_broken))
    }

    /// Soft-break wrapping: `callee(args)` collapses to one line when it fits and breaks its
    /// own parens when it does not. The default argument-list layout in every printer, and
    /// prettier's default tail: `group(contents, { shouldBreak: printedArguments.some(willBreak) })`.
    ///
    /// The `shouldBreak` is not redundant, though it looks it. Render alone cannot tell the
    /// two groups apart (the plain-group arm breaks a group whose contents will break), but
    /// `arena_fits`' Group arm keys only on `should_break` — tsv has no `propagateBreaks` —
    /// so an outer flat fits walk measures a plain group to its first hardline, where
    /// prettier's stops at the list's first softline. Every outer walk observes it: a member
    /// chain's `oneLine` state (a callback too wide for the line as a non-last argument,
    /// `obj.a().b(lead, function (…) {…}, tail)`, or inside a sole argument's operand,
    /// `obj.a().b(x && function () {…})`, read as not fitting and expanded the chain), and the
    /// angle-bracket cast ladder (`<A>fn(a, (y) => { … }, c)` selected the parenthesized
    /// state, `expressions/type_assertion_call_block_arg_long`). The flag lives here rather
    /// than at each caller so no default argument list can be built without it.
    #[inline]
    pub(in crate::printer::calls) fn wrap_soft(self, d: &DocArena, args: DocId) -> DocId {
        let contents = self.soft_list_contents(d, args);
        let list = if d.will_break(args) {
            d.group_break(contents)
        } else {
            d.group(contents)
        };
        self.after_callee(d, list)
    }

    /// [`Self::wrap_soft`] without its group — prettier's default tail for a long-curried
    /// call (`isLongCurriedCallExpression`), whose list then breaks with the nearest group
    /// around it, ahead of the outer call's own list.
    #[inline]
    pub(in crate::printer::calls) fn soft_list(self, d: &DocArena, args: DocId) -> DocId {
        self.after_callee(d, self.soft_list_contents(d, args))
    }

    /// `(`, the arguments behind a soft break, a soft break, `)` — the default tail's contents.
    #[inline]
    fn soft_list_contents(self, d: &DocArena, args: DocId) -> DocId {
        d.concat(&[
            self.open,
            d.indent_softline(args),
            d.softline(),
            d.text(")"),
        ])
    }

    /// A single huggable argument: hugs the opening delimiter and drops the `)` to its own
    /// line when the content breaks internally.
    ///
    /// For expressions with natural break points (objects, arrays, ternaries). Under tsv's
    /// hardcoded `trailingComma: 'none'` no trailing comma is added.
    #[inline]
    pub(in crate::printer::calls) fn hug_arg(self, d: &DocArena, arg: DocId) -> DocId {
        self.after_callee(
            d,
            d.group(d.concat(&[self.open, arg, d.softline(), d.text(")")])),
        )
    }

    /// The two-state ladder: inline → expand all.
    ///
    /// Prettier's expand-last shape for a last argument whose own doc expands (a block-bodied
    /// callback, a same-type array/object pair): there is nothing between "everything on one
    /// line" and "every argument on its own", so no hug state sits between them.
    #[inline]
    pub(in crate::printer::calls) fn inline_or_expand_all(
        self,
        d: &DocArena,
        head_parts: &[DocId],
        last_arg_doc: DocId,
        all_args_broken: DocId,
    ) -> DocId {
        self.ladder(
            d,
            &[
                self.inline(d, head_parts, last_arg_doc),
                self.expand_all_state(d, all_args_broken),
            ],
        )
    }

    /// [`Self::inline_or_expand_all`] for a block-bodied callback last argument, with the
    /// [`AssumedParamHug`](super::assumed_hug::AssumedParamHug) states between its two, each where `assumed` has it: the
    /// return-type hug, an ungated inline state over the callback printed with its return
    /// type's first `{` assumed broken, so it is measured to that `{`; then the literal's
    /// state, over the callback printed with its literal assumed expanded, gated on
    /// `last_arg_doc`, the argument as the broken-out state prints it.
    ///
    /// The return-type hug comes first: where the broken-out line cannot hold the literal
    /// flat either, both are admitted, and prettier keeps the literal flat and breaks the
    /// return type (`calls/function_arg_hugged_return_type_long`).
    ///
    /// `params_break_in_hug` adds prettier's hug, whose parameter list may break inside it.
    ///
    /// For a nested literal ([`UnforcedHugDocs`]) the inline state and the return-type hug
    /// print the callback with the literal's expansion unread, and the authored hug follows
    /// them through its own gate.
    #[inline]
    pub(in crate::printer::calls) fn inline_assumed_or_expand_all(
        self,
        d: &DocArena,
        head_parts: &[DocId],
        last_arg_doc: DocId,
        assumed: AssumedHugStates,
        all_args_broken: DocId,
        params_break_in_hug: bool,
    ) -> DocId {
        let hug_doc = assumed
            .nested
            .as_ref()
            .map_or(last_arg_doc, |nested| nested.doc);
        let expand_all = self.expand_all_state(d, all_args_broken);
        // A callback whose parameter list stays breakable in prettier's `lastArg` takes
        // prettier's hug, measured to the list's `(` (see the caller). A callback that WILL
        // break takes it first, as [`Self::inline_hug_or_expand_all`] does; one that may
        // print on one line (an empty body) takes the inline state ahead of it, since the
        // hug's forced break as the FIRST state would open every group around the call.
        let mut states: SmallVec<[DocId; 4]> = SmallVec::new();
        if !params_break_in_hug || !d.will_break(hug_doc) {
            let inline = self.inline(d, head_parts, hug_doc);
            states.push(member_gated_contents(d, &assumed.members, inline));
        }
        if params_break_in_hug {
            states.push(self.hug(d, head_parts, hug_doc));
        }
        let authored = self.inline(d, head_parts, last_arg_doc);
        if let Some(nested) = &assumed.nested {
            states.extend(nested.refused(d, &[authored], expand_all));
        }
        states.extend(member_refused(d, &assumed.members, &[], expand_all));
        if let Some(return_hug) = assumed.return_hug {
            states.push(self.inline(d, head_parts, return_hug));
        }
        if let Some(nested) = &assumed.nested {
            states.push(nested.state(d, nested.doc, authored));
        }
        if let Some(literal) = assumed.literal {
            states.push(literal.state(d, last_arg_doc, self.inline(d, head_parts, literal.doc)));
        }
        states.push(expand_all);
        self.ladder(d, &states)
    }

    /// The three-state ladder for a **different-type** expand-last argument:
    /// inline → hug → expand all.
    ///
    /// - State 0: everything inline — `fn('x', [a, b])`
    /// - State 1: hug — head args inline, the last one expands internally
    ///   (`fn('x', [⏎\ta,⏎\tb⏎])`)
    /// - State 2: every argument on its own line
    ///
    /// The hug wraps `last_arg_doc` in `group_break` (prettier's
    /// `group(lastArg, { shouldBreak: true })`), which is what lets `fits()` answer on the
    /// last argument's *first* line and so select the hug whenever the head plus the opening
    /// bracket fit.
    ///
    /// A last argument that WILL break — a block body with a statement in it, a hardline
    /// from an interior comment, a source-multiline `group_break` — gets prettier's other
    /// ladder, `[breakParent, conditionalGroup([hug, allArgsBrokenOut()])]`: the hug is state
    /// 0 and there is no inline state. Rendered directly the two ladders agree, because such
    /// an argument falls out of the inline state onto the hug anyway. They part where the
    /// call is MEASURED from outside: a member chain's `oneLine` walks a nested conditional
    /// group's first state only, so with the inline state first it read the whole hugged
    /// signature flat and every chain state failed — where prettier's walk enters the hug's
    /// broken group, stops at the parameter list's own softline, and keeps the chain flat
    /// with the parameters breaking inside the hug
    /// (`calls/chained/function_arg_params_break_long`). The *same*-type path, which has no
    /// hug state, screens for the forced break at its own call site.
    #[inline]
    pub(in crate::printer::calls) fn inline_hug_or_expand_all(
        self,
        d: &DocArena,
        head_parts: &[DocId],
        last_arg_doc: DocId,
        all_args_broken: DocId,
    ) -> DocId {
        if d.will_break(last_arg_doc) {
            return self.ladder(
                d,
                &[
                    self.hug(d, head_parts, last_arg_doc),
                    self.expand_all_state(d, all_args_broken),
                ],
            );
        }
        self.ladder(
            d,
            &[
                self.inline(d, head_parts, last_arg_doc),
                self.hug(d, head_parts, last_arg_doc),
                self.expand_all_state(d, all_args_broken),
            ],
        )
    }

    /// One expand-FIRST state: `(first_arg tail)` — [`Self::flat`] pivoted at the other end,
    /// with the argument that may open in the FIRST position and the rest of the list riding
    /// flat behind it.
    #[inline]
    pub(super) fn expand_first_state(
        self,
        d: &DocArena,
        first_arg_doc: DocId,
        tail: DocId,
    ) -> DocId {
        self.flat(d, first_arg_doc, tail)
    }

    /// The expand-FIRST ladder — prettier's `shouldExpandFirstArg` conditional group:
    ///
    /// - State 0: everything inline — `fn(() => {}, 100)`
    /// - State 1: the first argument breaks open and the tail still rides past its close
    ///   (prettier's `group(firstArg, { shouldBreak: true })`) — `fn(function (⏎\ta,⏎\tb⏎) {}, e)`
    /// - State 2: every argument on its own line
    ///
    /// All three are needed. State 1 is not reachable by collapsing the ladder to two:
    /// prettier breaks the first argument's own parameter list before it breaks the
    /// argument list, and a two-state ladder would take the last state there instead.
    /// State 2 is not optional either — without it a first argument with nothing of its
    /// own to break (`() => {}`) holds an over-width line forever, which is the shape this
    /// ladder replaced. `all_args_broken` is that state whole, built through
    /// [`Self::args_only`] so it carries no callee of its own.
    ///
    /// A first argument that already carries a forced break (the usual block body) simply
    /// falls out of state 0 onto state 1, so no pre-check screens for one, and prettier's
    /// own `willBreak(firstArg)` two-state branch reduces to exactly that. The expand-LAST
    /// twin does screen ([`Self::inline_hug_or_expand_all`]) — not because the render
    /// differs, but because a chain measuring the call from outside walks only a nested
    /// ladder's FIRST state, and there the two orderings part. Nothing measures an
    /// expand-first call that way.
    ///
    /// `assumed` is the [`AssumedParamHug`](super::assumed_hug::AssumedParamHug) printing of the first argument, which gates one
    /// more hug state ahead of the last, on `first_arg_doc` and its comma standing for the
    /// broken-out line. `nested` is its printings for a nested literal instead: the two hug
    /// states print it, and the authored hug follows them through its own gate
    /// ([`UnforcedHugDocs`]).
    #[inline]
    pub(super) fn inline_hug_first_or_expand_all(
        self,
        d: &DocArena,
        first_arg_doc: DocId,
        tail: DocId,
        assumed: Option<AssumedHugDoc>,
        nested: Option<UnforcedHugDocs>,
        all_args_broken: DocId,
    ) -> DocId {
        if let Some(nested) = nested {
            let authored_hug = self.expand_first_state(d, d.group_break(first_arg_doc), tail);
            let first_line = d.concat(&[nested.doc, d.text(",")]);
            let mut states: SmallVec<[DocId; 8]> =
                smallvec![self.expand_first_state(d, nested.doc, tail)];
            states.extend(nested.refused(
                d,
                &[
                    self.expand_first_state(d, first_arg_doc, tail),
                    authored_hug,
                ],
                all_args_broken,
            ));
            states.push(self.expand_first_state(d, d.group_break(nested.doc), tail));
            states.push(nested.state(d, first_line, authored_hug));
            states.push(all_args_broken);
            return self.ladder(d, &states);
        }
        let flat = self.expand_first_state(d, first_arg_doc, tail);
        let hug = self.expand_first_state(d, d.group_break(first_arg_doc), tail);
        match assumed {
            Some(assumed) => {
                let assumed_hug = self.expand_first_state(d, d.group_break(assumed.doc), tail);
                let first_line = d.concat(&[first_arg_doc, d.text(",")]);
                self.ladder(
                    d,
                    &[
                        flat,
                        hug,
                        assumed.state(d, first_line, assumed_hug),
                        all_args_broken,
                    ],
                )
            }
            None => self.ladder(d, &[flat, hug, all_args_broken]),
        }
    }

    /// The always-multiline argument layout: `callee(⏎\targs⏎)`, with the
    /// `(`→first-argument gap's same-line comment run injected on the `(` line when there
    /// is one (`fn( // c⏎\targs⏎)`).
    ///
    /// That run is [`emit_first_arg_leading_comments`](crate::printer::calls::arg_comments::emit_first_arg_leading_comments)'s `paren_line` output, and the
    /// reason it obliges a hard break: it ends in a `//` whose `line_suffix` needs a
    /// following break to flush against, and any argument printed onto that line would be
    /// swallowed by the comment.
    ///
    /// The callee stays outside, so a hardline inside it (a multiline array, say) cannot
    /// force the arguments open — the args make their own flat/break decision. The soft
    /// counterpart is [`Self::wrap_soft`]. No trailing comma is emitted
    /// (`trailingComma: 'none'`).
    #[inline]
    pub(super) fn wrap_hard_broken(self, d: &DocArena, paren_line: &[DocId], args: DocId) -> DocId {
        // One flat concat rather than a nest of them: the run is short and fixed, and this
        // layout is reached once per forced-expansion construct.
        let mut parts: DocBuf = DocBuf::new();
        parts.push(self.open);
        parts.extend(paren_line.iter().copied());
        parts.push(d.indent_hardline(args));
        parts.push(d.hardline());
        parts.push(d.text(")"));
        self.after_callee(d, d.concat(&parts))
    }
}
