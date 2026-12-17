// Binary chain layouts and operator gaps.

use super::{
    BinaryChainStyle, ChainOperand, ChainOperator, OperandBuf, OperatorBuf, OperatorGap,
    OperatorPosition,
};
use crate::ast::AstView;
use crate::ast::{self, Expression, ExpressionKind};
use crate::printer::comments::CommentSpacing;
use crate::printer::{ParenContext, Printer, RunLeadingBlank};
use smallvec::{SmallVec, smallvec};
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};

/// A binary chain's parts as [`Printer::build_binary_chain_parts`] splits them.
#[derive(Default)]
struct ChainParts {
    /// The first operand and, unless it went to the continuation, the first operator.
    head: DocBuf,
    /// Everything after the head.
    continuation: DocBuf,
    /// Whether a line comment forced the first operator below operand 0
    /// ([`OperatorGap::ForcedDown`]).
    first_operator_forced_down: bool,
}

impl<'a> Printer<'a> {
    /// Build a doc for a chain of binary operators with line wrapping support — **the
    /// default layout**, what a `BinaryExpression` gets from the generic
    /// `build_expression_doc` dispatch in every context that has not named a style.
    ///
    /// The default is prettier's: **continuation indent**. Prettier's rule
    /// (`shouldNotIndent`, `print/binaryish.js`) is a *fall-through* — a parent indents unless it is named
    /// in `shouldNotIndent` or `shouldIndentIfInlining` — so a position nobody thought
    /// about must land on indent, or it is wrong by omission. It landed on flat here
    /// until the default was inverted, and eleven positions were silently wrong for
    /// exactly that reason (`yield`/`yield*` argument, `case` test, `for…of`/`for…in`
    /// right, `class extends`, a bare expression statement, a labeled body, `export
    /// default`, `export =`, a default parameter value — each first fixed as a point hunk
    /// that named the style, and each now taking it from this default instead).
    ///
    /// The two exempt buckets are the ones that now opt OUT, each at its call site:
    ///
    /// - `shouldNotIndent` → [`Self::build_binary_chain_doc_flat`] (or, where the parent
    ///   owns the group, [`Self::build_binary_chain_doc_ungrouped`] /
    ///   [`Self::build_binary_chain_doc_ungrouped_condition`]).
    /// - `shouldIndentIfInlining` → no call-site change: those four parents are the ones
    ///   `Printer::mark_assignment_value` marks, so this entry point reads the mark and
    ///   answers [`BinaryChainStyle::AssignmentValue`] for them. tsv has no parent
    ///   pointer, and the mark already existed for the inlining arm.
    ///
    /// Positions that take the expanding-paren shape prettier returns *before*
    /// `shouldNotIndent` is even computed — a call/`new` callee, a non-computed member
    /// object, an uncommented unary argument — build their own parens and reach the
    /// ungrouped builders, not this one. Both callee spellings say so through one seam
    /// (`super::super::calls::CalleeParens::Binary`), which shares
    /// [`Printer::build_expanding_parens_doc`] with the unary argument; the member object
    /// takes the same layout from the other side — its parens stay bare outside the group
    /// ([`Printer::build_expanding_parens_body_doc`]) so the chain's `conditional_group`
    /// drives the break.
    ///
    /// ⚠️ One position reaches the same *layout* through a different builder: a call/`new`
    /// argument and an array element take `Printer::build_binary_chain_doc_indented`,
    /// which indents the continuation exactly as this default does but puts it directly in
    /// the outer group rather than in a sub-group. That is not an opt-in to the indent —
    /// it is a group-structure difference: a break forced in that outer group breaks every
    /// operand, where this default's sub-group lets the continuation re-evaluate and stay
    /// flat.
    ///
    /// When the chain exceeds print width, breaks after operators:
    /// ```text
    /// a +
    ///     b +
    ///     c
    /// ```
    ///
    /// Implements prettier's "add parens for clarity" behavior where mixing certain
    /// operators requires parentheses for readability (`a && b || c` →
    /// `(a && b) || c`, chained equality, right-side same-precedence parens).
    /// Flattens same-precedence operators that can be chained (e.g., a + b + c)
    /// but preserves parentheses where needed for clarity (e.g., a * b / c).
    ///
    /// Handles comments between operands (Prettier 3.7 #17723):
    /// - Line comments force a line break
    /// - Block comments are printed inline
    pub(in crate::printer) fn build_binary_chain_doc(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
    ) -> DocId {
        // Read the marks BEFORE any operand is built: an operand's own marking positions
        // (an object literal's property values) re-mark as they build, so a later read
        // would answer for the last one instead of for this chain.
        let style = if self.flat_chain_target.get() == Some(span) {
            BinaryChainStyle::Flat
        } else if self.assignment_value_target.get() == Some(span) {
            BinaryChainStyle::AssignmentValue
        } else {
            BinaryChainStyle::ContinuationIndent
        };
        self.build_binary_chain_doc_core(binary, span, style)
    }

