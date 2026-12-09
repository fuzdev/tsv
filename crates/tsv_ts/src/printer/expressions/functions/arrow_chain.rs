// Curried arrow chains: the chain contexts, the stacked layout and the chain doc builder

use super::{
    ArrowGapGluedHead, HeadForcedChainLead, arrow_token_end, has_leftmost_arrow_body_parens,
    join_arrow_chain_heads, prepend_leading, ternary_body_parens_group, walk_arrow_chain,
};
use crate::ast;
use crate::printer::ArrowChainContext;
use crate::printer::expressions::assignment::{
    is_curried_arrow_chain, is_curried_arrow_chain_that_breaks,
};
use crate::printer::{CommentFilter, CommentSpacing, CommentVec, ParenContext, Printer};
use smallvec::SmallVec;
use tsv_lang::Span;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;
use tsv_lang::doc::{DocBuf, arena::GroupId};

impl<'a> Printer<'a> {
    /// Build a doc with `context` active so the outermost curried arrow chain in
    /// it picks the right flattened layout. The arrow printer consumes the
    /// context at entry (`replace(None)`); restoring the prior value here keeps it
    /// from leaking to a sibling argument / operand / RHS. Mirrors prettier
    /// routing the parent context into `printArrowFunctionSignatures`.
    pub(in crate::printer) fn build_with_arrow_chain_context(
        &self,
        context: ArrowChainContext,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let prev = self.arrow_chain_context.replace(context);
        let doc = build();
        self.arrow_chain_context.set(prev);
        doc
    }

    /// Build a curried chain RHS under [`ArrowChainContext::AssignmentRhs`] and print the
    /// seam's operator→value comment run (`gap` is its window) with it — exactly once,
    /// wherever it belongs:
    ///
    /// - a run glued through to the chain rides INTO it, behind the chain's own
    ///   break-after-operator softline, so it leads the first head on whichever line the
    ///   heads land on. Printed ahead of the chain instead it stays on the operator's line
    ///   while the heads break below (`= /* c */⏎(a) =>`), which the next pass reads as a run
    ///   the author broke after. Where no chain layout consumed it — the chain declined,
    ///   the value froze — the context comes back still holding it and it leads the value;
    /// - a run holding a MULTI-LINE block leads the chain from the operator's line, and the
    ///   chain takes no break after the operator at all: inside the chain's group the
    ///   comment's body would force that break on a chain that fits
    ///   (`const i = /* a⏎b */ (p) => (q) => p;`), so the first head rides the comment's
    ///   closing line and the rest indent under it — prettier's own answer for the shape;
    /// - a run that is not glued through (the author gave part of it a line of its own)
    ///   leads the chain as built.
    pub(in crate::printer) fn build_led_curried_chain_doc(
        &self,
        leading_run: Option<DocId>,
        gap: (u32, u32),
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let d = self.d();
        let unled = ArrowChainContext::AssignmentRhs { leading_run: None };
        let Some(run) = leading_run else {
            return self.build_with_arrow_chain_context(unled, build);
        };
        if self.has_multiline_block_comments_on_page_between(gap.0, gap.1) {
            let doc = self.build_with_arrow_chain_context(ArrowChainContext::None, build);
            return d.concat(&[run, doc]);
        }
        if !self.comment_run_glued_through(gap.0, gap.1) {
            return d.concat(&[run, self.build_with_arrow_chain_context(unled, build)]);
        }
        let prev = self
            .arrow_chain_context
            .replace(ArrowChainContext::AssignmentRhs { leading_run });
        let doc = build();
        match self.arrow_chain_context.replace(prev) {
            ArrowChainContext::AssignmentRhs {
                leading_run: Some(_),
            } => d.concat(&[run, doc]),
            _ => doc,
        }
    }

    /// Whether a curried chain under a seam that has ALREADY broken after its operator and
    /// indented — a comment arm's forced break, or a hang — stacks its heads at the one
    /// indent the comment-free chain gives them ([`ArrowChainContext::AssignmentRhsHung`]).
    ///
    /// Two gaps, the two where prettier has no form to match:
    ///
    /// - a `//` on the OPERATOR's line (`= // c⏎(a) => (b) => …`), where prettier fabricates
    ///   a blank line below the comment and indents the chain twice;
    /// - an indentable block GLUED to the first head, which hangs it
    ///   ([`Printer::indentable_block_leads_value`]) and which prettier likewise indents twice.
    ///
    /// A run the author gave lines of its own above the chain (`=⏎// c⏎(a) => …`,
    /// `= /* c */⏎(a) => …`, and an indentable block with the chain on the line BELOW its
    /// `*/` — the kind does not make an own-line comment anything else) is NOT one: prettier
    /// prints that chain in its default shape —
    /// the heads past the first indented under it — stably, and tsv matches it, which is
    /// the no-context build every such arm already does.
    pub(in crate::printer) fn seam_break_stacks_curried_chain(
        &self,
        value: &ast::Expression,
        gap_start: u32,
    ) -> bool {
        if !is_curried_arrow_chain(self.view, value) {
            return false;
        }
        let value_start = value.span().start;
        self.comments_on_page_between(gap_start, value_start)
            .next()
            // The SOURCE question, never a distance from `gap_start`: a seam's gap may open
            // ahead of its operator (the assignment's, at the target's end), so a line break
            // the author put before the `=` would read as one before the comment.
            .is_some_and(|c| !c.is_block && self.comment_follows_content_on_its_line(c))
            || (self.indentable_block_leads_value(gap_start, value_start)
                && self.comment_run_glued_through(gap_start, value_start))
    }

    /// How the operator→value gap's comment run places a curried chain whose heads force
    /// the break ([`is_curried_arrow_chain_that_breaks`]) — the one reading both
    /// `printAssignment` twins take (`build_declarator_init_doc`,
    /// [`Printer::build_assignment_layout`]), so the declarator, the assignment, the class
    /// field and the object property cannot answer one comment four ways. `gap_start` opens
    /// the gap.
    ///
    /// ⚠️ Every arm is a question about the SOURCE, never about which arm of a cascade ran
    /// first. The declarator reaches its preserved-block arm only past its broke-after and
    /// own-line arms, so there "a multi-line block is in the gap" implied "glued through";
    /// the assignment layout has no such order, and the same test pulled a class
    /// property's OWN-LINE block onto the `=` line with the first head at the member's
    /// indent — idempotent, so no fixed-point fixture saw it.
    pub(in crate::printer) fn head_forced_chain_lead(
        &self,
        value: &ast::Expression,
        gap_start: u32,
    ) -> HeadForcedChainLead {
        let value_start = value.span().start;
        if !self.has_comments_on_page_between(gap_start, value_start)
            || self.seam_break_stacks_curried_chain(value, gap_start)
        {
            HeadForcedChainLead::Stacked
        } else if !self.comment_run_glued_through(gap_start, value_start) {
            HeadForcedChainLead::OwnLineRun
        } else if self.has_multiline_block_comments_on_page_between(gap_start, value_start) {
            HeadForcedChainLead::PreservedBlock
        } else {
            HeadForcedChainLead::Stacked
        }
    }

