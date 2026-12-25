// What an argument's shape allows: soft wrapping, expansion as an arrow, and the kind a chain's lone argument is.

use crate::ast;
use crate::ast::AstView;
use crate::printer::calls::arg_predicates::{
    arrow_body_is_call_through_non_null, is_cast_wrapped_expandable_function, is_ternary_arrow_body,
};
use crate::printer::{arrow_chain_should_break, is_curried_arrow_chain};
use tsv_lang::Span;

/// Check if a single argument needs soft-break wrapping (not huggable)
///
/// Call expressions, member expressions, new expressions, identifiers, and conditionals
/// should allow breaking after "(" so the outer call can break before the inner expression.
/// Objects and arrays are "huggable" and don't need soft wrapping.
///
/// Conditionals (ternaries) are included because when a call's ternary argument exceeds
/// print width, Prettier breaks after "(" and keeps the ternary on one line (if it fits),
/// rather than keeping "(cond" hugged and breaking the ternary at ? and :.
pub(in crate::printer::calls) fn arg_needs_soft_wrap(arg: &ast::Expression) -> bool {
    matches!(
        arg.kind,
        ast::ExpressionKind::CallExpression(_)
            | ast::ExpressionKind::MemberExpression(_)
            | ast::ExpressionKind::NewExpression(_)
            | ast::ExpressionKind::Identifier(_)
            | ast::ExpressionKind::ThisExpression(_)
            | ast::ExpressionKind::ConditionalExpression(_)
    )
}

/// How a single argument should be formatted in chain context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::printer::calls) enum ChainArgKind {
    /// Hugs naturally - objects, arrays, block bodies have their own formatting
    HugsNaturally,
    /// Needs huggable wrapper - ternaries hug but need trailing comma wrapper
    NeedsWrapper,
    /// Needs soft wrap - long strings, identifiers need call to expand
    NeedsSoftWrap,
}

/// Classify how a single argument should be formatted in chain context.
///
/// Most expressions need soft wrapping so the call can break before the argument.
/// Only objects, arrays and `function`s hug naturally, including when wrapped in TS type
/// assertions (`{...} as T`, `[...] satisfies T`); arrow functions are classified by their
/// body type. A class expression is NOT huggable: prettier's `couldExpandArg` has no class
/// arm, so a member call breaks a sole class argument onto its own line exactly as a plain
/// call does (`calls/chain_class_arg_no_hug`).
pub(in crate::printer::calls) fn classify_chain_arg(
    view: AstView<'_>,
    arg: &ast::Expression,
) -> ChainArgKind {
    match &arg.kind {
        // Block-like expressions hug the call parens naturally
        ast::ExpressionKind::ObjectExpression(_)
        | ast::ExpressionKind::ArrayExpression(_)
        | ast::ExpressionKind::FunctionExpression(_) => ChainArgKind::HugsNaturally,
        // TS cast wrappers: classify based on the inner expression
        // e.g., `{...} as any` hugs, `longExpr as T` soft-wraps. Mirrors prettier's
        // couldExpandArg, which looks through `as`/`satisfies`/`<T>` but NOT a
        // non-null assertion, so `{...}!` / `[...]!` soft-wraps rather than hugging.
        // A cast-wrapped function `couldExpandArg` expands hugs as one doc, whatever its
        // body: prettier's `expandLastArg` stops at the cast, so the arrow's body kind —
        // what the recursion below would read — never reaches its printing
        // ([`is_cast_wrapped_expandable_function`]).
        ast::ExpressionKind::TSAsExpression(_)
        | ast::ExpressionKind::TSSatisfiesExpression(_)
        | ast::ExpressionKind::TSTypeAssertion(_)
            if is_cast_wrapped_expandable_function(view, arg) =>
        {
            ChainArgKind::HugsNaturally
        }
        ast::ExpressionKind::TSAsExpression(e) => classify_chain_arg(view, view.expr(e.expression)),
        ast::ExpressionKind::TSSatisfiesExpression(e) => {
            classify_chain_arg(view, view.expr(e.expression))
        }
        ast::ExpressionKind::TSTypeAssertion(e) => {
            classify_chain_arg(view, view.expr(e.expression))
        }
        // Arrow functions: prettier's couldExpandArg keys on the body type and
        // looks through the return-type annotation, so arrows are classified by
        // their body regardless of any return type.
        &ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            classify_arrow_body(view, view.arrow_fn(arrow))
        }
        // Everything else needs soft wrapping so the call can break
        // before the argument, giving the argument a fresh line to fit on
        _ => ChainArgKind::NeedsSoftWrap,
    }
}