    /// Record `expr` as sitting at one of prettier's `shouldNotIndent` positions
    /// (`shouldNotIndent`, `print/binaryish.js`), so a binary chain there takes [`BinaryChainStyle::Flat`].
    ///
    /// The `shouldNotIndent` twin of [`Printer::mark_assignment_value`], and reserved for
    /// the same shape of caller: a position that hands its value to a **generic value
    /// builder** and so cannot name the chain style at the build site — a ternary branch
    /// (its value goes through the paren shell, which owns the gap between the value and
    /// the `:` / terminator and must keep owning it), a C-style `for` header clause
    /// (whose element builder belongs to its caller), and a `Boolean()` coercion's
    /// argument (whose builder, [`Printer::build_arg_expression_doc`], is shared by every
    /// call layout and marked by both call-argument printers). Every other
    /// `shouldNotIndent` position builds its own value and says so directly; the list of
    /// them all lives on [`Printer::build_flat_chain_expression_doc`].
    ///
    /// Keyed by span and not consumed, like `mark_assignment_value`. Mark immediately
    /// before building the value: the cell holds one span, so anything built in between
    /// that marks its own value would clear this one.
    pub(in crate::printer) fn mark_flat_chain(&self, expr: &Expression) {
        self.flat_chain_target.set(Some(expr.span()));
    }

    /// Build a binary chain doc with **no** continuation indent — prettier's
    /// `shouldNotIndent` answer, `group(parts)`.
    ///
    /// ⚠️ An OPT-OUT of [`Self::build_binary_chain_doc`], not a default, and not a call
    /// site's entry point: reach it through [`Printer::build_flat_chain_expression_doc`],
    /// which lists the positions and owns the owned-comment obligation this builder does
    /// not discharge. (return/throw and the statement-head conditions are also
    /// `shouldNotIndent` / `isInsideParenthesis`, but their parent owns the group, so they
    /// take the ungrouped twins below.)
    pub(in crate::printer) fn build_binary_chain_doc_flat(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
    ) -> DocId {
        self.build_binary_chain_doc_core(binary, span, BinaryChainStyle::Flat)
    }

    /// Build a binary chain doc WITHOUT the outer group wrapper
    ///
    /// Use in contexts where the parent group should control breaking
    /// (e.g., !!(), new expression callee, return/throw).
    /// The line() elements will break with the parent group, but shouldGroup
    /// is computed normally — 2-operand chains get a sub-group.
    pub(in crate::printer) fn build_binary_chain_doc_ungrouped(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
    ) -> DocId {
        self.build_binary_chain_doc_core(binary, span, BinaryChainStyle::Ungrouped)
    }

    /// Build a binary chain doc for condition parentheses (if/while/for/do-while/switch)
    ///
    /// Like ungrouped, but also suppresses shouldGroup for logical operators so that
    /// logical chain breaks are controlled by the parent condition group.
    /// Matches Prettier's `isInsideParenthesis` behavior (`printBinaryishExpressions`, `print/binaryish.js`).
    pub(in crate::printer) fn build_binary_chain_doc_ungrouped_condition(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
    ) -> DocId {
        self.build_binary_chain_doc_core(binary, span, BinaryChainStyle::UngroupedCondition)
    }

    /// Build a binary chain doc with continuation indent
    ///
    /// When the chain breaks, continuation lines are indented relative to the first:
    /// ```text
    /// first &&
    ///   second &&
    ///   third
    /// ```
    ///
    /// The style every position where prettier's `shouldNotIndent` chain yields false
    /// takes — which is to say the DEFAULT, reached through
    /// [`Self::build_binary_chain_doc`]. Two callers name it instead: the Embedded
    /// expression root (`build_root_expression_doc`), because there it must override an
    /// assignment-value mark the host may have set, and the argument / element builder's
    /// comment-aware hand-off (`build_binary_chain_doc_indented`), which needs the group
    /// inside the chain's stripped-shell run.
    pub(in crate::printer) fn build_binary_chain_doc_with_continuation_indent(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
    ) -> DocId {
        self.build_binary_chain_doc_core(binary, span, BinaryChainStyle::ContinuationIndent)
    }

    /// Core implementation for binary chain doc building
    ///
    /// One body for every `BinaryChainStyle` (the variants document themselves):
    /// the flat styles route through `build_binary_chain_flat`, the
    /// continuation-indent pair through
    /// `build_binary_chain_continuation_indent{,_parts}`.
    fn build_binary_chain_doc_core(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
        style: BinaryChainStyle,
    ) -> DocId {
        let left = self.view.expr(binary.left);
        // A comment in a shell below a pair this chain's left spine prints leads the whole
        // chain: the claim hands it to `wrap_chain_with_paren_comments` here
        // (`Printer::left_spine_run_claim`).
        // A run that takes a line of its own breaks whatever group it prints in, so one
        // hoisted from below with no pair between (through a call, a member, a tag or a
        // binary of its own) must print outside this chain's group too, where its reparse,
        // which reads the run ahead of the whole chain, prints it.
        let claim = self.left_spine_run_claim(span, span.start, left, || {
            self.needs_parens(
                left,
                ParenContext::BinaryLeft {
                    parent_op: binary.operator,
                },
            ) || self.left_spine_run_breaks_its_line(left)
        });
        self.with_left_spine_claim(claim, || {
            self.build_binary_chain_doc_claimed(binary, span, style)
        })
    }