    /// Build `value`'s doc for a seam that has ALREADY broken after its operator and
    /// indented, under [`ArrowChainContext::AssignmentRhsHung`] where
    /// [`Self::seam_break_stacks_curried_chain`] says the chain stacks, and untouched
    /// otherwise. `gap_start` opens the operator→value gap.
    ///
    /// Every `=` / `:` seam with such an arm asks this, so the declarator, the assignment,
    /// the class field and the object property cannot answer one comment four ways.
    pub(in crate::printer) fn build_hung_value_doc(
        &self,
        value: &ast::Expression,
        gap_start: u32,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        if self.seam_break_stacks_curried_chain(value, gap_start) {
            self.build_with_arrow_chain_context(ArrowChainContext::AssignmentRhsHung, build)
        } else {
            build()
        }
    }

    /// The root doc of an EMBEDDER's assignment value
    /// (`crate::__private::build_assignment_value_expression_doc`, which states the contract): the
    /// assignment-value and call-tail marks, then — where the host leaves the break after its operator to
    /// the value, handing it the operator→value gap that opens at `value_gap_start` — a
    /// curried chain's assignment-RHS shape, printing the gap's run itself.
    ///
    /// The run is placed exactly as `build_assignment_layout`'s fluid chain arm places it:
    /// hoisted whole off the page ([`Self::hoist_owned_value_gap_run`] — a chain that owns
    /// its break is that hoist's second licence), else the gap's emit-axis block run, and
    /// handed to [`Self::build_led_curried_chain_doc`], which puts it behind the chain's
    /// own softline.
    pub(crate) fn build_assignment_value_root_doc(
        &self,
        expression: &ast::Expression,
        value_gap_start: Option<u32>,
    ) -> DocId {
        self.mark_assignment_value(expression);
        self.mark_member_call_tail_operand(expression);
        let build = || self.build_root_expression_doc(expression);
        let Some(gap_start) =
            value_gap_start.filter(|_| is_curried_arrow_chain(self.view, expression))
        else {
            return build();
        };
        let value_start = expression.span().start;
        // The gap's emit-axis block run — what either arm below leads the chain with.
        let emit_run = || {
            self.build_comments_between_filtered_opt(
                gap_start,
                value_start,
                CommentSpacing::Trailing,
                CommentFilter::BlockOnly,
            )
        };
        if is_curried_arrow_chain_that_breaks(self.view, expression) {
            // The host breaks after its operator for such a chain, so the gap's run leads the
            // first head below that break — the declarator's own answer, where the arrow
            // prints the one comment glued to its `(` and the gap prints the rest. The
            // context only makes the arrow printer decline a break of its own.
            let doc = self.build_with_arrow_chain_context(
                ArrowChainContext::AssignmentRhs { leading_run: None },
                build,
            );
            return match emit_run() {
                Some(run) => self.d().concat(&[run, doc]),
                None => doc,
            };
        }
        self.hoist_owned_value_gap_run(gap_start, expression, false, |hoisted| {
            // `or`, never a concat — see [`Printer::hoisted_owned_value_gap_run_opt`]. The
            // emit-axis run is built only where the hoist declined.
            let run = hoisted.or_else(emit_run);
            self.build_led_curried_chain_doc(run, (gap_start, value_start), build)
        })
        .1
    }

    /// The whole `" =" …` right-hand side of an EMBEDDER's assignment seam whose
    /// operator→value gap stacks a curried chain under the break it forces
    /// ([`Self::seam_break_stacks_curried_chain`]: a `//` on the operator's line, an
    /// indentable block leading the value), or `None` where it does not — the host then
    /// keeps its own layout. `crate::__private::build_stacked_curried_chain_rhs_doc` states the
    /// contract.
    ///
    /// The declarator's own arms, in the declarator's order
    /// (`Printer::build_declarator_init_doc`): the broke-after block run, the
    /// comment-forced break ([`Self::build_eq_comment_break_rhs`], which keeps a `//` on the
    /// operator's line), then the indentable hang with the run hoisted out of the value. Each
    /// prints the gap's whole run, so the host prints none of it. `build_suffix` is handed
    /// the value's doc, only on `Some`, and what it returns rides after the value inside
    /// whatever indent the arm opened.
    pub(crate) fn build_stacked_curried_chain_rhs_doc(
        &self,
        expression: &ast::Expression,
        operator_pos: u32,
        build_suffix: impl Fn(DocId) -> DocId,
    ) -> Option<DocId> {
        let gap_start = operator_pos + 1;
        if !self.seam_break_stacks_curried_chain(expression, gap_start) {
            return None;
        }
        let d = self.d();
        self.mark_assignment_value(expression);
        let value_start = expression.span().start;
        let hoisted_run = self.hoisted_owned_value_gap_run_opt(gap_start, expression, false);
        let hung_value = || {
            let value = self.build_hung_value_doc(expression, gap_start, || {
                self.build_gap_value_doc(hoisted_run, expression, || {
                    self.build_root_expression_doc(expression)
                })
            });
            d.concat(&[value, build_suffix(value)])
        };
        let emit_run = self.build_comments_between_filtered_opt(
            gap_start,
            value_start,
            CommentSpacing::Trailing,
            CommentFilter::BlockOnly,
        );
        if emit_run.is_some()
            && let Some(rhs) = self.broke_after_operator_rhs_doc(gap_start, value_start, hung_value)
        {
            return Some(d.concat(&[d.text(" ="), rhs]));
        }
        if let Some(rhs) =
            self.build_eq_comment_break_rhs(operator_pos, value_start, " =", hung_value)
        {
            return Some(rhs);
        }
        let value = hung_value();
        let value = match hoisted_run.or(emit_run) {
            Some(run) => d.concat(&[run, value]),
            None => value,
        };
        Some(d.concat(&[d.text(" ="), hang_after_operator(d, value)]))
    }

    /// Run `build` with [`Printer::in_stacked_arrow_chain`] set to `value`, restoring the
    /// prior value afterward. Mirrors `build_with_arrow_chain_context`: the flag is
    /// per-chain layout state that must not leak to sibling arrows nested inside the
    /// body (callbacks, object-property arrows). The arms that set it to the value
    /// it already holds rely on the restore returning that same value.
    pub(super) fn build_with_stacked_chain(
        &self,
        value: bool,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let prev = self.in_stacked_arrow_chain.replace(value);
        let doc = build();
        self.in_stacked_arrow_chain.set(prev);
        doc
    }

