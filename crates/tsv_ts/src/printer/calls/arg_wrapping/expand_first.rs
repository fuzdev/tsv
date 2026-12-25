// The expand-first layout: a leading callback hugged ahead of a short second argument.

use super::arg_list::build_call_args_expanded;
use super::assumed_hug::{AssumedHugKind, AssumedParamHug};
use super::callback_body::prebuild_callback_block_body;
use super::last_arg::build_flat_params_arg_doc;
use super::opener::ArgOpener;
use crate::ast;
use crate::printer::Printer;
use crate::printer::calls::arg_comments::{build_arg_gap_docs, emit_last_arg_trailing_comments};
use crate::printer::calls::arg_predicates::{
    is_block_function, is_short_second_arg_for_expand_first,
};
use crate::printer::expressions::functions::arrow_signature_refuses_hug;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Prettier's expand-FIRST layout: a block-function first argument hugs and the tail stays
/// inline past its `}` (`setTimeout(() => { tick(); }, 100)`).
///
/// The layout twin of [`should_expand_first_arg`], which gates it. The **predicate** was
/// already shared and the layout was not, which is precisely how one copy gets a fix and the
/// other doesn't — the `new` spelling reached neither the argument-gap seam nor the last
/// argument's gap and dropped a comment in each, the chain's asked its break question of the
/// argument doc alone, and the two disagreed on both the argument builder and whether the
/// layout had a fallback at all. One body now for all three, through [`ArgOpener`] — the
/// chain's `&'static str` opener and hand-rolled hardline form are gone, as they are for the
/// expand-last ladder ([`ArgOpener::inline_hug_or_expand_all`]).
///
/// The tail is written as **everything after the first argument** — prettier's
/// `printedArguments.slice(1)` — though `should_expand_first_arg` admits exactly two, so it
/// is one argument plus the two gaps around it: the inter-argument seam
/// ([`build_arg_gap_docs`]) and the last argument's gap to the `)`
/// ([`emit_last_arg_trailing_comments`]).
///
/// The three states are [`ArgOpener::inline_hug_first_or_expand_all`]; without the last one
/// a first argument with nothing of its own to break held an over-width line forever.
///
/// Returns the fully-expanded form OUTRIGHT when the tail will break — prettier's
/// `if (tailArgs.some(willBreak)) return allArgsBrokenOut()`, which precedes the ladder
/// rather than being one of its states. An inline tail cannot carry an
/// argument that breaks: without it the first argument hugs and a broken tail trails it
/// (`new A(() => {⏎…⏎}, fn(⏎// c⏎b))`), a form prettier never emits. `tailArgs` is the printed
/// argument **plus the comments printed with it**, which is why the question is asked of the
/// whole `tail_parts` and not of the argument's own doc — ownership decides what that doc
/// carries (`docs/comments.md` hazard 2).
pub(in crate::printer::calls) fn build_expand_first_arg_doc(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arguments: &[ast::ExprId],
    paren_open: u32,
    call_end: u32,
) -> DocId {
    let d = printer.d();
    // The hug states read prettier's `expandFirstArg` printing of the first argument: an
    // arrow's parameters flat (`removeLines`), so a head too wide for the callee's line falls
    // through to the broken-out state rather than shattering its parameters inside the hug.
    // That state rebuilds the argument as `printedArguments` prints it, with its parameters
    // breakable on a line of their own. A `function` first argument takes no flattening —
    // `printFunction` flattens under `expandLastArg` alone — so its parameters still break
    // inside the hug.
    let build_first = || {
        if matches!(
            printer.view.expr(arguments[0]).kind,
            ast::ExpressionKind::ArrowFunctionExpression(_)
        ) {
            build_flat_params_arg_doc(printer, || {
                printer.build_arg_expression_doc(printer.view.expr(arguments[0]))
            })
        } else {
            printer.build_arg_expression_doc(printer.view.expr(arguments[0]))
        }
    };
    let assumed = AssumedParamHug::new(printer, printer.view.expr(arguments[0]));
    // The callback's body is built ONCE and injected into both of its printings — the hug's
    // and the broken-out state's, which differ in the parameters alone. Built in each, a
    // callback first argument nested in its own body (`f(() => { f(() => { … }, a) }, a)`)
    // doubled per level. The state above already shares it where it has one.
    let inject = assumed.as_ref().map_or_else(
        || prebuild_callback_block_body(printer, printer.view.expr(arguments[0])),
        |hug| Some(hug.body_inject()),
    );
    let first_arg_doc = printer.with_arrow_body_inject(inject, build_first);

    let mut tail_parts = DocBuf::new();
    let mut prev_end = printer.view.expr(arguments[0]).span().end;
    for arg in arguments.iter().skip(1) {
        let arg = printer.view.expr(*arg);
        let (through_comma, leading) = build_arg_gap_docs(printer, prev_end, arg.span().start);
        tail_parts.extend(through_comma);
        tail_parts.push(d.text(" "));
        tail_parts.extend(leading);
        tail_parts.push(printer.build_arg_expression_doc(arg));
        prev_end = arg.span().end;
    }
    if let Some(last_arg) = printer.view.opt_expr(arguments.last().copied()) {
        // No argument here is frozen: this layout builds each through
        // `build_arg_expression_doc`, so the interior is the argument's own.
        emit_last_arg_trailing_comments(
            printer,
            &mut tail_parts,
            last_arg,
            printer.printed_paren_interior(last_arg),
            call_end,
        );
    }

    if tail_parts.iter().any(|&id| d.will_break(id)) {
        return printer.with_arrow_body_inject(inject, || {
            build_call_args_expanded(printer, opener, arguments, paren_open, call_end)
        });
    }

    // The first argument can expand internally; the tail stays on its closing line — and
    // when even that does not fit, every argument breaks out.
    //
    // TODO: the tail's width break (`calls/expand_first_binary_tail_long_prettier_divergence`)
    // rests on the first argument's closing `}` hardline rendering in the hug state's flat
    // mode, which re-arms measurement for the tail on that line. Anything that puts that
    // hardline in break mode — a `group(firstArg, { shouldBreak: true })` as prettier builds
    // it, a group around the arrow — keeps the tail flat with no other signal. Building the
    // tail as a conditional group, measured in every mode, would make the measurement this
    // layout's own.
    let all_args_broken = printer.with_arrow_body_inject(inject, || {
        build_call_args_expanded(printer, opener.args_only(), arguments, paren_open, call_end)
    });
    if let Some(first) = assumed
        .as_ref()
        .and_then(|hug| hug.take_forced(printer, AssumedHugKind::ParamLiteral, build_first))
    {
        return opener.after_callee(
            d,
            opener.expand_first_state(d, d.group_break(first), d.concat(&tail_parts)),
        );
    }
    let states = assumed.map_or_else(Default::default, |hug| {
        hug.build(printer, false, build_first)
    });
    opener.inline_hug_first_or_expand_all(
        d,
        first_arg_doc,
        d.concat(&tail_parts),
        states.literal,
        states.nested,
        all_args_broken,
    )
}