    /// [`Self::build_binary_chain_doc_core`] under its left-spine claim.
    fn build_binary_chain_doc_claimed(
        &self,
        binary: &ast::BinaryExpression,
        span: Span,
        style: BinaryChainStyle,
    ) -> DocId {
        // Collect all operands (with spans) and operators in the chain
        let mut operands: OperandBuf = OperandBuf::new();
        let mut operators: OperatorBuf = OperatorBuf::new();
        self.collect_binary_chain_with_spans(
            binary,
            &mut operands,
            &mut operators,
            span.start,
            true,
        );

        if operands.len() <= 1 {
            // Single operand, shouldn't happen but handle gracefully
            return self.build_expression_doc(self.view.expr(binary.left));
        }

        // shouldInlineLogicalExpression: when the outermost logical has a non-empty
        // object/array on the right, keep operator and RHS on the same line.
        // Prettier ref: `printBinaryishExpressions` + `shouldInlineLogicalExpression` (`print/binaryish.js`)
        let should_inline_last =
            super::super::assignment::should_inline_logical_expression(self.view, binary);

        // Resolve the assignment-value layout, the one style keyed on a *property of the
        // chain* rather than on the position alone. An inlining chain there is flat: the
        // assignment withholds its break-after-operator for it, and prettier's binaryish
        // printer answers with a bare `group(parts)` — UNLESS an earlier operator of the
        // chain does not hug its own right operand, whose line then needs a home:
        // `group([head, indent(rest)])`, since `isInlineLogicalExpression` is false:
        // ```text
        // const a = b ??
        //     c ?? [1];
        // ```
        // Prettier asks that of `node.left`, link by link; tsv reads it off the FLATTENED
        // operators (`ChainOperator::every_hugs`). Both read the same structure: prettier's
        // parse postprocess rebalances `a ?? (b ?? [1])` into `(a ?? b) ?? [1]` before the
        // printer runs, so its links are tsv's flattened operators in order, each link's
        // `node.right` the operand after that operator (`ChainOperator::hugs_right`), and
        // the root's the last operand — which is what `should_inline_logical_expression`
        // reads (`BinaryExpression::rebalanced_right`). A chain whose every operator hugs
        // has no line for either answer to act on, a two-operand inlining chain among them —
        // so the arm hands every inlining chain to the continuation-indent layout, which
        // asks that question itself and is flat when it holds.
        //
        // The non-inlining half needs no arm of its own: `shouldIndentIfInlining` with
        // `!shouldInlineLogicalExpression` is prettier's flat answer, which is what the
        // variant falls through to.
        // Fixtures: `logical/inline_chain_long`, `logical/inline_chain_paren_nested_long`,
        // `logical/inline_all_long`.
        //
        // Resolved in the dispatch below rather than by reassigning `style`, so the whole
        // enum is answered in ONE exhaustive match: a `_` arm there would render a seventh
        // variant flat-and-ungrouped by omission, which is the exact shape this rule exists
        // to retire.

        // Compute shouldGroup from the original binary expression.
        // This matches Prettier's shouldGroup in printBinaryishExpressions:
        // the continuation gets its own group only when both operand types
        // differ from the current node type (BinaryExpression vs LogicalExpression).
        //
        // In UngroupedCondition mode (if/while/for/do-while/switch conditions),
        // logical operators (&&, ||, ??) must NOT get a sub-group — the parent
        // condition group controls their breaking. This matches Prettier's
        // `isInsideParenthesis` suppression (`printBinaryishExpressions`, `print/binaryish.js`).
        // Without this, `while (a < b && c === d)` keeps the chain flat when
        // the condition group breaks, because the sub-group evaluates fit
        // independently.
        //
        // In plain Ungrouped mode (!!(), new, return/throw), shouldGroup is
        // computed normally — 2-operand chains get a sub-group so they can
        // stay flat when the parent's paren group breaks.
        let should_group = if matches!(style, BinaryChainStyle::UngroupedCondition)
            && binary.operator.is_logical()
        {
            false
        } else {
            Self::should_group_binary_continuation(self.view, binary)
        };

        // The continuation-indent styles separate the first operand from the rest; the
        // flat ones build one parts list and differ only in whether the group is theirs.
        let indent_continuation = |p: &Self| {
            p.build_binary_chain_continuation_indent(
                &operands,
                &operators,
                should_inline_last,
                should_group,
            )
        };
        let flat = |p: &Self, grouped: bool| {
            p.build_binary_chain_flat(
                &operands,
                &operators,
                grouped,
                should_group,
                should_inline_last,
            )
        };
        let chain = match style {
            BinaryChainStyle::AssignmentValue if should_inline_last => indent_continuation(self),
            BinaryChainStyle::AssignmentValue | BinaryChainStyle::Flat => flat(self, true),
            BinaryChainStyle::Ungrouped | BinaryChainStyle::UngroupedCondition => flat(self, false),
            BinaryChainStyle::ContinuationIndent => indent_continuation(self),
        };
        self.wrap_chain_with_paren_comments(span, &operands, chain)
    }

    /// Wrap a binary chain doc with comments from stripped grouping parens.
    ///
    /// When the parser strips parens like `(/* l */ a + b /* t */)`, the
    /// comments are orphaned in the gaps between `span` and the outer
    /// operand spans. Without this, those comments are silently dropped — a
    /// SAFETY violation.
    ///
    /// Leading comments (between `span.start` and the leftmost operand)
    /// are prepended via `prepend_removed_paren_comments`. Trailing comments
    /// (between the rightmost operand and `span.end`) emit inline for
    /// same-line blocks (` /* t */`) and via `line_suffix` for line/own-line
    /// comments (so they defer past any enclosing semicolon).
    fn wrap_chain_with_paren_comments(
        &self,
        span: Span,
        operands: &[ChainOperand],
        chain: DocId,
    ) -> DocId {
        let Some(leftmost_start) = operands.first().map(|o| o.span.start) else {
            return chain;
        };
        let Some(rightmost_end) = operands.last().map(|o| o.span.end) else {
            return chain;
        };

        let with_leading =
            self.prepend_removed_paren_comments(span, span.start, leftmost_start, chain);

        if rightmost_end >= span.end {
            return with_leading;
        }
        // A member gap that opens at the chain base's printed end prints this region
        // itself, after the base's `)` ([`Printer::member_gap_start`]).
        if let Some(claim) = self.claimed_right_spine_run.get()
            && claim.start <= rightmost_end
            && span.end <= claim.end
        {
            return with_leading;
        }
        debug_assert!(
            self.claimed_right_spine_run
                .get()
                .is_none_or(|claim| span.end <= claim.start || claim.end <= rightmost_end),
            "a claimed right-spine region covers a binary's whole trailing region or none of it"
        );
        let mut parts = smallvec![with_leading];
        self.append_trailing_paren_comments(&mut parts, rightmost_end, span.end);
        // `concat` short-circuits the no-trailing-comment case (`[with_leading]`).
        self.d().concat(&parts)
    }

