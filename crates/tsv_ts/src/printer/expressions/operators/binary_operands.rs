// Binary chain collection, operand docs, and minted pairs.

use super::{
    ChainEndShape, ChainOperand, ChainOperator, MintedPairFollower, OperandBuf, OperatorBuf,
};
use crate::ast::{self, BinaryOperator, Expression, ExpressionKind};
use crate::printer::ignore::FrozenOperandPair;
use crate::printer::{
    ParenContext, Printer, RunLeadingBlank, class_expr_has_decorators, flattened_left_operand,
};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};

impl<'a> Printer<'a> {
    /// Collect all operands (with spans) and operators from a chain of binary expressions
    ///
    /// Uses `should_flatten()` to determine which operators can be chained together.
    /// Flattens both left and right sides when operators are compatible (e.g., `&&`, `||`).
    ///
    /// `ends_chain` says whether `expr`'s right operand is the chain's LAST operand — true
    /// at the root, carried through a rebalanced right side, false down a flattened left
    /// one — which is the one operand whose pair can hold a run nothing after it in the
    /// chain can end ([`Self::build_chain_end_operand`]).
    pub(super) fn collect_binary_chain_with_spans(
        &self,
        expr: &ast::BinaryExpression,
        operands: &mut OperandBuf,
        operators: &mut OperatorBuf,
        chain_start: u32,
        ends_chain: bool,
    ) {
        let (spine, node) = self.binary_left_spine(expr);
        let left = self.view.expr(node.left);
        // The LEFTMOST operand — the first one the collector pushes — takes the erased-paren
        // freeze over the chain's leading region, which the chain itself emits
        // ([`Self::wrap_chain_with_paren_comments`]). A later operand's shell keeps the
        // ordinary builder: its erased-paren region belongs to the operator gap before it,
        // which is a separate question.
        // The operand→operator gap opens at the operand's printed end
        // ([`Self::operand_operator_gap_start`]), the region claimed from the operand's doc —
        // unless a directive freezes the leftmost operand, whose slice prints its shells.
        let gap = self.operand_operator_gap_start(left);
        let gap = if gap < left.span().end
            && operands.is_empty()
            && self
                .left_spine_operand_frozen_span(chain_start, left)
                .is_some()
        {
            left.span().end
        } else {
            gap
        };
        let doc = self.with_claimed_right_spine_run(gap, left.span().end, || {
            self.build_left_spine_operand_doc_if(
                operands.is_empty(),
                chain_start,
                left,
                FrozenOperandPair::position(ParenContext::BinaryLeft {
                    parent_op: node.operator,
                }),
                || self.build_binary_operand_doc(left, node.operator, false),
            )
        });
        operands.push(ChainOperand {
            doc,
            span: Span::new(left.span().start, gap),
        });
        // Beneath a rebalanced right side the leftmost leaf is the right operand of the
        // operator the link pushed ahead of it; at the chain's root there is none.
        ChainOperator::mark_hug(operators, left);
        for (depth, &node) in spine.iter().enumerate().rev() {
            self.collect_binary_chain_link(
                node,
                operands,
                operators,
                chain_start,
                ends_chain && depth == 0,
            );
        }
    }

    /// One link of [`Self::collect_binary_chain_with_spans`]'s chain, its left side
    /// collected: its operator, then its right operand — flattened in turn where prettier
    /// rebalances it. `ends_chain` as there.
    fn collect_binary_chain_link(
        &self,
        expr: &ast::BinaryExpression,
        operands: &mut OperandBuf,
        operators: &mut OperatorBuf,
        chain_start: u32,
        ends_chain: bool,
    ) {
        let right = self.view.expr(expr.right);
        // Add current operator
        operators.push(ChainOperator::of(expr));

        // Also flatten the right side where prettier rebalances it ([`Self::flattenable_right`]).
        if let Some(right_binary) = self.flattenable_right(expr, ends_chain) {
            self.collect_binary_chain_with_spans(
                right_binary,
                operands,
                operators,
                chain_start,
                ends_chain,
            );
            return;
        }

        // Right operand can't be flattened - add as-is
        ChainOperator::mark_hug(operators, right);
        operands.push(if ends_chain {
            self.build_chain_end_operand(right, expr.operator)
        } else {
            let gap = self.operand_operator_gap_start(right);
            ChainOperand {
                doc: self.with_claimed_right_spine_run(gap, right.span().end, || {
                    self.build_binary_operand_doc(right, expr.operator, true)
                }),
                span: Span::new(right.span().start, gap),
            }
        });
    }