    /// Whether to render an arrow as a flattened curried chain (prettier's
    /// `printArrowFunctionSignatures`): the body must be another arrow, and every comment
    /// must sit in a region [`Printer::build_arrow_chain_doc`] emits
    /// ([`Self::chain_comment_outside_emitted_regions`]). Prettier asks nothing of the
    /// POSITION — `shouldPrintAsChain` is `!expandLastArg && body is arrow` — so a `None`
    /// context (no enclosing chain site: `export default`, `return`, an array element, a
    /// ternary branch, a default parameter, `yield`, `throw`, a cast's operand) takes the
    /// layout too, in prettier's default shape.
    ///
    /// ⚠️ [`crate::printer::arrow_chain_should_break`] — prettier's `shouldBreakChain` — is a **break**
    /// decision, not a refusal, and it is one here in every context but `AssignmentRhs`.
    /// The exception is real rather than stylistic: at an assignment the SITE already owns
    /// the break, `choose_layout` answering the identical question with
    /// `AssignmentLayout::BreakAfterOperator` (`assignment.rs`, `is_curried_arrow_chain_that_breaks`),
    /// whose newline-after-`=` plus indent renders exactly what the chain layout's own
    /// `indent([softline, …])` would — so letting the chain through there would apply the
    /// indent twice. Nothing owns the break in call-argument or binaryish position, which is
    /// why the refusal there simply lost it: the heads stayed flat one indent short of
    /// prettier. Any future site that widens the context set inherits the break arm, not the
    /// refusal, unless it can point at its own owner the way the assignment does.
    ///
    /// The `skip_arrow_chain` term below is **load-bearing**, not a restatement. Prettier's
    /// `expandLastArg` print has no chain layout at all (`printArrowFunction`'s
    /// `shouldPrintAsChain = !args.expandLastArg && …`), and every hug state that reads that
    /// printing builds it through `calls::build_expand_last_arg_doc` — which sets the flag for
    /// an **untyped** chain too, one nothing further down refuses. The context is no backstop:
    /// only an arrow consumes `arrow_chain_context` (`build_arrow_doc_wrapping` takes it), so a
    /// call NESTED in an argument still has the enclosing `CallArgOrBinaryish` ambient while its
    /// own hug states build — `fn0(g1((a) => (b) => (c) => ({ … })))`, where dropping the term
    /// gives the expanded printing a chain layout, whose own heads then break and FIT, hugging a
    /// run prettier breaks out.
    ///
    /// The one `None` that declines is an INNER head of a chain the assignment site
    /// stacked: the context was consumed by the head that declined, and the heads below it
    /// belong to that stacked layout ([`Printer::in_stacked_arrow_chain`]), not to a chain
    /// of their own.
    pub(super) fn should_use_arrow_chain_layout(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
        context: ArrowChainContext,
    ) -> bool {
        if self.skip_arrow_chain.get() {
            return false;
        }
        // Inside a chain the ASSIGNMENT site stacked (its `=` owns the break and the indent),
        // every inner head is built with the consumed `None` context. Those belong to the
        // stacked layout already under way, not to a fresh chain of their own.
        if context == ArrowChainContext::None && self.in_stacked_arrow_chain.get() {
            return false;
        }
        let body_is_arrow = matches!(
            &arrow.body,
            ast::ArrowFunctionBody::Expression(b)
                if matches!(self.view.expr(*b).kind, ast::ExpressionKind::ArrowFunctionExpression(_))
        );
        if !body_is_arrow || self.chain_holds_region_kept_body(arrow) {
            return false;
        }
        if matches!(
            context,
            ArrowChainContext::AssignmentRhs { .. } | ArrowChainContext::AssignmentRhsHung
        ) && crate::printer::arrow_chain_should_break(self.view, arrow)
        {
            return false;
        }
        !self.chain_comment_outside_emitted_regions(arrow, span)
    }

    /// Whether an arrow body down `arrow`'s curried chain prints inside the pair the author
    /// wrote around it, kept by a comma-list owner's region rules
    /// ([`Printer::relational_sibling_pair_is_kept`]): `fn(() => (c => c < d), e > (f, g))`,
    /// `fn(a < b, () => (c => c > (d, e)))`. The chain layout prints every head's body bare,
    /// which between the `<` and the later `>` reads as one generic call, or puts a head's
    /// `=>` past another inside the region, a line tsv's own parse can refuse; so such a chain
    /// takes the ordinary arrow layout, whose body builds through the kept pair.
    fn chain_holds_region_kept_body(&self, arrow: &ast::ArrowFunctionExpression) -> bool {
        if !self.has_relational_sibling_pairs.get() {
            return false;
        }
        let mut current = arrow;
        while let ast::ArrowFunctionBody::Expression(body) = &current.body
            && let &ast::ExpressionKind::ArrowFunctionExpression(inner) =
                &self.view.expr(*body).kind
        {
            if self.relational_sibling_pair_is_kept(self.view.expr(*body)) {
                return true;
            }
            current = self.view.arrow_fn(inner);
        }
        false
    }

    /// Whether the chain holds a comment in a gap [`Printer::build_arrow_chain_doc`] has
    /// no emitter for — the question that decides whether the flattened layout is legal
    /// at all.
    ///
    /// The chain doc's byte range partitions into five region kinds, and it emits three
    /// of them:
    ///
    /// - each head's **signature**, `[head.span.start, arrow_signature_end(head))`, printed
    ///   by [`Self::build_arrow_signature_doc`] — the same region the default arrow layout
    ///   delegates to that builder, [`Self::append_pre_arrow_comments`] owning the complement;
    /// - each inner head's leading **`=>`→body gap**, via [`Self::arrow_gap_leading_run`];
    /// - the **terminal `=>`→body gap**, whose run rides the terminal body glued — but only
    ///   when every comment in it CAN glue ([`Self::terminal_arrow_gap_emitted`]);
    /// - the **terminal body**'s own span, printed by `build_arrow_body_doc` /
    ///   `build_block_statement_doc`.
    ///
    /// The other two are unemitted, so a comment in one is DROPPED — hazard 4 in
    /// `docs/comments.md`, measured rather than assumed: each head's signature→`=>` gap
    /// (`(x) /* c */ =>`), and the terminal body→chain-end region (a stripped grouping
    /// paren's trailing comments, whose retained-paren form is a sanctioned divergence the
    /// default layout owns). ⚠️ **Ownership masks both**: a glued block comment rides
    /// inside its own node's doc, so only a line or own-line comment exposes the loss and a
    /// block-comment repro reports the chain healthy. Those gaps route to the default arrow
    /// layout, which owns them — and at both, that layout already converges with prettier.
    ///
    /// ⚠️ The question is **positional** — comment offsets against span regions — and must
    /// stay that way. A kind or own-line test here would be conditioned on what this very
    /// layout produces (breaking a parameter list is what puts a comment at a line start),
    /// the rake spelled out at
    /// [`Self::range_has_layout_stable_break_forcing_comment`].
    fn chain_comment_outside_emitted_regions(
        &self,
        head: &ast::ArrowFunctionExpression,
        head_span: Span,
    ) -> bool {
        if !self.has_comments_to_emit_between(head_span.start, head_span.end) {
            return false;
        }
        let mut emitted: SmallVec<[(u32, u32); 8]> = SmallVec::new();
        let mut terminal_gap_start = head_span.start;
        let terminal = walk_arrow_chain(
            self.view,
            head,
            head_span,
            |current, current_span, gap_start| {
                emitted.push((
                    current_span.start,
                    self.arrow_signature_end(current, current_span),
                ));
                if let Some(gap_start) = gap_start {
                    emitted.push((gap_start, current_span.start));
                }
                terminal_gap_start = arrow_token_end(current);
            },
        );
        let body = terminal.span(self.view);
        if self.terminal_arrow_gap_emitted(terminal_gap_start, body) {
            emitted.push((terminal_gap_start, body.start));
        }
        // ⚠️ The terminal body's emitted region stops where its DOC stops printing, which is
        // not its span end for a SEQUENCE: the span overshoots the operands by the grouping
        // shell the parser erased from the LAST one, and the chain's `build_arrow_body_doc`
        // takes the float-out builder, which carries a comment there OUT of the pair
        // (`(a) => (b) => (x, (y /* t */))` → `(x, y) /* t */`, and a `//` past the `;`).
        // That region is the retained-paren form's, which only the DEFAULT arrow layout
        // owns ([`Printer::arrow_body_shell_holds_comments`]) — the same reason the
        // body→chain-end region above it is unemitted, one node's span inward.
        let printed_end = match terminal {
            ast::ArrowFunctionBody::Expression(expr) => {
                self.shell_trailing_gap_start(self.view.expr(*expr), head_span.end, None, false)
            }
            ast::ArrowFunctionBody::BlockStatement(_) => body.end,
        };
        emitted.push((body.start, printed_end));

        self.comments_to_emit_between(head_span.start, head_span.end)
            .any(|comment| {
                !emitted
                    .iter()
                    .any(|&(start, end)| comment.span.start >= start && comment.span.end <= end)
            })
    }

