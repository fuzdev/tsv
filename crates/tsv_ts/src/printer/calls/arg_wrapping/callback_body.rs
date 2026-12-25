// A callback's body doc, built once and shared by the states that print it.

use super::classify::{
    arrow_terminal_expression_body, is_break_forcing_block_chain, terminal_arrow,
};
use crate::ast;
use crate::printer::calls::arg_predicates::arrow_body_is_call_through_non_null;
use crate::printer::expressions::functions::arrow_body_is_its_own_leftmost_pair;
use crate::printer::{ArrowChainContext, Printer, ShareTag, is_curried_arrow_chain};
use tsv_lang::doc::arena::DocId;

/// Build an arrow's expression body the same way the whole arrow's own body build does
/// (`build_arrow_doc_wrapping` clears `arrow_chain_context` before building the body — a
/// nested curried arrow in the body must not inherit the outer chain context), so the
/// pre-built DocId is byte-identical to what the arrow would build.
pub(super) fn build_arrow_body_like_arrow(
    printer: &Printer<'_>,
    body_expr: &ast::Expression,
) -> DocId {
    let prev = printer.arrow_chain_context.replace(ArrowChainContext::None);
    let doc = printer.build_arrow_arg_body_doc(body_expr);
    printer.arrow_chain_context.set(prev);
    doc
}

impl Printer<'_> {
    /// The BODY of an arrow that a call-argument state reassembles from signature + body,
    /// built as the whole arrow's own body build builds it
    /// (`Printer::build_arrow_body_doc_with_leading`): a multi-line comment the body owns
    /// prints outside the body's own group ([`Printer::build_value_with_outermost_owned_comment`]).
    ///
    /// Built here by the pre-built injection, the lone ternary ladders of the plain call, `new`
    /// and the member chain, and the break-body ladder of a call's or `new`'s last argument.
    /// Claimed by the innermost node instead, the comment's hard break explodes a ternary the
    /// break-body state keeps flat, while the own-line authoring that state prints takes a
    /// claimed route on the next pass — so the state wobbled. (The chain's force-expanded and
    /// multi-argument states build their body plainly: no authoring reaches either as the
    /// printed state of a ternary body, so a claim there could not be pinned.)
    ///
    /// A body whose leftmost token takes its own pair INSIDE it is built through that seam
    /// ([`Printer::build_inner_leftmost_parens_arrow_body_doc`]), as the whole arrow builds it.
    pub(in crate::printer::calls) fn build_arrow_arg_body_doc(
        &self,
        body_expr: &ast::Expression,
    ) -> DocId {
        self.build_arrow_arg_body_doc_with(body_expr, || {
            self.build_expression_doc_claiming_outermost(body_expr)
        })
    }

    /// [`Self::build_arrow_arg_body_doc`] for the states that build their body unclaimed (the
    /// member chain's force-expanded and multi-argument states): the leftmost pair, else the
    /// plain expression doc.
    pub(in crate::printer::calls) fn build_arrow_arg_body_doc_unclaimed(
        &self,
        body_expr: &ast::Expression,
    ) -> DocId {
        self.build_arrow_arg_body_doc_with(body_expr, || self.build_expression_doc(body_expr))
    }

    /// The pair such a body takes inside the arrow, around `build`: the author's, where a
    /// comma-list region keeps it, else the leftmost token's own. A body that takes its own
    /// pair whole (a bare object) is the caller's to wrap.
    fn build_arrow_arg_body_doc_with(
        &self,
        body_expr: &ast::Expression,
        build: impl Fn() -> DocId,
    ) -> DocId {
        if self.region_adds_pair(body_expr)
            && !arrow_body_is_its_own_leftmost_pair(self.view, body_expr)
        {
            return self.build_around_relational_sibling_pair(body_expr, || {
                self.d()
                    .parens(self.with_position_pair(body_expr.span().end, &build))
            });
        }
        self.build_inner_leftmost_parens_arrow_body_doc(body_expr)
            .unwrap_or_else(build)
    }
}