    /// The chain's LAST operand, when the pair its position requires holds a run that
    /// would defer: a `//`, a multi-line block, or a comment the author gave its own line,
    /// between the operand and the pair's `)` (`x - (y - z // c⏎)`).
    ///
    /// Every other operand's pair is followed by an operator, and the operand→operator gap
    /// emitter ends the line there. The last one's is followed by nothing the chain owns:
    /// left to [`Self::wrap_chain_with_paren_comments`], the run defers past the pair's
    /// `)` to the end of the ENCLOSING line — flushed inside an enclosing list, but past a
    /// statement's `;` (merging with a comment already there, in prettier) and past a
    /// Svelte tag's `}` into rendered page text. A deferred run must not leave the
    /// construct it was written in (`docs/comments.md` §Trailing and dangling runs), and
    /// this pair is still in the output to hold it, so the pair keeps the run and opens
    /// around it: the operand one indent in, the run behind it in authored order, the `)`
    /// back out on its own line — the expanded shell every required pair in the family
    /// takes (the unary comment-holder, the non-null operand, the return and export
    /// operands).
    ///
    /// The opened pair owns its `(`→operand gap too, so the returned span covers the
    /// whole pair: the chain's operator→operand gap ends at the `(`, and its own
    /// trailing-paren emitter starts after the `)`, neither printing a run a second time. A
    /// run of same-line single-line blocks prints inline and cannot escape, so it keeps the
    /// ordinary path.
    fn build_chain_end_operand(
        &self,
        operand: &Expression,
        parent_op: BinaryOperator,
    ) -> ChainOperand {
        let span = operand.span();
        match self.chain_end_operand_shape(operand, parent_op) {
            ChainEndShape::Bare => {
                // The comments a pair a region keeps around this operand prints behind its `)`
                // ([`Self::build_minted_pair_doc`]) end the chain, so the chain's own trailing
                // emitter prints them ([`Self::wrap_chain_with_paren_comments`]), past the
                // continuation's indent and group: the reparse finds them there.
                let end = self
                    .kept_pair_trailing_region(operand)
                    .map_or(span.end, |region| region.start);
                ChainOperand {
                    doc: self.with_claimed_right_spine_run(end, span.end, || {
                        self.build_binary_operand_doc(operand, parent_op, true)
                    }),
                    span: Span::new(span.start, end),
                }
            }
            ChainEndShape::Inline { open, close } => {
                // A run of same-line blocks stays inline, inside the kept pair.
                let d = self.d();
                let mut body: DocBuf = smallvec![d.text("(")];
                body.push(self.build_value_with_outermost_owned_comment(operand, || {
                    self.build_chain_aware_operand_doc(operand)
                }));
                self.push_anchored_trailing_run(&mut body, span.end, close, RunLeadingBlank::Keep);
                body.push(d.text(")"));
                ChainOperand {
                    doc: d.concat(&body),
                    span: Span::new(open, close),
                }
            }
            ChainEndShape::Opened { open, close } => {
                // The opened pair owns BOTH its gaps, as every required pair in the family
                // does: a `//` the author glued to the `(` keeps the `(` line (the
                // opening-delimiter rule), and the rest of the `(`→operand run leads the
                // operand inside the pair. Left to the operator→operand gap, that run printed
                // AHEAD of the `(` (`x - // c⏎(⏎y - z …`), so the span reported to the chain
                // opens at the `(` — the operator gap ends there.
                let (paren_trailing, run_start) =
                    self.split_open_delimiter_glued_run(open + 1, span.start);
                let mut body = DocBuf::new();
                if let Some(run) = self.build_rhs_comments_opt(run_start, span.start) {
                    body.push(run);
                }
                body.push(self.build_value_with_outermost_owned_comment(operand, || {
                    self.build_chain_aware_operand_doc(operand)
                }));
                self.push_anchored_trailing_run(&mut body, span.end, close, RunLeadingBlank::Keep);
                ChainOperand {
                    doc: self.compose_expanded_shell_doc(paren_trailing, &body, ")"),
                    span: Span::new(open, close),
                }
            }
        }
    }