    /// Whether [`Printer::build_arrow_chain_doc`] emits the **terminal** `=>`→body gap —
    /// the one gap the chain spans that the inter-head emitter cannot reach, since the
    /// terminal body is not a head.
    ///
    /// The body part answers that gap with the **same emitters** the default arrow layout's
    /// `=>`→body arms use — the glued run, the owned-comment hoist, the broke-after pair, and
    /// the own-line arm's [`Self::push_arrow_gap_tail`] — so every comment in it has a home
    /// and the region is emitted for every authoring but one.
    ///
    /// ⚠️ **The exception is a FROZEN body head**, not a comment kind. An alone-on-line
    /// format-ignore directive in this gap freezes the whole body
    /// ([`Printer::value_head_frozen_span`]), and the frozen slice is built from the
    /// directive's own span by the default layout's own-line arm, which resolves that span
    /// above its cascade. The chain reassembles the body through builders that know nothing
    /// of it, so a freeze here would print the body reformatted and no gate would see it —
    /// the wrong output is its own fixed point. That one gap routes to the default layout,
    /// which owns it.
    ///
    /// ⚠️ **Deciding this by comment KIND is the own-line rake, and it bit.** While the gap's
    /// own-line runs were refused, this layout's own forced broke-after emission
    /// (`=> /* a */⏎/**⏎ * b⏎ */ v`, whose break prettier keeps) *produced* an own-line run on
    /// pass 1, which pass 2 then read as a refusal — one authoring, two layouts, two head
    /// indents, forever. A region this layout emits must be decided by something its own
    /// output cannot manufacture; a freeze is such a thing, an own-line comment is not.
    ///
    /// The gap needs an emitter at all because its comment is invisible on the *emit* axis
    /// exactly when the body's first token OWNS it — a glued block binds to the token after
    /// it, so the author's redundant grouping parens around the body (`=> /* c */ (z)`) hand
    /// the binding to the `(` instead and the same comment, in the same position, reads as
    /// unemitted. Since the shell is stripped on the way out, one pass later the comment is
    /// owned: two forms of one authoring, two passes apart. A redundant paren carries no
    /// authoring signal, so at this gap both format alike.
    fn terminal_arrow_gap_emitted(&self, gap_start: u32, body_span: Span) -> bool {
        self.value_head_frozen_span(gap_start, body_span).is_none()
    }

    /// The leading-comment run for an arrow-adjacent gap that is **already broken** — the
    /// `=>`→body gap in its own-line arms, and a chain's head→head gap — or `None` when the
    /// gap holds nothing to emit.
    ///
    /// One question, one builder, for the three sites that ask it: the block-body own-line
    /// arm, the expression-body own-line arm ([`Self::build_arrow_body_with_comments_doc`],
    /// which hands the run to the body so it lands on the right side of its parens), and the
    /// chain's inter-head gap. All three take `LeadingGlue::Adjacent` — the mode whose extra
    /// glued rule cannot fire, since every comment reaching them is own-line by their
    /// callers' gates — so the difference between them is only what they do with the run,
    /// which is [`prepend_leading`]'s job.
    ///
    /// ⚠️ At the chain's gap, what reaches here is only ever a run needing a line of its own:
    /// a **glued block** there is owned and rides the inner arrow's own doc, claimed by
    /// `prepend_owned_leading_comment_at` a step earlier. That is why the chain layout
    /// printed glued blocks correctly while dropping every line and own-line comment beside
    /// them — the ownership mask on hazard 4 (`docs/comments.md`).
    pub(super) fn arrow_gap_leading_run(&self, start: u32, end: u32) -> Option<DocId> {
        self.build_rhs_comments_opt(start, end)
    }

