//! The pair a value keeps around the `as` assertion it would END on, for a host that reads
//! such an assertion as its own syntax (a Svelte `{#each}` head with no `as` binding).

use super::Printer;
use super::expressions::functions::arrow_token_end;
use crate::ast::{ArrowFunctionBody, AssignmentExpression, Expression, ExpressionKind};
use crate::printer::expressions::conditional::ternary_branch_needs_parens;
use tsv_lang::Span;

impl Printer<'_> {
    /// Mark the pair [`Self::trailing_as_assertion_pair_target`] answers, so the position
    /// that prints the node keeps it ([`Printer::relational_sibling_pair_is_kept`], which
    /// every position deciding a pair without `needs_parens` asks too, and the frozen value
    /// arms with them).
    pub(crate) fn mark_trailing_as_assertion_pair(&self, expr: &Expression) {
        if let Some(span) = self.trailing_as_assertion_pair_target(expr) {
            self.mark_relational_sibling_pair(span);
        }
    }

    /// The node that must keep a pair so that `expr`, printed at a position that adds no
    /// pair of its own, does not END on an `as` assertion — or `None` when it ends on
    /// anything else.
    ///
    /// The walk follows the three positions that print a child bare at the right edge: an
    /// assignment's value (`a = b = …`, only ahead of any other step, since every later
    /// position pairs an assignment by kind), an arrow's expression body (`() => …`), and a
    /// conditional's alternate (`c ? d : …`). An unfrozen child is printed by the printer's
    /// own rules, so the walk answers the outermost `as` assertion it reaches, and stops with
    /// `None` at every other node: each ends on a token of its own or pairs an assertion by
    /// kind (an assertion alternate the branch pairs, a binary's right operand, a prefix
    /// operator's or `await`'s argument, a sequence's operand inside the sequence's own pair).
    /// A child an honored format-ignore directive FREEZES prints its author's bytes instead,
    /// where none of those pairs is the printer's to add, so the walk stops there and answers
    /// the child itself when those bytes end on an `as` assertion
    /// ([`Self::frozen_bytes_end_on_as`]) — unless the position pairs the child anyway (a
    /// conditional branch's clarity pair). The root is never the answer: a host that asks
    /// reads a root `as` as its own syntax.
    ///
    /// Each freeze is asked through the predicate its printing arm asks
    /// ([`Printer::value_head_frozen_span`] over the same gap), so a child the printer prints
    /// unfrozen is never answered as frozen. The exception is a curried chain's next head: the
    /// chain layout prints it unfrozen whatever the gap holds, unless a pair around it stops
    /// the chain. So the walk answers it when its bytes end on an `as`, and otherwise walks on
    /// into it. An arrow's conditional body is walked although the flat layout prints it in the
    /// arrow's pair: the broken layout prints it bare, and the pair this answers is sound in
    /// both.
    pub(crate) fn trailing_as_assertion_pair_target(&self, expr: &Expression) -> Option<Span> {
        let view = self.view;
        let mut node = expr;
        let mut through_value_only = true;
        let mut at_root = true;
        loop {
            let (child, frozen) = match &node.kind {
                ExpressionKind::AssignmentExpression(assign) if through_value_only => {
                    let value = view.expr(assign.right);
                    (value, self.assignment_value_frozen(assign, value))
                }
                ExpressionKind::ConditionalExpression(conditional) => {
                    let alternate = view.expr(conditional.alternate);
                    if ternary_branch_needs_parens(alternate) {
                        // The branch pairs it, frozen or not.
                        return None;
                    }
                    let colon = self.find_char_outside_comments(
                        view.expr(conditional.consequent).span().end,
                        alternate.span().start,
                        b':',
                    );
                    let frozen =
                        colon.is_some_and(|colon| self.value_frozen_after(colon + 1, alternate));
                    through_value_only = false;
                    (alternate, frozen)
                }
                &ExpressionKind::ArrowFunctionExpression(arrow) => {
                    let arrow = view.arrow_fn(arrow);
                    let ArrowFunctionBody::Expression(body) = arrow.body else {
                        return None;
                    };
                    let body = view.expr(body);
                    through_value_only = false;
                    (body, self.value_frozen_after(arrow_token_end(arrow), body))
                }
                ExpressionKind::TSAsExpression(_) if !at_root => return Some(node.span),
                _ => return None,
            };
            if frozen {
                if self.frozen_bytes_end_on_as(child) {
                    return Some(child.span);
                }
                let curried_head = matches!(
                    (&node.kind, &child.kind),
                    (
                        ExpressionKind::ArrowFunctionExpression(_),
                        ExpressionKind::ArrowFunctionExpression(_)
                    )
                );
                if !curried_head {
                    return None;
                }
            }
            node = child;
            at_root = false;
        }
    }

    /// Whether an assignment's value is frozen — the `=`→value head the assignment printer
    /// freezes ([`Printer::value_head_frozen_span`]), its gap opening past the operator: a
    /// directive ahead of the operator is the target's, never the value's.
    fn assignment_value_frozen(&self, assign: &AssignmentExpression, value: &Expression) -> bool {
        let left_end = self.view.expr(assign.left).span().end;
        let value_start = value.span().start;
        self.has_comments_on_page_between(left_end, value_start)
            && self
                .find_operator_in_source(left_end, value_start, assign.operator.as_str())
                .is_some_and(|op| {
                    self.value_frozen_after(op + assign.operator.as_str().len() as u32, value)
                })
    }

    /// Whether `value`'s delimiter→value head, its gap opening at `gap_start`, freezes it.
    fn value_frozen_after(&self, gap_start: u32, value: &Expression) -> bool {
        self.value_head_frozen_span(gap_start, value.span())
            .is_some()
    }

    /// Whether the author's bytes of `expr` end on an `as` assertion: a node ending where
    /// `expr` ends, down its right edge — a conditional's alternate, a binary's right operand,
    /// an assignment's value, an arrow's expression body — is one (Svelte's own reading of
    /// the head, which matches any node whose end is the head's). A child the author
    /// parenthesized ends before its parent's `)`, so the walk stops there, as Svelte's does.
    /// A sequence answers `false`: it prints a pair of its own, frozen or not, and only a
    /// parenthesized one stands below it.
    fn frozen_bytes_end_on_as(&self, expr: &Expression) -> bool {
        let view = self.view;
        let end = expr.span().end;
        let mut node = expr;
        loop {
            let child = match &node.kind {
                ExpressionKind::TSAsExpression(_) => return true,
                ExpressionKind::ConditionalExpression(conditional) => {
                    view.expr(conditional.alternate)
                }
                ExpressionKind::BinaryExpression(binary) => view.expr(binary.right),
                ExpressionKind::AssignmentExpression(assign) => view.expr(assign.right),
                &ExpressionKind::ArrowFunctionExpression(arrow) => {
                    match view.arrow_fn(arrow).body {
                        ArrowFunctionBody::Expression(body) => view.expr(body),
                        ArrowFunctionBody::BlockStatement(_) => return false,
                    }
                }
                _ => return false,
            };
            if child.span().end != end {
                return false;
            }
            node = child;
        }
    }
}