    /// Check if the binary continuation should be wrapped in its own group.
    ///
    /// Matches Prettier's `shouldGroup` in `printBinaryishExpressions`:
    /// - Returns true when both left and right operands are a different AST type
    ///   category than the current node (BinaryExpression vs LogicalExpression).
    /// - In ESTree, `+`, `*`, etc. are BinaryExpression while `&&`, `||`, `??`
    ///   are LogicalExpression. We use `is_logical()` to distinguish these categories.
    ///
    /// When shouldGroup is true, the continuation gets its own group, allowing it
    /// to independently evaluate whether it fits on the current line when the outer
    /// group breaks (e.g., due to a multi-line parenthesized left operand).
    ///
    /// Unlike `should_inline_logical_expression` this needs no rebalanced view: a right
    /// operand prettier would rebalance away is same-category by definition, and the
    /// rebalanced tree's LEFT is then same-category too — so both trees answer false.
    pub(in crate::printer) fn should_group_binary_continuation(
        view: AstView<'_>,
        binary: &ast::BinaryExpression,
    ) -> bool {
        let current_is_logical = binary.operator.is_logical();

        // Check if left operand is same AST type category
        let left_is_same_category = matches!(
            &view.expr(binary.left).kind,
            ExpressionKind::BinaryExpression(inner) if inner.operator.is_logical() == current_is_logical
        );

        // Check if right operand is same AST type category
        let right_is_same_category = matches!(
            &view.expr(binary.right).kind,
            ExpressionKind::BinaryExpression(inner) if inner.operator.is_logical() == current_is_logical
        );

        // shouldGroup when NEITHER operand is the same category
        !left_is_same_category && !right_is_same_category
    }

    /// Common logic for building binary chain (shared by flat and continuation indent styles)
    ///
    /// Returns the [`ChainParts`]: the head (first operand + operator) and the
    /// continuation.
    ///
    /// `forced_down_opens_continuation` places a first operator forced below a line comment
    /// ([`OperatorGap::ForcedDown`]) in the continuation rather than the head — the gap's
    /// comment run, the break and the operator — so it takes the continuation's indent like
    /// every later forced-down operator does (`a // c⏎↹?? b`), instead of landing at the
    /// chain's own column. The continuation-indent style asks for it; the flat styles do
    /// not, since their continuation shares the head's column and a sub-grouped one would
    /// break its own lines on the moved hardline.
    ///
    /// An operand that hugs its operator uses a space instead of `line()`, keeping operator
    /// and literal on the same line so the object/array can self-expand: the last when
    /// `should_inline_last` is true (shouldInlineLogicalExpression of the root), any other
    /// by [`ChainOperator::hugs_right`] (the same question of its own link). Prettier ref:
    /// `printBinaryishExpressionPart` + `shouldInlineLogicalExpression` (`print/binaryish.js`)
    fn build_binary_chain_parts(
        &self,
        operands: &[ChainOperand],
        operators: &[ChainOperator],
        should_inline_last: bool,
        forced_down_opens_continuation: bool,
    ) -> ChainParts {
        if operands.is_empty() || operands.len() == 1 {
            // Edge cases handled by callers
            return ChainParts::default();
        }

        // Whole-chain comment presence gate (idiom 8): one on-page lookup over the chain's
        // whole span lets the per-gap emitters below skip their per-gap comment scans for the
        // ~all chains that hold no comment anywhere. A *presence* flag (on-page counts owned),
        // so it fails open — it can only add work on a commented chain, never suppress a
        // comment (the hazard any fast-path flag must avoid). Every operand→operator / operator→operand gap the
        // emitters scan lies within `[first operand start, last operand end]`.
        let chain_has_comments = self.has_comments_on_page_between(
            operands[0].span.start,
            operands[operands.len() - 1].span.end,
        );

        // First operand + first operator (stays at base indent)
        let mut head_parts: DocBuf = smallvec![operands[0].doc];

        let first_op_str = operators[0].as_str();

        let first_op_pos =
            self.find_operator_position(operands[0].span.end, operands[1].span.start, first_op_str);

        // Build continuation parts
        let mut continuation_parts: DocBuf = DocBuf::new();

        // shouldInlineLogicalExpression, asked of every link: an operand that hugs its operator
        // (a non-empty object/array) follows it with a space instead of line(), keeping
        // operator and literal on one line. The last operand's answer is the root's.
        let inlined = |i: usize| {
            if i == operands.len() - 1 {
                should_inline_last
            } else {
                operators[i - 1].hugs_right
            }
        };

        // Whether the operator ahead of `operands[i]` leads its line rather than ending the
        // one before ([`ChainOperator::leads_line`]). It needs a `line` of its own to lead
        // — an inlined operand has none — and it yields to a comment that already forces
        // the operand below the operator: that authoring is a syntax error to tsc as
        // written, and the only repair is a comment relocation.
        let leads_line = |i: usize, op_end: u32| {
            operators[i - 1].leads_line
                && !inlined(i)
                && !(chain_has_comments
                    && self.comment_hangs_binary_operand(op_end, operands[i].span.start))
        };

        // An operator that leads its line opens the CONTINUATION, wherever the gap before
        // it sat — for the first operator that is the indented half rather than the head.
        let push_leading_operator = |continuation_parts: &mut DocBuf, op_str: &'static str| {
            continuation_parts.push(self.d().line());
            continuation_parts.push(self.d().text(op_str));
        };