    /// How [`Self::build_chain_end_operand`] prints the chain's last operand, decided
    /// apart from the build so [`Self::binary_printed_last_operand`] reads the same answer.
    fn chain_end_operand_shape(
        &self,
        operand: &Expression,
        parent_op: BinaryOperator,
    ) -> ChainEndShape {
        let span = operand.span();
        let ctx = ParenContext::BinaryRight { parent_op };
        // The pair must be the AUTHOR's, around this operand: a `(` right before it and a
        // `)` right after. A pair the printer mints for clarity (`p && q || r && s`) has no
        // `)` of its own in the source, and the next one belongs to an enclosing construct
        // (`void(… r && s // c⏎)`) whose own trailing emitter prints that run.
        let kept_for_value_end = self.value_end_kept_pair(operand);
        let keeps_for_value_end = kept_for_value_end.is_some();
        let Some((open, close)) = kept_for_value_end.or_else(|| {
            if !self.needs_parens_at_operand_end(operand, ctx) {
                return None;
            }
            let open = self
                .prev_significant_pos(span.start)
                .filter(|&at| self.source.as_bytes()[at as usize] == b'(')?;
            Some((open, self.paren_shell_close_after(span.end)?))
        }) else {
            return ChainEndShape::Bare;
        };
        // A kept pair whose `(`→operand gap holds a comment takes the opened shape, which
        // owns that gap too.
        let leading_run =
            keeps_for_value_end && self.has_comments_to_emit_between(open + 1, span.start);
        if !leading_run && !self.pair_trailing_run_defers(span.end, close) {
            return if keeps_for_value_end {
                ChainEndShape::Inline { open, close }
            } else {
                ChainEndShape::Bare
            };
        }
        ChainEndShape::Opened { open, close }
    }