/// Pre-build an expand-last-arg arrow's **break-body-state** body **once** so the whole-arrow
/// argument doc and the break-body state can share it, keeping the doc-node count linear
/// instead of O(2^depth) (see the `arrow_body_inject` field on `Printer`).
///
/// Returns `(body-expr span start, body DocId)` when `last_arg` is an arrow whose expression
/// body routes through [`build_break_body_ladder`](super::broken_body::build_break_body_ladder) — a **call** (through a trailing `!`) or a
/// **conditional** (ternary). The caller injects it via `Printer::inject_arrow_body` before
/// `build_args_split_last`; the whole arrow reuses it (a call body via `build_arrow_body_doc`,
/// a conditional body via the conditional arm of `build_arrow_expression_body`), and the
/// break-body state reuses the same DocId. A body whose leftmost token takes its own pair is
/// built through the seam the whole arrow's body build asks first
/// ([`Printer::build_arrow_arg_body_doc`]), so it matches too. Returns `None` (unchanged behavior)
/// when the last arg isn't such an arrow.
///
/// A commented call is injected too: one comment in the innermost body puts every enclosing
/// call on page, so declining there rebuilt the body in both docs at every level of nested
/// call-bodied callbacks (`a(l, (x) => b(l, (y) => … z(/* c */ q)))`, O(2^depth)). The
/// comment positions that need a different composition never reach the states that read
/// the injection: the reassembling arms refuse them first (`arrow_hug_refused_by_comments`,
/// and a call's leading or trailing comment on the last argument), and the own-line
/// `=>`→body gap takes its own state, built from its own prebuild.
pub(in crate::printer::calls) fn prebuild_expand_last_break_body(
    printer: &Printer<'_>,
    last_arg: Option<&ast::Expression>,
) -> Option<(u32, DocId)> {
    if let Some(&ast::Expression {
        kind: ast::ExpressionKind::ArrowFunctionExpression(arrow),
        ..
    }) = last_arg
        && let ast::ArrowFunctionBody::Expression(body_expr) = &printer.view.arrow_fn(arrow).body
        && (arrow_body_is_call_through_non_null(printer.view, printer.view.expr(*body_expr))
            || matches!(
                printer.view.expr(*body_expr).kind,
                ast::ExpressionKind::ConditionalExpression(_)
            ))
    {
        // Shared across a member chain's `conditional_group` candidates, as the object/array
        // twin's is ([`prebuild_expand_last_obj_array_body`]): this prebuild runs per
        // candidate, and without the share the second candidate rebuilds the whole body.
        // Outside a chain the key is `None` and it builds as before.
        let share_key =
            printer.chain_share_key(printer.view.expr(*body_expr), ShareTag::ExpandLastBreakBody);
        let body_doc = printer.chain_shared_doc(share_key, || {
            build_arrow_body_like_arrow(printer, printer.view.expr(*body_expr))
        });
        return Some((printer.view.expr(*body_expr).span().start, body_doc));
    }
    None
}

/// Whether the parens an arrow's object/array body is rendered inside are the GRAMMAR's.
///
/// Only an **object** body needs them — a brace-less `{` after `=>` would parse as a block —
/// and an array body needs none, which is what prettier emits (`(x) => [`). Parenthesizing an
/// array's hug slot fabricated a pair prettier never writes (`fn(a, (x) => ([⏎…⏎]))`), and
/// because the fabricated form is its own fixed point, F1, the fuzzer, the round-trip and every
/// comment gate were blind to it — only a prettier compare could see it. One site, so the
/// inject doc and the hug doc cannot drift apart on it.
fn arrow_hug_body_needs_parens(body_expr: &ast::Expression) -> bool {
    matches!(body_expr.kind, ast::ExpressionKind::ObjectExpression(_))
}