    /// Emit the `=>`-GLUED head of an arrow gap's comment run — the comments the author
    /// wrote on the `=>`'s own line — and report where the remaining, own-line run resumes.
    ///
    /// This is the `=>` spelling of [§Uniform Forced-Continuation
    /// Indent](../../../../docs/conformance_prettier.md): a `//` runs to end-of-line, so
    /// whatever follows it cannot stay on that line, and tsv keeps the comment where the
    /// author wrote it and drops the tail to the continuation. Every sibling gap already
    /// answers this way through [`Printer::append_keyword_value_line_comments`] (`new`,
    /// `await`, `keyof`, `: T`, and the **function-type** arrow's own `=>`), whose same-line
    /// loop this mirrors — a glued block takes a space, a glued `//` takes the deferred
    /// trailing form and ends the line.
    ///
    /// ⚠️ The *emission* is that emitter's; the **policy around it is not**, so the two are
    /// deliberately not one function. The family emitter glues a same-line block whether or
    /// not a `//` follows it; here a prefix with no `//` in it glues nothing, because a
    /// multiline block the author broke after is a different rule at this gap (below).
    ///
    /// ⚠️ **Anything emitted here owes a HARDLINE below it**, not the soft
    /// [`hang_after_operator`] line: a glued `//` is a `line_suffix`, so a tail that renders
    /// flat behind it is swallowed into the comment — output that does not reparse. The
    /// three `=>`→body sites get that for free from [`Self::push_arrow_gap_tail`], which is
    /// the only way they reach this; the chain's head gap owes it by hand because its break
    /// is a *separator* rather than a hang, and it pays through the same
    /// [`Self::arrow_glued_head_break`].
    ///
    /// Returning the resume position rather than the whole run keeps the own-line half on
    /// its existing route — [`Self::build_arrow_body_with_comments_doc`] hands that run to
    /// the body so it lands on the correct side of the body's parens, which a wholesale
    /// switch to the family emitter would lose.
    fn push_arrow_gap_glued_head(
        &self,
        parts: &mut DocBuf,
        sig_end: u32,
        body_start: u32,
    ) -> Option<ArrowGapGluedHead> {
        let d = self.d();
        // The same-line prefix, and whether it ends in the `//` that makes it one.
        let glued: CommentVec<'_> = self
            .comments_to_emit_between(sig_end, body_start)
            .take_while(|c| self.is_same_line(sig_end, c.span.start))
            .collect();
        // ⚠️ **The rule is the LINE comment's**, not every glued comment's. A `//` runs to
        // end-of-line, so the author could not have put the tail on that line and the
        // comment's position is unambiguous; a **block** the author glued and then broke
        // after is the [§Authored breaks in value
        // position](../../../../docs/conformance_prettier.md) case instead, where the break
        // is the signal and the run hangs own-line under `=>` with the body below it. So a
        // same-line prefix with no `//` in it glues nothing and leaves the gap to the
        // caller's existing route (`arrow/body_comment`'s `unformatted_inline` is the pin).
        if glued.last().is_none_or(|c| c.is_block) {
            return None;
        }
        let mut resume = sig_end;
        for comment in &glued {
            if comment.is_block {
                parts.push(d.text(" "));
                parts.push(self.build_comment_doc(comment));
            } else {
                parts.push(self.build_trailing_line_comment_doc(comment));
            }
            resume = comment.span.end;
        }
        // The `//` ended the `=>` line, so the rest of the run is own-line by construction.
        // An author blank below it has no other emitter — the break below is the next thing
        // out — so it is measured here, stepping over any comment in the gap (the in-source
        // axis).
        let next = self.blank_scan_end(resume, body_start);
        Some(ArrowGapGluedHead {
            resume,
            blank_below: self.has_blank_line_between_strict(resume, next),
        })
    }

    /// The forced break a glued comment head owes below itself, carrying an author blank
    /// that survived it. One spelling for the two shapes that need it — the `=>`→body
    /// continuation and the chain's head→head separator — so the blank cannot be honored at
    /// one and dropped at the other.
    fn arrow_glued_head_break(&self, head: &ArrowGapGluedHead) -> DocId {
        let d = self.d();
        if head.blank_below {
            d.concat(&[d.literalline(), d.hardline()])
        } else {
            d.hardline()
        }
    }

    /// Emit an arrow's `=>`→body gap and the tail below it: the author's glued comment head
    /// keeps the `=>` line, and the tail hangs under it.
    ///
    /// **The single route for all three `=>`→body sites** (expression body, block body, and
    /// the retained-paren arm), and the reason none of them can get the break wrong: a glued
    /// head forces a hardline continuation, an unglued gap keeps the soft
    /// [`hang_after_operator`] the uncommented arrow has always used, and the choice is made
    /// here rather than restated at each. `build_tail` receives the position the own-line
    /// half of the run resumes at, which is all the three sites differ by.
    pub(super) fn push_arrow_gap_tail(
        &self,
        parts: &mut DocBuf,
        sig_end: u32,
        body_start: u32,
        build_tail: impl FnOnce(u32) -> DocId,
    ) {
        let d = self.d();
        let head = self.push_arrow_gap_glued_head(parts, sig_end, body_start);
        let tail = build_tail(head.as_ref().map_or(sig_end, |h| h.resume));
        parts.push(match head {
            Some(head) => d.indent(d.concat(&[self.arrow_glued_head_break(&head), tail])),
            None => hang_after_operator(d, tail),
        });
    }