/// Classify how an arrow function body should be formatted in chain context.
fn classify_arrow_body(view: AstView<'_>, arrow: &ast::ArrowFunctionExpression) -> ChainArgKind {
    match &arrow.body {
        ast::ArrowFunctionBody::BlockStatement(_) => ChainArgKind::HugsNaturally,
        ast::ArrowFunctionBody::Expression(expr) => {
            classify_expression_body(view, view.expr(*expr))
        }
    }
}

/// Check if a nested arrow chain has an expandable terminal body.
///
/// Matches prettier's `couldExpandArg(arg.body, true)` — the `arrowChainRecursion`
/// flag disables Call and Conditional expansion inside arrow chains, but Block,
/// Object, and Array bodies remain expandable at any nesting depth.
///
/// Examples:
/// - `() => () => { block }` → true (block body)
/// - `() => () => ({obj})` → true (object body)
/// - `() => () => [arr]` → true (array body)
/// - `() => () => call()` → false (call in arrow chain)
/// - `() => () => cond ? a : b` → false (conditional in arrow chain)
///
/// The chain walk is [`arrow_terminal_expression_body`]'s — `None` there IS the block
/// terminal, so this is that predicate plus the two literal kinds, and the two cannot drift
/// on how deep a chain reaches.
pub(in crate::printer::calls) fn could_expand_arrow_chain(
    view: AstView<'_>,
    arrow: &ast::ArrowFunctionExpression,
) -> bool {
    arrow_terminal_expression_body(view, arrow).is_none_or(|body| {
        matches!(
            body.kind,
            ast::ExpressionKind::ObjectExpression(_) | ast::ExpressionKind::ArrayExpression(_)
        )
    })
}

/// Prettier's `couldExpandArg` for an **arrow** argument — the pure body-kind half of
/// `shouldExpandLastArg`, with none of the comment refusals layered over it.
///
/// The chain half is [`could_expand_arrow_chain`] (block / object / array terminal, at any
/// nesting); the two direct-body kinds beside it are the ones `arrowChainRecursion` turns
/// off one level down, so they are asked of THIS arrow's body rather than the terminal's.
/// Anything else — a member, an identifier, a binary, a template, a `new` — prettier never
/// prints with `expandLastArg` at all: `printCallArguments` falls through to its default
/// `group(contents)`, where a break anywhere inside the arguments breaks every one of them
/// out.
///
/// Kept separate from the hug-eligibility spellings that layer
/// [`arrow_hug_refused_by_comments`](super::gap_break::arrow_hug_refused_by_comments) on top: a comment refusal answers "can THIS arm render
/// the argument", a different question from "would prettier expand it at all", and the gap
/// break ([`last_arg_arrow_gap_break`](super::gap_break::last_arg_arrow_gap_break)) needs the second one alone.
pub(in crate::printer::calls) fn could_expand_arrow_arg(
    view: AstView<'_>,
    arrow: &ast::ArrowFunctionExpression,
) -> bool {
    could_expand_arrow_chain(view, arrow)
        || match &arrow.body {
            ast::ArrowFunctionBody::Expression(body) => {
                arrow_body_is_call_through_non_null(view, view.expr(*body))
                    || is_ternary_arrow_body(view.expr(*body))
            }
            ast::ArrowFunctionBody::BlockStatement(_) => false,
        }
}

