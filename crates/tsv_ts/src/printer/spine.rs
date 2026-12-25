// Gap starts past a node's printed right spine.

use super::{Printer, chain, expressions, right_spine_may_end_in_shells};
use crate::ast;
use tsv_lang::Span;

impl<'a> Printer<'a> {
    /// Where the gap between a member's object and its property OPENS: the object's end,
    /// or — when the object's right spine ends in a binary whose last operand sits in
    /// stripped grouping shells holding a comment — the end of what the object prints, so
    /// the gap claims the shells' run and prints it after the object's `)`, exactly as it
    /// prints a comment written directly before that `)` (`(a + (b // c⏎)).h` reads as
    /// `(a + b // c⏎).h`). Left to the binary, the run deferred past the `)` to the line's
    /// end, behind anything the gap printed first, and out of reach of every predicate that
    /// reads the gap ([`Printer::claimed_right_spine_run`]). Every reader of a member gap
    /// opens it here.
    #[inline]
    pub(crate) fn member_gap_start(&self, object: &ast::Expression) -> u32 {
        // Every member linearization asks; the gate is [`Self::pair_trailing_gap_start`]'s own.
        self.pair_trailing_gap_start(object)
    }

    /// Where the trailing gap after `expr` OPENS for an emitter that prints it: `expr`'s
    /// right-spine printed end ([`Self::right_spine_printed_end`]) when the stripped grouping
    /// shells past it hold a comment to emit, else its span end. The one answer for every
    /// gap that follows a value and prints its comments — a member gap
    /// ([`Self::member_gap_start`]), a paren-headed statement's test and a `for` header's
    /// clause item, and a pair the printer keeps around a value (a retained value shell,
    /// an `as` / `satisfies` operand's pair, the required pair ahead of `!`, a JSDoc cast's
    /// pair, the `export default` line-comment shell, a `case` test's head→`:` gap). A
    /// comment written last in such a shell (`a + (b // c⏎)`) sits inside the value's span,
    /// yet the gap's emitter is what the reparse hands it to once the shell strips; the
    /// caller claims the region ([`Self::with_claimed_right_spine_run`]) so the value's own
    /// trailing emitters decline it and the gap prints it in source order, ahead of the
    /// comments written after the value.
    #[inline]
    pub(in crate::printer) fn pair_trailing_gap_start(&self, expr: &ast::Expression) -> u32 {
        // Most values asked are no head of the walk — an identifier operand, a member callee.
        if !right_spine_may_end_in_shells(expr) {
            return expr.span().end;
        }
        self.pair_trailing_gap_start_wide(expr)
    }

    /// [`Self::pair_trailing_gap_start`] past its kind gate, out of line.
    #[inline(never)]
    fn pair_trailing_gap_start_wide(&self, expr: &ast::Expression) -> u32 {
        let end = expr.span().end;
        // Only a comment inside the value can be claimed, and most values hold none.
        if !self.has_comments_to_emit_between(expr.span().start, end) {
            return end;
        }
        let start = self.right_spine_printed_end(expr);
        if start < end && self.has_comments_to_emit_between(start, end) {
            start
        } else {
            end
        }
    }

    /// [`Self::pair_trailing_gap_start`] for a gap whose emitter prints nothing of its own
    /// unless the gap past the value already holds a comment: there it widens only then,
    /// so a lone comment in a stripped shell keeps the deferral the value gives it (past a
    /// `case` test's `:`, past the `;` after a non-null operand) — the form both formatters
    /// give that spelling.
    pub(in crate::printer) fn pair_trailing_gap_start_guarded(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
    ) -> u32 {
        let end = expr.span().end;
        if self.has_comments_to_emit_between(end, boundary_end) {
            self.pair_trailing_gap_start(expr)
        } else {
            end
        }
    }

    /// Run `build` with the stripped-shell region `[gap, end)` claimed
    /// ([`Printer::claimed_right_spine_run`]): the value's own trailing emitters decline it
    /// for the gap emitter that opened at `gap` ([`Self::pair_trailing_gap_start`]), which
    /// prints it. An empty region claims nothing.
    pub(in crate::printer) fn with_claimed_right_spine_run<T>(
        &self,
        gap: u32,
        end: u32,
        build: impl FnOnce() -> T,
    ) -> T {
        if gap >= end {
            return build();
        }
        let outer = self
            .claimed_right_spine_run
            .replace(Some(Span::new(gap, end)));
        let out = build();
        self.claimed_right_spine_run.set(outer);
        out
    }

