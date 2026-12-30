// The object literal in a chain's last call that breaks for width inside the expanded chain, and the line it breaks on.

use super::callback_body::prebuild_expand_last_break_body;
use super::classify::last_two_args_same_type;
use crate::ast::{self, AstView, ExprId, Expression, ExpressionKind};
use crate::printer::Printer;
use crate::printer::calls::chain_has_calls;
use tsv_lang::doc::arena::DocId;

/// An object literal a call's argument list ends in that is not the call's sole argument as
/// such, so the chain printer's sole-object hug does not reach it ([`width_broken_object`]).
pub(in crate::printer) struct WidthBrokenObject {
    /// The literal's `{`.
    pub(in crate::printer) literal: u32,
    /// Whether the argument list breaks out around the literal, whose line then starts at the
    /// call or `new` expression ending in it ([`width_broken_object_line`]). Otherwise the
    /// literal hugs its own call's parentheses, on the call's line.
    pub(in crate::printer) own_line: bool,
}

/// The object literal `args` ends in, for the chain printer's width-broken literal state
/// (`docs/conformance_prettier_ts.md` §Member-chain wide-last-argument hug convergence), or
/// `None` for a shape without the state.
///
/// Two places the literal can stand, by what holds it:
///
/// - on the **call's** line, the argument hugging the parentheses: an object that is the last
///   of several arguments, one under a cast (`as`, `satisfies`, `<T>`), and the body of an
///   arrow that is the last of several;
/// - on a line of its **own**, the argument list broken out: the last argument of a call or
///   `new` expression that is itself the sole argument, or of a call that is a sole arrow's
///   body.
///
/// The literal must be all that can break behind its `{`, so a cast to a type that can break
/// has no state. A curried arrow lays its heads out apart, and is not read.
///
/// Two last arguments of one kind take no hug (prettier's `penultimateArg.type ===
/// lastArg.type`), so a literal behind another has no state, at either level. A callee holding
/// a call of its own is a chain with its own layout, and is not read.
///
/// Every test is a node-kind read but the cast's, which builds the type.
pub(in crate::printer) fn width_broken_object<'a>(
    printer: &Printer<'a>,
    args: &[ExprId],
) -> Option<WidthBrokenObject> {
    let view = printer.view;
    let last = view.expr(*args.last()?);
    let is_sole = args.len() == 1;
    let on_call_line = |literal: u32| WidthBrokenObject {
        literal,
        own_line: false,
    };
    let found = match &last.kind {
        ExpressionKind::ObjectExpression(_) if !is_sole => on_call_line(object_start(last)?),
        ExpressionKind::TSAsExpression(_)
        | ExpressionKind::TSSatisfiesExpression(_)
        | ExpressionKind::TSTypeAssertion(_) => {
            on_call_line(object_start(peel_casts(printer, last)?)?)
        }
        &ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = view.arrow_fn(arrow);
            let ast::ArrowFunctionBody::Expression(body) = &arrow.body else {
                return None;
            };
            let body = view.expr(*body);
            if is_sole {
                if !matches!(body.kind, ExpressionKind::CallExpression(_)) {
                    return None;
                }
                WidthBrokenObject {
                    literal: call_last_object_start(view, body)?,
                    own_line: true,
                }
            } else {
                on_call_line(object_start(body)?)
            }
        }
        ExpressionKind::CallExpression(_) | ExpressionKind::NewExpression(_) if is_sole => {
            WidthBrokenObject {
                literal: call_last_object_start(view, last)?,
                own_line: true,
            }
        }
        _ => return None,
    };
    (is_sole || !last_two_args_same_type(view, args)).then_some(found)
}

/// The line of its own a [`WidthBrokenObject`] stands on where the argument list breaks out:
/// the sole argument `last`, or its body where it is an arrow. Shared with the layouts beside
/// this one, but for a build under an assumed break inside it.
pub(in crate::printer) fn width_broken_object_line(
    printer: &Printer<'_>,
    last: &Expression,
) -> DocId {
    prebuild_expand_last_break_body(printer, Some(last))
        .map_or_else(|| printer.build_arg_expression_doc(last), |(_, body)| body)
}

/// The start of `expr` where it is an object literal with a property to break at.
fn object_start(expr: &Expression) -> Option<u32> {
    match &expr.kind {
        ExpressionKind::ObjectExpression(obj) if !obj.properties.is_empty() => {
            Some(expr.span.start)
        }
        _ => None,
    }
}

/// The expression under `expr`'s casts (`as`, `satisfies`, `<T>`), or `None` where the type of
/// one can break. A `!` and a JSDoc cast stay: neither hugs the object it wraps.
fn peel_casts<'a>(printer: &Printer<'a>, mut expr: &'a Expression) -> Option<&'a Expression> {
    let view = printer.view;
    loop {
        let (inner, ty) = match &expr.kind {
            ExpressionKind::TSAsExpression(cast) => (cast.expression, cast.type_annotation),
            ExpressionKind::TSSatisfiesExpression(cast) => (cast.expression, cast.type_annotation),
            ExpressionKind::TSTypeAssertion(cast) => (cast.expression, cast.type_annotation),
            _ => return Some(expr),
        };
        if printer.d().can_break(printer.build_type_doc(view.ty(ty))) {
            return None;
        }
        expr = view.expr(inner);
    }
}

/// The start of the object literal that is the last argument of the call or `new` expression
/// `expr`, hugging its parentheses.
fn call_last_object_start(view: AstView<'_>, expr: &Expression) -> Option<u32> {
    let (callee, arguments) = match &expr.kind {
        ExpressionKind::CallExpression(call) => (call.callee, call.arguments),
        ExpressionKind::NewExpression(new) => (new.callee, new.arguments),
        _ => return None,
    };
    if chain_has_calls(view, view.expr(callee)) {
        return None;
    }
    let args = view.expr_list(arguments);
    let literal = object_start(view.expr(*args.last()?))?;
    (args.len() == 1 || !last_two_args_same_type(view, args)).then_some(literal)
}
