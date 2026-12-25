// Print-context paren wrappers over `needs_parens`: the for-init `in` pairs and the region and
// clarity pairs.

use super::{
    ParenContext, Printer, SecondTypeArgs, clarity_pairs_behind_region_close,
    instantiation_keeps_pair_before_type_args, is_called_function, is_in_binary, needs_parens,
    next_significant_byte, paren_shell_close_after, region_close_opens_on_angle_bracket,
};
use crate::ast;
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// Wrap `doc` in parens when `expr` is an `in` binary built directly inside a
    /// `for` header init. Used at positions that build an expression *without* a
    /// [`fn@needs_parens`] check — assignment RHS, ternary branches/test, and the
    /// init clause's own expression/declarator — so the for-init `in` rule still
    /// applies there. Positions that already route through [`fn@needs_parens`] (call
    /// args, object values, binary operands, …) get the same wrap via that path.
    #[inline]
    pub(crate) fn wrap_for_init_in(&self, expr: &ast::Expression, doc: DocId) -> DocId {
        if self.for_init_in_needs_parens(expr) {
            self.arena.parens(doc)
        } else {
            doc
        }
    }

    /// The ambient for-header rule alone — an `in` binary lexically under a `for` init
    /// takes a pair whatever its position — for a seam that asks no [`ParenContext`] of
    /// its own (the assignment RHS): the verdict [`Self::wrap_for_init_in`] wraps by, and
    /// what such a seam hands the value-gap hoist as its pair
    /// ([`Self::hoisted_owned_value_gap_run_opt`]).
    pub(crate) fn for_init_in_needs_parens(&self, expr: &ast::Expression) -> bool {
        self.in_for_init.get() && is_in_binary(expr)
    }

    /// [`Self::wrap_for_init_in`] for a value the position FROZE.
    ///
    /// The ambient rule asks "is this node an `in` binary?" of the node a position holds,
    /// and that is enough for a printed value: every `in` deeper in the tree reaches a
    /// position of its own, which parenthesizes it there. A frozen slice has no deeper
    /// positions — it prints verbatim — so the question becomes "does this slice hand the
    /// header a bare `in` anywhere?" ([`Self::frozen_slice_hands_header_a_bare_in`]) and the
    /// one pair goes around the whole slice.
    ///
    /// `already_parenthesized` is the calling position's own answer to "is something else
    /// already putting a pair around this slice?" — its clarity parens, a retained author
    /// shell, a ternary branch's pair. Each site holds that fact; a second pair is valid but
    /// is neither prettier's output nor the unfrozen twin's.
    ///
    /// The wrap is keyed on the ambient init flag, not on the calling position's own `[?In]`
    /// threading, so a frozen arrow body at a `[+In]` host under the init (a call argument, an
    /// object value, a template substitution) takes the pair too. That matches its unfrozen
    /// twin, which prettier parenthesizes as well; prettier's FROZEN output prints that one
    /// bare and still parses, so it is the one cell of this family where tsv adds a pair a
    /// valid prettier output lacks. One answer is the NODE's rather
    /// than the position's and so is read here: every caller reaches
    /// [`Self::build_frozen_expression_doc`], which gives a `SequenceExpression` back the
    /// grouping pair it prints for itself. (The `for` init CLAUSE is the one place a frozen
    /// sequence prints bare, and it asks the walk directly rather than through this
    /// wrapper.)
    pub(crate) fn wrap_frozen_for_init_in(
        &self,
        expr: &ast::Expression,
        frozen: Span,
        already_parenthesized: bool,
        doc: DocId,
    ) -> DocId {
        let self_parenthesizing = matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_));
        if self.in_for_init.get()
            && !already_parenthesized
            && !self_parenthesizing
            && self.frozen_slice_hands_header_a_bare_in(expr, frozen.end)
        {
            self.arena.parens(doc)
        } else {
            doc
        }
    }

    /// Whether a frozen slice printed bare in a `for` header's init would hand the header
    /// an `in` it reads as the `for (x in y)` separator.
    ///
    /// The walk descends exactly the child positions the grammar threads `[?In]` through:
    /// a sequence's operands, an assignment's value (plain and compound), a binary's two
    /// operands (logical operators included), a conditional's test and ALTERNATE, an
    /// arrow's concise body, a `yield` / `yield*` argument, and an `as` / `satisfies`
    /// operand. A conditional's CONSEQUENT is absent on purpose: ecma262 gives it
    /// `AssignmentExpression[+In]` whatever the conditional's own parameter, so an `in`
    /// there is already legal (`for (a ? b in c : d; ;)` parses).
    ///
    /// Everything else is absent because its operand cannot BE an unparenthesized `in`
    /// binary: a prefix operator (`!`, `typeof`, `void`, `delete`, a sign, `await`, a
    /// `<T>` assertion) binds tighter, so `typeof a in b` is `(typeof a) in b` and the
    /// `in` is the root the walk already answers; a postfix `!`, a member access, a chain
    /// base and a template tag are the same story; and a call or `new` argument, an array
    /// element, an object value, a computed index, a template substitution and any braced
    /// body are `[+In]` in their own right.
    ///
    /// ⚠️ Two of those `[+In]` positions carry a spec-vs-tsc split rather than a clean
    /// skip: an **array element** and a **parameter default**. The spec threads `[+In]`
    /// into both, so `for (['a' in b]; ;)` and `for (function (q = 'a' in b) {}; ;)` are
    /// legal and V8 accepts them, but tsc reports `',' expected`; tsv's own parser sides
    /// with tsc on the arrow spelling (`for ((q = 'a' in b) => 1; ;) {}` is rejected at parse), and its
    /// unfrozen printer supplies the pair like prettier does. The frozen path supplies it
    /// too for a BARE element or default, through this position's own `needs_parens`. What
    /// is left is a DESCENDED `in` there (`[c || 'a' in b]`), which this walk does not reach
    /// because it does not descend into a `[+In]` position. Pre-existing, and not
    /// re-synthesized by the freeze.
    ///
    /// A child the AUTHOR parenthesized stops the walk: the slice is verbatim, so it
    /// carries that pair. The test is the next significant byte past the child, bounded by
    /// the slice's own end — unbounded it would find the pair the slice EXCLUDES (a clause
    /// written `(aaa, bbb in ccc)` freezes as `aaa, bbb in ccc`, with the author's `)`
    /// sitting just past the span) and call every such clause already parenthesized.
    ///
    /// Prettier's rule is the mirror image and has no boundary at all
    /// (`isPathInForStatementInitializer` walks every ancestor to the root), so the two
    /// agree on which `in`s are covered; they differ only in where the pair can go, which
    /// is what a verbatim slice decides.
    pub(crate) fn frozen_slice_hands_header_a_bare_in(
        &self,
        expr: &ast::Expression,
        slice_end: u32,
    ) -> bool {
        use ast::ExpressionKind as E;
        if is_in_binary(expr) {
            return true;
        }
        let reaches = |child: &ast::Expression| {
            !self.frozen_slice_child_is_parenthesized(child, slice_end)
                && self.frozen_slice_hands_header_a_bare_in(child, slice_end)
        };
        match &expr.kind {
            E::SequenceExpression(seq) => self
                .view
                .expr_list(seq.expressions)
                .iter()
                .any(|e| reaches(self.view.expr(*e))),
            E::AssignmentExpression(assign) => reaches(self.view.expr(assign.right)),
            E::BinaryExpression(binary) => {
                reaches(self.view.expr(binary.left)) || reaches(self.view.expr(binary.right))
            }
            E::ConditionalExpression(cond) => {
                reaches(self.view.expr(cond.test)) || reaches(self.view.expr(cond.alternate))
            }
            &E::ArrowFunctionExpression(arrow) => match &self.view.arrow_fn(arrow).body {
                ast::ArrowFunctionBody::Expression(body) => reaches(self.view.expr(*body)),
                ast::ArrowFunctionBody::BlockStatement(_) => false,
            },
            // `yield AssignmentExpression[?In]`, `yield*` alike; a bare `yield` has none.
            E::YieldExpression(yield_expr) => {
                self.view.opt_expr(yield_expr.argument).is_some_and(reaches)
            }
            // `'a' in b as T` parses as a cast OVER the binary, so the `in` is the cast's
            // operand rather than the root.
            E::TSAsExpression(cast) => reaches(self.view.expr(cast.expression)),
            E::TSSatisfiesExpression(cast) => reaches(self.view.expr(cast.expression)),
            _ => false,
        }
    }

    /// Whether the author wrote a grouping pair around `child` inside a frozen slice that
    /// ends at `slice_end` — read as "the next significant byte past the child, still
    /// inside the slice, is `)`". See [`Self::frozen_slice_hands_header_a_bare_in`] for why
    /// the bound is load-bearing.
    fn frozen_slice_child_is_parenthesized(&self, child: &ast::Expression, slice_end: u32) -> bool {
        next_significant_byte(self.source, child.span().end, slice_end)
            .is_some_and(|pos| self.source.as_bytes()[pos] == b')')
    }

    /// Print-context-aware wrapper over the free [`fn@needs_parens`]: supplies the
    /// ambient for-header-init flag so the for-init `in` rule applies at every
    /// call site without threading the flag by hand. Prefer this inside `Printer`
    /// methods; the free function (which still requires the flag explicitly) is
    /// only for the few free helpers that have no `self`.
    ///
    /// It also withholds a clarity pair where it would commit a type-argument list
    /// ([`Self::clarity_pair_is_withheld`]), and the assignment pair a comma-list region
    /// leaves out where the author wrote none ([`Self::region_withholds_assignment_pair`]),
    /// and prints the pairs such a region keeps where the author wrote them
    /// ([`Self::region_keeps_authored_pair`]), and the pair a comparison owes when its
    /// region-closing `>` is followed by a `<` ([`Self::comparison_owes_region_pair`]).
    #[inline]
    pub(crate) fn needs_parens(&self, expr: &ast::Expression, ctx: ParenContext) -> bool {
        (needs_parens(self.view, expr, ctx, self.in_for_init.get())
            && !self.clarity_pair_is_withheld(expr, ctx)
            && !self.region_withholds_assignment_pair(expr, ctx))
            || ((self.has_relational_sibling_pairs.get() || self.has_region_source_marks.get())
                && self.region_keeps_authored_pair(expr, ctx))
            || self.comparison_owes_region_pair(expr)
    }

    /// Whether `expr` is a comparison whose `>` may close a type-argument region and whose
    /// right operand prints a `<` first, so it owes a pair of its own at every position
    /// (`needs_parens`'s `region_close_opens_on_angle_bracket`): `fn(a < b, (c > <U>x))`.
    ///
    /// Asked by [`Self::needs_parens`] and, for the positions that decide their pair
    /// without it, through [`Self::relational_sibling_pair_is_kept`].
    #[inline]
    pub(in crate::printer) fn comparison_owes_region_pair(&self, expr: &ast::Expression) -> bool {
        matches!(
            &expr.kind,
            ast::ExpressionKind::BinaryExpression(binary)
                if binary.may_close_type_arguments && self.region_close_opens_on_angle_bracket(binary)
        )
    }

    /// [`Self::comparison_owes_region_pair`]'s walk, out of line: a comparison behind an open
    /// `<` region is the rare one.
    #[cold]
    #[inline(never)]
    fn region_close_opens_on_angle_bracket(&self, close: &ast::BinaryExpression) -> bool {
        region_close_opens_on_angle_bracket(
            self.view,
            close,
            self.in_for_init.get(),
            |operand| self.source_holds_pair_around(operand),
            |operand| self.region_adds_pair(operand),
        )
    }

    /// The pairs a comma-list region keeps where the author wrote them, asked only in a
    /// document that marked one: an authored pair around a node holding either end of it, at
    /// every position ([`Self::region_adds_pair`]), and the shell around an
    /// assignment target or the head a `typeof` / unary `-` operand opens on
    /// ([`Self::region_keeps_shell`]).
    #[cold]
    #[inline(never)]
    fn region_keeps_authored_pair(&self, expr: &ast::Expression, ctx: ParenContext) -> bool {
        self.region_adds_pair(expr)
            || (matches!(
                ctx,
                ParenContext::AssignmentTarget { .. }
                    | ParenContext::Callee { .. }
                    | ParenContext::TaggedTemplateTag
                    | ParenContext::NonNull
            ) && self.region_keeps_shell(expr))
    }

    /// Whether `expr` is an assignment at one of the positions whose pair is the printer's
    /// style — an argument or array element, a property value, a template substitution, an
    /// arrow body — that a comma-list region prints bare ([`Self::region_withholds_pair`]).
    /// The sequence operand, which prints its pair itself, asks the region directly.
    #[inline]
    fn region_withholds_assignment_pair(&self, expr: &ast::Expression, ctx: ParenContext) -> bool {
        self.has_region_source_marks.get()
            && matches!(
                ctx,
                ParenContext::Argument
                    | ParenContext::ObjectPropertyValue
                    | ParenContext::TemplateLiteralExpression
                    | ParenContext::ArrowBody
            )
            && matches!(expr.kind, ast::ExpressionKind::AssignmentExpression(_))
            && self.region_withholds_pair(expr)
    }

    /// Whether `expr`, at the position `ctx`, is a node whose clarity pair
    /// [`Self::withhold_clarity_pairs_behind_region_close`] recorded — a binary operand's,
    /// or a called or tagging function expression's. Asked only once the position has
    /// answered that it would print a pair, so every other expression pays nothing.
    ///
    /// The chain linearizer answers the same question for a base that is its first
    /// call's callee, off the same marks ([`Self::linearize_input`]).
    #[cold]
    fn clarity_pair_is_withheld(&self, expr: &ast::Expression, ctx: ParenContext) -> bool {
        let takes_a_clarity_pair = match ctx {
            ParenContext::BinaryLeft { .. } | ParenContext::BinaryRight { .. } => matches!(
                expr.kind,
                ast::ExpressionKind::AwaitExpression(_)
                    | ast::ExpressionKind::BinaryExpression(_)
                    | ast::ExpressionKind::UnaryExpression(_)
                    | ast::ExpressionKind::TSTypeAssertion(_)
                    | ast::ExpressionKind::TSInstantiationExpression(_)
            ),
            ParenContext::Callee { .. } | ParenContext::TaggedTemplateTag => {
                is_called_function(expr)
            }
            _ => false,
        };
        takes_a_clarity_pair && self.withheld_clarity_pair_targets.is_marked(expr.span())
    }

    /// Record the nodes that print BARE behind `expr`, where it is a `>` / `>>` / `>>>`
    /// that may close a type-argument region
    /// (`BinaryExpression::may_close_type_arguments`): a `(` the printer invents directly
    /// behind that token commits the list on any line, so the clarity pairs between it
    /// and the right operand's first token are left out. The rule, what ends its walk
    /// and what it leaves behind: `needs_parens`'s `clarity_pairs_behind_region_close`.
    ///
    /// Called by both chain collectors on every binary they visit, ahead of any operand's
    /// build, beside [`Self::mark_dividend_tail`] — a flattened chain's inner comparison
    /// is visited, never built as a node.
    #[inline]
    pub(in crate::printer) fn withhold_clarity_pairs_behind_region_close(
        &self,
        expr: &ast::BinaryExpression,
    ) {
        if expr.may_close_type_arguments {
            self.record_withheld_clarity_pairs(expr);
        }
    }

    /// [`Self::withhold_clarity_pairs_behind_region_close`]'s recording, out of line: a
    /// comparison behind an open `<` region is the rare one.
    #[cold]
    fn record_withheld_clarity_pairs(&self, close: &ast::BinaryExpression) {
        let withheld = clarity_pairs_behind_region_close(
            self.view,
            close,
            self.in_for_init.get(),
            |operand| self.source_holds_pair_around(operand),
        );
        for span in withheld {
            self.withheld_clarity_pair_targets.mark(span);
        }
    }

    /// Whether the author wrote a paren pair directly around `expr`: the token before it
    /// is a `(` and the token after it a `)`, whitespace and comments stepped over. Read
    /// only where one side of `expr` is its parent's own token, so a `(` right before and
    /// a `)` right after are a pair around `expr` itself or around a run of pairs that
    /// begins and ends on it.
    pub(super) fn source_holds_pair_around(&self, expr: &ast::Expression) -> bool {
        paren_shell_close_after(self.source, expr.span().end).is_some()
            && self.prev_significant_byte(expr.span().start) == Some(b'(')
    }

    /// [`Self::needs_parens`] at a position a division's left operand can END on — a prefix
    /// unary's argument, a binary's right operand, an angle-bracket assertion's expression,
    /// the three `Printer::mark_dividend_tail` descends through — where a function or class
    /// expression recorded there takes a pair as well ([`Self::is_dividend_tail`]).
    #[inline]
    pub(crate) fn needs_parens_at_operand_end(
        &self,
        expr: &ast::Expression,
        ctx: ParenContext,
    ) -> bool {
        self.needs_parens(expr, ctx) || self.is_dividend_tail(expr)
    }

    /// Whether the pair `expr` prints at an operand's end ([`Self::needs_parens_at_operand_end`])
    /// is a comma-list region's alone. A host with a pair of its own around the operand — the
    /// unary shell that holds a comment, the angle-bracket cast's broken one — prints that one
    /// pair for both: on the next pass its own is the author's, which the region would keep
    /// inside it.
    pub(in crate::printer) fn operand_pair_is_the_regions(
        &self,
        expr: &ast::Expression,
        ctx: ParenContext,
    ) -> bool {
        self.region_adds_pair(expr)
            && !needs_parens(self.view, expr, ctx, self.in_for_init.get())
            && !self.is_dividend_tail(expr)
    }

    /// Whether `expr` is a function or class expression a division's left operand ends on
    /// ([`Self::dividend_tail_targets`]).
    #[inline]
    pub(crate) fn is_dividend_tail(&self, expr: &ast::Expression) -> bool {
        matches!(
            expr.kind,
            ast::ExpressionKind::FunctionExpression(_) | ast::ExpressionKind::ClassExpression(_)
        ) && self.dividend_tail_targets.is_marked(expr.span())
    }

    /// The byte before `pos` once whitespace — the lexer's JavaScript class — and comments
    /// are stepped over backwards: the reverse of [`next_significant_byte`], reading the
    /// comment table rather than the bytes to know where a comment began.
    pub(super) fn prev_significant_byte(&self, pos: u32) -> Option<u8> {
        self.prev_significant_pos(pos)
            .map(|at| self.source.as_bytes()[at as usize])
    }

    /// Where [`Self::prev_significant_byte`]'s byte sits — the offset of the last byte
    /// before `pos` that is neither whitespace nor comment text.
    pub(crate) fn prev_significant_pos(&self, mut pos: u32) -> Option<u32> {
        loop {
            while let Some(c) = self.source[..pos as usize].chars().next_back()
                && tsv_lang::is_js_whitespace(c)
            {
                pos -= c.len_utf8() as u32;
            }
            if pos == 0 {
                return None;
            }
            let before = self.comments.partition_point(|c| c.span.start < pos);
            match before.checked_sub(1).map(|i| self.comments[i].span) {
                Some(comment) if comment.end >= pos => pos = comment.start,
                _ => return Some(pos - 1),
            }
        }
    }

    /// [`instantiation_keeps_pair_before_type_args`] over this printer's source.
    pub(crate) fn instantiation_keeps_pair(
        &self,
        head: &ast::Expression,
        follow: SecondTypeArgs,
    ) -> bool {
        instantiation_keeps_pair_before_type_args(self.view, self.source, head, follow)
    }
}