    /// [`Self::pair_trailing_gap_start`] for a value whose position prints a REQUIRED pair
    /// around it and whose gap past that pair belongs to what follows the value — a callee's
    /// argument list, a `new` callee's, a template tag's template, a superclass's class body
    /// ([`Self::with_claimed_right_spine_run`] claims the region at the caller). Ungated: with
    /// no comment after the stripped shell, the shell's comment still stays ahead of the
    /// arguments, the template or the body, as the bare spelling's does (`(a + b // c⏎)()`
    /// prints `(a + b) // c⏎\t();`); deferred past them instead, an own-line one moved again on
    /// the next pass. `requires_pair` is the position's own answer; a value printing no pair
    /// opens its gap at its span end.
    #[inline]
    pub(in crate::printer) fn required_pair_gap_start(
        &self,
        expr: &ast::Expression,
        requires_pair: impl FnOnce() -> bool,
    ) -> u32 {
        let end = expr.span().end;
        let start = self.pair_trailing_gap_start(expr);
        if start < end && requires_pair() {
            start
        } else {
            end
        }
    }

    /// A spread's stripped-paren interior as the printer partitions it: from the argument's
    /// right-spine printed end ([`Self::pair_trailing_gap_start`]) when the interior holds a
    /// comment, so a comment written last in a stripped shell down the argument's right edge
    /// (`...(a + (b // c⏎) /* x */ // d⏎)`) is the spread's share, ahead of the run written
    /// after that shell, as in the bare spelling `...(a + b // c⏎/* x */ // d⏎)`. The ONE
    /// answer for both halves of the partition — the spread's own doc and the parent list's
    /// share ([`Self::paren_interior_own_line_comments`]) — so each comment is printed once.
    /// A frozen argument's slice prints its shells and their comments verbatim, so its
    /// interior opens at its span end.
    pub(in crate::printer) fn spread_printed_interior(&self, spread: &ast::SpreadElement) -> Span {
        let interior = spread.paren_interior(self.view);
        if !self.has_comments_to_emit_between(interior.start, interior.end) {
            return interior;
        }
        let dots_end = spread.span.start + "...".len() as u32;
        if self
            .value_head_frozen_span(dots_end, self.view.expr(spread.argument).span())
            .is_some()
        {
            return interior;
        }
        Span::new(
            self.pair_trailing_gap_start(self.view.expr(spread.argument)),
            interior.end,
        )
    }

    /// [`ast::Expression::paren_interior`] as the printer partitions it: a spread's from
    /// [`Self::spread_printed_interior`]. Every reader of an element's interior asks this.
    pub(in crate::printer) fn printed_paren_interior(&self, e: &ast::Expression) -> Option<Span> {
        match &e.kind {
            ast::ExpressionKind::SpreadElement(s) => Some(self.spread_printed_interior(s)),
            _ => e.paren_interior(self.view),
        }
    }

    /// [`ast::ObjectProperty::paren_interior`] as the printer partitions it
    /// ([`Self::printed_paren_interior`]).
    pub(in crate::printer) fn printed_property_paren_interior(
        &self,
        prop: &ast::ObjectProperty,
    ) -> Option<Span> {
        match prop {
            ast::ObjectProperty::SpreadElement(s) => Some(self.spread_printed_interior(s)),
            ast::ObjectProperty::Property(_) => None,
        }
    }

    /// Where `expr`'s printed content ends ahead of the stripped grouping shells a binary
    /// on its right spine prints after it: down the last child that ends where its parent
    /// does — an arrow's expression body, a conditional's alternate, an assignment's or a
    /// `yield`'s operand — and through a binary's bare last operand
    /// ([`Self::binary_printed_last_operand`]). A child that sits behind a grouping shell
    /// (`yield (x)`, `() => (x)`, `x = (y = …)`) ends the walk at the parent's end — whether
    /// that shell prints is its parent printer's decision, not re-derived here — so a comment
    /// in a shell below it still defers (a known gap), except an arrow's body in a pair a region
    /// keeps ([`Self::arrow_body_pair_ends_arrow`]); a kept pair ends it at the pair's `)`; a
    /// child a format-ignore directive freezes ends it at the parent's end
    /// ([`Self::right_spine_child_frozen`]).
    pub(in crate::printer) fn right_spine_printed_end(&self, expr: &ast::Expression) -> u32 {
        self.right_spine_printed_end_with(expr, false)
    }