/// Check if a call/new should use the "expand first arg" pattern.
///
/// This matches prettier's behavior for calls like `setTimeout(() => {...}, 100)`:
/// - First arg is function/arrow with block body
/// - Remaining args are "hopefully short" (simple values)
/// - Result: first arg expands, tail args stay inline after closing `}`
pub(in crate::printer::calls) fn should_expand_first_arg(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
) -> bool {
    // Need exactly 2 args (first is function, second is short)
    if args.len() != 2 {
        return false;
    }

    // First arg must be a function with block body
    if !is_block_function(printer.view, printer.view.expr(args[0])) {
        return false;
    }

    // Second arg must be short/simple. `couldExpandArg`'s `hasComment(node)` needs to see
    // the argument's leading gap, so the previous argument's end goes with it — a comment
    // there attaches to a BARE collection (blocking the hug) but to the CAST of a wrapped
    // one (`/* c */ {} as T` still hugs); the predicate owns that asymmetry. The expand-first
    // path then carries the inter-arg leading comment through the shared argument-gap seam
    // (`build_arg_gap_docs`).
    //
    // **on page**: `hasComment` is a pure layout question, so an owned annotation blocks the
    // hug just like any other comment.
    //
    // A comment ahead of a JSDoc cast second argument (`() => {…}, /* c */ /** @type {T} */
    // ({})`) is no leading comment of the cast's: prettier attaches it as a TRAILING comment
    // of the first argument, which `shouldExpandFirstArg`'s `!hasComment(firstArg)` refuses,
    // so every argument breaks out. tsv prints the comment where it was written, ahead of
    // the cast (a cataloged comment-position divergence).
    let first_end = printer.view.expr(args[0]).span().end;
    let second = printer.view.expr(args[1]);
    if let ast::ExpressionKind::CommentBoundPair(pair) = second.kind {
        let pair = printer.view.comment_pair(pair);
        if pair.kind == ast::CommentBoundPairKind::Cast
            && printer.has_comments_on_page_between(first_end, pair.comment.span.start)
        {
            return false;
        }
    }
    is_short_second_arg_for_expand_first(printer.view, second, first_end, |start, end| {
        printer.has_comments_on_page_between(start, end)
    })
}

/// Whether the first argument's own signature refuses the expand-FIRST hug — prettier's
/// `ArgExpansionBailout` reached through `expandFirstArg` instead of `expandLastArg`.
///
/// The expand-first hug renders the first argument's signature head on the callee's line,
/// so a signature that will break cannot be honored there, exactly as at the expand-last
/// states ([`arrow_signature_refuses_hug`], which this delegates to so the two directions ask
/// one question — its sole-parameter carve-out included, since an expand-first argument is
/// always block-bodied). Every argument breaks out instead, where the signature may break on
/// a line of its own.
///
/// A comment in an EMPTY parameter list refuses too, though no bailout reads it (the list
/// returns ahead of the throw): it is a comment on the argument itself, and
/// `shouldExpandFirstArg` opens with `!hasComment(firstArg)`. The expand-last direction has
/// no such gate, so there the argument hugs with the comment on its own line.
///
/// **Arrow only, deliberately.** `printArrowFunctionSignature` takes
/// `shouldExpandParameters = expandLastArg || expandFirstArg`, so an arrow bails out in both
/// directions; `printFunction` gates its own on `args.expandLastArg` **alone**, so a
/// `function` first argument never bails out and keeps the hug with its signature broken —
/// in every callee spelling (plain call, `new`, member chain). Reaching for the kind-agnostic
/// [`callback_signature_refuses_hug`](crate::printer::expressions::functions::callback_signature_refuses_hug)
/// here would expand a list prettier hugs.
pub(in crate::printer::calls) fn first_arg_signature_refuses_expand_first(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
) -> bool {
    matches!(
        printer.view.opt_expr(args.first().copied()),
        Some(&ast::Expression { span, kind: ast::ExpressionKind::ArrowFunctionExpression(arrow) })
            if arrow_signature_refuses_hug(printer, printer.view.arrow_fn(arrow), span)
                || printer.arrow_empty_params_hold_comments(printer.view.arrow_fn(arrow))
    )
}
