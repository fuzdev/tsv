// `await` and `yield` expression docs.

use crate::ast::{self, ExpressionKind};
use crate::printer::comments::{
    leading_decorated_class, left_spine_holds_decorated_class, left_spine_shell_is_comment_free,
};
use crate::printer::statements::restricted_production::ArgumentHang;
use crate::printer::{ParenContext, Printer};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::{
    DocBuf,
    arena::{DocId, LeadingBreak},
};

impl<'a> Printer<'a> {
    /// Build a Doc for an await expression
    pub(in crate::printer) fn build_await_doc(
        &self,
        await_expr: ast::AwaitExpression,
        await_expr_span: Span,
    ) -> DocId {
        let argument = self.view.expr(await_expr.argument);
        let d = self.d();

        // Preserve comments from stripped grouping parens: `await (/** @type {T} */ expr)`
        let keyword_end = await_expr_span.start + "await".len() as u32;
        // `await` argument — an `ancestorNameMap` value position.
        self.mark_ternary_extra_indent(argument);
        let argument_start = argument.span().start;
        // The `await`→operand value head ([`Printer::value_head_frozen_span`]): an own-line
        // directive in the gap freezes the whole operand. Resolved ONCE, above the arms, so
        // every route to the operand's doc carries it — the grouping parens `await` needs are
        // the PRINTER's and stay outside the slice, exactly as at every other value head.
        let frozen = self.value_head_frozen_span(keyword_end, argument.span());
        // The ordinary dispatch, so a binary operand takes the continuation-indent default
        // (`AwaitExpression` is in neither of prettier's exempt lists). The grouping parens
        // the operand needs are the PRINTER's and stay outside this doc. A FROZEN operand
        // emits the author's bytes, where no layout rule applies.
        let operand_doc = || {
            frozen.map_or_else(
                || self.build_expression_doc(argument),
                |frozen| self.build_frozen_expression_doc(argument, frozen),
            )
        };

        // A comment in a shell below the pair `await` gives its operand leads the whole
        // operand from the keyword gap, ahead of that pair, which is where the reparse reads
        // it (`Printer::left_spine_run_claim`): the gap runs to the claimed region's end. So
        // does a run the operand's doc would OPEN with on a line of its own, pair or no
        // pair: printed by the operand, it lands below `await` flush, where the reparse
        // reads it as the keyword gap's and hangs the operand (`await ((// c⏎(a) || d).e)`).
        let claim = self.left_spine_run_claim(await_expr_span, keyword_end, argument, || {
            self.needs_parens(argument, ParenContext::AwaitArgument)
                || self.left_spine_shell_has_own_line_comment(argument)
        });
        let gap_end = claim.map_or(argument_start, |claim| claim.region.end.max(argument_start));
        // A run the claim declines — one holding an honored directive, which stays with the
        // construct that freezes ([`Printer::left_spine_declined_run_leads`]) — still opens the
        // operand's doc on a line of its own, so the operand hangs below `await` as a claimed
        // run would: flush, the reparse reads the directive as the keyword's, inert.
        let unclaimed_run_hangs = claim.is_none() && self.left_spine_declined_run_leads(argument);
        self.with_left_spine_claim(claim, || {
            // `await` binds tighter than a binary / ternary operand (`await x + y` is
            // `(await x) + y`), so those take the precedence pair; a trailing comment retains a
            // redundant one. Mirrors `build_spread_doc`.
            let argument_doc = self.build_keyword_operand_pair_doc(
                argument,
                ParenContext::AwaitArgument,
                await_expr_span.end,
                frozen.is_some(),
                operand_doc,
            );

            // The keyword→operand gap, shared with `new`→callee. The run is emitted OUTSIDE
            // any parens the operand needs — the gap belongs to the keyword, not to a pair
            // the printer must emit — so it answers one way whether or not the operand's
            // precedence happens to require one. A comment the author wrote INSIDE those
            // parens is glued to the operand and therefore owned, so it never reaches this
            // axis and keeps its place (the `grouped_operand_comment` divergence).
            //
            // The argument hangs whole below the run when the gap hangs
            // ([`Printer::keyword_value_hang_doc`]) — `await /* c */⏎fn({…})` stays broken, and
            // `await` is not a restricted production, so the break is layout, not ASI (contrast
            // `yield`). A resolved freeze always hangs, since an honored directive hangs what
            // follows it; the inline arm glues the run to the keyword, where a directive would be
            // inert and the freeze lost on the next pass.
            let hung = if unclaimed_run_hangs {
                Some(argument_doc)
            } else {
                self.keyword_value_hang_doc(keyword_end, gap_end, || argument_doc)
            };
            if let Some(argument_doc) = hung {
                return self.build_keyword_hang_doc("await", keyword_end, gap_end, argument_doc);
            }
            debug_assert!(frozen.is_none(), "an await→operand freeze must hang");
            match self.build_inline_comments_between_doc_trailing_space_opt(keyword_end, gap_end) {
                Some(run) => d.concat(&[d.text("await "), run, argument_doc]),
                None => d.concat(&[d.text("await "), argument_doc]),
            }
        })
    }