    /// [`Self::right_spine_printed_end`], optionally stopping at an arrow whose expression
    /// body is a conditional — the one step of the walk where the printer adds a pair of its
    /// own (`() => (c ? d : e)`), which a statement tail must not reach past
    /// ([`Printer::with_statement_tail`]).
    pub(in crate::printer) fn right_spine_printed_end_with(
        &self,
        expr: &ast::Expression,
        stop_at_printed_pair: bool,
    ) -> u32 {
        use ast::ExpressionKind as K;
        let mut expr = expr;
        loop {
            let next = match &expr.kind {
                K::BinaryExpression(binary) => match self.binary_printed_last_operand(binary) {
                    Ok(operand) => {
                        expr = operand;
                        continue;
                    }
                    Err(close) => return close,
                },
                &K::ArrowFunctionExpression(arrow) => match self.view.arrow_fn(arrow).body {
                    ast::ArrowFunctionBody::Expression(body)
                        if stop_at_printed_pair
                            && matches!(self.view.expr(body).kind, K::ConditionalExpression(_)) =>
                    {
                        return expr.span().end;
                    }
                    ast::ArrowFunctionBody::Expression(body) => body,
                    ast::ArrowFunctionBody::BlockStatement(_) => return expr.span().end,
                },
                K::ConditionalExpression(conditional) => conditional.alternate,
                K::AssignmentExpression(assignment) => assignment.right,
                K::YieldExpression(ast::YieldExpression {
                    argument: Some(argument),
                    ..
                }) => *argument,
                _ => return expr.span().end,
            };
            let child = self.view.expr(next);
            if (child.span().end != expr.span().end
                && !self.arrow_body_pair_ends_arrow(expr, child))
                || self.right_spine_child_frozen(expr, child)
            {
                return expr.span().end;
            }
            expr = child;
        }
    }

    /// Whether `child` is `parent`'s arrow body inside a pair a comma-list region keeps, with
    /// no comment behind it in that pair. A comment written last inside the body then ends
    /// the arrow as well, and prints behind the arrow's own pair, where the reparse reads one
    /// written between the two `)`s.
    fn arrow_body_pair_ends_arrow(
        &self,
        parent: &ast::Expression,
        child: &ast::Expression,
    ) -> bool {
        matches!(parent.kind, ast::ExpressionKind::ArrowFunctionExpression(_))
            && self.relational_sibling_pair_is_kept(child)
            && !self.has_comments_to_emit_between(child.span().end, parent.span().end)
    }

    /// Whether a format-ignore directive in the gap between `parent`'s delimiter and `child`
    /// — the last child [`Self::right_spine_printed_end_with`] steps into — freezes `child`:
    /// the slice prints its stripped shells and their comments verbatim, so the walk stops
    /// ahead of it, or the gap a caller opens there prints them a second time. The gap opens
    /// where the position's own freeze reads it — past the `=>`, the conditional's `:`, the
    /// assignment operator, `yield` — never at `parent`'s start, where a directive freezing
    /// an earlier child (a parameter, the consequent) would stop the walk as well. Behind the
    /// document-level flag, so a directive-free document never locates a delimiter.
    fn right_spine_child_frozen(&self, parent: &ast::Expression, child: &ast::Expression) -> bool {
        use ast::ExpressionKind as K;
        if !self.has_format_ignore {
            return false;
        }
        let head_end = match &parent.kind {
            &K::ArrowFunctionExpression(arrow) => {
                expressions::functions::arrow_token_end(self.view.arrow_fn(arrow))
            }
            K::ConditionalExpression(conditional) => {
                match self.find_char_outside_comments(
                    self.view.expr(conditional.consequent).span().end,
                    child.span().start,
                    b':',
                ) {
                    Some(colon) => colon + 1,
                    None => return false,
                }
            }
            K::AssignmentExpression(assignment) => {
                let operator = assignment.operator.as_str();
                match self.find_operator_in_source(
                    self.view.expr(assignment.left).span().end,
                    child.span().start,
                    operator,
                ) {
                    Some(op) => op + operator.len() as u32,
                    None => return false,
                }
            }
            K::YieldExpression(_) => parent.span().start + "yield".len() as u32,
            _ => return false,
        };
        self.member_gap_frozen(head_end, child.span().start)
    }

    /// What the chain linearizer reads — the printer itself, and the region marks when the
    /// document has any — as one value, so no call site can hand one over without the other.
    pub(in crate::printer) fn linearize_input(&self) -> chain::LinearizeInput<'a, '_> {
        chain::LinearizeInput {
            printer: self,
            region_kept_shells: self
                .has_region_source_marks
                .get()
                .then_some(&self.region_kept_shell_targets),
        }
    }
}
