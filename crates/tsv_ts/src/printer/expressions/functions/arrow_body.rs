// Arrow bodies: the wrapping builder, the expression and block bodies, and the gap comments

use super::{
    arrow_body_always_hugs, arrow_body_is_its_own_leftmost_pair, arrow_token_end,
    leftmost_arrow_body_parens_span, prepend_leading, ternary_body_parens_group,
    ternary_body_parens_group_spaced,
};
use crate::ast;
use crate::printer::ArrowChainContext;
use crate::printer::expressions::operators::SeqLayout;
use crate::printer::{CommentVec, ParenContext, Printer};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// Print an arrow function expression using doc-based formatting with width-aware wrapping.
    ///
    /// Prettier behavior for arrow functions:
    /// Build a Doc for an arrow function with width-aware wrapping.
    ///
    /// Prettier's algorithm (from arrow-function.js and function-parameters.js):
    /// 1. Type params are wrapped in their OWN group - they break independently
    /// 2. Function params are NOT in their own group - just softlines
    /// 3. The whole signature (type params group + params + return type) is wrapped in a group
    /// 4. When the signature group breaks, params break but type params may stay flat
    ///
    /// Structure:
    /// ```text
    /// group([
    ///     group(type_params),  // inner group - breaks independently
    ///     "(", indent([softline, params...]), ifBreak(","), softline, ")",
    ///     return_type,
    ///     " =>"
    /// ])
    /// " " + body
    /// ```
    pub(super) fn build_arrow_doc_wrapping(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> DocId {
        // Consume the chain context (set by the enclosing assignment / call-arg /
        // binary-operand printer) so only the outermost chain arrow uses it;
        // nested arrows in the chain reset to the default layout.
        let chain_context = self.arrow_chain_context.replace(ArrowChainContext::None);
        if self.should_use_arrow_chain_layout(arrow, span, chain_context) {
            return self.build_arrow_chain_doc(arrow, span, chain_context);
        }
        // A leading run the seam handed in goes back to it: only the chain layout has a
        // softline to put it behind ([`Self::build_led_curried_chain_doc`]).
        if matches!(
            chain_context,
            ArrowChainContext::AssignmentRhs {
                leading_run: Some(_)
            }
        ) {
            self.arrow_chain_context.set(chain_context);
        }

        let d = self.d();
        let mut parts = DocBuf::new();

        // The `=>` token position (parser-recorded) distinguishes:
        // - Comments between the signature and `=>` → print BEFORE `=>`
        // - Comments between `=>` and body → print AFTER `=>`
        let arrow_end = arrow_token_end(arrow);

        // Build the signature (async + type params + params + return type) via the
        // shared builder, then append any comment between the signature and `=>`
        // (`(x) /* c */ =>`) — the seam the call-argument states share.
        //
        // The stacked-chain flag describes this arrow's place in its chain — the BODY build
        // below reads it — and says nothing about an arrow nested in the signature (a default
        // parameter's own curried chain), so the signature is built with it cleared.
        let sig_doc = self.build_with_stacked_chain(false, || {
            self.append_pre_arrow_comments(arrow, span, self.build_arrow_signature_doc(arrow, span))
        });

        // Wrap entire signature in a group. In expand-last-arg context, render the
        // signature flat (remove_lines) so the params can't break — prettier's
        // `expandLastArg` path prints params with `removeLines`, which is what lets a
        // force-broken arrow keep its destructuring param inline and fall through to
        // the all-args-broken-out layout instead of shattering the param.
        // An empty list is not flattened when it holds a comment: prettier returns an empty
        // list ahead of its `removeLines`, so a dangling `//` keeps its own line.
        let flat_params = self.expand_last_arg_flat_params.get();
        if flat_params && !self.arrow_empty_params_hold_comments(arrow) {
            parts.push(d.remove_lines(sig_doc));
        } else {
            parts.push(d.group(sig_doc));
        }

        // " =>" outside the sig group so fits() look-ahead sees it as text
        // consuming remaining width. When sig + " =>" = print_width, the " =>"
        // leaves remaining=0 for the body — ternary body's " " text then
        // pushes to -1 and forces the sig group to break params.
        parts.push(d.text(" =>"));

        // Body: expression bodies can break to a new line with indent; block bodies
        // stay hugged to `=>`.
        //
        // ⚠️ This is where `expand_last_arg_flat_params` STOPS. Prettier hands
        // `expandLastArg` to exactly one nested print — `bodyDoc = print("body", args)`
        // (`print/arrow-function.js`) — so it reaches the hugged argument and then travels
        // only down an ARROW-BODY spine (`shouldPrintAsChain` is false under the flag, so
        // each head prints its body with the same `args` and the run of signatures all take
        // `removeLines`). Every other body kind receives the flag and ignores it: the object
        // / array / ternary printers pass no `args` to their own children, so an arrow nested
        // inside the hugged body keeps its break points. tsv spells the flag as ambient
        // `Printer` state, so without this clear it survived the whole descent and
        // `remove_lines`ed such an arrow's parameters — printing a 101-column line where
        // prettier shatters the destructuring param
        // (`calls/chained/expand_last_nested_arrow_params_long`). The signature above is
        // built with the flag still set, which is what keeps prettier's `removeLines` over
        // the argument's OWN parameters — including anything nested in a parameter default,
        // where prettier's doc-level transform strips lines too.
        let body_is_arrow = matches!(
            &arrow.body,
            ast::ArrowFunctionBody::Expression(expr)
                if matches!(self.view.expr(*expr).kind, ast::ExpressionKind::ArrowFunctionExpression(_))
        );
        let restore_flat = flat_params && !body_is_arrow;
        if restore_flat {
            self.expand_last_arg_flat_params.set(false);
        }
        match &arrow.body {
            ast::ArrowFunctionBody::Expression(expr) => {
                self.build_arrow_expression_body(
                    &mut parts,
                    self.view.expr(*expr),
                    arrow,
                    span,
                    arrow_end,
                );
            }
            ast::ArrowFunctionBody::BlockStatement(block) => {
                self.build_arrow_block_body(&mut parts, block, arrow_end);
            }
        }
        if restore_flat {
            self.expand_last_arg_flat_params.set(true);
        }

        d.concat(&parts)
    }

    /// Whether the grouping shell the parser stripped from an arrow BODY holds a comment —
    /// the gate on the retained-paren arm of [`Self::build_arrow_expression_body`].
    ///
    /// Not `has_trailing_paren_comments(body.span().end, …)`, and the difference is one node
    /// kind: a SEQUENCE's span overshoots its operands by the shell the parser erased from
    /// the LAST one, so a comment written there sits *behind* that start and the gate reads
    /// the gap as empty. [`Printer::shell_trailing_gap_start`] is the one statement of where
    /// a shell's trailing gap opens, and an arrow body is a value position exactly like the
    /// declarator's and the `return` argument's: the comment belongs inside the pair the
    /// sequence prints (prettier #19263), not floated out past it by the statement default
    /// (`() => (x, (y /* t */))`, whose float landed the comment after the `)` and, for a
    /// `//`, past the statement's `;` as well).
    ///
    /// ⚠️ **Two askers, one predicate — and the second asker cannot currently reach the
    /// widened reading.** The body arm asks it to take the retained-paren route; the hug
    /// arm's geometry probe asks it as a *precondition* — "this body took that route, so
    /// the hug ladder is not in play" ([`Self::arrow_gap_broke_after_run`]). A sequence
    /// body does HUG (`arrow_body_always_hugs`), so the probe's own hug test admits it,
    /// but no sequence body with a comment in that shell survives to be asked: the in-file
    /// caller sits BELOW the retained-paren early return, which asks this same predicate
    /// and has already returned when it is true, and the call-side caller is reached only
    /// past `could_expand_arrow_arg`, which is false for a sequence body (prettier expands
    /// only an object / array / block terminal, a call through a trailing `!`, or a
    /// ternary). Reverting just this call site to the narrow reading formats the whole
    /// fixture suite and the whole gates corpus to the same bytes. It is spelled this way
    /// anyway because the two askers must not be able to drift: if `could_expand_arrow_arg`
    /// or the retained-paren arm ever widens, a second copy of the rule left here would be
    /// one state the two report differently.
    fn arrow_body_shell_holds_comments(
        &self,
        expr: &ast::Expression,
        arrow_span_end: u32,
        frozen: Option<Span>,
    ) -> bool {
        // No comment from the body's start to the arrow's end: the trailing gap, which opens
        // inside that range when nothing is frozen, holds none.
        if frozen.is_none() && self.gap_known_comment_free(expr.span().start, arrow_span_end) {
            return false;
        }
        let gap_start = self.shell_trailing_gap_start(expr, arrow_span_end, frozen, false);
        self.has_trailing_paren_comments(gap_start, arrow_span_end)
    }

    /// Emit the body of an arrow with an expression body (the `=>` already pushed)
    /// into `parts`. Branches on whether the body hugs `=>` (object/array/template),
    /// hangs on the next line, joins a curried chain, or carries comments — mirroring
    /// prettier's `shouldPutBodyOnSameLine` / `shouldAddParensIfNotBreak` cascade.
    fn build_arrow_expression_body(
        &self,
        parts: &mut DocBuf,
        expr: &ast::Expression,
        arrow: &ast::ArrowFunctionExpression,
        arrow_span: Span,
        arrow_end: u32,
    ) {
        let d = self.d();

        // The `=>`→body value head ([`Printer::value_head_frozen_span`]): an own-line
        // directive in the gap freezes the whole body, the assignment family's rule with
        // `=>` as the delimiter. Resolved ONCE, above the cascade, because the two arms
        // that can hold such a directive sit on opposite sides of the early return below —
        // the retained-paren arm here and arm 1 of the cascade, and no other (asserted
        // where `has_own_line_comment` is computed). Resolved above the gate too, since the
        // gap the gate measures opens at the FROZEN slice's end where there is one.
        let frozen = self.value_head_frozen_span(arrow_end, expr.span());

        // Check for trailing comments from stripped grouping parens.
        // When the parser strips parens from `() => (x /* c */)`, comments
        // between the body's printed end and the arrow's span end are lost. Re-add parens
        // to preserve them, matching the unary expression approach.
        let has_trailing_paren_comments =
            self.arrow_body_shell_holds_comments(expr, arrow_span.end, frozen);

        if has_trailing_paren_comments {
            let body_start = expr.span().start;
            // A sequence body hangs (prettier's `shouldIndentSequenceExpression`) — the
            // same answer the comment-free arrow-body path gives; this arm reaches the
            // sequence through the retained-paren helper, so it names the layout itself.
            //
            // A FROZEN body prints verbatim, so no layout of the retained pair's contents
            // is available to it — the shell keeps its own emission
            // ([`Printer::build_frozen_kept_paren_doc`], the same one the declarator and
            // assignment shells take), which is what keeps this gap's comment inside the
            // pair on both the frozen and the unfrozen path.
            let body_doc = match frozen {
                Some(frozen) => self.build_frozen_kept_paren_doc(frozen, arrow_span.end),
                None => self.build_expression_doc_keep_paren_comments(
                    expr,
                    arrow_span.end,
                    SeqLayout::Hanging,
                ),
            };
            // This arm reassembles the body — it wraps the retained parens itself — so it
            // must answer the `=>`→body gap on its own, exactly as the cascade below does.
            // Emitting the run inline unconditionally is the blind-twin bug that costs a
            // `//` its line end: `() => // c⏎(x /* t */)` printed
            // `() => // c (x /* t */);`, the whole body swallowed into the comment.
            if self.has_own_line_post_arrow_comment(arrow_end, body_start) {
                self.push_arrow_gap_tail(parts, arrow_end, body_start, |resume| {
                    prepend_leading(d, self.arrow_gap_leading_run(resume, body_start), body_doc)
                });
            } else {
                // Leading comments between `=>` and body (if any):
                // `() => /* lead */ (x /* trail */)` — emit inline leading,
                // then paren-wrapped body with trailing. Only glued blocks reach
                // here; the arm above took every comment that must end its line.
                // The run is the hug arm's own (`gap_run` below, defined past this
                // early return), so the two agree on the gap by construction.
                parts.push(d.text(" "));
                if let Some(run) = self.build_rhs_comments_glued_opt(arrow_end, body_start) {
                    parts.push(run);
                }
                parts.push(body_doc);
            }
            // Skip normal body handling — paren wrapping covers all cases
            return;
        }

        // Check for comments between `=>` and body start
        // These are comments like: `() => /* comment */ expr`
        let body_start = expr.span().start;
        let has_post_arrow_comments = self.has_comments_to_emit_between(arrow_end, body_start);

        // Prettier's `hasLeadingOwnLineComment`: checks if any comment
        // between `=>` and body has a newline after it. Inline block
        // comments like `=> /* c */ expr` return false (body stays hugged),
        // while own-line comments return true (body breaks).
        let has_own_line_comment =
            has_post_arrow_comments && self.has_own_line_post_arrow_comment(arrow_end, body_start);

        // A resolved freeze reaches arm 1 and no other: an honored directive is a `//` alone
        // on its line, which satisfies both conjuncts above, and arms 2-7 are each reached
        // only once arm 1 declined. Every one of them builds the body through a route that
        // knows nothing of `frozen`, so a shape that broke this would drop the freeze
        // silently — the wrong output being its own fixed point, invisible to every gate.
        debug_assert!(
            frozen.is_none() || has_own_line_comment,
            "an =>→body freeze must reach the own-line-comment arm"
        );

        // Prettier's `shouldPutBodyOnSameLine`: certain expression types stay hugged to =>
        // Object/array literals always hug.
        // Nested arrows hug ONLY when outer has no return type annotation.
        // With return type: const f = (x: T): H => (y) => expr; // breaks
        // Without:          const f = (x: T) => (y) => expr;    // hugs
        //
        // A body inside the pair a comma-list region keeps is no chain head: the pair closes
        // the chain there ([`Printer::chain_holds_region_kept_body`]).
        let is_arrow_body = matches!(expr.kind, ast::ExpressionKind::ArrowFunctionExpression(_))
            && !self.relational_sibling_pair_is_kept(expr);

        // Check if this is a curried arrow where ANY arrow triggers chain breaking.
        // Triggers: return type with params, type parameters, non-identifier params.
        // ⚠️ This reader is what `skip_arrow_chain` is FOR. Its other reader
        // (`should_use_arrow_chain_layout`) is redundant with the flag's own set condition, so
        // this is the flag's only live effect: in an expand-last hug (prettier's
        // `expandLastArg`, where `shouldPrintAsChain` is false) the body must stay on the `=>`
        // line rather than break. Dropping the term unhugs every typed curried callback.
        //
        // ⚠️ The verdict belongs to the WHOLE chain (prettier accumulates `shouldBreakChain`
        // over every head before it prints any), and `arrow_chain_should_break` only looks
        // inwards from the arrow it is handed. A head BELOW the trigger therefore reads the
        // verdict from the stacked flag its outer heads set, or the plain heads past a
        // destructured one hug each other on one line (`(b) => (c) =>`).
        let chain_should_break = is_arrow_body
            && !self.skip_arrow_chain.get()
            && (self.in_stacked_arrow_chain.get()
                || crate::printer::arrow_chain_should_break(self.view, arrow));

        // Check if body arrow has trailing param comments (forces break)
        let body_arrow_param_comment_forces_break = matches!(
            &expr.kind,
            &ast::ExpressionKind::ArrowFunctionExpression(body_arrow)
                if self.arrow_trailing_param_comment_forces_break(self.view.arrow_fn(body_arrow))
        );

        // Inline block comments don't prevent hugging — only own-line comments do.
        // `() => /* comment */ ({...})` hugs (inline block comment)
        // `() =>\n  /* comment */\n  ({...})` breaks (own-line comment)
        //
        // The two extra conjuncts are tsv's, not prettier's, and both are compensations for
        // being on THIS path rather than the chain layout: a chain the break forces open must
        // stack its heads here (the chain layout renders that break itself), and a trailing
        // param comment in the body arrow's signature forces it multiline. Neither can fire
        // for a body that is not an arrow, so a sequence / object / array / template body
        // reaches the same answer both printers give.
        let should_hug = !has_own_line_comment
            && self.arrow_body_hugs(expr)
            && !chain_should_break
            && !body_arrow_param_comment_forces_break;

        // The curried-chain and parenthesized-ternary arms below *reassemble* the body —
        // they build its doc and wrap it themselves — so nothing on those routes emits the
        // `=>`→body gap and the comment is dropped outright (`(x) => /* c */ (a ? b : c)`).
        // The run is handed to the body (`build_arrow_body_doc_with_leading`), which is the
        // single place that decides which side of the body's parens it belongs on: inside a
        // ternary's `if_break` layout parens, outside every required one. That is where the
        // call-argument routes already put it (`prepend_arrow_body_comments`) and where
        // prettier puts it — the ternary's parens are a layout artifact that vanishes when
        // the body breaks, so a position outside them exists in only one rendering.
        //
        // Own-line comments took the first arm, so the gap holds nothing but inline blocks
        // and takes the same emitter the hug and normal arms use. The lookup is the *emit*
        // axis, which skips owned comments: one glued to the body's first token rides the
        // body's own doc and still prints exactly once.
        // Lazy: only the arms below read it, and the own-line arm never does — it always has
        // `has_post_arrow_comments` set (a conjunct of `has_own_line_comment`) and routes to
        // `build_arrow_body_with_comments_doc`, so building this up front would leave a dead
        // comments doc in the arena on every commented arrow that isn't one of the rest.
        //
        // `AdjacentGlued` is the one glue mode that is provably a SPACE per comment here, which
        // is what lets the whole glued half of this gap share the single leading-comment emitter
        // (`docs/comments.md`) instead of hand-rolling the separator: every arm below is reached
        // only once `has_own_line_comment` declined, so no comment in the gap can satisfy
        // `comment_cannot_glue_to_operator`, and the mode's hug test is then unconditionally true.
        // A MULTI-LINE block the BODY owns is glued to the body's first token and travels
        // INSIDE its doc, so its reprinted body force-breaks the body's own group and a body
        // prettier keeps flat explodes ([`Printer::hoist_owned_value_gap_run`] carries the
        // why). The `=>`→body gap is a value gap like the `=` seams — it already marks
        // itself one (`mark_jsdoc_cast_value_gap`) — so it hoists the same way: the run
        // REPLACES the gap's own emitter below, and every arm that builds the body does so
        // under the paired suppression (`build_value_under_hoist`), or the comment is
        // dropped outright (`docs/comments.md` hazard 1).
        //
        // ⚠️ Declined for an INJECTED body: the expand-last paths pre-build the body doc
        // elsewhere (`Printer::with_arrow_body_inject`), without this suppression, so the
        // comment is already inside it and hoisting would print it twice.
        let hoisted_run = self
            .arrow_body_inject
            .get()
            .is_none_or(|(span, _)| span != body_start)
            .then(|| {
                self.hoisted_owned_value_gap_run_opt(
                    arrow_end,
                    expr,
                    self.needs_parens(expr, ParenContext::ArrowBody),
                )
            })
            .flatten();
        let build_body = |build: &dyn Fn() -> DocId| -> DocId {
            self.build_value_under_hoist(hoisted_run, expr, build)
        };
        // `or`, never a concat — the hoisted run is the same gap read on the wider
        // (on-page) axis, so emitting both prints every un-owned comment in it twice.
        let gap_run = || {
            hoisted_run.or_else(|| {
                has_post_arrow_comments
                    .then(|| self.build_rhs_comments_glued_opt(arrow_end, body_start))
                    .flatten()
            })
        };

        // ⚠️ These arms are ORDERED and the order is LOAD-BEARING — each is reached only
        // because every arm above it declined, so an arm's stated condition is never its
        // full precondition. In precedence order:
        //
        //   1. own-line comment      — takes every own-line/line comment out of the gap, so
        //                              arms 2-7 see nothing but inline blocks there.
        //   2. hug                   — object / array / same-line template bodies stop here.
        //   3. curried, typed        — a nested arrow under a return type, or inside a chain.
        //   4. curried, param comment— a nested arrow whose params carry a trailing comment.
        //   5. curried, innermost    — the terminal body of a curried chain, ANY body type.
        //   6. ternary               — `shouldAddParensIfNotBreak`.
        //   7. normal expression.
        //
        // The trap that has already cost a bug: **5 fires before 6**, so a ternary body
        // inside a curried chain is printed by arm 5 (which delegates to
        // `build_arrow_body_doc`, whose own ternary branch adds the parens) and never
        // reaches arm 6. The two routes must therefore agree about the `=>`→body gap —
        // arms 3/4/5/6 each reassemble the body and so must each hand the gap run to it,
        // which is what `gap_run` above is for. `build_arrow_chain_doc` is an eighth route
        // for the gaps it emits — the inter-head ones, via `arrow_gap_leading_run` — but
        // never for the TERMINAL `=>`→body gap: `chain_comment_outside_emitted_regions`
        // leaves that region out of the chain's emitted set, so a comment there declines
        // the chain layout and lands in the arms below. (Declining for a comment
        // anywhere in the chain at all would make the whole flattened layout dead code.)
        if has_own_line_comment {
            // Own-line or line comments — always break. A run the author GLUED to `=>`
            // keeps that line first; only what is left resumes on the leading-run route.
            self.push_arrow_gap_tail(parts, arrow_end, body_start, |resume| {
                self.build_arrow_body_with_comments_doc(expr, resume, body_start, frozen)
            });
        } else if should_hug {
            // Hugged body (possibly with inline block comments):
            // `() => ({...})` or `() => /* c */ ({...})`. The whole arm is
            // [`Self::arrow_hug_body_doc`], which the curried-chain layout's terminal
            // hug arm calls too.
            parts.push(self.arrow_hug_body_doc(
                arrow,
                arrow_span,
                arrow_end,
                expr,
                hoisted_run,
                gap_run(),
            ));
        } else if is_arrow_body && (chain_should_break || self.in_stacked_arrow_chain.get()) {
            // Curried arrow chain - all arrows break without indent so they align:
            // const f = (x: T): H => (y) => expr   // outer has return type
            // const f = (x: T) => (y): H => expr   // inner has return type
            // becomes:
            // const f =
            //     (x: T): H =>      or      (x: T) =>
            //     (y) =>                    (y): H =>
            //         expr                      expr
            //
            // The flag is already set when reached via `in_stacked_arrow_chain`, so
            // unconditionally setting it `true` for the body build is equivalent.
            let body_doc = build_body(&|| {
                self.build_with_stacked_chain(true, || {
                    self.build_arrow_body_doc_with_leading(expr, gap_run())
                })
            });
            parts.push(d.concat(&[d.hardline(), body_doc]));
        } else if is_arrow_body && body_arrow_param_comment_forces_break {
            // Nested arrow with trailing param comments - first level gets indent,
            // subsequent levels align (use curried pattern)
            // (a, // c) => (b, // c) => {}
            // becomes:
            // (a, // c) =>
            //     (b, // c) =>
            //     (c, // c) => {}
            let body_doc = build_body(&|| {
                self.build_with_stacked_chain(true, || {
                    self.build_arrow_body_doc_with_leading(expr, gap_run())
                })
            });
            parts.push(d.indent_hardline(body_doc));
        } else if self.in_stacked_arrow_chain.get() {
            // Innermost arrow in curried chain - body is NOT another arrow.
            // This needs indent since it's the final expression.
            // Reset flag so arrows inside the body (e.g. callback args) aren't
            // treated as part of the curried chain; restore to `true` (its value on
            // entry, since this arm is reached only when the flag is set) afterward.
            let body_doc = build_body(&|| {
                self.build_with_stacked_chain(false, || {
                    self.build_arrow_body_doc_with_leading(expr, gap_run())
                })
            });
            parts.push(d.indent_hardline(body_doc));
        } else if self.arrow_body_takes_ternary_pair(expr) {
            // Prettier's shouldAddParensIfNotBreak: ternary body gets conditional
            // parens when inline, no parens when on its own line.
            // Excludes ternaries whose test starts with ObjectExpression (matches
            // Prettier's startsWithNoLookaheadToken check) — those fall through
            // to the normal path which calls build_arrow_body_doc for object parens.
            //
            // Structure: [" ", group([ifBreak("","("), indent([softline, body]),
            //                         ifBreak("",")")])]
            //
            // The " " TEXT element before the group is critical for fits() boundary:
            // when sig + " =>" = exactly print_width, remaining=0. The " " consumes
            // 1 char (→ -1), making the sig group fail fits() and break params.
            // With the old group(indent(line, body)), line() in Break mode would
            // short-circuit fits() to return true, keeping the sig flat.
            //
            // Flat:  ` => (cond ? a : b)` — parens, same line
            // Break: ` =>\n\tcond ? a : b` — no parens, next line
            //
            // Expand-last-arg body reuse: the multi-arg conditional-body break state builds
            // this same ternary separately; reuse the pre-built DocId (span-keyed) to avoid an
            // O(2^depth) double build when the ternary recurses. See the `arrow_body_inject` field.
            let body_doc = if let Some((span, doc)) = self.arrow_body_inject.get()
                && span == expr.span().start
            {
                doc
            } else {
                // A multi-line comment the body owns prints outside the ternary's own
                // group, or its hard break explodes a ternary prettier keeps flat
                // ([`Printer::build_value_with_outermost_owned_comment`]).
                build_body(&|| self.build_expression_doc_claiming_outermost(expr))
            };
            // This arm emits the paren tokens itself rather than going through
            // `build_arrow_body_doc`, so it prepends the run on its own seam — the same
            // side of the parens that helper picks for a ternary, i.e. inside.
            // `will_break` asks about the BODY, so it reads the raw doc.
            //
            // A run the author broke after takes its newline-after soft `line`
            // instead of the glued space: inside the parens group it materializes
            // exactly when the ternary drops to its own (paren-less) line — width
            // or a hard break in the body — and collapses to the glued bytes flat.
            // An author blank yields with a WIDTH break, as at every value gap
            // (`Printer::value_gap_soft_broke_after_run`); a body with a hard break of its
            // own forces the break instead, so the run takes the forced emitter and the
            // blank survives with it — the `=` seams' two halves
            // ([`Printer::break_or_hang_after_operator_run_doc`]).
            let soft_run = self.value_gap_soft_broke_after_run(arrow_end, body_start);
            if let Some(run) = &soft_run
                && self.broke_after_run_break_is_forced(run, body_doc)
            {
                parts.push(self.break_after_operator_run_doc(run, body_start, body_doc));
            } else {
                // Prettier's `hasLeadingOwnLineComment` is a newline after ANY comment in the
                // gap, so a run the author broke after takes its own-line arm: no space after
                // `=>` and no paren pair to measure, the signature's `fits()` ending at `=>`.
                let broke_after = soft_run.is_some();
                let with_leading = if let Some(run) = soft_run {
                    let mut run_parts = DocBuf::new();
                    self.push_leading_run_with_soft_line(&mut run_parts, &run);
                    run_parts.push(body_doc);
                    d.concat(&run_parts)
                } else {
                    prepend_leading(d, gap_run(), body_doc)
                };
                if broke_after {
                    // The run's own line is the BROKEN layout, so the space rides the flat
                    // half with the `(` — a `(sig) =>` line of exactly the print width keeps
                    // its parameters flat with the run below `=>`
                    // (`calls/arrow_ternary_body_lone_arg_comment_long`), while a signature
                    // that must break still joins the run into the parens on `) =>` when it fits.
                    // The body cannot break here: one that will takes the forced emitter above
                    // (`broke_after_run_break_is_forced`).
                    parts.push(ternary_body_parens_group_spaced(d, with_leading));
                } else {
                    // Prettier's `" "` before the parens group, whatever that group decides: the
                    // renderer trims it at a break, but the signature's `fits()` counts it, so a
                    // `(sig) =>` line one short of the print width breaks the parameters
                    // (`calls/arrow_ternary_body_lone_arg_long`).
                    parts.push(d.text(" "));
                    parts.push(if d.will_break(body_doc) {
                        // Body has hardlines (multiline template in ternary, etc.)
                        // Use normal break layout — no parens needed
                        hang_after_operator(d, with_leading)
                    } else {
                        ternary_body_parens_group(d, with_leading)
                    });
                }
            }
        } else {
            // Normal expression: can break after => with indentation
            // Short: (x) => x + 1
            // Long:  (veryLongParams) =>
            //            veryLongExpr
            //
            // The body is wrapped in a group so it can make its own fits() decision.
            // This allows the arrow body to stay inline even when the parent element
            // is in break mode, as long as the body content fits from its position.
            //
            // Normal expression body: can break after => with indentation.
            // Template literal bodies with literalline nodes will propagate
            // breaks naturally, enabling chain/call expansion decisions.
            // Inline block comments before a non-huggable body:
            // `() => /* comment */ a + b`
            //
            // A run the author broke after takes the `=` seams' two halves
            // ([`Printer::break_or_hang_after_operator_run_doc`]): a body with a hard break of
            // its own forces the break, and an author blank survives with it; anything else
            // rides the hang group's own machinery — flat renders the glued bytes, a width
            // break puts the run on its own line with the body re-fitting below, prettier's
            // `printLeadingComment` `line`, and an author blank yields with that break, as at
            // the ternary arm (`Printer::value_gap_soft_broke_after_run`).
            let body_doc = build_body(&|| self.build_arrow_body_doc(expr));
            parts.push(
                if let Some(run) = self.value_gap_soft_broke_after_run(arrow_end, body_start) {
                    self.break_or_hang_after_operator_run_doc(&run, body_start, body_doc)
                } else {
                    hang_after_operator(d, prepend_leading(d, gap_run(), body_doc))
                },
            );
        }
    }

    /// The `=>`→body emission for a HUG-eligible body — an object / array / sequence /
    /// same-line template — with the gap's run already read on both axes by the caller.
    ///
    /// **Both arrow layouts print their hug arm through here**, which is what holds the
    /// curried chain's terminal hug to the single arrow's: the chain's own copy of this
    /// cascade drifted, feeding its terminal gap the SOFT broke-after run
    /// ([`Printer::push_leading_run_with_soft_line`]) where this arm feeds the glued one, so
    /// a run the author broke after landed its own forced break inside the hug's
    /// `concat([" ", …])` — no group, no indent — and printed flush at column 0, a second
    /// fixed point one pass away.
    ///
    /// A block run glued to `=>` that the author broke after, before a body that WILL break,
    /// takes prettier's break-after-operator form instead of the hug — the run own-line under
    /// `=>`, the body below it (the `=` seams' rule; the shared gate + emitter). A body that
    /// FITS declines and keeps the glued hug, whose flat render is the same bytes prettier's
    /// collapsed `line` produces.
    ///
    /// The geometry is [`Self::arrow_gap_broke_after_run`] rather than this arm's own
    /// reading, because the enclosing CALL must ask the identical question to know whether
    /// its `)` drops with the body — see that predicate.
    ///
    /// `gap_run` is the caller's glued-or-hoisted run and `hoisted_run` the hoist half of it,
    /// so the fallback body is built under the hoist's paired suppression
    /// ([`Printer::build_value_under_hoist`]). The broken arm needs neither: the hoist fires
    /// only on a run glued through to the body and `arrow_gap_broke_after_run` only on one
    /// the author broke after, so the two are disjoint by construction.
    pub(super) fn arrow_hug_body_doc(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        arrow_span: Span,
        gap_start: u32,
        expr: &ast::Expression,
        hoisted_run: Option<DocId>,
        gap_run: Option<DocId>,
    ) -> DocId {
        let d = self.d();
        let body_start = expr.span().start;
        // the body ends the chain, so an arrow inside it is none of the chain's
        let build_body =
            || self.build_with_stacked_chain(false, || self.build_arrow_body_doc(expr));
        let broken = self
            .arrow_gap_broke_after_run(arrow, arrow_span, gap_start, body_start)
            .and_then(|run| {
                let body_doc = build_body();
                d.will_break(body_doc)
                    .then(|| self.break_after_operator_run_doc(&run, body_start, body_doc))
            });
        if let Some(doc) = broken {
            return doc;
        }
        let mut parts: DocBuf = smallvec![d.text(" ")];
        if let Some(run) = gap_run {
            parts.push(run);
        }
        parts.push(self.build_value_under_hoist(hoisted_run, expr, build_body));
        d.concat(&parts)
    }

    /// Emit the body of an arrow with a block-statement body (the `=>` already
    /// pushed) into `parts`. A block body always stays hugged to `=>` and
    /// terminates any curried-arrow chain.
    /// The doc an arrow's **block** body renders as, on its own — the block-body counterpart
    /// of [`Self::build_arrow_body_doc`], split out so an argument printer can pre-build it
    /// once and inject it ([`Self::inject_arrow_body`]) rather than have each of the two
    /// `expandLastArg` printings rebuild the whole body.
    ///
    /// A block body terminates any curried-arrow chain — arrows nested inside it (callbacks,
    /// object-property arrows) are NOT part of the chain, so the stacked-chain flag is cleared
    /// so they aren't force-broken after `=>`. Mirrors the innermost expression-body case.
    pub(in crate::printer) fn arrow_block_body_doc(&self, block: &ast::BlockStatement) -> DocId {
        if let Some((span, doc)) = self.arrow_body_inject.get()
            && span == block.span.start
        {
            return doc;
        }
        self.build_with_stacked_chain(false, || self.build_function_block_doc(block))
    }

    pub(super) fn build_arrow_block_body(
        &self,
        parts: &mut DocBuf,
        block: &ast::BlockStatement,
        arrow_end: u32,
    ) {
        let d = self.d();

        // Block body: always stays hugged to => (no break)
        // (params) => {
        //     ...
        // }
        // Check for comments between `=>` and body start
        let body_start = block.span.start;
        let has_post_arrow_comments = self.has_comments_to_emit_between(arrow_end, body_start);

        // The `=>`→body head's freeze for a BLOCK body, the statement-shaped twin of the
        // expression body's ([`Printer::gap_frozen_span`]): an own-line directive in the gap
        // freezes the block whole, braces included. A block owes no terminator, so the
        // emission is the plain node slice — the same one the `export default` declaration
        // values take. Prettier freezes here too, and self-stably.
        let block_doc = match self.gap_frozen_span(arrow_end, block.span) {
            Some(frozen) => self.build_frozen_node_doc(frozen),
            None => self.arrow_block_body_doc(block),
        };

        // A line comment (or own-line block comment) between `=>` and the block
        // body must break so the comment sits on its own line and the `{` drops
        // to the next line — emitting it inline would let the `//` run to
        // end-of-line and swallow the `{`, dropping the whole block body
        // (non-idempotent, non-reparseable). Mirrors the expression-body path
        // (`build_arrow_body_with_comments_doc`).
        if has_post_arrow_comments && self.has_own_line_post_arrow_comment(arrow_end, body_start) {
            self.push_arrow_gap_tail(parts, arrow_end, body_start, |resume| {
                prepend_leading(d, self.arrow_gap_leading_run(resume, body_start), block_doc)
            });
            return;
        }

        // Otherwise the block stays hugged to `=>`; an inline block comment
        // (`=> /* c */ {}`) sits between and can't swallow the brace.
        if has_post_arrow_comments {
            let mut comment_parts: DocBuf = DocBuf::new();
            for comment in self.comments_to_emit_between(arrow_end, body_start) {
                comment_parts.push(d.text(" "));
                comment_parts.push(self.build_comment_doc(comment));
            }
            parts.push(d.concat(&comment_parts));
        }

        parts.push(d.text(" "));
        parts.push(block_doc);
    }

    /// Build doc for arrow function body expression.
    /// Whether this body hugs the `=>` — [`arrow_body_always_hugs`]'s kinds, minus a body
    /// whose doc OPENS with a hoisted own-line run: a sequence whose leading edge holds an
    /// own-line comment floats it out ahead of its own `(`
    /// (`append_floated_leading_comments`), so the doc is `// c⏎(a, b)` and a hug prints
    /// `=> // c⏎(a, b)` flush — which the reparse reads as the `=>`→body gap's comment and
    /// indents, a second fixed point one pass away. Such a body takes the own-line-comment
    /// arm's break instead (`=>⏎↹// c⏎↹(a, b)`), the same answer every other value seam
    /// gives a hoisted left-spine run (`Printer::left_spine_shell_has_own_line_comment`).
    /// The one predicate all three hug sites read, so they cannot part on it.
    pub(super) fn arrow_body_hugs(&self, expr: &ast::Expression) -> bool {
        arrow_body_always_hugs(self.view, expr, self.source)
            && !self.left_spine_shell_has_own_line_comment(expr)
    }

    /// An arrow's expression body whose leftmost token takes its own pair — an object's `{`
    /// (read as a block) or a decorated class's `@`, which `ConciseBody` rejects
    /// ([`leftmost_arrow_body_parens_span`]) — built with that pair; `None` for any other body.
    ///
    /// The one seam for it: the whole arrow's body build asks it first, and so does every
    /// call-argument state that reassembles an arrow from its signature and a body it builds
    /// itself ([`Printer::build_arrow_arg_body_doc`]) — a body built past it prints
    /// `(a) =>⏎\t{}.x ? b : c`, which does not reparse.
    fn build_leftmost_parens_arrow_body_doc(&self, expr: &ast::Expression) -> Option<DocId> {
        let leftmost_span = leftmost_arrow_body_parens_span(self.view, expr)?;
        // The pair a comparison region keeps there is the chain base's to print.
        let target = (!self.region_keeps_shell_at(leftmost_span)).then_some(leftmost_span);
        let prev = self.leftmost_pair_target.replace(target);
        let doc = self.build_flat_chain_expression_doc(expr);
        self.leftmost_pair_target.set(prev);
        Some(doc)
    }

    /// [`Self::build_leftmost_parens_arrow_body_doc`] for a body whose leftmost pair sits
    /// INSIDE it (`({}).x ? b : c`, `({}) as T`): `None` as well when the body itself is the
    /// node that takes the pair (a bare object, a bare decorated class) — the call-argument
    /// states print those through their own hug, which adds the pair around the whole body.
    pub(in crate::printer) fn build_inner_leftmost_parens_arrow_body_doc(
        &self,
        expr: &ast::Expression,
    ) -> Option<DocId> {
        if arrow_body_is_its_own_leftmost_pair(self.view, expr) {
            return None;
        }
        self.build_leftmost_parens_arrow_body_doc(expr)
    }

    pub(super) fn build_arrow_body_doc(&self, expr: &ast::Expression) -> DocId {
        self.build_arrow_body_doc_with_leading(expr, None)
    }

    /// `build_arrow_body_doc` with a leading comment run placed correctly relative to
    /// whatever parens the body takes.
    ///
    /// The run rides **inside** the ternary's `if_break` parens and **outside** every
    /// other kind. The others are *required* parens (object / assignment
    /// disambiguation), where both formatters keep a leading comment before the `(`;
    /// the ternary's are a layout artifact that vanishes the moment the body breaks, so
    /// a run left outside them would occupy a position that exists in one rendering
    /// only, and the two renderings would disagree about what the comment leads. Inside
    /// is also what lets the authored blank-after-`(` spelling reach its fixed point in
    /// ONE pass, as prettier does, instead of relocating on a second.
    ///
    /// `None` is the no-run case and adds no doc node — this is a hot path.
    pub(super) fn build_arrow_body_doc_with_leading(
        &self,
        expr: &ast::Expression,
        leading: Option<DocId>,
    ) -> DocId {
        let d = self.d();
        let prepend = |doc: DocId| prepend_leading(d, leading, doc);
        // Expand-last-arg body reuse: when the enclosing call/new expand-last path has
        // pre-built this exact body (to also compose the break-body state), reuse that
        // DocId instead of rebuilding — rebuilding here *and* separately recurses into
        // itself for `f(lead, x => f(lead, y => …))`, making the doc-node count
        // O(2^depth). See the `arrow_body_inject` field.
        if let Some((span, doc)) = self.arrow_body_inject.get()
            && span == expr.span().start
        {
            return prepend(doc);
        }
        // An arrow body is a value gap (`mark_jsdoc_cast_value_gap`).
        self.mark_jsdoc_cast_value_gap(expr);
        // The node at the arrow body's leftmost position needs parens so the body does not
        // start with a token `ConciseBody` rejects — an object's `{` (read as a block) or a
        // decorated class's `@` ([`leftmost_arrow_body_parens_span`]).
        // Examples: `() => ({}) as T`, `() => ({}).prop`, `() => ({}) && a`, `() => ({}).b++`,
        // `() => (@dec class {}).k`.
        // The span target tells build_expression_doc to wrap exactly that node in parens
        // when reached. Keyed by span (not a bool) so it survives a chain base being
        // rebuilt across conditional-group variants, and never matches a same-shaped node
        // nested deeper (e.g. a call argument). Saved/restored for nested arrows.
        //
        // A body whose own pair is kept ([`Printer::relational_sibling_pair_is_kept`]) skips
        // the arm: that pair already opens the body on a `(`, so the leftmost node needs none,
        // and the arm, which never asks, would drop it (`() => ({} as A)` printing
        // `() => ({}) as A`). It takes the `needs_parens` arm below, which asks.
        if !self.relational_sibling_pair_is_kept(expr)
            && let Some(doc) = self.build_leftmost_parens_arrow_body_doc(expr)
        {
            return prepend(doc);
        }

        // Conditional expressions: parens when inline, none when on own line.
        // The primary ternary path is shouldAddParensIfNotBreak in
        // build_arrow_doc_wrapping. This branch handles ternaries reached
        // via other callers (curried innermost arrow, post-arrow comments)
        // where the body always breaks via hardline — if_break selects
        // the break variant (no parens). A body a comma-list region leaves bare takes the
        // standard arm below, which adds no pair a conditional does not need.
        if self.arrow_body_takes_ternary_pair(expr) {
            // A multi-line comment the body owns prints outside the ternary's own group,
            // after the run ([`Printer::build_value_with_outermost_owned_comment`]).
            let body_doc = self.build_expression_doc_claiming_outermost(expr);
            // The leading run rides INSIDE these parens, so the paren decision wraps
            // both — `will_break` asks about the body AND the run.
            let with_leading = prepend(body_doc);
            // A forced break in the body OR in the run mandates the no-parens arm.
            // The run's half is not redundant with the `if_break`: `arena_fits`
            // stops measuring at the first forced newline, so an own-line run's
            // hardline reads as "fits" to the enclosing group, the `if_break`
            // picks its flat arm, and the parens close around content that still
            // breaks (`=> (/* c */⏎a ? …)`) — a form prettier never prints and a
            // second pass cannot hold.
            if d.will_break(body_doc) || leading.is_some_and(|l| d.will_break(l)) {
                return with_leading;
            }
            // Otherwise, use if_break to check enclosing group
            return d.if_break(with_leading, d.parens(with_leading));
        }

        // A sequence body is prettier's other `shouldIndentSequenceExpression` position
        // (with the `return`/`throw` argument): the operands hang inside the parens the
        // sequence prints for itself, `)` dropping to its own line. Claimed here because
        // the expression dispatch below has no parent to read the layout from.
        //
        // ⚠️ **The float-out builder, and that is only safe because a comment in the
        // shell never reaches here.** An arrow body is a VALUE position, so a comment the
        // author wrote between the last operand and a grouping `)` belongs INSIDE the
        // parens the sequence prints (prettier #19263, the `return` argument's rule) —
        // floated out it lands past the pair (`() => (x, (y /* t */))` → `(x, y) /* t */`)
        // and a `//` rides past the statement's `;`. Two gates keep such a body off this
        // arm, and both read the region through one seam
        // ([`Printer::shell_trailing_gap_start`], which is where the LAST OPERAND's own
        // erased shell is accounted for): the default layout's retained-paren arm
        // ([`Self::arrow_body_shell_holds_comments`], which routes it to
        // `build_expression_doc_keep_paren_comments` → the value-position sequence
        // printer), and the chain layout's legality test
        // ([`Self::chain_comment_outside_emitted_regions`], which calls the region
        // unemitted and falls the whole chain through to that same default layout). A
        // third route into this builder would owe the same gate.
        if let ast::ExpressionKind::SequenceExpression(seq) = &expr.kind {
            return prepend(self.build_sequence_doc(*seq, expr.span, SeqLayout::Hanging));
        }

        // Standard cases: objects and assignments always need parens.
        //
        // `build_flat_chain_expression_doc`, not `build_expression_doc`: an arrow body is
        // a `shouldNotIndent` position (`node === parent.body && parent.type ===
        // "ArrowFunctionExpression"`, `shouldNotIndent` in `print/binaryish.js`), so its binary chain's
        // continuation lines stay at the body's own column — the `=>` already put the body
        // one level in.
        //
        // ⚠️ **The `=>`→body gap is a value gap, so a MULTI-LINE block the body OWNS is
        // claimed HERE**, outside the body's own group — the CLAIM half of the fallback every
        // value gap takes where the hoist declines ([`Printer::build_gap_value_doc`]; its
        // suppression half reaches this builder one level up, through the body closure the
        // layouts build under the hoist), spelled at this builder because the arrow claims
        // BENEATH the leading run it prepends rather than around it (`docs/comments.md`
        // §Owned comments). The hoist
        // ([`Printer::hoisted_owned_value_gap_run_opt`]) covers a run glued through to the
        // body; a run the author BROKE AFTER routes to a different emitter, and its glued
        // TAIL is owned all the same — claimed by the innermost node, its reprinted
        // `MultilineText` force-breaks a binary / logical / member body both formatters
        // keep flat, while the same comment written ahead of the author's redundant body
        // parens is gap-emitted and leaves it flat: one authoring, two forms, two passes
        // apart. Stated once here, so the default layout and the curried-chain layout —
        // which reaches every body kind through this builder — cannot part on it, and the
        // ternary arm above carries the same rule inside its own pair.
        //
        // The paren arm declines for the hoist's reason: the pair the position prints
        // stands between the comment and the value, so a claim outside it would carry the
        // comment in front of the `(`. A sequence declines on its own (`outermost_claim_child`),
        // and a claim the hoist already made is refused by the shared gate, so the two
        // cannot double-print.
        if self.needs_parens(expr, ParenContext::ArrowBody) {
            prepend(self.build_around_relational_sibling_pair(expr, || {
                d.parens(self.with_position_pair(expr.span().end, || {
                    self.build_flat_chain_expression_doc(expr)
                }))
            }))
        } else {
            prepend(self.build_value_with_outermost_owned_comment(expr, || {
                self.build_flat_chain_expression_doc(expr)
            }))
        }
    }

    /// Build doc for arrow function body with own-line leading comments.
    ///
    /// Called when at least one comment between `=>` and body is on its own line
    /// (line comment or block comment with newline after). The glued-only state takes
    /// [`Printer::build_rhs_comments_glued_opt`] instead — the same shared emitter under
    /// the one glue mode whose extra rule cannot fire here, since an own-line comment is
    /// by definition not glued.
    /// ```typescript
    /// () =>
    ///     /* comment */
    ///     expr
    /// ```
    ///
    /// `frozen` is the `=>`→body freeze the caller resolved. A frozen body prints as its
    /// verbatim slice inside the parens the ARROW-BODY position supplies, so the two forms
    /// agree about the pair — an object body keeps the required pair a brace-less `{` would
    /// otherwise turn into a block, and a sequence keeps its own
    /// ([`Printer::build_frozen_value_doc`]). The layout branches
    /// [`Self::build_arrow_body_doc_with_leading`] picks between are unavailable to a slice
    /// that renders verbatim, and the one they would decide — the ternary's `if_break` pair
    /// — is already settled here: the run this arm emits ends in a hardline, so that pair
    /// takes its break arm and prints nothing.
    pub(super) fn build_arrow_body_with_comments_doc(
        &self,
        expr: &ast::Expression,
        sig_end: u32,
        body_start: u32,
        frozen: Option<Span>,
    ) -> DocId {
        // Leading comments: a block comment inline-adjacent to the next comment / the body
        // hugs it with a space; a line comment or own-line block drops to its own line (a
        // line comment must break so it can't absorb the body). Same shape as the
        // RHS-of-`=` leading run, and the same builder the block-body and chain-gap arms
        // take.
        //
        // The run is handed to the body rather than concatenated ahead of it, so it
        // lands on the correct side of whatever parens the body takes — see
        // `build_arrow_body_doc_with_leading`. For every body but a ternary the two are
        // the same bytes; for a ternary the run belongs inside its layout parens.
        let leading = self.arrow_gap_leading_run(sig_end, body_start);
        match frozen {
            Some(frozen) => {
                // A concise body is `[?In]`, so under a `for` header's init the slice owes
                // the ambient pair — and over the SLICE, since a verbatim body has no inner
                // positions to parenthesize a deeper `in` at
                // ([`Printer::wrap_frozen_for_init_in`]). `build_frozen_value_doc` supplies
                // the POSITION's pair from the same `needs_parens` answer, which is what
                // keeps a root `in` body (or an assignment one) at exactly one pair.
                let position_parens = self.needs_parens(expr, ParenContext::ArrowBody);
                let body = self.build_frozen_value_doc(expr, frozen, ParenContext::ArrowBody);
                prepend_leading(
                    self.d(),
                    leading,
                    self.wrap_frozen_for_init_in(expr, frozen, position_parens, body),
                )
            }
            None => self.build_arrow_body_doc_with_leading(expr, leading),
        }
    }

    /// Whether a comment between `=>` and the body forces the body onto its own line —
    /// the arrow's name for [`Printer::comment_hangs_value_after_operator`], which states
    /// the rule and the reasoning for both of its conjuncts.
    ///
    /// A named delegate rather than three inlined calls: the three readers here ask *the
    /// arrow's* question, and the name is what makes them legible next to the arrow's own
    /// geometry half ([`Self::arrow_gap_broke_after_run`]).
    ///
    /// ⚠️ **The `=>` gap is why the shared predicate has its glue conjunct at all.** The
    /// arrow once asked `comment_cannot_glue_to_operator` alone, whose bare `multiline`
    /// fires whether or not the author broke, so a multiline block the author GLUED to
    /// the body (`=> /* line1⏎line2 */ ({ b: 1 })`) read as own-line and dropped the body
    /// below `=>` — tsv moving a comment the author glued, which its own position doctrine
    /// forbids, and alone among the sibling value seams. The rule is body-kind independent
    /// here by construction: a body that does not hug opens below `=>` through the layout,
    /// comment or no comment, so this only ever decides a body that *could* have hugged.
    pub(in crate::printer) fn has_own_line_post_arrow_comment(
        &self,
        sig_end: u32,
        body_start: u32,
    ) -> bool {
        self.comment_hangs_value_after_operator(sig_end, body_start)
    }

    /// The start of the one comment in `arrow`'s `=>`→`body` gap when it is a single-line
    /// block glued to `=>` with a newline after it — `=> /* c */⏎body`, the comment
    /// prettier separates from the body by a soft line on its first pass and by a hard one
    /// on its second (`printLeadingComment` gives a hard line only with a newline before the
    /// comment too). `None` for any other gap.
    pub(in crate::printer) fn arrow_gap_glued_block_comment(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        body: &ast::Expression,
    ) -> Option<u32> {
        let gap_start = arrow_token_end(arrow);
        let body_start = body.span().start;
        let mut comments = self.comments_in_source_between(gap_start, body_start);
        let comment = comments.next()?;
        (comments.next().is_none()
            && comment.is_block
            && !comment.multiline
            && !self.has_newline_between(gap_start, comment.span.start)
            && self.has_newline_between(comment.span.end, body_start))
        .then_some(comment.span.start)
    }

    /// The hug arm's half of "does the `=>`→body gap break": `Some(run)` when a block run
    /// glued to `=>` that the author broke AFTER precedes a hug-eligible body — the geometry
    /// [`Self::breaking_value_leading_run`] asks in [`Self::build_arrow_expression_body`]'s
    /// hug arm, plus the two conditions that arm is reached through.
    ///
    /// ⚠️ **It exists so the CALL can ask the arrow's own question.** The gap breaks down two
    /// arms — [`Self::has_own_line_post_arrow_comment`] (a newline BEFORE the comment, or a
    /// line / multiline one) and this one (a newline AFTER it) — and prettier has no such
    /// split: `shouldPutBodyOnSameLine` is one boolean, and the `softline` that lands an
    /// `expandLastArg` call's `)` sits in the same group as the `line` that drops the body
    /// (`trailingSpace` in `print/arrow-function.js`), so the two move together by
    /// construction. tsv's call printers read only the first arm, so a gap broken by this one
    /// dropped the body while `))` stayed glued — and pass 2, now reading the emitted break as
    /// a newline BEFORE, moved the `)`. An F1 2-cycle, not a divergence; pinned by
    /// `calls/arrow_object_body_broke_after_comment` and by three `blanks:audit` shapes.
    ///
    /// The two extra conditions are the arm's preconditions, not this question's: a
    /// **trailing-paren comment** takes the retained-paren arm ABOVE the ladder (which asks
    /// the first arm alone), and a body that does not always hug never reaches the hug arm at
    /// all. `should_hug`'s remaining conjuncts cannot fire here — both require an ARROW body,
    /// and every caller has already walked to the terminal arrow.
    ///
    /// Geometry only: the arm also requires the body doc to `will_break`, which the caller
    /// answers against the body it is about to inject, so no probe builds a doc of its own.
    /// A body that FITS keeps the glued hug in both formatters (`=> /* c */ ({ a: 1 })`).
    pub(in crate::printer) fn arrow_gap_broke_after_run(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
        sig_end: u32,
        body_start: u32,
    ) -> Option<CommentVec<'a>> {
        let ast::ArrowFunctionBody::Expression(body) = &arrow.body else {
            return None;
        };
        if !self.arrow_body_hugs(self.view.expr(*body)) {
            return None;
        }
        // The retained-paren arm's own gate, asked through the shared predicate so the two
        // askers cannot drift ([`Self::arrow_body_shell_holds_comments`], whose ⚠️ states why
        // the widened reading is currently unreachable from here). The freeze is resolved the
        // same way the body arm resolves it, over the same `=>`→body gap; asked behind the hug
        // so the scan is paid only where an arm could still be taken.
        let frozen = self.value_head_frozen_span(sig_end, self.view.expr(*body).span());
        if self.arrow_body_shell_holds_comments(self.view.expr(*body), span.end, frozen) {
            return None;
        }
        self.broke_after_value_leading_run(sig_end, body_start)
    }
}