    /// Build a Doc for a yield expression
    pub(in crate::printer) fn build_yield_doc(
        &self,
        yield_expr: ast::YieldExpression,
        yield_expr_span: Span,
    ) -> DocId {
        let Some(target) = self.yield_operand_class_pair_target(yield_expr, yield_expr_span) else {
            return self.build_yield_doc_inner(yield_expr, yield_expr_span);
        };
        let prev = self.leftmost_pair_target.replace(Some(target));
        let doc = self.build_yield_doc_inner(yield_expr, yield_expr_span);
        self.leftmost_pair_target.set(prev);
        doc
    }

    /// The decorated class at a plain `yield` operand's leftmost position whose AUTHORED pair
    /// the printer keeps — `yield (@dec class {}).x` — or `None`.
    ///
    /// The pair is kept, never added: a bare `yield @dec class {}` is grammatical (tsc reads
    /// it, and prettier prints it), but acorn — Svelte's parser — rejects an `@` right after
    /// `yield`, so stripping an authored pair would turn a component that compiles into one
    /// that does not. `yield*` reads the `@` fine in every parser and takes no pair.
    ///
    /// The pair is the class's unless the operand already prints one ahead of the `@`, which
    /// then carries the class's `(` — three such pairs, and the class takes no second:
    ///
    /// - **the operand's own required pair**: an assignment (`yield (x = 1)`), a sequence, or
    ///   any pair on the printed left spine between the operand and the class
    ///   ([`leading_decorated_class`] stops at the first one). This is also what keeps the
    ///   rule a fixed point: a `(` the printer writes right before the `@` for one of these
    ///   three is read by the same test on the next pass, which declines it the same way;
    /// - **a comment kept before the `)` of the author's shell around the WHOLE operand**,
    ///   which retains that shell ([`Self::build_keyword_operand_pair_doc`]);
    /// - **the hanging restricted-production pair** (`yield (⏎// c⏎…⏎)`), which the hang
    ///   arms of [`Self::build_yield_doc_inner`] clear the target under.
    ///
    /// An author's pair around the WHOLE operand (`yield (@dec class {}.x)`) is read as the
    /// class's: the `(` stands right before the `@` either way, and the pair moves onto the
    /// class, which is where the reparse needs it.
    ///
    /// One authoring keeps no pair at all: a comment on the page inside the author's shell
    /// around the class alone, behind the class (`yield (@dec class {} // c⏎) < 1`,
    /// `yield (@dec class {} /* c */).x`). What follows that shell prints the comment — a
    /// retained comment shell, an operator's or a member's gap — so a pair of the class's
    /// own would close ahead of it and print twice or move it. The class prints bare there,
    /// as it does without the rule, which acorn rejects; behind a `!` / `as` / `satisfies`
    /// tail the retained comment shell keeps the author's `(` instead.
    // TODO: the class's pair could print that comment inside itself and claim it, which
    // would keep the pair here and fix the arrow-body and statement-start twins of this
    // shape (`() => (@dec class {} // c⏎)!.x` breaks F1 the same way). It needs a claim
    // every one of those followers reads.
    fn yield_operand_class_pair_target(
        &self,
        yield_expr: ast::YieldExpression,
        yield_expr_span: Span,
    ) -> Option<Span> {
        let arg = self
            .view
            .expr(yield_expr.argument.filter(|_| !yield_expr.delegate)?);
        if self.needs_parens(arg, ParenContext::YieldArgument) {
            return None;
        }
        let class = leading_decorated_class(self.view, arg)?;
        if self.prev_significant_byte(class.span.start) != Some(b'(')
            || self.has_comments_on_page_between(arg.span().end, yield_expr_span.end)
        {
            return None;
        }
        // A comment inside the author's shell around the class ALONE, behind the class
        // (`yield (@dec class {} // c⏎) < 1`), belongs to whatever follows the shell: a
        // retained comment shell, an operator's gap, a member gap. The class's own pair
        // would close ahead of it, printing a second pair or moving the comment on the next
        // pass, so the class takes none and the line prints as it did without the rule.
        let mut end = class.span.end;
        while let Some(close) = self.paren_shell_close_after(end) {
            if close > yield_expr_span.end {
                break;
            }
            if self.has_comments_on_page_between(end, close) {
                return None;
            }
            end = close;
        }
        Some(class.span)
    }