/// Classify how an expression body should be formatted.
///
/// Note: for arrows without TSTypeReference return types, object/array bodies
/// are caught earlier by the conditional_group path in chain_args.rs. This
/// HugsNaturally classification is primarily reached for arrows with
/// TSTypeReference returns (which bypass that path) and nested arrow chains.
fn classify_expression_body(view: AstView<'_>, expr: &ast::Expression) -> ChainArgKind {
    match &expr.kind {
        // Objects and arrays hug naturally (reached mainly for typed-return arrows)
        ast::ExpressionKind::ObjectExpression(_) | ast::ExpressionKind::ArrayExpression(_) => {
            ChainArgKind::HugsNaturally
        }
        // Ternaries hug but need trailing comma wrapper
        ast::ExpressionKind::ConditionalExpression(_) => ChainArgKind::NeedsWrapper,
        // A curried chain hugs only through its TERMINAL — a block, object or array, prettier's
        // `couldExpandArg(body, arrowChainRecursion)`, which drops the ternary (and the call)
        // one level down. A ternary terminal is no hug: the call breaks the argument out, as
        // the plain call's ladder does (`calls/chained/curried_ternary_chain_arg_long`).
        &ast::ExpressionKind::ArrowFunctionExpression(inner) => {
            if could_expand_arrow_chain(view, view.arrow_fn(inner)) {
                ChainArgKind::HugsNaturally
            } else {
                ChainArgKind::NeedsSoftWrap
            }
        }
        // Everything else needs soft wrap
        _ => ChainArgKind::NeedsSoftWrap,
    }
}

/// The **terminal** arrow of a curried run (`(a) => (b) => X`) — the innermost `=>`, whose
/// body is not itself an arrow; `arrow` unchanged when it heads no chain.
///
/// The chain is walked because prettier's `expandLastArg` print has no chain layout
/// (`printArrowFunction`: `shouldPrintAsChain = !args.expandLastArg && …`), so a curried
/// argument is just a run of signatures ending here — which is why every hug question is
/// keyed on the terminal, at any depth: the body kind, the `=>`→body gap, and the body's
/// pre-built doc are all THIS arrow's.
///
/// One walk, because three call sites had hand-rolled it into three spellings that agreed
/// only by luck — and "how deep does a chain reach" is exactly the kind of question a second
/// spelling answers differently the first time a shape is added.
///
/// The span is walked with it: an arrow node holds no span of its own, so the terminal's
/// span is the one on the body `Expression` that holds it — `None` when `arrow` is its own
/// terminal, whose span only the caller holds. A span-keyed question about the terminal must
/// read this one, never the chain head's: the head's span ends past every stripped `)` of
/// the chain (`x => (y => …)`), so a gap scan over it reads the shell's comments as the
/// terminal's.
pub(super) fn terminal_arrow<'a>(
    view: AstView<'a>,
    arrow: &'a ast::ArrowFunctionExpression,
) -> (&'a ast::ArrowFunctionExpression, Option<Span>) {
    let mut current = arrow;
    let mut span = None;
    loop {
        let ast::ArrowFunctionBody::Expression(body) = &current.body else {
            return (current, span);
        };
        let &ast::ExpressionKind::ArrowFunctionExpression(inner) = &view.expr(*body).kind else {
            return (current, span);
        };
        current = view.arrow_fn(inner);
        span = Some(view.expr(*body).span);
    }
}

/// An arrow's **terminal** expression body — its own, or, through a curried chain
/// (`(a) => (b) => X`), the last head's. `None` for a block terminal.
///
/// [`terminal_arrow`] plus the block-vs-expression split.
pub(super) fn arrow_terminal_expression_body<'a>(
    view: AstView<'a>,
    arrow: &'a ast::ArrowFunctionExpression,
) -> Option<&'a ast::Expression> {
    match &terminal_arrow(view, arrow).0.body {
        ast::ArrowFunctionBody::Expression(body) => Some(view.expr(*body)),
        ast::ArrowFunctionBody::BlockStatement(_) => None,
    }
}

