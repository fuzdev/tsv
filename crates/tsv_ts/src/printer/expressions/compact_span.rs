//! Compact-rigid expressions: a short expression whose doc is provably its own source bytes,
//! printed as one source-span node instead of the doc its builders would assemble.
//!
//! The shapes, read from the outside in: an `await` or none, any run of unary prefixes, then a
//! zero-argument call or none, then a single non-computed lookup or none, over a plain base
//! (`!a.b()`, `await f()`, `typeof x`, `a.b`). Every part sits flush against the next, which
//! the span arithmetic proves — so no paren, gap or comment lies inside the span — and every
//! name is plain ASCII, one column a byte. Each such shape's doc is flat text with no break
//! point: a lone lookup off a bare identifier is one flat run (`lone_lookup_off_bare_base`),
//! an empty argument list has nothing in it to break, and a prefix is glued to its operand.
//! The debug build checks that claim against the full doc at every accept.
//!
//! What this declines, and why:
//! - a `this` base under a lookup, a second lookup, a computed or private lookup: the member
//!   builder gives those a group that can break before the lookup;
//! - a call on anything but a bare name or a lone lookup, and any argument or type argument:
//!   the chain and argument layouts own those;
//! - an `await` under a prefix: the unary printer parenthesizes it (`!(await f())`);
//! - a span whose start a statement-level or arrow-body paren targets
//!   (`expr_stmt_paren_target`, `leftmost_pair_target`): the builders add that pair;
//! - a document holding a format-ignore directive, and a span with a block comment glued
//!   ahead of it in a document holding an owned comment: the general path owns both.
//!
//! The owned leading comment of the expression itself is not this module's: its caller,
//! `build_expression_doc`, prepends it around whatever doc comes back.

use super::super::Printer;
use crate::ast::{Expression, ExpressionKind, Identifier, UnaryOperator};
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan;

/// Whether `id` is a plain reference — a variable name with no `?` and no binding extra,
/// spelled in plain ASCII with no escape, whose node covers the name and nothing more (no
/// grouping paren). Such a node prints as its bytes, one column a byte.
fn is_plain_reference(id: &Identifier) -> bool {
    id.name_plain_ascii
        && id.escaped_name.is_none()
        && !id.optional
        && id.extra.is_none()
        && id.span.end - id.span.start == u32::from(id.name_len)
}

/// The length of `span`.
fn len(span: Span) -> u32 {
    span.end - span.start
}

/// Whether `expr` is a plain lookup off a plain reference, `a.b` or `a?.b`, its parts flush.
fn is_plain_lookup(printer: &Printer<'_>, expr: &Expression) -> bool {
    let ExpressionKind::MemberExpression(member) = &expr.kind else {
        return false;
    };
    if member.computed {
        return false;
    }
    let view = printer.view;
    let (ExpressionKind::Identifier(object), ExpressionKind::Identifier(property)) = (
        &view.expr(member.object).kind,
        &view.expr(member.property).kind,
    ) else {
        return false;
    };
    let dot = if member.optional { 2 } else { 1 };
    is_plain_reference(object)
        && is_plain_reference(property)
        && object.span.start == expr.span.start
        && len(expr.span) == len(object.span) + dot + len(property.span)
}

/// Whether `expr` is the core of a compact-rigid expression: a plain lookup
/// ([`is_plain_lookup`]), or a zero-argument call on a plain reference or a plain lookup with
/// its empty list flush (`f()`, `a.b()`, `f?.()`). A bare reference is a core only under a
/// prefix, where `compact_rigid_span` admits it — on its own it is already one node.
fn is_rigid_core(printer: &Printer<'_>, expr: &Expression) -> bool {
    match &expr.kind {
        ExpressionKind::MemberExpression(_) => is_plain_lookup(printer, expr),
        ExpressionKind::CallExpression(call) => {
            if call.type_args.is_some() || !call.arguments.is_empty() {
                return false;
            }
            let callee = printer.view.expr(call.callee);
            let list = if call.optional { 4 } else { 2 };
            callee.span.start == expr.span.start
                && len(expr.span) == len(callee.span) + list
                && match &callee.kind {
                    ExpressionKind::Identifier(id) => is_plain_reference(id),
                    ExpressionKind::MemberExpression(_) => is_plain_lookup(printer, callee),
                    _ => false,
                }
        }
        _ => false,
    }
}