    /// The right side of `expr` as the binary [`Self::collect_binary_chain_link`] flattens
    /// into, if it does: prettier REBALANCES it, which removes the redundant parens
    /// (`a && (b && c)` becomes `a && b && c`, [`BinaryOperator::rebalances_with`] —
    /// logical operators only; arithmetic preserves right-side parens), unless a comma-list
    /// region keeps the author's pair ([`Self::relational_sibling_pair_is_kept`]:
    /// `fn(a && (b && c < d), e > (f, g))`) or it is the chain's last operand and its pair
    /// is kept for the value's end. Read by both chain collectors, so the two cannot flatten
    /// one chain two ways.
    pub(in crate::printer::expressions) fn flattenable_right<'e>(
        &self,
        expr: &'e ast::BinaryExpression,
        ends_chain: bool,
    ) -> Option<&'e ast::BinaryExpression>
    where
        'a: 'e,
    {
        if let ExpressionKind::BinaryExpression(right_binary) = &self.view.expr(expr.right).kind
            && expr.operator.rebalances_with(right_binary.operator)
            && !self.relational_sibling_pair_is_kept(self.view.expr(expr.right))
            && !(ends_chain
                && self
                    .value_end_kept_pair(self.view.expr(expr.right))
                    .is_some())
        {
            return Some(right_binary);
        }
        None
    }

    /// `binary`'s last operand as its chain prints it ([`Self::collect_binary_chain_link`]
    /// rebalancing into a right side, [`Self::build_chain_end_operand`] deciding its pair):
    /// `Ok(operand)` when the operand prints bare, so the stripped shells between its end and
    /// `binary`'s are the region [`Self::wrap_chain_with_paren_comments`] emits, or
    /// `Err(close)` when a kept pair prints them, ending at its `)`.
    pub(in crate::printer) fn binary_printed_last_operand<'e>(
        &self,
        binary: &'e ast::BinaryExpression,
    ) -> Result<&'e Expression, u32>
    where
        'a: 'e,
    {
        // A statement tail asks this ahead of the chain's build, so the region's pairs are
        // marked here first. The root link is enough: every deeper one lies in its left
        // operand, and the last operand is in its right.
        self.mark_relational_chain_region(binary);
        let mut node = binary;
        while let Some(right) = self.flattenable_right(node, true) {
            node = right;
        }
        // The clarity pair a region leaves out behind its closer, too: the shape asks it.
        self.withhold_clarity_pairs_behind_region_close(node);
        match self.chain_end_operand_shape(self.view.expr(node.right), node.operator) {
            ChainEndShape::Bare => Ok(self.view.expr(node.right)),
            ChainEndShape::Inline { close, .. } | ChainEndShape::Opened { close, .. } => Err(close),
        }
    }

    /// Whether the run in `[start, end)` holds a comment the trailing emitters DEFER — a
    /// `//`, a multi-line block, or one the author gave a line of its own — as opposed to
    /// a run of same-line single-line blocks, which prints inline where it stands.
    fn pair_trailing_run_defers(&self, start: u32, end: u32) -> bool {
        let mut prev_end = start;
        self.comments_to_emit_between(start, end).any(|comment| {
            let defers = !comment.is_block
                || comment.multiline
                || self.comment_has_newline_between(prev_end, comment.span.start);
            prev_end = comment.span.end;
            defers
        })
    }

    /// The author's pair around `operand` — a chain's last operand — that must be KEPT
    /// because the host rejects a comment at the value's end
    /// (`EmbedContext::value_end_takes_no_comment`), as `(open, close)` with `close` past its
    /// `)`: the OUTERMOST pair the author wrote around the operand, when a comment sits
    /// between the operand and that pair's `)`. Stripped, the comment could end the value
    /// (`{#each a || (b // c⏎)}` would print `{#each a || b // c⏎}`, which Svelte rejects);
    /// kept, the pair is the one place the comment can stand. Whatever follows the pair —
    /// `.m`, `[i]`, a call's `)` — does not matter: the host builds under the field only
    /// when the value's ordinary build ends on a comment, and the kept pair is valid either
    /// way. Nested redundant pairs (`((b // c1⏎) // c2⏎)`) keep the outermost one, holding
    /// every comment the layers held.
    pub(in crate::printer) fn value_end_kept_pair(
        &self,
        operand: &Expression,
    ) -> Option<(u32, u32)> {
        if !self.embed.value_end_takes_no_comment {
            return None;
        }
        let bytes = self.source.as_bytes();
        let span = operand.span();
        let (mut start, mut end) = (span.start, span.end);
        let mut pair = None;
        while let Some(open) = self
            .prev_significant_pos(start)
            .filter(|&at| bytes[at as usize] == b'(')
            && let Some(close) = self.paren_shell_close_after(end)
        {
            pair = Some((open, close));
            start = open;
            end = close;
        }
        let (open, close) = pair?;
        self.has_comments_to_emit_between(span.end, close)
            .then_some((open, close))
    }

    /// The left operand of `expr` as the binary this chain FLATTENS into, if it does:
    /// its operator chains with `expr`'s (`can_flatten_with`) and it takes no pair of
    /// its own in this position. The second condition is what keeps a flattened chain
    /// honest about the instantiation-tail rule — `(1 + fn<T>) + 2` ends on a `>` the
    /// `+` would re-lex, so the left stays a parenthesized operand rather than being
    /// printed bare as three operands. Read by both chain collectors, so the two
    /// spellings cannot drift, and spelled by [`flattened_left_operand`], which the
    /// parser's depth limit prices the walk with.
    pub(in crate::printer) fn flattenable_left<'e>(
        &self,
        expr: &'e ast::BinaryExpression,
    ) -> Option<&'e ast::BinaryExpression>
    where
        'a: 'e,
    {
        flattened_left_operand(expr.operator, self.view.expr(expr.left), |left, ctx| {
            self.needs_parens(left, ctx)
        })
    }

    /// Record the function or class expression the printed text of a division's left
    /// operand ENDS on, so the position that prints it gives it a pair
    /// ([`Printer::needs_parens_at_operand_end`]): `!function () {} / 2` prints `!(function
    /// () {}) / 2`, `a / async function () {} / 2` prints `a / (async function () {}) / 2`.
    ///
    /// One invariant, of which the dividend's own pair
    /// (`needs_parens::needs_parens_binary_operand`) is the direct case: **no function or
    /// class body's `}` prints directly before a `/` operator**. acorn, which Svelte parses
    /// every `<script>` and template expression with, reads the `/` after such a body as a
    /// regex wherever its tokenizer took the keyword for a statement's, and where that is
    /// follows the tokens before the keyword rather than the operand's position — an
    /// anonymous `async function` and a decorated class read that way after any operator.
    /// So the rule is uniform over every function and class expression rather than a model
    /// of acorn's contexts.
    ///
    /// Called by both chain collectors on every binary they visit, ahead of any operand's
    /// build — a flattened chain's inner division is visited, never built as a node.
    #[inline]
    pub(in crate::printer) fn mark_dividend_tail(&self, expr: &ast::BinaryExpression) {
        if expr.operator == BinaryOperator::Slash {
            self.mark_tail_of_dividend(self.view.expr(expr.left));
        }
    }

    /// [`Self::mark_dividend_tail`]'s walk, over a division's left operand.
    ///
    /// It follows the operand's rightmost printed child through the three positions that
    /// can print it bare at the end of a `/`'s left operand: a prefix unary's argument, a
    /// binary's right operand, an angle-bracket assertion's expression — the positions
    /// whose builders ask [`Printer::needs_parens_at_operand_end`]. Every other composite
    /// either ends on a token of its own or takes a pair in that position (a conditional,
    /// an arrow, an assignment, `await`, `yield`), which ends it on a `)`. The direct left
    /// operand is not recorded: its position's own rule gives it the pair.
    fn mark_tail_of_dividend(&self, dividend: &Expression) {
        let mut operand = dividend;
        let mut ctx = ParenContext::BinaryLeft {
            parent_op: BinaryOperator::Slash,
        };
        loop {
            // An operand inside a pair ends on its `)` — the dividend itself included.
            if self.needs_parens(operand, ctx) {
                return;
            }
            (operand, ctx) = match &operand.kind {
                ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_) => {
                    self.dividend_tail_targets.mark(operand.span());
                    return;
                }
                ExpressionKind::UnaryExpression(unary) => (
                    self.view.expr(unary.argument),
                    ParenContext::UnaryArgument {
                        parent_op: unary.operator,
                    },
                ),
                ExpressionKind::BinaryExpression(binary) => (
                    binary.rebalanced_right(self.view),
                    ParenContext::BinaryRight {
                        parent_op: binary.operator,
                    },
                ),
                ExpressionKind::TSTypeAssertion(assertion) => (
                    self.view.expr(assertion.expression),
                    ParenContext::AngleBracketAssertion,
                ),
                _ => return,
            };
        }
    }

    /// The pair a position puts around `operand`, whose doc is `inner`. A DECORATED class
    /// takes it broken open and indented, as at a statement's start and in a heritage
    /// clause: the decorator owns a line of its own either way. The pairs a class operand
    /// takes are a dividend's (`(@dec class {}) / 2`), a dividend tail's
    /// ([`Self::mark_dividend_tail`]) and an `export default` value's
    /// (`export default (@dec class {});`).
    pub(in crate::printer) fn build_operand_pair_doc(
        &self,
        operand: &Expression,
        inner: DocId,
    ) -> DocId {
        let decorated_class = matches!(
            &operand.kind,
            &ExpressionKind::ClassExpression(c) if class_expr_has_decorators(self.view, self.view.class_expr(c))
        );
        if decorated_class {
            self.build_break_open_parens(inner)
        } else {
            self.d().parens(inner)
        }
    }

    /// Where an operator-followed chain operand's operand→operator gap opens: the operand's
    /// right-spine printed end ([`Printer::pair_trailing_gap_start`]) when the gap up to the
    /// operator — past any `)` the author wrote around the operand — already holds a comment,
    /// so a comment written last in a stripped shell down the operand's right edge
    /// (`(a + (b // c⏎) /* x */ // d⏎) * 2`) prints in that gap ahead of the run written after
    /// the shell, as the bare spelling's does; the caller claims the region from the operand's
    /// doc, and a pair the printer mints around it then appends nothing
    /// ([`Printer::minted_pair_trailing_region`] declines a claimed region). A lone such comment
    /// keeps the operand's own placement (after a minted `)`, or trailing the statement).
    fn operand_operator_gap_start(&self, operand: &Expression) -> u32 {
        let end = operand.span().end;
        let start = self.pair_trailing_gap_start(operand);
        if start >= end {
            return end;
        }
        let mut pos = end;
        while let Some(close) = self.paren_shell_close_after(pos) {
            pos = close;
        }
        let boundary = self
            .next_significant_byte(pos, self.source.len() as u32)
            .map_or(pos, |b| b as u32);
        if self.has_comments_to_emit_between(end, boundary) {
            start
        } else {
            end
        }
    }

    /// Build operand with parens if needed for clarity
    pub(in crate::printer) fn build_binary_operand_doc(
        &self,
        operand: &Expression,
        parent_op: BinaryOperator,
        is_right: bool,
    ) -> DocId {
        let ctx = if is_right {
            ParenContext::BinaryRight { parent_op }
        } else {
            ParenContext::BinaryLeft { parent_op }
        };

        // A nested binary sub-expression takes continuation indent, parenthesized or not
        // — prettier's `shouldNotIndent` evaluates to false when the parent is a
        // BinaryExpression (none of its conditions match), so the inner chain gets
        // `indent(rest)` and its continuation lines sit one level in
        // (`(first &&\n\t\tsecond)` not `(first &&\n\tsecond)`; likewise
        // `0.5 * a(...) * b(...)` inside `... + 1.0`). No arm of its own says so: that IS
        // the default `Printer::build_binary_chain_doc` gives every unexempt position.
        //
        // One shape for every context. No separate `group(parens(parts))` twin (parens
        // inside the group so the fit reserves `)`) for the Standalone parenthesized
        // arm: the renderer's lookahead fits (`rest_commands`) measures the `)`
        // either way, and the two shapes are output-identical over the full
        // fixture corpus, so the mode split retired with the depth-blind
        // `is_embedded()` keying.
        // A MULTI-LINE block the operand OWNS prints just inside the `(`, outside the
        // operand's own group ([`Printer::build_value_with_outermost_owned_comment`]).
        // Asked only where the pair is KEPT — see that seam's ⚠️.
        if self.needs_parens(operand, ctx) || (is_right && self.is_dividend_tail(operand)) {
            let run_leads_pair = is_right
                && (self.relational_sibling_pair_is_kept(operand)
                    || self.leading_run_opens_on_pair(operand));
            self.build_behind_leading_run_if(operand, run_leads_pair, || {
                self.build_minted_pair_doc(operand, || {
                    let inner = self.build_pair_interior(operand, || {
                        self.build_chain_aware_operand_doc(operand)
                    });
                    self.build_operand_pair_doc(operand, inner)
                })
            })
        } else {
            self.build_chain_aware_operand_doc(operand)
        }
    }

    /// `build`'s pair around `operand`, with the comments of the stripped shells the operand's
    /// right spine ends in printed after the pair's `)`
    /// ([`Self::minted_pair_trailing_region`]), where the reparse reads them: the
    /// shell-trailing gap of the pair it now sees.
    pub(in crate::printer) fn build_minted_pair_doc(
        &self,
        operand: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let Some(region) = self.minted_pair_trailing_region(operand, MintedPairFollower::Operator)
        else {
            return build();
        };
        let pair = self.with_claimed_right_spine_run(region.start, region.end, build);
        let mut parts: DocBuf = smallvec![pair];
        self.append_trailing_paren_comments(&mut parts, region.start, region.end);
        self.d().concat(&parts)
    }

    /// The region at the end of `operand` a pair kept around it prints behind its `)`
    /// ([`Self::minted_pair_trailing_region`]).
    pub(in crate::printer) fn kept_pair_trailing_region(
        &self,
        operand: &Expression,
    ) -> Option<Span> {
        self.relational_sibling_pair_is_kept(operand)
            .then(|| self.minted_pair_trailing_region(operand, MintedPairFollower::Operator))
            .flatten()
    }

    /// Whether the stripped shells on `expr`'s left spine hold a comment that breaks the line
    /// it prints on in every layout: a `//`, an unowned multi-line block, or a block the
    /// author gave a line of its own (a newline before it). A glued single-line block is not
    /// one, since the soft `line` after it stays flat in the group it prints in. The scan
    /// reads the comments to EMIT, so a block the leaf owns (glued to it, a multi-line one
    /// included) never counts: the leaf prints it, inside whatever group the leaf is in.
    pub(super) fn left_spine_run_breaks_its_line(&self, expr: &Expression) -> bool {
        let start = expr.span().start;
        let end = self.left_spine_printed_start(expr);
        if start >= end {
            return false;
        }
        let mut prev_end = start;
        self.comments_to_emit_between(start, end).any(|c| {
            let breaks = !c.is_block
                || c.multiline
                || self.comment_has_newline_between(prev_end, c.span.start);
            prev_end = c.span.end;
            breaks
        })
    }

    /// The stripped-shell region at the end of `operand` that a pair the printer mints
    /// around it must print AFTER its `)`: from the operand's printed end
    /// ([`Printer::right_spine_printed_end`]) to its span's end, when no enclosing claim
    /// already owns it.
    ///
    /// The minted `)` closes the operand's right edge, where the author's stripped `)`
    /// stood, so the reparse reads a comment written there in that pair's trailing gap; the
    /// operand's own trailing emitters, printing a block inside the pair, would take two
    /// passes to reach the form this one prints in one. The region prints through the same
    /// emitter the operand's would use ([`Printer::append_trailing_paren_comments`]), so a
    /// same-line block ahead of a `//` or an own-line comment keeps its place after the `)`,
    /// and a deferred run flushes at the indent of the line the pair ends rather than one
    /// level deeper.
    ///
    /// A keyword `follower` must share the `)`'s line, so there no region holding a
    /// multi-line block is claimed: printed after the `)`, its line break would end the
    /// expression ahead of the keyword. A `//` or an own-line block defers past the
    /// keyword (the run flushes where the operand's own would), so it does not count.
    pub(in crate::printer) fn minted_pair_trailing_region(
        &self,
        operand: &Expression,
        follower: MintedPairFollower,
    ) -> Option<Span> {
        let end = operand.span().end;
        if !self.has_comments_to_emit_between(operand.span().start, end) {
            return None;
        }
        if self
            .claimed_right_spine_run
            .get()
            .is_some_and(|claim| claim.start <= end && end <= claim.end)
        {
            return None;
        }
        let start = self.right_spine_printed_end(operand);
        if start >= end || !self.has_comments_to_emit_between(start, end) {
            return None;
        }
        let claims = matches!(follower, MintedPairFollower::Operator)
            || !self
                .comments_to_emit_between(start, end)
                .any(|c| c.multiline);
        claims.then(|| Span::new(start, end))
    }

    /// Build a binary operand's doc, routing a curried arrow-chain operand
    /// (`cond ?? ((a) => (b) => …)`) through the progressive call-arg/binaryish
    /// chain layout. Mirrors prettier's `isBinaryish(parent)` reaching
    /// `printArrowFunctionSignatures`. Every curried operand is routed; a head triggering
    /// `arrow_chain_should_break` gets the break INSIDE that layout rather than being turned
    /// away from it. `should_use_arrow_chain_layout` still gates on every comment sitting in
    /// a region the chain doc emits, so an operand whose comment lands in a gap that layout
    /// has no emitter for falls through to the default path.
    fn build_chain_aware_operand_doc(&self, operand: &Expression) -> DocId {
        if crate::printer::is_curried_arrow_chain(self.view, operand) {
            self.build_with_arrow_chain_context(
                crate::printer::ArrowChainContext::CallArgOrBinaryish,
                || self.build_expression_doc(operand),
            )
        } else {
            self.build_expression_doc(operand)
        }
    }

    /// The operand doc of `await` / `yield`, whose own span covers the operand's `)`: ONE
    /// pair, from either of two causes.
    ///
    /// - **The position's** (`ctx`): precedence for `await x + y`, clarity for `yield (a = b)`.
    ///   A MULTI-LINE block the operand OWNS is claimed beneath it, outside the operand's own
    ///   group but inside the `(` ([`Printer::build_value_with_outermost_owned_comment`]).
    /// - **A retained shell**: a comment in the operand→`)` gap keeps the author's parens even
    ///   where they were redundant, and stays inside them where the author wrote it. The
    ///   shell is not optional: the keyword's span covers the `)`, so a stripped form hands
    ///   the comment to the enclosing terminator gap on reparse. A block comment then lands
    ///   past the `;` on pass 2, and a `//` merges with whatever already trails that line.
    ///   Prettier relocates it past the `)` and then past the `;`.
    ///
    /// When both hold, the retained shell IS the position's pair. The claim is keyed on the
    /// position's pair alone, since the shell's `(` is re-added around this body either way.
    /// The keyword→operand gap's run is the caller's and prints outside the pair. `frozen` says
    /// a directive freezes the operand, whose slice prints its stripped shells itself.
    pub(super) fn build_keyword_operand_pair_doc(
        &self,
        operand: &Expression,
        ctx: ParenContext,
        shell_end: u32,
        frozen: bool,
        build_operand: impl FnOnce() -> DocId,
    ) -> DocId {
        let d = self.d();
        let needs_parens = self.needs_parens(operand, ctx);
        let operand_end = operand.span().end;
        // A shell retained for a comment past the operand opens its run where the operand's
        // PRINTED content ends ([`Printer::pair_trailing_gap_start`]), so a comment written last
        // in a stripped shell down the operand's right edge prints inside the shell ahead of the
        // run written after that shell, claimed from the operand's own trailing emitters. Only
        // a retained shell: without one, the comment trails the statement as the operand's own
        // emitters place it — claimed with nothing to print it, it would be dropped. A FROZEN
        // operand's slice prints its shells verbatim.
        // A sequence operand whose last operand's stripped shell ends in a block retains one
        // too ([`Printer::sequence_operand_shell_run`]): the block trails the sequence's pair.
        let sequence_run = if frozen {
            None
        } else {
            self.sequence_operand_shell_run(operand)
        };
        let retains =
            sequence_run.is_some() || self.has_comments_to_emit_between(operand_end, shell_end);
        let gap = match sequence_run {
            Some(start) => start,
            None if retains && !frozen => self.pair_trailing_gap_start(operand),
            None => operand_end,
        };
        let inner = self.with_claimed_right_spine_run(gap, operand_end, || {
            if needs_parens {
                self.build_value_with_outermost_owned_comment(operand, build_operand)
            } else {
                build_operand()
            }
        });
        let retained = if retains {
            self.build_paren_operand_comment_doc(gap, shell_end, inner, ")")
        } else {
            None
        };
        match retained {
            Some(shell) => shell,
            None if needs_parens => d.parens(inner),
            None => inner,
        }
    }
}