        // operand[0] → first operator. A line comment in this gap would swallow the
        // operator if emitted inline; the helper keeps it trailing the operand and
        // reports where the operator went.
        let first_gap_start = head_parts.len();
        let mut gap = self.push_operand_operator_gap(
            &mut head_parts,
            operands[0].span.end,
            first_op_pos.start,
            first_op_str,
            chain_has_comments,
            leads_line(1, first_op_pos.end),
        );
        if gap == OperatorGap::LeadsLine {
            push_leading_operator(&mut continuation_parts, first_op_str);
        }
        // A forced-down first operator opens the continuation, as a leading one does: a
        // comment the author left on operand 0's line still trails it there (a
        // `line_suffix` or an inline block, which the indent does not move); every break in
        // the run, an own-line comment and the operator land one level in.
        let first_operator_forced_down = gap == OperatorGap::ForcedDown;
        if first_operator_forced_down && forced_down_opens_continuation {
            continuation_parts.extend(head_parts.drain(first_gap_start..));
        }

        // The operand[i-1]→operand[i] operator gap is located once and carried across
        // iterations: iteration i's leading gap is either the first gap (i == 1) or the
        // trailing gap the previous iteration already scanned, so it is never re-scanned.
        let mut op_pos = first_op_pos;

        for i in 1..operands.len() {
            let operand = &operands[i];

            // When the operator already leads this operand's line — forced down by a line
            // comment, or leading by rule — the operand hugs it with a space (not a line).
            self.append_post_operator_parts(
                &mut continuation_parts,
                op_pos.end,
                operand,
                !inlined(i),
                gap != OperatorGap::EndsLine,
                chain_has_comments,
            );

            // operand[i] → next operator (if not last operand)
            if i < operands.len() - 1 {
                let next_op_str = operators[i].as_str();
                let next_op_pos = self.find_operator_position(
                    operand.span.end,
                    operands[i + 1].span.start,
                    next_op_str,
                );

                gap = self.push_operand_operator_gap(
                    &mut continuation_parts,
                    operand.span.end,
                    next_op_pos.start,
                    next_op_str,
                    chain_has_comments,
                    leads_line(i + 1, next_op_pos.end),
                );
                if gap == OperatorGap::LeadsLine {
                    push_leading_operator(&mut continuation_parts, next_op_str);
                }

                // Carry this trailing gap forward as the next iteration's leading gap.
                op_pos = next_op_pos;
            }
        }