    /// [`Self::build_yield_doc`] once its leftmost-class target is set.
    fn build_yield_doc_inner(
        &self,
        yield_expr: ast::YieldExpression,
        yield_expr_span: Span,
    ) -> DocId {
        let d = self.d();
        let keyword = if yield_expr.delegate {
            "yield*"
        } else {
            "yield"
        };
        let Some(arg) = self.view.opt_expr(yield_expr.argument) else {
            return d.text(keyword);
        };

        // The gap starts at the end of the bare `yield`, never past a computed `*`:
        // `yield*` is one fixed string in the OUTPUT, but in the source the `*` follows
        // whatever the author wrote between the two (`yield/* c */* x`), so measuring the
        // gap as `+ "yield*".len()` lands inside that comment and both scans below start
        // past it — dropping it. A keyword's own bytes can hold no comment, so its end
        // bounds the region exactly; the `*` then sits inside the gap, which is harmless
        // because both readers look for comments (and `(`) rather than slicing text.
        let keyword_end = yield_expr_span.start + "yield".len() as u32;
        // `yield` argument — an `ancestorNameMap` value position.
        self.mark_ternary_extra_indent(arg);
        let argument_start = arg.span().start;

        // A comment that forces the break takes the parenthesized form. `yield` is a
        // restricted production (`yield [no LineTerminator here] AssignmentExpression`,
        // ECMA-262 §15.5), so without the parens ASI ends the `yield` at the newline and
        // the operand becomes a separate expression statement — the `yield` silently
        // loses its argument. Same gate and same layout as its `return`/`throw` siblings;
        // see `build_hanging_paren_doc` for the shared rule, and
        // docs/conformance_prettier_ts_comments.md §Comment relocation for why prettier (whose own
        // retention is scoped to those two) diverges here.
        let hang = self.argument_hang(yield_expr_span.start, arg);
        if matches!(hang, ArgumentHang::Always) {
            // Shared with `return`/`throw` (`build_comment_paren_doc`), the three restricted
            // productions on one path: a same-line-as-`(` `//` comment trails the `(`, a
            // sequence operand renders bare, and a comment before the `)` stays inside. The
            // boundary is discarded — `yield` is an expression, so its enclosing statement
            // (not this doc) appends the `;`, and `yield_expr_span.end` is the `)`. The
            // hanging pair is the one a leftmost decorated class needs, so it takes no second.
            let prev = self.leftmost_pair_target.replace(None);
            let (hanging, _boundary) = self.build_restricted_production_paren_doc(
                keyword,
                keyword_end,
                arg,
                yield_expr_span.end,
            );
            self.leftmost_pair_target.set(prev);
            return hanging;
        }

        let mut parts: DocBuf = smallvec![d.text(keyword), d.text(" ")];
        // Every remaining comment is glued to the keyword with the operand after it on
        // some line, so the operand is pulled up onto the comment's line rather than
        // keeping the author's break — the break would be ASI, not layout.
        let leading_comments_opt = self.build_rhs_comments_glued_opt(keyword_end, argument_start);

        // An assignment operand takes clarity parens (`yield (x ??= y)`); a trailing
        // comment retains a redundant pair.
        let argument_doc = self.build_keyword_operand_pair_doc(
            arg,
            ParenContext::YieldArgument,
            yield_expr_span.end,
            false,
            || self.build_hanging_sequence_operand_doc(arg),
        );

        // The keyword→operand run prints OUTSIDE the operand's pair, as at `await`: the gap
        // belongs to the keyword, and the author wrote it ahead of any `(` there. Asking the
        // pair of the gap's comment is how `yield /* c */ (a = b)` lost its parens.
        let tail = self.prepend_opt(leading_comments_opt, argument_doc);

        // The built operand is the authority on ASI, as at `return` / `throw`
        // (`Printer::argument_leading_break`): a line it ends ahead of its first token in
        // every layout takes the hanging pair, and one it ends only when a group breaks
        // takes a pair printed with that break. Gated on page, since a comment the operand
        // owns is invisible to the gap's emit axis and still prints there (in the gap's own
        // stripped `(` or the operand's left-spine shell).
        // A member gap the source shows an own-line comment in hangs only when the operand's
        // doc prints that comment on a line of its own (`ArgumentHang`).
        let edge = if self.argument_gap_hangs(&hang, tail) {
            LeadingBreak::Hard
        } else if self.has_comments_on_page_between(keyword_end, argument_start)
            || !left_spine_shell_is_comment_free(self.source, argument_start)
        {
            self.argument_leading_break(tail)
        } else {
            LeadingBreak::None
        };
        match edge {
            LeadingBreak::Hard => {
                // the hanging pair is a leftmost decorated class's, as above
                let prev = self.leftmost_pair_target.replace(None);
                let (hanging, _boundary) = self.build_restricted_production_paren_doc(
                    keyword,
                    keyword_end,
                    arg,
                    yield_expr_span.end,
                );
                self.leftmost_pair_target.set(prev);
                hanging
            }
            LeadingBreak::Soft | LeadingBreak::None
                if let ExpressionKind::BinaryExpression(binary) = &arg.kind
                    && (matches!(edge, LeadingBreak::Soft)
                        || self.yield_binary_takes_hanging_pair(
                            yield_expr,
                            yield_expr_span,
                            arg,
                        )) =>
            {
                self.build_yield_binary_pair_doc(parts, leading_comments_opt, binary, arg)
            }
            LeadingBreak::Soft => {
                let pair = self.build_asi_soft_pair(tail);
                self.debug_assert_argument_edge_holds(pair);
                parts.push(pair);
                d.concat(&parts)
            }
            LeadingBreak::None => {
                self.debug_assert_argument_edge_holds(tail);
                parts.push(tail);
                d.concat(&parts)
            }
        }
    }