    /// Build a flattened curried arrow chain: the signature heads
    /// (`(a) => (b) => …`) form a breakable keyed group ([`GroupId`]),
    /// so they stay on one line when they fit and break otherwise. The terminal
    /// arrow's `=>` is emitted after the group so the body hugs the last head; a
    /// hugging body (object/array/template/block) stays inline, others hang on
    /// the next line.
    ///
    /// Mirrors prettier's `printArrowFunction`. The heads' shape depends on the
    /// parent context (`printArrowFunctionSignatures` branches):
    /// - `AssignmentRhs`: all heads join in one group indented one level after
    ///   `=` (the leading softline is the break-after-`=`); when they break, each
    ///   head shares the same indent. The break-after-`=` decision is supplied by
    ///   the enclosing fluid assignment layout (`choose_layout` routes untyped
    ///   chains to `Fluid`).
    /// - `CallArgOrBinaryish`: progressive indent — the first head stays on the
    ///   line, the rest indent one level (`group([sig0, " =>", indent([line,
    ///   join([" =>", line], rest)])])`).
    /// - `None`: prettier's default branch, `group(indent(join([" =>", line], sigs)))` —
    ///   which renders exactly as the progressive shape does (the first head is already on
    ///   the line, so the indent reaches only the rest), and so shares its arm.
    /// - `Callee`: the joined heads at one shared indent inside the callee's own parens,
    ///   which open onto their own lines when the chain breaks.
    pub(super) fn build_arrow_chain_doc(
        &self,
        head: &ast::ArrowFunctionExpression,
        span: Span,
        context: ArrowChainContext,
    ) -> DocId {
        let d = self.d();

        // Collect each head's signature, in the walk the legality predicate shares.
        let mut sig_docs: DocBuf = DocBuf::new();
        // The separator tail for the gap BEFORE each head past the first — a bare `line`,
        // or that gap's `=>`-glued comment run plus the forced break it owes. Indexed
        // against `sig_docs` one behind: `gap_tails[i]` sits between head `i` and head
        // `i + 1`.
        let mut gap_tails: DocBuf = DocBuf::new();
        // Where the TERMINAL `=>`→body gap opens. The walk hands each head the gap before
        // it; the last head's own `=>` closes the one before the body, which no head
        // consumes — so it is tracked here and emitted by the body part below.
        let mut terminal_gap_start = span.start;
        // The LAST head — the arrow the terminal body belongs to. The hug arm below hands it
        // to the single arrow's own emitter, which asks the arrow-shaped questions
        // ([`Self::arrow_gap_broke_after_run`]: the hug test, the retained-paren gate and the
        // `=>`→body freeze) of exactly the arrow whose `=>` opens the terminal gap.
        let mut terminal_arrow = (head, span);
        let terminal =
            walk_arrow_chain(self.view, head, span, |current, current_span, gap_start| {
                // Each signature is its own group so its params break independently of
                // the chain (prettier wraps each `printArrowFunctionSignature` in a
                // group): when the heads break onto separate lines, the params stay
                // flat unless a single signature genuinely overflows.
                let sig = d.group(self.build_arrow_signature_doc(current, current_span));
                // An INNER arrow is built from its signature here and never routed through
                // `build_expression_doc`, so this is the only place its owned leading comment
                // can be claimed — otherwise it is dropped. The head is not: this whole chain
                // doc is what `build_expression_doc` wraps, and it claims the head's comment
                // there, so claiming it again here would print it twice. The head's leading
                // gap is the enclosing site's for the same reason, which is what `gap_start`
                // being `None` there says.
                let sig = match gap_start {
                    None => sig,
                    Some(gap_start) => {
                        let sig = self.prepend_owned_leading_comment_at(current_span.start, sig);
                        // The head gap answers the `=>`-glued question exactly as the body gap
                        // does; what differs is only where the run can go. Here the `=>` lives
                        // in the SEPARATOR between two heads, so a glued run rides the gap tail
                        // rather than the following signature — and takes the separator's line
                        // with it, since a `//` is a `line_suffix` and the head behind it must
                        // not render flat onto the comment's line.
                        let mut glued: DocBuf = DocBuf::new();
                        let head = self.push_arrow_gap_glued_head(
                            &mut glued,
                            gap_start,
                            current_span.start,
                        );
                        let resume = head.as_ref().map_or(gap_start, |h| h.resume);
                        gap_tails.push(match head {
                            Some(head) => {
                                glued.push(self.arrow_glued_head_break(&head));
                                d.concat(&glued)
                            }
                            None => d.line(),
                        });
                        prepend_leading(
                            d,
                            self.arrow_gap_leading_run(resume, current_span.start),
                            sig,
                        )
                    }
                };
                sig_docs.push(sig);
                terminal_gap_start = arrow_token_end(current);
                terminal_arrow = (current, current_span);
            });

        // Prettier's `shouldBreakChain` — a head carrying a return type with params, type
        // parameters, or a non-identifier parameter puts every head on its own line however
        // short the chain is, and (below) denies the ternary terminal its same-line parens.
        // Provably `false` under `AssignmentRhs`, where such a chain never reaches this
        // builder at all — see `should_use_arrow_chain_layout`.
        let should_break_chain = crate::printer::arrow_chain_should_break(self.view, head);

        // The heads group is keyed — its own instance, so a chain nested in a parameter
        // default or in the body never answers for this one; its shape depends on
        // the parent context. Either way the terminal `=>` + body are emitted
        // after the group (below), and `indent_if_break` ties the body's indent
        // to this group's break decision. The hung assignment shape is the one arm
        // nothing reads (no body indent, no callee `)`), so it alone is unkeyed.
        let keyed = |id: GroupId| (id.doc(), Some(id));
        let (heads, heads_id) = match context {
            // Assignment-RHS: the inner group joins ALL heads with ` =>` + line so
            // they stay on one line when they fit and each drop to their own line
            // otherwise; the outer group wraps `indent([softline, inner])`, so
            // when the chain doesn't fit on the `=` line its leading softline
            // breaks (newline after `=`) and indents the heads one level. The
            // enclosing fluid assignment marker stays flat — the break-after-`=`
            // is this softline.
            ArrowChainContext::AssignmentRhs { leading_run } => {
                let inner = d.group(join_arrow_chain_heads(d, &sig_docs, &gap_tails));
                let led = match leading_run {
                    Some(run) => d.concat(&[d.softline(), run, inner]),
                    None => d.concat(&[d.softline(), inner]),
                };
                keyed(d.group_with_id(d.indent(led)))
            }
            // The assignment shape under a seam that already broke and indented: the
            // joined heads alone. The body below takes no `indent_if_break` either — it
            // already stands inside the seam's indent with the heads.
            ArrowChainContext::AssignmentRhsHung => (
                d.group(join_arrow_chain_heads(d, &sig_docs, &gap_tails)),
                None,
            ),
            // Callee: the assignment shape's joined heads under one indent, behind a
            // leading softline that opens the callee's parens — prettier's
            // `group(indent([softline, group(join(heads), {shouldBreak})]), {shouldBreak:
            // !shouldPutBodyOnSameLine})`. The closing softline is emitted after the body
            // (below), keyed on this same group.
            ArrowChainContext::Callee => {
                let joined = join_arrow_chain_heads(d, &sig_docs, &gap_tails);
                let inner = if should_break_chain {
                    d.group_break(joined)
                } else {
                    d.group(joined)
                };
                keyed(d.group_with_id_break(
                    d.indent(d.concat(&[d.softline(), inner])),
                    !self.arrow_chain_body_stays_on_head_line(
                        terminal,
                        terminal_gap_start,
                        should_break_chain,
                    ),
                ))
            }
            // Call-arg/binaryish: progressive indent. The first head stays on the
            // current line; the rest indent one level and each drop to their own
            // line when the group breaks. Mirrors prettier's
            // `group([sig0, " =>", indent([line, join([" =>", line], rest)])])`.
            // `None` — prettier's default `group(indent(join(heads)))` — renders the
            // same: the first head already sits on the line, so the indent reaches only
            // the rest.
            ArrowChainContext::CallArgOrBinaryish | ArrowChainContext::None => {
                // `split_first` is always `Some` here — a curried chain has ≥2
                // heads — but matching avoids a panic path; the `None` arm falls
                // back to the assignment-style joined group.
                let heads_doc = match sig_docs.split_first() {
                    Some((&sig0, rest)) => {
                        // The first gap's tail is emitted here rather than by the join —
                        // it is the one that carries the indent — so the join sees the
                        // tails from the second gap on.
                        let first_tail = gap_tails.first().copied().unwrap_or_else(|| d.line());
                        let rest_joined =
                            join_arrow_chain_heads(d, rest, gap_tails.get(1..).unwrap_or(&[]));
                        d.concat(&[
                            sig0,
                            d.text(" =>"),
                            d.indent(d.concat(&[first_tail, rest_joined])),
                        ])
                    }
                    None => join_arrow_chain_heads(d, &sig_docs, &gap_tails),
                };
                // Prettier's `shouldBreak: shouldBreakChain` on the same group. Only this
                // arm passes it: `AssignmentRhs` never sees a triggering chain (see
                // `should_use_arrow_chain_layout`, where the assignment site owns the break).
                keyed(d.group_with_id_break(heads_doc, should_break_chain))
            }
        };

        // The terminal body (`=> body`) is wrapped in `indent_if_break` keyed on
        // the heads group: when the heads broke onto their own indented lines, the
        // body sits at the heads' indent level too (so a block/object body's own
        // content lands one level deeper); when the heads stayed on the `=` line,
        // the body keeps the base indent. Mirrors prettier's
        // `indentIfBreak(bodyDoc, { groupId: chainGroupId })`.
        // ⚠️ **The terminal `=>`→body gap is answered by the SAME emitters the default arrow
        // layout's `=>`→body arms use**, so the gap and body print as they would on a single
        // arrow with the same gap and body — modulo this layout's own head indent, which is
        // the only thing it owns. Every body kind routes there: a BLOCK body hands the whole
        // gap to [`Self::build_arrow_block_body`] and a HUG-eligible one to
        // [`Self::arrow_hug_body_doc`], the two arms the single arrow prints through; the
        // ternary and normal-expression arms below reassemble the body (they own the chain's
        // hanging `line`) and so ask the gap's questions themselves, one emitter each: a
        // glued run rides the body glued ([`Printer::build_rhs_comments_glued_opt`]), a
        // MULTI-LINE block the body owns is hoisted out of its group
        // ([`Printer::hoisted_owned_value_gap_run_opt`]), and a run the author BROKE AFTER
        // takes the `=` seams' broke-after pair ([`Printer::value_gap_soft_broke_after_run`])
        // — forced onto its own line when the break is paid for
        // ([`Printer::broke_after_run_break_is_forced`]: the body's doc breaks, or the run
        // holds a multi-line block), collapsed to the glued bytes when it is not. Deciding
        // chain-vs-default by predicting that machinery instead is what traded cells between
        // the two layouts on every pass; the only gap still refused the layout is a FROZEN
        // body head ([`Self::terminal_arrow_gap_emitted`]).
        //
        // ⚠️ **Mirroring an arm rather than calling it is what drifts.** The hug arm was a
        // copy of the default's, and its fallback took the SOFT broke-after run where the
        // original takes the glued one, so the run's own forced break landed inside
        // `concat([" ", …])` — no group, no indent — and printed flush at column 0. The block
        // arm was a copy of the glued half alone, so an own-line run welded onto the `=>`
        // line and un-indented the `{`. Both are one call now.
        //
        // ⚠️ **The terminal `=>`→body gap is a VALUE gap, and this is its eighth route into
        // it**, so it owes the same hoist every other value gap reads
        // ([`Printer::hoisted_owned_value_gap_run_opt`]; the default arrow layout asks it in
        // [`Self::build_arrow_expression_body`]). A MULTI-LINE block the body's first token
        // OWNS travels INSIDE the body's doc, where its reprinted `MultilineText` force-breaks
        // the body's own group and a chain body prettier keeps flat explodes. The emit-axis
        // run below cannot see that comment by definition, which is why reading it alone made
        // the layout turn on OWNERSHIP: with the author's redundant parens around the body the
        // comment binds to the `(` instead, the emit axis sees it, the body stays flat — and
        // the next pass, the shell stripped, reaches the owned form and breaks.
        //
        // `or`, never a concat — the hoisted run is this same gap read on the wider (on-page)
        // axis, so emitting both prints every un-owned comment in it twice. A block body owns
        // nothing (ownership is an `Expression` property), so it asks no hoist.
        //
        // ⚠️ Declined for an INJECTED body, the default layout's guard and for its reason: a
        // call printer that pre-built the body doc elsewhere ([`Printer::with_arrow_body_inject`])
        // built it without this suppression, so the comment is already inside it and hoisting
        // would print it twice. The chain reaches that state through an object / array terminal
        // a single-argument hug pre-builds (`prebuild_expand_last_obj_array_body`), which the
        // walk above lands on exactly like any other terminal.
        let body_part = match terminal {
            ast::ArrowFunctionBody::Expression(expr) => {
                let hoisted_run = self
                    .arrow_body_inject
                    .get()
                    .is_none_or(|(span, _)| span != self.view.expr(*expr).span().start)
                    .then(|| {
                        self.hoisted_owned_value_gap_run_opt(
                            terminal_gap_start,
                            self.view.expr(*expr),
                            self.needs_parens(self.view.expr(*expr), ParenContext::ArrowBody),
                        )
                    })
                    .flatten();
                // The glued-or-hoisted run, and — when the author BROKE AFTER it — the run
                // read as the `=` seams read it. Disjoint by construction: the hoist fires
                // only on a run glued through to the body, this one only on a run that is
                // not.
                let glued_run = hoisted_run.or_else(|| {
                    self.build_rhs_comments_glued_opt(
                        terminal_gap_start,
                        self.view.expr(*expr).span().start,
                    )
                });
                let broke_run: Option<CommentVec<'a>> = self.value_gap_soft_broke_after_run(
                    terminal_gap_start,
                    self.view.expr(*expr).span().start,
                );
                // The run as the reassembling arms take it: the SOFT broke-after form when
                // the author broke after it — the run plus its newline-after `line`, which
                // collapses to the glued bytes flat and holds its own line when this layout's
                // group breaks — else the glued run. The forced half is a shape, not a
                // separator, so each arm asks for it once it holds the body doc that decides
                // it. ⚠️ The hug arm does NOT take this form: its own layout has no group
                // around the gap, so a soft `line` there renders as a bare break at column 0.
                let terminal_run = match &broke_run {
                    Some(run) => {
                        let mut run_parts = DocBuf::new();
                        self.push_leading_run_with_soft_line(&mut run_parts, run);
                        Some(d.concat(&run_parts))
                    }
                    None => glued_run,
                };
                // ⚠️ Every arm that reassembles the body builds it under the hoist's paired
                // suppression, or the hoisted comment is printed twice — the emit and the
                // suppression are one call (`docs/comments.md` §Owned comments).
                let build_body = |build: &dyn Fn() -> DocId| -> DocId {
                    self.build_value_under_hoist(hoisted_run, self.view.expr(*expr), build)
                };
                if self.has_own_line_post_arrow_comment(
                    terminal_gap_start,
                    self.view.expr(*expr).span().start,
                ) {
                    // A `//`, or a block the author gave a line of its own: the gap breaks,
                    // and it breaks through the default layout's own-line arm — the run the
                    // author GLUED to `=>` keeps that line, the rest resumes below
                    // ([`Self::push_arrow_gap_tail`]). A frozen head never reaches here
                    // ([`Self::terminal_arrow_gap_emitted`]), so the builder's `frozen` is
                    // `None` by construction.
                    let mut gap_parts = DocBuf::new();
                    self.push_arrow_gap_tail(
                        &mut gap_parts,
                        terminal_gap_start,
                        self.view.expr(*expr).span().start,
                        |resume| {
                            build_body(&|| {
                                self.build_arrow_body_with_comments_doc(
                                    self.view.expr(*expr),
                                    resume,
                                    self.view.expr(*expr).span().start,
                                    None,
                                )
                            })
                        },
                    );
                    d.concat(&gap_parts)
                } else if self.arrow_body_hugs(self.view.expr(*expr)) {
                    // Object/array/template/sequence body: hugs the last head, supplies its
                    // own internal indent, and does so however the chain broke — through the
                    // single arrow's own hug arm, so the two cannot part on it. The arrow it
                    // is asked about is the LAST head, whose `=>` opens this gap.
                    let (arrow, arrow_span) = terminal_arrow;
                    self.arrow_hug_body_doc(
                        arrow,
                        arrow_span,
                        terminal_gap_start,
                        self.view.expr(*expr),
                        hoisted_run,
                        glued_run,
                    )
                } else if self.arrow_body_takes_ternary_pair(self.view.expr(*expr))
                    && !should_break_chain
                {
                    // Ternary body: parens when inline, none when broken
                    // (prettier's shouldAddParensIfNotBreak). ⚠️ Prettier gates this
                    // disjunct of `shouldPutBodyOnSameLine` on `!shouldBreakChain`, and
                    // alone among the three — a sequence (`shouldAlwaysAddParens`) and a
                    // hugging body (`mayBreakAfterShortPrefix`) both keep the `=>` line
                    // whatever the chain does. The reason is that this arm's parens exist
                    // only to hold the ternary on ONE line, and a force-broken chain has
                    // already given up on that: the heads are stacked, so the body hangs
                    // bare beneath the last one (`() =>⏎  test ? 1 : 2`) rather than
                    // rendering a delimiter for a rendering that no longer happens.
                    // The run rides INSIDE these layout parens — the side
                    // `build_arrow_body_doc_with_leading` picks for a ternary — so the two
                    // renderings cannot disagree about what the comment leads, and a run
                    // that breaks takes the paren-less arm with the body.
                    //
                    // A run whose break is FORCED takes the break-after-operator form and
                    // the ternary hangs paren-less below it, exactly as the default
                    // layout's ternary arm prints the same gap — including its claim: a
                    // multi-line comment the body owns prints OUTSIDE the ternary's own
                    // group, or its hard break explodes a ternary prettier keeps flat
                    // ([`Printer::build_value_with_outermost_owned_comment`]).
                    let raw_body = build_body(&|| {
                        self.build_expression_doc_claiming_outermost(self.view.expr(*expr))
                    });
                    match broke_run
                        .as_ref()
                        .filter(|run| self.broke_after_run_break_is_forced(run, raw_body))
                    {
                        Some(run) => self.break_after_operator_run_doc(
                            run,
                            self.view.expr(*expr).span().start,
                            raw_body,
                        ),
                        None => {
                            let body_doc = prepend_leading(d, terminal_run, raw_body);
                            if d.will_break(body_doc) {
                                // No own group — the body's line is governed by the outer
                                // chain group below (prettier's `indent([line, bodyDoc])`).
                                d.indent_line(body_doc)
                            } else {
                                d.concat(&[d.text(" "), ternary_body_parens_group(d, body_doc)])
                            }
                        }
                    }
                } else {
                    // Other expression body: hang on the next line when the chain
                    // breaks. No own group — the body's `line` is governed by the
                    // outer chain group below, so the body hangs whenever the heads
                    // break (matching prettier's `indent([line, bodyDoc])` inside
                    // the outer `group([…])`), not on an independent fit check.
                    //
                    // A run whose break is FORCED takes the break-after-operator form, the
                    // default layout's normal-expression arm over the same gap — its own
                    // hardline, so it carries the break rather than reading this layout's
                    // group.
                    let forced = broke_run.as_ref().and_then(|run| {
                        let body_doc =
                            build_body(&|| self.build_arrow_body_doc(self.view.expr(*expr)));
                        self.broke_after_run_break_is_forced(run, body_doc)
                            .then(|| {
                                self.break_after_operator_run_doc(
                                    run,
                                    self.view.expr(*expr).span().start,
                                    body_doc,
                                )
                            })
                    });
                    match forced {
                        Some(doc) => doc,
                        None => d.indent_line(build_body(&|| {
                            self.build_arrow_body_doc_with_leading(
                                self.view.expr(*expr),
                                terminal_run,
                            )
                        })),
                    }
                }
            }
            // A BLOCK body hands the whole gap to the single arrow's own block-body arm —
            // the freeze, the own-line route ([`Self::push_arrow_gap_tail`], whose `//` keeps
            // its line and drops the `{` below it) and the glued-comment route, all in one
            // call. Read on its own the gap looked glue-only, and the glued half copied here
            // welded an own-line run onto the `=>` line with the `{` left flush behind it.
            ast::ArrowFunctionBody::BlockStatement(block) => {
                let mut block_parts = DocBuf::new();
                self.build_arrow_block_body(&mut block_parts, block, terminal_gap_start);
                d.concat(&block_parts)
            }
        };