/// Pre-build an expand-last-arg arrow's **object/array** terminal body once, returning
/// `(body span, body doc)`.
///
/// The doc is what the whole arrow's `build_arrow_body_doc` produces for this body —
/// `d.parens(obj)` for an object (the leftmost-object parens: `build_arrow_body_doc` wraps the
/// whole-body object in `d.parens` exactly as this does), or the bare array doc for an array.
/// The caller injects it ([`Printer::inject_arrow_body`]) so **both** printings of the
/// argument reuse the one build: prettier's `printedArguments` entry and its `expandLastArg`
/// `lastArg`. Without that, the second printing recurses into any call nested in the body and
/// `f(lead, x => ({ k: f(lead, y => …) }))` costs 2^depth doc nodes (`fanout:audit`).
///
/// Returns `Some` for exactly the shape [`arrow_body_expands_internally`](super::classify::arrow_body_expands_internally) claims — the two ask
/// the same question of the same [terminal](arrow_terminal_expression_body) — and `None`
/// otherwise. **Deliberately not gated on the call carrying comments**, unlike its
/// `prebuild_expand_last_break_body` sibling: this body kind reaches `build_arrow_body_doc`'s
/// leftmost-object arm, whose only work beside the build is the parens reproduced here, so the
/// injected doc is what that arm would produce with or without comments — and a comment-gated
/// prebuild would leave the second printing to rebuild the subtree, which is the 2^depth shape
/// on any nesting the gate happens to open.
pub(in crate::printer::calls) fn prebuild_expand_last_obj_array_body(
    printer: &Printer<'_>,
    last_arg: Option<&ast::Expression>,
) -> Option<(u32, DocId)> {
    let d = printer.d();
    let &ast::ExpressionKind::ArrowFunctionExpression(arrow) = &(last_arg?).kind else {
        return None;
    };
    let body_expr = arrow_terminal_expression_body(printer.view, printer.view.arrow_fn(arrow))?;
    if !matches!(
        body_expr.kind,
        ast::ExpressionKind::ObjectExpression(_) | ast::ExpressionKind::ArrayExpression(_)
    ) {
        return None;
    }
    // Shared across a member chain's `conditional_group` candidates like every other build
    // under one — this prebuild runs per candidate, and without the share it rebuilds the
    // whole terminal subtree each time (`fanout:audit`'s `ts_nested_curried_arrow_obj_chain`
    // caught exactly that). Outside a chain the key is `None` and it builds as before.
    let share_key = printer.chain_share_key(body_expr, ShareTag::ExpandLastBody);
    let doc = printer.chain_shared_doc(share_key, || {
        let raw = build_arrow_body_like_arrow(printer, body_expr);
        // One paren rule, one site ([`arrow_hug_body_needs_parens`]) — the injected doc stands
        // in for what the arrow's own body build would have produced, so it must answer
        // identically.
        if arrow_hug_body_needs_parens(body_expr) {
            d.parens(raw)
        } else {
            raw
        }
    });
    Some((body_expr.span().start, doc))
}

/// Pre-build the terminal block of a [break-forcing block-terminal
/// chain](is_break_forcing_block_chain) once, returning `(block span start, block doc)` — the
/// injection ([`Printer::inject_arrow_body`]) both of the argument's printings are built under,
/// so the second costs the chain's signatures and not the subtree. `None` for any other
/// argument.
///
/// ⚠️ **Built with no `expandLastArg` state and no chain context in force**, and that is a
/// correctness rule rather than hygiene. Prettier's `expandLastArg` ends at the block: a block
/// body prints its statements with no `args` to hand down, so a chain nested in it
/// (`fn(({ a }) => (b) => { return (x = 1) => (y) => z; })`) takes its own layout in the hug
/// states too. Built under the hug's `skip_arrow_chain` instead, that nested chain would lose
/// its layout. Cleared here, the doc is the one the `printedArguments` printing's own terminal
/// arm builds — its heads have consumed the chain context by then, and
/// [`Printer::arrow_block_body_doc`] clears the stacked-chain flag itself — which is what
/// lets one doc stand in for both printings
/// ([`build_block_chain_printed`] checks it in a debug build).
///
/// Shared across a member chain's candidates like the other callback bodies
/// ([`ShareTag::AssumedHugBody`], keyed on the argument): every candidate rebuilds the call's
/// arguments, and a body built per candidate would compound with the nesting.
#[inline]
pub(in crate::printer::calls) fn prebuild_block_chain_body(
    printer: &Printer<'_>,
    arg: Option<&ast::Expression>,
) -> Option<(u32, DocId)> {
    let arg = arg?;
    // Every chain candidate asks for every argument: only a curried arrow can be a
    // block-terminal chain, so every other argument leaves here without the call.
    if !is_curried_arrow_chain(printer.view, arg) {
        return None;
    }
    prebuild_block_chain_body_of(printer, arg)
}