        ChainParts {
            head: head_parts,
            continuation: continuation_parts,
            first_operator_forced_down,
        }
    }

    /// Build a flat binary chain — `grouped` says whether the group is THIS builder's
    /// (prettier's `shouldNotIndent` answer, `group(parts)`) or the caller's (the two
    /// ungrouped styles, where a parent controls the breaking).
    ///
    /// Matches Prettier's binaryish.js structure:
    /// - First operand + first operator at base indent (head)
    /// - Continuation (line + remaining operands) optionally in a sub-group
    ///
    /// When `should_group` is true (operand types differ from current node,
    /// e.g., `(LogicalExpr) + d`), the continuation gets its own group so it
    /// can independently evaluate fit when the outer group breaks due to a
    /// multi-line left operand. When false (same category, e.g., `(a+b)*c`),
    /// continuation breaks with the outer group.
    fn build_binary_chain_flat(
        &self,
        operands: &[ChainOperand],
        operators: &[ChainOperator],
        grouped: bool,
        should_group: bool,
        should_inline_last: bool,
    ) -> DocId {
        let d = self.d();
        if operands.is_empty() {
            return d.empty();
        }

        if operands.len() == 1 {
            return operands[0].doc;
        }

        let ChainParts {
            head: mut head_parts,
            continuation: continuation_parts,
            ..
        } = self.build_binary_chain_parts(operands, operators, should_inline_last, false);

        if !continuation_parts.is_empty() {
            if should_group {
                // Sub-group: continuation evaluates fit independently
                head_parts.push(d.group(d.concat(&continuation_parts)));
            } else {
                // No sub-group: continuation breaks with outer group
                head_parts.extend(continuation_parts);
            }
        }

        if grouped {
            d.group(d.concat(&head_parts))
        } else {
            d.concat(&head_parts)
        }
    }

    /// Build a binary chain with continuation indent
    ///
    /// When flat: "first && second && third"
    /// When broken:
    /// "first &&
    ///   second &&
    ///   third"
    fn build_binary_chain_continuation_indent(
        &self,
        operands: &[ChainOperand],
        operators: &[ChainOperator],
        should_inline_last: bool,
        should_group: bool,
    ) -> DocId {
        let d = self.d();
        d.group(self.build_binary_chain_continuation_indent_parts(
            operands,
            operators,
            should_inline_last,
            should_group,
        ))
    }

    /// The parts [`Self::build_binary_chain_continuation_indent`] groups: the concat of
    /// first_parts + indent(continuation_parts).
    ///
    /// When `should_group` is true, wraps the continuation in a sub-group so it
    /// can independently evaluate fit (bypassing the renderer's `will_break` check
    /// on the outer group).
    fn build_binary_chain_continuation_indent_parts(
        &self,
        operands: &[ChainOperand],
        operators: &[ChainOperator],
        should_inline_last: bool,
        should_group: bool,
    ) -> DocId {
        let d = self.d();
        let ChainParts {
            head: first_parts,
            continuation: continuation_parts,
            first_operator_forced_down,
        } = self.build_binary_chain_parts(operands, operators, should_inline_last, true);

        // When should_group is true, wrap the continuation in its own group so it
        // can independently evaluate fit. Without this, the renderer's will_break()
        // check on the outer group sees hardlines in the left operand (e.g., a
        // multi-line call expression) and forces the entire group to Break mode,
        // even when the continuation (e.g., `?? 'text'`) fits on the closing line.
        //
        // A chain whose every operator hugs its right operand (a space in place of a line)
        // is flat — prettier's `isInlineLogicalExpression` arm, a bare `group(parts)` — so
        // a hugged object's body sits one level past the chain, not two
        // (`svelte/expressions/logical_object_attr`, `logical/inline_all_long`). With an
        // operator that does not hug, the continuation takes the indent, hugs included:
        // prettier's `indent(rest)`, at every position this style serves — a nested
        // operand, a cast operand, a return-ternary's test, the Svelte expression root.
        // Read off the flattened operators rather than `left` for the reason
        // `build_binary_chain_doc_core` gives. A comment that breaks a line between two
        // operands keeps the indent even then, so the broken line never lands at the
        // chain's own column ([`Self::chain_gap_comment_breaks_line`];
        // `logical/inline_all_comment`). A first operator a line comment forced down sits
        // in the continuation itself, so it asks for the indent on its own account rather
        // than through whatever the gap scan answers
        // (`binary/operand_operator_line_comment_first_gap_prettier_divergence`).
        let indent_continuation = first_operator_forced_down
            || !ChainOperator::every_hugs(operators, should_inline_last)
            || self.chain_gap_comment_breaks_line(operands);
        let continuation_doc = if indent_continuation {
            d.indent(d.concat(&continuation_parts))
        } else {
            d.concat(&continuation_parts)
        };
        let continuation_doc = if should_group {
            d.group(continuation_doc)
        } else {
            continuation_doc
        };

        d.concat(&[d.concat(&first_parts), continuation_doc])
    }

    /// Emit a binary chain's operand→operator gap, reporting where the operator went
    /// ([`OperatorGap`]).
    ///
    /// Without a line comment the gap renders inline as it always has
    /// (`operand <inline block comments> operator`). With a line comment, emitting it
    /// inline would run to end-of-line and **swallow the operator**
    /// (`1 // c⏎+ 2` → `1 // c + 2`, the `+ 2` absorbed into the comment — content
    /// loss). Instead the comment is kept trailing the operand where the author wrote
    /// it — the first, on the operand's own line, via `line_suffix` (zero width); any
    /// later ones on their own line — and a hardline then forces the operator down to
    /// hug its right operand (`1 // c⏎+ 2`, [`OperatorGap::ForcedDown`], where a breakable
    /// line after it would over-break to `1 // c⏎+⏎2`). Prettier instead relocates the
    /// comment past the operator; see conformance_prettier_ts_comments.md §Comment
    /// relocation.
    ///
    /// `leads_line` asks for the third layout ([`ChainOperator::leads_line`]): the gap's
    /// comments stay with the operand and the operator is NOT emitted — the caller puts it
    /// behind a breakable `line` of its own ([`OperatorGap::LeadsLine`]). A line comment in
    /// the gap already forces the operator down, which is the same place.
    fn push_operand_operator_gap(
        &self,
        parts: &mut DocBuf,
        operand_end: u32,
        op_start: u32,
        op_str: &'static str,
        chain_has_comments: bool,
        leads_line: bool,
    ) -> OperatorGap {
        let d = self.d();
        let has_comments =
            chain_has_comments && self.has_comments_to_emit_between(operand_end, op_start);
        let has_line_comments =
            has_comments && self.has_line_comments_between(operand_end, op_start);

        if leads_line && !has_line_comments {
            if has_comments {
                parts.push(self.build_inline_comments_between_doc(operand_end, op_start));
            }
            return OperatorGap::LeadsLine;
        }

        // Zero-comment fast path: the operand→operator gap holds no comment (the
        // ubiquitous case), so emit just the operator — no empty comment node in the
        // parts concat, and no per-gap comment scan at all. Byte-identical: the gap is
        // comment-free, so the general path below would build `empty()` here (renders to
        // nothing). The gap ⊆ the binary span, so this can only skip work, never a comment.
        // The whole-chain gate short-circuits the per-gap scan when the chain is
        // comment-free (`chain_has_comments` false ⇒ this gap holds none to emit either).
        if !has_comments {
            parts.push(d.text(" "));
            parts.push(d.text(op_str));
            return OperatorGap::EndsLine;
        }

        if !has_line_comments {
            // No line comment — inline gap (block comments stay inline, as before).
            parts.push(self.build_inline_comments_between_doc(operand_end, op_start));
            parts.push(d.text(" "));
            parts.push(d.text(op_str));
            return OperatorGap::EndsLine;
        }

        // Keep each comment where the author wrote it, then break before the operator —
        // the shared anchored-run emitter ([`Printer::push_anchored_trailing_run`]).
        self.push_anchored_trailing_run(parts, operand_end, op_start, RunLeadingBlank::Keep);

        parts.push(d.hardline());
        parts.push(d.text(op_str));
        OperatorGap::ForcedDown
    }

    /// Whether a comment between two operands of the chain breaks a line — a `//`, or a
    /// block the author gave a line of its own, on either side of the operator. Prettier
    /// indents a hugged link whose right operand carries such a comment
    /// (`indent([line, right])` in `printBinaryishExpressionPart`) even when
    /// `isInlineLogicalExpression` drops the chain's indent, so a chain whose every
    /// operator hugs keeps its continuation indent for it: the broken line lands one level
    /// in, never at the chain's own column.
    fn chain_gap_comment_breaks_line(&self, operands: &[ChainOperand]) -> bool {
        let (Some(first), Some(last)) = (operands.first(), operands.last()) else {
            return false;
        };
        self.has_comments_on_page_between(first.span.start, last.span.end)
            && operands
                .windows(2)
                .any(|pair| self.comment_hangs_binary_operand(pair[0].span.end, pair[1].span.start))
    }

    /// Append post-operator parts (comments and line breaks) to a parts vector
    ///
    /// Handles line comments vs block comments appropriately.
    /// When `allow_breaks` is true, uses `line()` (space when flat, newline when broken).
    /// When `lead_with_space` is true, the leading separator is a hard space instead of a
    /// breakable line — used when the previous operand→operator gap forced a break, so the
    /// operator now leads this operand on the same line (`1 // c⏎+ 2`, not `1 // c⏎+⏎2`).
    ///
    /// Handles multiple consecutive comments by preserving their line structure:
    /// - `a && // comment1\n// comment2\nb` keeps each comment on its own line
    ///
    /// The inline arm's separators are the leading-run rule read FORWARD, per comment,
    /// from the source around that comment alone ([`Printer::comment_hugs_next`],
    /// prettier's `printLeadingComment`): the author's glue keeps a space and a break the
    /// author wrote after a comment survives as a break. It reaches that rule through the
    /// shared broke-after pair — [`Printer::breaking_value_leading_run`] for the geometry
    /// plus the forced-break question, then
    /// [`Printer::push_leading_run_before_breaking_value`] — exactly as the annotation `:`
    /// seam does, so the operator→operand gap cannot answer a run differently from every
    /// other value gap. A run whose break is not forced keeps the kind-keyed inline
    /// emitter, whose flat render is what prettier's collapsed `line` produces.
    fn append_post_operator_parts(
        &self,
        parts: &mut DocBuf,
        op_end: u32,
        operand: &ChainOperand,
        allow_breaks: bool,
        lead_with_space: bool,
        chain_has_comments: bool,
    ) {
        let d = self.d();
        // Zero-comment fast path, the same shape as the operand→operator gap's: the
        // whole-chain gate short-circuits the per-gap scan for the ~all chains with no
        // comment (`chain_has_comments` false ⇒ this gap, ⊆ the chain span, holds none to
        // emit). A *presence* flag, so a false gate proves this gap emits nothing.
        if !chain_has_comments || !self.has_comments_to_emit_between(op_end, operand.span.start) {
            // No comments - simple case
            if allow_breaks && !lead_with_space {
                parts.push(d.line());
            } else {
                parts.push(d.text(" "));
            }
            parts.push(operand.doc);
            return;
        }

        // Whether the run forces the operand onto its own (broken) line — a **line**
        // comment, or a block the author gave a line of its own. Anything else is
        // inline-leading and lets the chain's group decide on width.
        let forces_own_line = self.comment_hangs_binary_operand(op_end, operand.span.start);

        if !forces_own_line {
            // Only inline-leading block comments - place as leading on RHS operand.
            // In flat mode: `a || /* comment */ b` (space from line(), comment+trailing space, operand)
            // In break mode: `a ||\n<indent>/* comment */ b` (comment leads continuation line)
            let lead = if allow_breaks && !lead_with_space {
                d.line()
            } else {
                d.text(" ")
            };
            // A block run the author broke AFTER whose break is already FORCED — a
            // multi-line comment in the run, or an operand that breaks on its own — takes
            // the shared forced emitter ([`Printer::breaking_value_leading_run`] +
            // [`Printer::push_leading_run_before_breaking_value`]): every separator the
            // author broke is a blank-preserving hardline, so the operand leads the
            // continuation line below the run's closing `*/` exactly as the shell-free
            // authoring lays it, and an author blank after the run survives. The
            // kind-keyed emitter below spells a space at every comment→next seam, which
            // glued the operand onto a multi-line block's closing line and erased that
            // blank — the class `docs/comments.md` §Leading comments carries. A run that
            // FITS behind single-line comments declines here and keeps the glued path,
            // whose flat render is the bytes prettier's collapsed `line` produces.
            if let Some((run, operand_doc)) =
                self.breaking_value_leading_run(op_end, operand.span.start, || operand.doc)
            {
                parts.push(lead);
                self.push_leading_run_before_breaking_value(parts, &run, operand.span.start);
                parts.push(operand_doc);
                return;
            }
            let comments_doc =
                self.build_comments_between(op_end, operand.span.start, CommentSpacing::Trailing);
            parts.push(lead);
            parts.push(comments_doc);
            parts.push(operand.doc);
            return;
        }

        // An own-line (or line) comment forces the chain to break. Each comment keeps
        // its line; authored blank lines are preserved. A trailing comment glued to the
        // operator (no newline after it) stays inline-leading it. The shared
        // anchored-run emitter ([`Printer::push_anchored_trailing_run`]), which hands
        // back the cursor the operand separator below reads.
        let pos = self.push_anchored_trailing_run(
            parts,
            op_end,
            operand.span.start,
            RunLeadingBlank::Drop,
        );

        // Operand: on its own line when the last comment has a newline after it
        // (preserving an author blank line), else glued inline (`/* c */ operand`).
        // Comment-adjacency read (real even in canonical mode): a line comment always
        // has a source newline before the operand, and gluing the operand after its
        // `line_suffix` would swallow it at flush (inside `${…}` this even makes the
        // output unparseable).
        if self.comment_has_newline_between(pos, operand.span.start) {
            // ⚠️ The blank scan takes the in-source ceiling: the operand is an EXPRESSION
            // start, so a block comment the author glued to it is OWNED — physically in
            // this gap, printed by the operand's own doc, and skipped by the run above.
            // Scanning across it reads its interior newlines as an author blank, which
            // this gap already keeps for real (`RunLeadingBlank::Keep`, the sanctioned
            // `expressions/binary/operator_trailing_comment_blank`) — so the fabrication
            // wears the sanction's own output and nothing tells them apart.
            self.push_blank_preserving_hardline(
                parts,
                pos,
                self.blank_scan_end(pos, operand.span.start),
            );
        } else {
            parts.push(d.text(" "));
        }
        parts.push(operand.doc);
    }

    /// Find operator position between two operands in source
    ///
    /// Returns the start and end positions of the operator string in the source,
    /// which is used to correctly split comments before/after the operator.
    /// Skips over comments to avoid matching operators inside them.
    fn find_operator_position(
        &self,
        prev_span_end: u32,
        next_span_start: u32,
        op_str: &str,
    ) -> OperatorPosition {
        let range_start = prev_span_end as usize;
        let range_end = next_span_start as usize;
        let bytes = self.source.as_bytes();
        let op_bytes = op_str.as_bytes();
        let op_len = op_bytes.len();
        let mut i = range_start;

        while i + op_len <= range_end {
            // Skip comments
            if let Some(new_i) = tsv_lang::source_scan::skip_comment(bytes, i, range_end) {
                i = new_i;
                continue;
            }
            // Check for operator match
            if &bytes[i..i + op_len] == op_bytes {
                return OperatorPosition {
                    start: i as u32,
                    end: (i + op_len) as u32,
                };
            }
            i += 1;
        }
        // Fallback (shouldn't happen in valid code)
        OperatorPosition {
            start: prev_span_end,
            end: prev_span_end + op_str.len() as u32,
        }
    }

    /// The flattened left spine of `expr`'s chain, outermost first (`expr` itself the first),
    /// and its innermost binary — the one whose left operand opens the chain. Each binary's
    /// own marks are made on the way down, so a collector owes the rest in this order: the
    /// leftmost operand, then each binary's operator and right side, innermost first — the
    /// order a recursion down the left visits them in.
    ///
    /// Walked down without recursing: the chain's length is bounded only by `SPINE_LIMIT`,
    /// so a recursion per link would spend a frame per operator.
    pub(in crate::printer::expressions) fn binary_left_spine<'e>(
        &'e self,
        expr: &'e ast::BinaryExpression,
    ) -> (
        SmallVec<[&'e ast::BinaryExpression; 8]>,
        &'e ast::BinaryExpression,
    ) {
        let mut spine = smallvec![expr];
        let mut node = expr;
        // Whether a link above has walked the chain's region, which covers every link
        // below it ([`Self::mark_relational_chain_region`]).
        let mut chain_region_walked = false;
        loop {
            self.mark_dividend_tail(node);
            self.withhold_clarity_pairs_behind_region_close(node);
            if !chain_region_walked {
                chain_region_walked = self.mark_relational_chain_region(node);
            }
            let Some(left_binary) = self.flattenable_left(node) else {
                return (spine, node);
            };
            spine.push(left_binary);
            node = left_binary;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `should_group_binary_continuation` on a parsed binary expression.
    fn group(src: &str) -> bool {
        let mut stores = ast::AstStores::new();
        let id =
            crate::__private::parse_expression(src, 0, 0, &mut stores, "end of input", |_, _| {
                Ok(())
            })
            .expect("expression should parse")
            .0;
        let view = stores.view();
        match view.expr(id) {
            Expression {
                kind: ExpressionKind::BinaryExpression(b),
                ..
            } => Printer::should_group_binary_continuation(view, b),
            other => panic!("expected a binary expression, got: {other:?}"),
        }
    }

    #[test]
    fn should_group_binary_continuation_by_category() {
        // A logical operand under an arithmetic parent — categories differ, so the
        // continuation gets its own group.
        assert!(group("(a && b) + c"));
        assert!(group("(a && b) * c"));
        // Flattened same-category chains do NOT group (the left is the same category).
        assert!(!group("a && b && c"));
        assert!(!group("a * b * c"));
    }
}