        // Outer group, mirroring prettier's `printArrowFunction` return
        // (`group([group(signaturesDoc, {id}), " =>", indentIfBreak(bodyDoc)])`).
        // The body's hanging `line` is governed by THIS group, so a non-hugging
        // body hangs whenever the chain doesn't fit — even when the body itself is
        // short — while the nested heads group makes its own break decision.
        // A callee's parens close on their own line when the heads broke — prettier's
        // `ifBreak(softline, "", { groupId: chainGroupId })`.
        let close = match heads_id {
            Some(id) if context == ArrowChainContext::Callee => {
                d.if_break_with_id(d.softline(), d.empty(), id)
            }
            _ => d.empty(),
        };
        let body_part = match heads_id {
            Some(id) => d.indent_if_break(body_part, id),
            None => body_part,
        };
        d.group(d.concat(&[heads, d.text(" =>"), body_part, close]))
    }

    /// Prettier's `shouldPutBodyOnSameLine` for a chain's terminal body, as
    /// [`Self::build_arrow_chain_doc`]'s body arms answer it: a block, a hugging body
    /// ([`Self::arrow_body_hugs`]) and — unless the chain is force-broken — a ternary keep
    /// the last head's line; an own-line comment in the `=>`→body gap denies all of them.
    ///
    /// Read by the callee shape alone, where a body that must hang forces the callee's
    /// parens open.
    fn arrow_chain_body_stays_on_head_line(
        &self,
        terminal: &ast::ArrowFunctionBody,
        terminal_gap_start: u32,
        should_break_chain: bool,
    ) -> bool {
        let body_start = terminal.span(self.view).start;
        if self.has_own_line_post_arrow_comment(terminal_gap_start, body_start) {
            return false;
        }
        match terminal {
            ast::ArrowFunctionBody::BlockStatement(_) => true,
            ast::ArrowFunctionBody::Expression(expr) => {
                self.arrow_body_hugs(self.view.expr(*expr))
                    // A conditional body a comma-list region leaves bare stays on the
                    // head line too: the line is the one the pair would have held it on.
                    || (!should_break_chain
                        && matches!(
                            self.view.expr(*expr).kind,
                            ast::ExpressionKind::ConditionalExpression(_)
                        )
                        && !has_leftmost_arrow_body_parens(self.view, self.view.expr(*expr)))
            }
        }
    }
}