/// [`prebuild_block_chain_body`] past its inlined shape test.
fn prebuild_block_chain_body_of(
    printer: &Printer<'_>,
    arg: &ast::Expression,
) -> Option<(u32, DocId)> {
    if !is_break_forcing_block_chain(printer.view, arg) {
        return None;
    }
    let &ast::ExpressionKind::ArrowFunctionExpression(arrow) = &arg.kind else {
        return None;
    };
    let ast::ArrowFunctionBody::BlockStatement(block) =
        &terminal_arrow(printer.view, printer.view.arrow_fn(arrow))
            .0
            .body
    else {
        return None;
    };
    let prev_skip = printer.skip_arrow_chain.replace(false);
    let prev_flat = printer.expand_last_arg_flat_params.replace(false);
    let prev_context = printer.arrow_chain_context.replace(ArrowChainContext::None);
    let doc = shared_callback_body_doc(printer, arg, block, true);
    printer.arrow_chain_context.set(prev_context);
    printer.expand_last_arg_flat_params.set(prev_flat);
    printer.skip_arrow_chain.set(prev_skip);
    Some((block.span.start, doc))
}

/// Build the `printedArguments` printing of a [break-forcing block-terminal
/// chain](is_break_forcing_block_chain) — the argument alone, or the argument list holding it
/// (`argument` picks the chain's doc out of what `build` returns) — under its armed [pre-built
/// body](prebuild_block_chain_body).
///
/// In a debug build, the outermost such printing is built a second time with no injection and
/// the two flat renderings must agree: the injected body has to be the body the chain layout
/// would have built in its place, or every state reading this printing prints a body built
/// under the wrong state. Outermost only, so the check costs one extra build of the
/// outermost argument rather than one per nesting level.
pub(in crate::printer::calls) fn build_block_chain_printed<R>(
    printer: &Printer<'_>,
    build: impl Fn() -> R,
    argument: impl Fn(&R) -> DocId,
) -> R {
    #[cfg(debug_assertions)]
    {
        if printer.block_chain_shadow_armed.replace(true) {
            return build();
        }
        let built = build();
        let injected = printer.arrow_body_inject.replace(None);
        let runs = printer.deferred_paren_runs.get();
        let rebuilt = build();
        printer.deferred_paren_runs.set(runs);
        printer.arrow_body_inject.set(injected);
        printer.block_chain_shadow_armed.set(false);
        debug_assert_eq!(
            printer.render_arena_doc_flat(argument(&built)),
            printer.render_arena_doc_flat(argument(&rebuilt)),
            "a pre-built curried-chain body differs from the body its chain layout builds"
        );
        built
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = (printer, argument);
        build()
    }
}

/// A block-bodied callback argument's body, built for every printing of the callback to
/// share ([`ShareTag::AssumedHugBody`] across a member chain's candidates): the arrow's own
/// body build ([`Printer::arrow_block_body_doc`]) or the `function`'s block.
pub(super) fn shared_callback_body_doc(
    printer: &Printer<'_>,
    arg: &ast::Expression,
    body: &ast::BlockStatement,
    is_arrow: bool,
) -> DocId {
    let key = printer.chain_share_key(arg, ShareTag::AssumedHugBody);
    printer.chain_shared_doc(key, || {
        if is_arrow {
            printer.arrow_block_body_doc(body)
        } else {
            printer.build_block_statement_doc(body)
        }
    })
}

/// The block body of a callback argument — an arrow's or a `function`'s — built once and
/// returned as the body injection ([`Printer::inject_arrow_body`]) its printings are built
/// under, so a layout that prints the callback twice costs a second signature and not a
/// second subtree. `None` for any other argument.
pub(super) fn prebuild_callback_block_body(
    printer: &Printer<'_>,
    arg: &ast::Expression,
) -> Option<(u32, DocId)> {
    let (body, is_arrow) = match arg.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            match &printer.view.arrow_fn(arrow).body {
                ast::ArrowFunctionBody::BlockStatement(block) => (block, true),
                ast::ArrowFunctionBody::Expression(_) => return None,
            }
        }
        ast::ExpressionKind::FunctionExpression(func) => (&printer.view.fn_expr(func).body, false),
        _ => return None,
    };
    Some((
        body.span.start,
        shared_callback_body_doc(printer, arg, body, is_arrow),
    ))
}