    /// Whether a binary `yield` operand whose edge prints no break still takes the binary
    /// arm's pair ([`Self::build_yield_binary_pair_doc`]): no pair the target, the operand
    /// or a leftmost decorated class owes of its own, and no comment past the operand. A
    /// pair a comma-list region keeps around the operand, or a comparison there owes, is the
    /// arm's own once it breaks.
    fn yield_binary_takes_hanging_pair(
        &self,
        yield_expr: ast::YieldExpression,
        yield_expr_span: Span,
        arg: &ast::Expression,
    ) -> bool {
        self.leftmost_pair_target.get().is_none()
            && (!self.needs_parens(arg, ParenContext::YieldArgument)
                || self.relational_sibling_pair_is_kept(arg))
            && (yield_expr.delegate || !left_spine_holds_decorated_class(self.view, arg))
            && !self.has_comments_on_page_between(arg.span.end, yield_expr_span.end)
    }

    /// The binary arm of [`Self::build_yield_doc_inner`], appended to `parts` (the keyword
    /// and its space).
    fn build_yield_binary_pair_doc(
        &self,
        mut parts: DocBuf,
        leading_comments_opt: Option<DocId>,
        binary: &ast::BinaryExpression,
        arg: &ast::Expression,
    ) -> DocId {
        let d = self.d();
        // The binary arm's pair, as at `return` (`Printer::build_binary_paren_doc`): the ungrouped
        // chain, grouped inside the broken pair and flat in the keyword's group. Taken with no
        // break owed too, as prettier's `yield` shares `return`'s argument printer: a chain too
        // wide for the line breaks inside the pair. A comment past the operand keeps the operand's
        // own layout, and so does a leftmost decorated class under a plain `yield`: the pair would
        // open right before its `@`, which the next pass reads as the author's pair around the
        // class (`build_yield_doc`) and moves onto it — a known gap, since the bare form is the one
        // acorn rejects; closing it means telling that pair from the author's by its `)`. A pair
        // a comma-list region keeps around the operand prints flat too, and breaks to the same
        // form: the bare operand's broken pair is one the next pass reads as the author's.
        //
        // TODO: a width window here is not F1: `yield ((/* d */⏎a).b ** Z) ** q` with `Z` a run of
        // 68–80 `z`s at a two-tab depth (`yield*`: 67–80; the window moves with the indentation)
        // breaks the chain on the first pass and prints a different form on the second. `return` /
        // `throw` close the same window by gluing the comment's line
        // (`DocArena::glue_leading_comment_lines`), which measured worse here, so the boundary the
        // `left_spine_shell_comment_nested_pair` fixture pins (83 `z`s) sits past the window rather
        // than in it.
        let chain = self.build_binary_chain_doc_ungrouped(binary, arg.span);
        let expr_doc = self.prepend_opt(leading_comments_opt, chain);
        let broken = d.concat(&[
            d.text("("),
            d.indent(d.concat(&[d.softline(), d.group(expr_doc)])),
            d.softline(),
            d.text(")"),
        ]);
        let flat = if self.needs_parens(arg, ParenContext::YieldArgument) {
            self.prepend_opt(leading_comments_opt, d.parens(chain))
        } else {
            expr_doc
        };
        let pair = d.if_break(broken, flat);
        let force_break = d.will_break(expr_doc);
        if cfg!(debug_assertions) {
            self.debug_assert_argument_edge_holds(if force_break {
                d.group_break(pair)
            } else {
                d.group(pair)
            });
        }
        parts.push(pair);
        let inner = d.concat(&parts);
        if force_break {
            d.group_break(inner)
        } else {
            d.group(inner)
        }
    }
}