/// Whether an arrow's body **expands internally** — an object or array literal, whose own doc
/// breaks while the arrow itself stays hugged to the callee's `(`.
///
/// Asked of the [terminal](arrow_terminal_expression_body), so a curried chain whose last head
/// returns an object or array answers `true`: prettier hugs the whole run of signatures and
/// expands only the terminal (`fn((a) => (b) => ({⏎…⏎}))`).
///
/// ⚠️ **The states this selects must render the argument's `expandLastArg` printing**
/// ([`build_expand_last_arg_doc`](super::last_arg::build_expand_last_arg_doc)), never its `printedArguments` one. Wrapping the *chain*
/// doc in `group_break` breaks the chain's own heads onto separate lines, and the truncated
/// `fits` walk then reports that as fitting — hugging a many-head chain prettier breaks out
/// on width, since its `expandLastArg` print has no chain layout to break
/// (`expressions/arrow/curried_untyped_call_arg_long` catches exactly that).
pub(in crate::printer::calls) fn arrow_body_expands_internally(
    view: AstView<'_>,
    arrow: &ast::ArrowFunctionExpression,
) -> bool {
    arrow_terminal_expression_body(view, arrow).is_some_and(|body| {
        matches!(
            body.kind,
            ast::ExpressionKind::ObjectExpression(_) | ast::ExpressionKind::ArrayExpression(_)
        )
    })
}

/// A curried arrow chain whose terminal is a block (`(a) => (b) => {…}`) — the callback
/// prettier's `couldExpandArg` claims through its `arrowChainRecursion` arm, beside the
/// directly block-bodied arrow [`is_block_function`](crate::printer::calls::arg_predicates::is_block_function) names, so it takes the same expand-last
/// hug.
///
/// Asked of the argument as written: no expand-last arm here reads through a cast to the
/// callback inside it, and this predicate does not start.
pub(in crate::printer::calls) fn is_block_terminal_arrow_chain(
    view: AstView<'_>,
    arg: &ast::Expression,
) -> bool {
    matches!(
        &arg.kind,
        &ast::ExpressionKind::ArrowFunctionExpression(arrow)
            if is_curried_arrow_chain(view, arg)
                && arrow_terminal_expression_body(view, view.arrow_fn(arrow)).is_none()
    )
}

/// A [block-terminal chain](is_block_terminal_arrow_chain) one of whose heads prettier's
/// `shouldBreakChain` names ([`arrow_chain_should_break`]: a return type with parameters, type
/// parameters, a parameter that is not a plain identifier).
///
/// The one hugged callback whose two printings differ in EVERY state: prettier's
/// `expandLastArg` printing, which the hug states read, has no chain layout at all
/// (`shouldPrintAsChain = !args.expandLastArg && …` in `printArrowFunction`), so it keeps the
/// heads on the callee's line, while the `printedArguments` printing the broken-out state
/// reads breaks after every head. Every hug site builds both for it, under one pre-built body
/// ([`prebuild_block_chain_body`](super::callback_body::prebuild_block_chain_body)).
pub(super) fn is_break_forcing_block_chain(view: AstView<'_>, arg: &ast::Expression) -> bool {
    is_block_terminal_arrow_chain(view, arg)
        && matches!(
            &arg.kind,
            &ast::ExpressionKind::ArrowFunctionExpression(arrow)
                if arrow_chain_should_break(view, view.arrow_fn(arrow))
        )
}

/// Check if the last two arguments have the same outer AST type.
/// Prettier disables expand-last-arg hug state when `penultimateArg.type === lastArg.type`
/// (`couldExpandArg`, `print/call-arguments.js`). This covers both arrays, both objects, and also both TSAsExpression,
/// both TSSatisfiesExpression, etc.
pub(in crate::printer::calls) fn last_two_args_same_type(
    view: AstView<'_>,
    args: &[ast::ExprId],
) -> bool {
    let last = view.expr(args[args.len() - 1]);
    let penultimate = view.expr(args[args.len() - 2]);
    std::mem::discriminant(&last.kind) == std::mem::discriminant(&penultimate.kind)
}