impl Printer<'_> {
    /// The span of `expr` when it is compact-rigid (the module doc): its doc is its own
    /// source bytes. Asked by the full dispatch's member, call, unary and `await` arms.
    fn compact_rigid_span(&self, expr: &Expression) -> Option<Span> {
        let source = self.source.as_bytes();
        // Peel the prefixes, each glued to its operand: `!x`, `-x`, `typeof x`, `await x`.
        let mut core = expr;
        loop {
            let (keyword_len, argument) = match &core.kind {
                ExpressionKind::UnaryExpression(unary) => (
                    match unary.operator {
                        UnaryOperator::Typeof | UnaryOperator::Void | UnaryOperator::Delete => {
                            Some(unary.operator.as_str().len() as u32)
                        }
                        UnaryOperator::Minus
                        | UnaryOperator::Plus
                        | UnaryOperator::Bang
                        | UnaryOperator::Tilde => None,
                    },
                    unary.argument,
                ),
                // Only as the outermost prefix: the unary printer parenthesizes an `await`
                // operand (`!await f()` prints `!(await f())`), and so might `await` its own.
                ExpressionKind::AwaitExpression(await_expr)
                    if core.span.start == expr.span.start =>
                {
                    (Some("await".len() as u32), await_expr.argument)
                }
                _ => break,
            };
            let argument_expr = self.view.expr(argument);
            let start = core.span.start;
            // A symbol operator is one byte flush against its operand; a keyword takes one
            // space. Either way the operand ends where the prefix does.
            let operand_start = match keyword_len {
                None => start + 1,
                Some(keyword_len) => {
                    if source.get((start + keyword_len) as usize) != Some(&b' ') {
                        return None;
                    }
                    start + keyword_len + 1
                }
            };
            if argument_expr.span.start != operand_start || argument_expr.span.end != core.span.end
            {
                return None;
            }
            core = argument_expr;
        }
        let rigid = if core.span.start == expr.span.start {
            // No prefix: the expression is the core itself.
            is_rigid_core(self, core)
        } else {
            match &core.kind {
                ExpressionKind::Identifier(id) => is_plain_reference(id),
                ExpressionKind::ThisExpression(_) => len(core.span) == 4,
                _ => is_rigid_core(self, core),
            }
        };
        if !rigid || self.has_format_ignore {
            return None;
        }
        let start = expr.span.start;
        if self
            .expr_stmt_paren_target
            .get()
            .is_some_and(|target| target.start == start)
            || self
                .leftmost_pair_target
                .get()
                .is_some_and(|target| target.start == start)
        {
            return None;
        }
        // An owned comment glued ahead of the span may belong to an inner node the general
        // path would prepend it to; `AnyLine` is the widest glue an owner reads.
        if self.has_owned_comments
            && source_scan::block_comment_end_before(
                source,
                start as usize,
                source_scan::CommentGlue::AnyLine,
            )
            .is_some()
        {
            return None;
        }
        Some(expr.span)
    }

    /// `expr`'s doc as one source-span node when it is compact-rigid
    /// ([`Self::compact_rigid_span`]), else `None` for the general builder.
    ///
    /// The debug build also builds the general doc and checks the claim: it can never break
    /// and renders flat to exactly the span's bytes.
    /// `was_expr_stmt` is the dispatch's taken `is_expression_statement`, which only the
    /// debug oracle reads (the general member and call builders consume it).
    #[inline]
    pub(in crate::printer) fn compact_rigid_doc(
        &self,
        expr: &Expression,
        was_expr_stmt: bool,
    ) -> Option<DocId> {
        let span = self.compact_rigid_span(expr)?;
        #[cfg(debug_assertions)]
        self.debug_assert_compact_rigid(expr, span, was_expr_stmt);
        #[cfg(not(debug_assertions))]
        let _ = was_expr_stmt;
        Some(self.d().source_span_plain(span))
    }

    /// The debug oracle of [`Self::compact_rigid_doc`]: the general builder's doc for `expr`,
    /// built and discarded, is unbreakable and flat-equal to the span's bytes.
    #[cfg(debug_assertions)]
    fn debug_assert_compact_rigid(&self, expr: &Expression, span: Span, was_expr_stmt: bool) {
        // The dispatch arm's own builder, as the dispatch would call it.
        let full = match &expr.kind {
            ExpressionKind::MemberExpression(member) => {
                self.is_expression_statement.set(was_expr_stmt);
                self.build_member_doc(member, expr.span)
            }
            ExpressionKind::CallExpression(call) => {
                self.is_expression_statement.set(was_expr_stmt);
                self.build_call_doc(call, expr.span)
            }
            ExpressionKind::UnaryExpression(unary) => self.build_unary_doc(unary),
            ExpressionKind::AwaitExpression(await_expr) => {
                self.build_await_doc(*await_expr, expr.span)
            }
            // Only the four arms ask.
            _ => return,
        };
        self.is_expression_statement.set(false);
        let d = self.d();
        let flat = tsv_lang::doc::arena_measure_doc_flat_resolved(d, full, self.source);
        assert!(
            !d.can_break(full) && !d.will_break(full) && flat == span.text(self.source),
            "compact-rigid span `{}` has a general doc that is not its bytes: `{flat}` \
             (can_break {}, will_break {})",
            span.text(self.source),
            d.can_break(full),
            d.will_break(full),
        );
    }
}
