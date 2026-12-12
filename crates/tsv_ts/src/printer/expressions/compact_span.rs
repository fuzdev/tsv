//! Compact-rigid expressions: a short expression whose doc is provably its own source bytes,
//! printed as one source-span node instead of the doc its builders would assemble.
//!
//! The shapes, read from the outside in: an `await` or none, any run of unary prefixes, then a
//! core — a lone lookup off a plain reference (`a.b`, `a?.b`, `a[0]`), a zero-argument call on
//! a flush path (`f()`, `a.b.c()`, `this.f()`), a zero-argument `new` on one (`new A.B()`), or
//! a `!` over any of those or a plain reference — or, under a prefix, a plain reference,
//! `this` or a digits literal (`!x`, `-1`, `void 0`). Every part sits flush against the next,
//! which the span arithmetic proves — so no paren, gap or comment lies inside the span — and
//! every name is plain ASCII, one column a byte. Each such shape's doc is flat text with no
//! break point: a lone lookup off a bare identifier is one flat run
//! (`lone_lookup_off_bare_base`), a member chain with one call and no argument stays on one
//! line (prettier's `printMemberChain` returns `oneLine` at or under its group cutoff), an
//! empty argument list has nothing in it to break, and a prefix is glued to its operand. The
//! debug build checks that claim against the full doc at every accept.
//!
//! What this declines, and why:
//! - a lookup with no call over a `this` base or a second lookup, and a computed lookup off
//!   anything but a digits literal: the member builder gives those a group that can break
//!   before the lookup, or inside the brackets;
//! - any argument or type argument: the argument layouts own those;
//! - an `await` under a prefix: the unary printer parenthesizes it (`!(await f())`);
//! - a number spelled any way but plain decimal digits: the printer may normalize it;
//! - a span whose start a statement-level or arrow-body paren targets
//!   (`expr_stmt_paren_target`, `leftmost_pair_target`): the builders add that pair;
//! - a document holding a format-ignore directive, and a span with a block comment glued
//!   ahead of it in a document holding an owned comment: the general path owns both.
//!
//! The owned leading comment of the expression itself is not this module's: its caller,
//! `build_expression_doc`, prepends it around whatever doc comes back.

use super::super::Printer;
use crate::ast::{Expression, ExpressionKind, Identifier, Literal, LiteralValue, UnaryOperator};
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

/// Whether `expr` is a number literal spelled in decimal digits alone with no leading zero
/// (`0`, `42`), a spelling the number normalization leaves as written.
fn is_digits_literal(printer: &Printer<'_>, expr: &Expression) -> bool {
    matches!(
        &expr.kind,
        ExpressionKind::Literal(Literal {
            value: LiteralValue::Number(_),
            ..
        })
    ) && {
        let text = expr.span.text(printer.source).as_bytes();
        !text.is_empty()
            && text.iter().all(u8::is_ascii_digit)
            && (text.len() == 1 || text[0] != b'0')
    }
}

/// What a flush path ([`flush_path`]) stands on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PathBase {
    /// A plain reference ([`is_plain_reference`]).
    Name,
    /// `this`.
    This,
}

/// The base and the lookup count of `expr` when it is a flush path: a plain reference or
/// `this`, then any run of lookups — `.name` / `?.name` with a plain name, or `[0]` / `?.[0]`
/// over a digits literal ([`is_digits_literal`]) — each flush against the last, so the span
/// arithmetic leaves no room for a paren, a gap or a comment.
fn flush_path(printer: &Printer<'_>, expr: &Expression) -> Option<(PathBase, u32)> {
    let view = printer.view;
    let mut links = 0;
    let mut node = expr;
    loop {
        match &node.kind {
            ExpressionKind::Identifier(id) => {
                return is_plain_reference(id).then_some((PathBase::Name, links));
            }
            ExpressionKind::ThisExpression(_) => {
                return (len(node.span) == 4).then_some((PathBase::This, links));
            }
            ExpressionKind::MemberExpression(member) => {
                let object = view.expr(member.object);
                let property = view.expr(member.property);
                let between = if member.computed {
                    if !is_digits_literal(printer, property) {
                        return None;
                    }
                    if member.optional { 4 } else { 2 }
                } else {
                    let ExpressionKind::Identifier(name) = &property.kind else {
                        return None;
                    };
                    if !is_plain_reference(name) {
                        return None;
                    }
                    if member.optional { 2 } else { 1 }
                };
                if object.span.start != node.span.start
                    || len(node.span) != len(object.span) + between + len(property.span)
                {
                    return None;
                }
                links += 1;
                node = object;
            }
            _ => return None,
        }
    }
}

/// Whether `expr` is the core of a compact-rigid expression: a lone lookup off a plain
/// reference (`a.b`, `a?.b`, `a[0]`); a zero-argument call or `new` on a flush path with its
/// empty list flush (`f()`, `a.b.c()`, `this.f()`, `f?.()`, `new A()`); or a `!` over one of
/// those or over a plain reference. A bare reference is a core only under a prefix, where
/// `compact_rigid_span` admits it — on its own it is already one node.
fn is_rigid_core(printer: &Printer<'_>, expr: &Expression) -> bool {
    let view = printer.view;
    match &expr.kind {
        ExpressionKind::MemberExpression(_) => {
            flush_path(printer, expr) == Some((PathBase::Name, 1))
        }
        ExpressionKind::CallExpression(call) => {
            if call.type_args.is_some() || !call.arguments.is_empty() {
                return false;
            }
            let callee = view.expr(call.callee);
            let list = if call.optional { 4 } else { 2 };
            callee.span.start == expr.span.start
                && len(expr.span) == len(callee.span) + list
                && flush_path(printer, callee)
                    .is_some_and(|(base, links)| !(base == PathBase::This && links == 0))
        }
        ExpressionKind::NewExpression(new) => {
            if new.type_args.is_some() || !new.arguments.is_empty() {
                return false;
            }
            let callee = view.expr(new.callee);
            callee.span.start == expr.span.start + 4
                && printer.source.as_bytes().get(expr.span.start as usize + 3) == Some(&b' ')
                && len(expr.span) == 4 + len(callee.span) + 2
                && flush_path(printer, callee).is_some_and(|(base, _)| base == PathBase::Name)
        }
        ExpressionKind::TSNonNullExpression(non_null) => {
            let inner = view.expr(non_null.expression);
            inner.span.start == expr.span.start
                && len(expr.span) == len(inner.span) + 1
                && match &inner.kind {
                    ExpressionKind::Identifier(id) => is_plain_reference(id),
                    _ => is_rigid_core(printer, inner),
                }
        }
        _ => false,
    }
}

impl Printer<'_> {
    /// The span of `expr` when it is compact-rigid (the module doc): its doc is its own
    /// source bytes. Asked by the full dispatch's member, call, `new`, `!`, unary and `await` arms.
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
                ExpressionKind::Literal(_) => is_digits_literal(self, core),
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
            ExpressionKind::NewExpression(new) => self.build_new_doc(new, expr.span),
            ExpressionKind::TSNonNullExpression(non_null) => {
                self.is_expression_statement.set(was_expr_stmt);
                self.build_ts_non_null_doc(*non_null, expr.span)
            }
            // Only the dispatch arms above ask.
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
