// Depth limit: nesting, list and spine accounting

use super::Parser;
use super::{
    LINK_NON_NULL, LINK_OPERATOR, LINK_REENTRY, LINK_SUBSCRIPT, ListFrame, RootEnd,
    SPINE_WALK_LINKS, StatementFrame, call_spine_step,
};
use crate::ast::*;
use crate::lexer::TokenKind;
use crate::printer::ParenContext;
use std::ops::ControlFlow;
use tsv_lang::Error;
use tsv_lang::{DepthLimit, SpineCount};

impl<'a, const V: bool> Parser<'a, V> {
    /// Run `f` `units` wire levels deeper — the nesting half of the depth limit
    /// ([`DepthBudget`](tsv_lang::DepthBudget)), refused at the current token where it would pass
    /// `tsv_lang::NESTING_LIMIT`. `units` is at least the number of wire nodes the step puts
    /// on the path from the root, which is what the walks over the tree pay stack for. The levels
    /// are left on every path out, the error path included, since a speculative parse that
    /// fails is rewound and the parse goes on.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn nested<T>(
        &mut self,
        units: u32,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if !self.depth.try_enter_beside(units, self.grouping_depth) {
            return Err(self.too_deep(DepthLimit::Nesting));
        }
        let result = f(self);
        self.depth.leave(units);
        result
    }

    /// Run `f` in a frame of the spine count ([`SpineCount::take`]): the links it adds
    /// ([`Parser::spine_link`]) count from zero, and the frame's count is handed up as the
    /// greater of it and its siblings'. Opened where siblings can run long — each element of
    /// a list after the first, each operand of an operator chain, a qualified name, a
    /// decorator, a class heritage — so their chains bound one path each rather than adding
    /// up; within a frame, every link adds up.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn chain<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let outer = self.spine.take();
        let result = f(self);
        self.spine.fold(outer);
        result
    }

    /// Run `f` — a loop over a list of statements — as the list: `levels` wire levels of
    /// nesting for its statements ([`Parser::nested`]; a statement in a list is counted
    /// here, once, rather than at each, with any levels its container would enter just
    /// for it), and a spine frame per statement, `f` handing each finished one
    /// to [`StatementFrame::next`], the list handing the greatest up. Sibling statements are
    /// so measured apart, which keeps one long chain from being charged to the statements
    /// around it.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn statement_list<T>(
        &mut self,
        levels: u32,
        f: impl FnOnce(&mut Self, &mut StatementFrame) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.nested(levels, |p| {
            let heads = p.open_items();
            let mut frame = StatementFrame {
                grouping_mark: p.grouping_parens.len(),
                outer: p.spine.take(),
                statements: SpineCount::default(),
                closed: 0,
                outer_peak: p.depth.take_peak(p.grouping_depth),
                peak: 0,
            };
            let result = f(p, &mut frame);
            p.close_items(heads);
            frame.next(p);
            p.spine.fold(frame.outer.max(frame.statements));
            p.depth.fold_peak(frame.outer_peak.max(frame.peak));
            result
        })
    }

    /// Open a list's spine frames ([`ListFrame`]): the list calls [`ListFrame::element`] as
    /// each element starts and [`ListFrame::close`] when it ends — on its success path; a
    /// failed parse is abandoned or rewound with the count restored from a checkpoint. A
    /// list of a few elements touches no count at all.
    #[inline]
    #[expect(clippy::unused_self)]
    pub(super) fn list_frame(&self) -> ListFrame {
        ListFrame {
            greatest: SpineCount::default(),
            peak: 0,
        }
    }

    /// Count one link of a left-nested chain — a binary operator, a member access, a call,
    /// an assertion, a type's `[]` — as `units` spine units, refused at the current token
    /// where the frame's count would pass `tsv_lang::SPINE_LIMIT`
    /// ([`SpineCount::try_link`]). A link costs [`LINK_OPERATOR`] units unless its walks
    /// spend more stack than an operator's: [`LINK_NON_NULL`], [`LINK_REENTRY`], [`LINK_TAG`](super::LINK_TAG),
    /// [`LINK_ASSERTION`](super::LINK_ASSERTION), [`LINK_TYPE_SUFFIX`](super::LINK_TYPE_SUFFIX).
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn spine_link(&mut self, units: u32) -> Result<(), Error> {
        if self.spine.try_link(units, &self.depth) {
            Ok(())
        } else {
            Err(self.too_deep(DepthLimit::Spine))
        }
    }

    /// Count a pair the printer will add around a node the parse just built — a level of
    /// nesting in the format's output ([`SpineCount::try_pair`]), refused at the current
    /// token where that output would pass `tsv_lang::NESTING_LIMIT`, or its links
    /// `tsv_lang::SPINE_LIMIT` with the pair charged. Asked of the printer's own
    /// predicate wherever one can stack along a path
    /// ([`Parser::count_operand_pairs`], [`Parser::self_pair`]).
    #[inline]
    pub(super) fn printer_pair(&mut self) -> Result<(), Error> {
        self.mark_odd();
        self.printer_pair_if_broken()
    }

    /// [`Parser::printer_pair`] for a pair the printer writes only where the node breaks.
    #[inline]
    pub(super) fn printer_pair_if_broken(&mut self) -> Result<(), Error> {
        self.spine
            .try_pair(&self.depth)
            .map_err(|limit| self.too_deep(limit))
    }

    /// Count a wire level the parse finds only above an operand it has already read — an
    /// assignment over its target — which no top-down [`Parser::nested`] charge can reach:
    /// the operand's deepest node sits a level lower than it was counted, so the frame's
    /// deepest nesting is raised to `operand_peak` — the frame's [`DepthBudget::peak`](tsv_lang::DepthBudget::peak) once
    /// the operand was read, which holds the operand's own — plus one
    /// ([`DepthBudget::try_raise_peak`](tsv_lang::DepthBudget::try_raise_peak)). The right side parsed after
    /// the operand is not under the level, so a right-nested assignment chain is charged
    /// its own depth, not a level per assignment on top of it.
    #[inline]
    pub(super) fn level_above_operand(&mut self, operand_peak: u32) -> Result<(), Error> {
        self.depth
            .try_raise_peak(operand_peak + 1, &self.spine)
            .map_err(|limit| self.too_deep(limit))
    }

    /// Run `f` — the parse of an expression starting at the current token — as a pair-free
    /// root: a position where the printer writes a bare assignment without the pair it gives
    /// an assignment as a value nearly everywhere else (`f((a = b))`, `x = (a = b)`,
    /// `() => (a = b)`) — a statement's expression and a `for` header's own clause
    /// (`end`: [`RootEnd::BeforeAnyButComma`], [`RootEnd::ForClause`]), an assignment's right side
    /// ([`RootEnd::Anywhere`]) — or one where the author wrote the pair, a grouping paren
    /// ([`RootEnd::AtParenClose`]), counted as a level of nesting already.
    #[inline]
    pub(super) fn pair_free_root<T>(
        &mut self,
        end: RootEnd,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let outer = self.pair_free_root.replace((self.current_pos().0, end));
        let result = f(self);
        self.pair_free_root = outer;
        result
    }

    /// Count the pair the printer writes around a node that takes one wherever it stands
    /// as a value — an assignment, and an `in` binary inside a `for` header — unless the
    /// node, starting at `start` and ending at the current token, is the whole of the
    /// innermost pair-free root ([`Parser::pair_free_root`]). Decided as the node is built,
    /// with no pair counted and withdrawn: a pair counted at the bottom of a deep path and
    /// withdrawn above it would refuse a depth the printer's output never reaches.
    #[inline]
    pub(super) fn self_pair(&mut self, start: usize) -> Result<(), Error> {
        let whole_root = self.pair_free_root.is_some_and(|(root, end)| {
            root == start
                && match end {
                    RootEnd::Anywhere => true,
                    RootEnd::BeforeAnyButComma | RootEnd::ForClause => {
                        self.current.kind != TokenKind::Comma
                    }
                    RootEnd::AtParenClose => self.current.kind == TokenKind::ParenClose,
                }
        });
        if whole_root {
            Ok(())
        } else {
            self.printer_pair()
        }
    }

    /// Count the pairs the printer adds around a node's operands, each in its position — a
    /// binary's, an assertion's, a heritage, a `new` callee — where the source wrote none:
    /// the caller passes an operand only when it is bare, no grouping paren of the author's
    /// around it. Asked of the printer's own predicate (`printer::printer_adds_operand_pair`);
    /// an operand that counts a pair for itself ([`Parser::self_pair`]) is not counted again.
    ///
    /// Forced inline: it is asked at every operator, and almost every operand is answered by
    /// its kind alone, so the call site keeps that test and the rule stays out of line.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn count_operand_pairs(
        &mut self,
        left: Option<(ExprId, ParenContext)>,
        right: Option<(ExprId, ParenContext)>,
    ) -> Result<(), Error> {
        for (operand, ctx) in [left, right].into_iter().flatten() {
            let view = self.stores.view();
            if crate::printer::printer_adds_operand_pair(
                view,
                view.expr(operand),
                ctx,
                self.in_for_header,
            ) {
                self.printer_pair()?;
            }
        }
        Ok(())
    }

    /// Count the pairs the printer adds around a binary's operands where the source wrote
    /// none ([`Parser::count_operand_pairs`]): a left operand is bare where it starts the
    /// binary's own extent (`expr_start`), a right one where it ends at the last token
    /// read. Out of line: most operands take no pair by kind, which the caller asks first
    /// (`printer::operator_operand_takes_no_pair`).
    #[inline(never)]
    pub(super) fn binary_operand_pairs(
        &mut self,
        operator: BinaryOperator,
        left: ExprId,
        right: ExprId,
        expr_start: usize,
    ) -> Result<(), Error> {
        let view = self.stores.view();
        let left_bare = expr_start == view.expr(left).span().start as usize;
        let right_bare = view.expr(right).span().end as usize == self.prev_token_end();
        self.count_operand_pairs(
            left_bare.then_some((
                left,
                ParenContext::BinaryLeft {
                    parent_op: operator,
                },
            )),
            right_bare.then_some((
                right,
                ParenContext::BinaryRight {
                    parent_op: operator,
                },
            )),
        )
    }

    /// Count the pair the printer writes around a sequence (`(a, b);`, `return (a, b);`,
    /// `` `${(a, b)}` ``, `a[(b, c)]`) — every sequence takes one but the whole of a `for`
    /// header's init or update clause and the whole of a grouping paren the author wrote
    /// (counted as a level already). `start` is where the sequence starts, the current
    /// token the one after it.
    #[inline]
    pub(super) fn sequence_pair(&mut self, start: usize) -> Result<(), Error> {
        let whole_root = self.pair_free_root.is_some_and(|(root, end)| {
            root == start
                && match end {
                    RootEnd::ForClause => true,
                    RootEnd::AtParenClose => self.current.kind == TokenKind::ParenClose,
                    RootEnd::Anywhere | RootEnd::BeforeAnyButComma => false,
                }
        });
        if whole_root {
            Ok(())
        } else {
            self.printer_pair()
        }
    }

    /// Count the pairs the printer adds around a prefix operator's `operand` — a unary's,
    /// a prefix update's, an `await`'s, an angle-bracket assertion's, a spread's — in its
    /// position `ctx`, each a level of the output's nesting. `operand_token` is the start of
    /// the operand's first token, an author's `(` included.
    ///
    /// The count is the pairs the printer may write there, less the pairs the author wrote:
    /// what it writes is a function of the tree (and its comments), which formatting keeps,
    /// so on a format's output — whose authored pairs are the ones it wrote — the count is
    /// none, and the output's reparse counts no more than the input's parse did. The pairs
    /// it may write:
    ///
    /// - the one the operand's position takes, asked of the printer's predicate
    ///   (`printer::printer_adds_operand_pair`; `-(-x)`, `<T>(<U>x)`, `...(a || b)`) —
    ///   for an operand the author parenthesized, an assignment's or a sequence's too, which
    ///   count their own only where bare ([`Parser::self_pair`], [`Parser::sequence_pair`]);
    /// - `holder`, the unary operator's comment holder (the operator ending at `holder.0`,
    ///   the node at `holder.1`): a comment between the operator and the operand, or
    ///   between the operand and the node's end inside an author's pair, makes the printer
    ///   wrap the operand in a pair of its own (`!(/* c */ x)`), read over every comment
    ///   there, owned or not;
    /// - `shell`, the pair an angle-bracket assertion breaks its operand into
    ///   (`<T>(⏎\tx⏎)`), counted whether or not the cast breaks.
    ///
    /// Inline, it answers the commonest operand: one no operator position pairs by kind
    /// (`printer::operator_operand_takes_no_pair`), bare or in the author's pairs — less an
    /// assignment or a sequence, which take one there — with no shell to count and no
    /// comment past the operator to make a holder.
    #[inline]
    pub(super) fn count_prefix_operand_pairs(
        &mut self,
        operand: ExprId,
        ctx: ParenContext,
        operand_token: usize,
        holder: Option<(usize, usize)>,
        shell: bool,
    ) -> Result<(), Error> {
        let node = self.stores.view().expr(operand);
        if !shell
            && ctx.is_operator_position()
            && !matches!(
                node.kind,
                ExpressionKind::AssignmentExpression(_)
                    | ExpressionKind::SequenceExpression(_)
                    | ExpressionKind::ParenthesizedExpression(_)
            )
            && crate::printer::operator_operand_takes_no_pair(node)
            && holder.is_none_or(|(operator_end, _)| {
                self.comments()
                    .last()
                    .is_none_or(|c| (c.span.start as usize) < operator_end)
            })
        {
            return Ok(());
        }
        self.count_prefix_operand_pairs_by_rule(operand, ctx, operand_token, holder, shell)
    }

    /// [`Parser::count_prefix_operand_pairs`] past its inline answer.
    #[inline(never)]
    fn count_prefix_operand_pairs_by_rule(
        &mut self,
        operand: ExprId,
        ctx: ParenContext,
        operand_token: usize,
        holder: Option<(usize, usize)>,
        shell: bool,
    ) -> Result<(), Error> {
        // a wire-only parse keeps the author's pairs as nodes (`parse_preserve_parens`): they
        // are counted as the pairs they are, so it charges what the parse the printer reads
        // charges
        let view = self.stores.view();
        let mut operand = view.expr(operand);
        while let ExpressionKind::ParenthesizedExpression(paren) = &operand.kind {
            operand = view.expr(paren.expression);
        }
        let span = operand.span();
        let bare = span.start as usize == operand_token;
        let commented = holder.is_some_and(|(operator_end, node_end)| {
            self.has_comment_between(operator_end, span.start as usize)
                || self.has_comment_between(span.end as usize, node_end)
        });
        let position_pair = (!bare
            && matches!(
                operand.kind,
                ExpressionKind::AssignmentExpression(_) | ExpressionKind::SequenceExpression(_)
            ))
            || crate::printer::printer_adds_operand_pair(view, operand, ctx, self.in_for_header);
        let written = u32::from(position_pair) + u32::from(commented) + u32::from(shell);
        if written == 0 {
            return Ok(());
        }
        let authored = if bare {
            0
        } else {
            self.authored_pairs(operand_token, span.start as usize)
        };
        for _ in authored..written {
            self.printer_pair()?;
        }
        Ok(())
    }

    /// The grouping parens the author wrote in `[from, to)` (host offsets) — the run of
    /// `(` ahead of an operand the parser stripped them from, comments between them aside.
    pub(super) fn authored_pairs(&self, from: usize, to: usize) -> u32 {
        let bytes = self.source.as_bytes();
        let comments = self.comments();
        let mut comment = comments.partition_point(|c| (c.span.start as usize) < from);
        let mut pos = from;
        let mut pairs = 0;
        while pos < to {
            if let Some(c) = comments.get(comment)
                && c.span.start as usize == pos
            {
                pos = c.span.end as usize;
                comment += 1;
                continue;
            }
            pairs += u32::from(bytes[pos - self.base_offset] == b'(');
            pos += 1;
        }
        pairs
    }

    /// Count the pair the printer writes around a `return` / `throw` / `yield` argument that
    /// is a bare binary chain, once the chain breaks (`return (⏎\ta &&⏎\tb⏎);`, prettier's
    /// `printReturnOrThrowArgument`, which its `yield` shares) — a level of the output's
    /// nesting, counted whether or not the chain breaks. `argument_token` is the start of the
    /// argument's first token.
    #[inline]
    pub(super) fn restricted_argument_pair(
        &mut self,
        argument: ExprId,
        argument_token: usize,
    ) -> Result<(), Error> {
        let argument = self.stores.view().expr(argument);
        if matches!(argument.kind, ExpressionKind::BinaryExpression(_))
            && argument.span().start as usize == argument_token
        {
            self.printer_pair_if_broken()
        } else {
            Ok(())
        }
    }

    /// Count the pairs the printer adds around a conditional's `test` (the conditional
    /// starting at `expr_start`) and its `consequent` (its first token at
    /// `consequent_start`), each a level of the output's nesting: a bare conditional
    /// consequent's (`a ? (b ? c : d) : e`), and the clarity pairs around a bare test and
    /// branch (`(a ?? b) ? (c as T) : d`, [`Parser::ternary_branch_pair`]). Out of line,
    /// off the expression loop.
    #[inline(never)]
    pub(super) fn conditional_head_pairs(
        &mut self,
        test: ExprId,
        expr_start: usize,
        consequent: ExprId,
        consequent_start: usize,
    ) -> Result<(), Error> {
        let view = self.stores.view();
        let (test, consequent_node) = (view.expr(test), view.expr(consequent));
        let nested_conditional = matches!(
            consequent_node.kind,
            ExpressionKind::ConditionalExpression(_)
        ) && consequent_node.span().start as usize == consequent_start;
        let test_pair = test.span().start as usize == expr_start
            && crate::printer::ternary_test_takes_pair(test);
        if nested_conditional {
            self.printer_pair()?;
        }
        if test_pair {
            self.printer_pair()?;
        }
        self.ternary_branch_pair(consequent, consequent_start)
    }

    /// Count the pair the printer adds around a conditional's bare branch for clarity
    /// (`a ? (b as T) : (c ?? d)`, `printer::ternary_branch_takes_pair`) — a level of the
    /// output's nesting. An assignment branch counts its own ([`Parser::self_pair`]).
    #[inline]
    pub(super) fn ternary_branch_pair(
        &mut self,
        branch: ExprId,
        branch_token: usize,
    ) -> Result<(), Error> {
        let view = self.stores.view();
        let branch = view.expr(branch);
        if branch.span().start as usize == branch_token
            && crate::printer::ternary_branch_takes_pair(branch)
        {
            self.printer_pair()
        } else {
            Ok(())
        }
    }

    /// Count the pair the printer writes around a function expression a chain starting at
    /// `start` calls or tags bare (`(function () {})()`, `` (function () {})`t` ``) — a level
    /// of the output's nesting, asked of the printer's predicate in `ctx`
    /// (`printer::printer_adds_operand_pair`). Only a chain's head can be one.
    #[inline]
    pub(super) fn function_head_pair(
        &mut self,
        head: ExprId,
        start: u32,
        ctx: ParenContext,
    ) -> Result<(), Error> {
        let view = self.stores.view();
        let head = view.expr(head);
        if matches!(
            head.kind,
            ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_)
        ) && head.span().start == start
            && crate::printer::printer_adds_operand_pair(view, head, ctx, self.in_for_header)
        {
            self.printer_pair()
        } else {
            Ok(())
        }
    }

    /// Count the pair the printer writes around an arrow's bare function return type
    /// (`(x): ((y) => T) =>`, whose second `=>` would read as the arrow's own), or the tight
    /// one it adds inside an author's where a comment follows the type
    /// (`(x): ((C) // c⏎) =>`) — a level of the output's nesting.
    #[inline]
    pub(super) fn arrow_return_pair(
        &mut self,
        return_type: Option<&TSTypeAnnotation>,
    ) -> Result<(), Error> {
        let view = self.stores.view();
        let takes_pair = return_type.is_some_and(|r| {
            matches!(view.ty(r.type_annotation), TSType::Function(..))
                || crate::printer::arrow_return_may_take_tight_pair(view, r)
        });
        if takes_pair {
            self.printer_pair()
        } else {
            Ok(())
        }
    }

    /// Whether `operand`, read by a chain starting at `start`, is an instantiation the
    /// author wrote no pair around — one the printer parenthesizes where another type
    /// argument list follows it (`(f<T>)<U>`, `printer::instantiation_keeps_pair_before_type_args`,
    /// whose optional-chain exception this reads past: a pair counted the output lacks).
    #[inline]
    pub(super) fn is_bare_instantiation(operand: &Expression, start: u32) -> bool {
        matches!(operand.kind, ExpressionKind::TSInstantiationExpression(_))
            && operand.span().start == start
    }

    /// Count the pair the printer writes around a numeric literal a member access reads
    /// (`(1).toString()`, `printer::needs_parens`'s chain-base rule), where `object` —
    /// a chain's head starting at `start` — is one the author wrote bare.
    #[inline]
    pub(super) fn chain_base_pair(&mut self, object: ExprId, start: u32) -> Result<(), Error> {
        let view = self.stores.view();
        let object = view.expr(object);
        if matches!(object.kind, ExpressionKind::Literal(_))
            && object.span().start == start
            && crate::printer::printer_parenthesizes_chain_base(view, object)
        {
            self.printer_pair()
        } else {
            Ok(())
        }
    }

    /// Whether a comment starts in `[from, to)` (host offsets). The comments are collected
    /// in source order.
    ///
    /// A comment wholly inside a gap between two tokens is what the callers ask about, so a
    /// gap too narrow to hold one, or one past the last comment collected, holds none
    /// without a search.
    #[inline]
    fn has_comment_between(&self, from: usize, to: usize) -> bool {
        if to.saturating_sub(from) < Comment::MIN_SPAN_LEN as usize {
            return false;
        }
        let comments = self.comments();
        if comments
            .last()
            .is_none_or(|c| (c.span.start as usize) < from)
        {
            return false;
        }
        let i = comments.partition_point(|c| (c.span.start as usize) < from);
        comments
            .get(i)
            .is_some_and(|c| (c.span.start as usize) < to)
    }

    /// The spine units of a call or an instantiation on `operand`, and the call rule a `!`
    /// on it meets ([`Parser::non_null_link_units`]):
    /// [`LINK_REENTRY`] on a call, seen through any run of `!` and instantiations (`f()()`,
    /// `f()!()`, `f()!!!()`, `f()<T>()`) — the curried shapes the member-chain printer prints
    /// apart from the chain below them — or on a tagged template, which the member-chain
    /// printer takes for its chain's base and prints by re-entering the expression printer
    /// (`` a`t`() ``) — else [`LINK_SUBSCRIPT`].
    ///
    /// A run longer than [`SPINE_WALK_LINKS`] is walked past the bound by
    /// [`Parser::call_units_past`], so a run of `n` `!` costs `n` steps, not `n²`.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn call_link_units(&mut self, operand: ExprId) -> u32 {
        if !self.depth_exact {
            return LINK_REENTRY;
        }
        let view = self.stores.view();
        let mut inner = operand;
        let mut links = SPINE_WALK_LINKS;
        loop {
            match call_spine_step(view, inner) {
                ControlFlow::Continue(next) => inner = next,
                ControlFlow::Break(units) => return units,
            }
            links -= 1;
            if links == 0 {
                return self.call_units_past(inner);
            }
        }
    }

    /// [`Parser::call_link_units`]' walk from `cut`, the node its bounded walk stopped at,
    /// answered by [`SpineMemo`](super::SpineMemo) where the walk reaches the node the last such walk stopped
    /// at — one link below `cut` when the link before this one was a `!` or instantiation
    /// over it.
    #[inline(never)]
    fn call_units_past(&mut self, cut: ExprId) -> u32 {
        let view = self.stores.view();
        let mut inner = cut;
        let units = loop {
            if Some(inner) == self.spine_memo.call_at {
                break self.spine_memo.call_units;
            }
            match call_spine_step(view, inner) {
                ControlFlow::Continue(next) => inner = next,
                ControlFlow::Break(units) => break units,
            }
        };
        self.spine_memo.call_at = Some(cut);
        self.spine_memo.call_units = units;
        units
    }

    /// The spine units of a member access over `object`: [`LINK_REENTRY`] where `object` is
    /// a tagged template, the chain base the member-chain printer re-enters the expression
    /// printer for (`` a`t`.b ``), or where the first call down `object`'s spine may be one
    /// the printer prints whole, which a member over it prints over whole, re-entering too
    /// (`printer::call_may_print_whole`) — else [`LINK_SUBSCRIPT`].
    ///
    /// A spine longer than [`SPINE_WALK_LINKS`] is walked past the bound by
    /// [`Parser::spine_whole_past`], so a chain of `n` members costs `n` steps, not `n²`.
    ///
    /// Forced inline: it is asked of every member link, and the walk past the bound is
    /// outlined, so a call site keeps only the bounded walk.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn member_link_units(&mut self, object: ExprId) -> u32 {
        if !self.depth_exact {
            return LINK_REENTRY;
        }
        let view = self.stores.view();
        let whole =
            matches!(
                view.expr(object).kind,
                ExpressionKind::TaggedTemplateExpression(_)
            ) || match crate::printer::spine_first_call_within(view, object, SPINE_WALK_LINKS) {
                Ok(call) => {
                    call.is_some_and(|call| crate::printer::call_may_print_whole(view, call))
                }
                Err(cut) => self.spine_whole_past(cut),
            };
        if whole { LINK_REENTRY } else { LINK_SUBSCRIPT }
    }

    /// Whether the first call down the spine from `cut`, the node
    /// [`Parser::member_link_units`]'s bounded walk stopped at, may be one the printer prints
    /// whole — answered by [`SpineMemo`](super::SpineMemo) where the walk reaches the node the last such walk
    /// stopped at, one link below `cut` when the link before this one was a member or `!`
    /// over it.
    #[inline(never)]
    fn spine_whole_past(&mut self, cut: ExprId) -> bool {
        let view = self.stores.view();
        let mut node = cut;
        let whole = loop {
            if Some(node) == self.spine_memo.whole_at {
                break self.spine_memo.whole;
            }
            match crate::printer::spine_first_call_within(view, node, 1) {
                Ok(call) => {
                    break call
                        .is_some_and(|call| crate::printer::call_may_print_whole(view, call));
                }
                Err(next) => node = next,
            }
        };
        self.spine_memo.whole_at = Some(cut);
        self.spine_memo.whole = whole;
        whole
    }

    /// Whether `call` is one the printer may print whole (`printer::call_may_print_whole`),
    /// answered inline for the commonest call — a callee that is no call (nor a `!` over
    /// one) and no sole template argument, which no rule there admits.
    #[inline]
    fn call_prints_whole(view: AstView<'_>, call: ExprId) -> bool {
        match &view.expr(call).kind {
            ExpressionKind::CallExpression(c) => {
                (matches!(
                    view.expr(c.callee).kind,
                    ExpressionKind::CallExpression(_) | ExpressionKind::TSNonNullExpression(_)
                ) || matches!(
                    view.expr_list(c.arguments),
                    [argument] if matches!(
                        view.expr(*argument).kind,
                        ExpressionKind::TemplateLiteral(_)
                            | ExpressionKind::TaggedTemplateExpression(_)
                    )
                )) && crate::printer::call_may_print_whole(view, call)
            }
            _ => false,
        }
    }

    /// The spine units of a `!` over `operand`: the greatest of the rules a `!` meets —
    /// a curried call's ([`Parser::call_link_units`]), a member's
    /// ([`Parser::member_link_units`]) and its own ([`LINK_NON_NULL`]).
    #[inline]
    pub(super) fn non_null_link_units(&mut self, operand: ExprId) -> u32 {
        self.call_link_units(operand)
            .max(self.member_link_units(operand))
            .max(LINK_NON_NULL)
    }

    /// Top a call link up to [`LINK_REENTRY`] once its arguments are read, where they make
    /// `call` one the printer may print whole, re-entering the expression printer for its
    /// callee (a sole multi-line template argument — `printer::call_may_print_whole`). The
    /// link was charged [`Parser::call_link_units`] of the callee, read again here from the
    /// call (an instantiation the call lifted its list from is seen through there too)
    /// rather than carried across the argument list's parse.
    ///
    /// Forced inline: it is asked of every call, and almost every one fails the
    /// [`Parser::call_prints_whole`] test, so the call site keeps only that test.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn settle_call_link(&mut self, call: ExprId) -> Result<(), Error> {
        // the cheap tier charged the call [`LINK_REENTRY`] already
        if !self.depth_exact {
            return Ok(());
        }
        let view = self.stores.view();
        if Self::call_prints_whole(view, call)
            && let ExpressionKind::CallExpression(c) = &view.expr(call).kind
        {
            let charged = self.call_link_units(c.callee);
            if charged < LINK_REENTRY {
                self.spine_link(LINK_REENTRY - charged)?;
            }
        }
        Ok(())
    }

    /// The spine units of a binary or logical `operator` over `left`: [`LINK_REENTRY`]
    /// where the binary-chain printer builds `left` as an operand of its own rather than
    /// flattening it into the chain (`a == b == c`, `a * b / c`, `a + b as T + c`) — asked
    /// of the printer's own predicate (`printer::binary_left_operand_reenters`), so the
    /// price follows the walk it prices — else [`LINK_OPERATOR`].
    #[inline]
    pub(super) fn binary_link_units(&self, operator: BinaryOperator, left: ExprId) -> u32 {
        let view = self.stores.view();
        let left = view.expr(left);
        // the predicate's own first test, inline: every other operand ends the spine
        if !matches!(
            left.kind,
            ExpressionKind::BinaryExpression(_)
                | ExpressionKind::TSAsExpression(_)
                | ExpressionKind::TSSatisfiesExpression(_)
        ) {
            return LINK_OPERATOR;
        }
        if !self.depth_exact
            || crate::printer::binary_left_operand_reenters(
                view,
                operator,
                left,
                self.in_for_header,
            )
        {
            LINK_REENTRY
        } else {
            LINK_OPERATOR
        }
    }

    /// Whether the open frame's spine count has run long ([`SpineCount::runs_long`]), which
    /// opens a frame for the siblings that follow — in the exact tier only: the cheap tier's
    /// count, every link at its most, would open frames the exact tier does not, and a frame
    /// lowers a count, so it opens none of them and its count stays at or above the exact
    /// tier's ([`Parser::depth_exact`]). The frames a list's length opens are both tiers'.
    #[inline]
    pub(super) fn spine_runs_long(&self) -> bool {
        self.depth_exact && self.spine.runs_long()
    }

    /// Whether the parse refused a depth in the cheap tier ([`Parser::depth_exact`]), which
    /// the driver answers by running the parse again in the exact tier.
    #[inline]
    pub(super) fn refused_cheap_depth(&self) -> bool {
        self.depth_refused.get()
    }

    /// Run the parse in the exact tier of the spine count ([`Parser::depth_exact`]).
    #[inline]
    pub(super) fn count_depth_exactly(&mut self) {
        self.depth_exact = true;
    }

    /// The depth-limit error at the current token. In the cheap tier it also marks the parse
    /// for the exact tier's re-run ([`Parser::depth_refused`]), whatever becomes of the error.
    #[cold]
    #[inline(never)]
    pub(super) fn too_deep(&self, limit: DepthLimit) -> Error {
        if !self.depth_exact {
            self.depth_refused.set(true);
        }
        Error::too_deep(limit, self.current_pos().0)
    }
}
