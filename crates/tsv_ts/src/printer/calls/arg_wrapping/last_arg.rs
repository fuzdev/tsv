// An argument's printings, and the head/last split that expands the last one.

use super::arg_list::build_joined_argument_doc;
use super::opener::ArgOpener;
use crate::ast;
use crate::printer::calls::arg_comments::build_arg_gap_docs;
use crate::printer::{ArrowChainContext, Printer, is_curried_arrow_chain};
use smallvec::SmallVec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Build one call-argument doc, routing a curried arrow chain through the progressive
/// call-arg chain layout ([`Printer::build_arrow_chain_doc`], prettier's
/// `printArrowFunctionSignatures`, reached via its `isCallLikeExpression(parent)`).
///
/// **This is the shape of prettier's `printedArguments`** — printed with no
/// `expandLastArg`, so `shouldPrintAsChain` holds and the heads take their own lines.
/// `allArgsBrokenOut()` and the default `contents` path both read that array, so every
/// builder feeding either must build its arguments through here. A builder that instead
/// reused a `skip_arrow_chain` doc (tsv's spelling of `expandLastArg`) for its broken-out
/// state had no chain layout at all, which is the whole bug class this helper closes.
///
/// Prettier's other printing — the `expandLastArg` `lastArg` its hug states read — is
/// [`build_expand_last_arg_doc`]'s, and it is built BESIDE this one only where a hug state
/// renders the argument broken: the object/array terminal, in each of the four argument
/// printers. Every other shape reads one doc, this one. `build_arrow_hug_arg_docs` states
/// the rule per shape, and why paying for a second build off the injected-body path would be
/// 2^depth.
///
/// **Every** curried chain is routed, break-forcing or not — the binaryish site
/// (`build_chain_aware_operand_doc`) has always done the same, and the refusal lives in one
/// place, `should_use_arrow_chain_layout`. A second copy of it here is what kept prettier's
/// `shouldBreakChain` from ever reaching a call argument: the trigger it names (a return
/// type with params, type params, a non-identifier param) is a **break** decision inside the
/// chain layout, not a reason to leave it, and gating the context on it meant the outer
/// arrow fell back to the default layout, which owns no chain break in this position.
///
/// `build` stays a closure because the callers disagree on which builder to run
/// (`build_expression_doc` vs `build_arg_expression_doc`) — only the context is shared.
/// ⚠️ It also **clears `skip_arrow_chain` for the duration of the build**, and that is a
/// correctness fix rather than hygiene. Prettier's `expandLastArg` is an argument to one
/// `print()` call — it describes the node being printed and nested prints never inherit it —
/// whereas tsv spells it as ambient `Printer` state, so without a clear it survives the
/// descent: the hug of a chain `arrow_chain_should_break` forces open (one of the positions
/// that set it) suppressed the progressive layout of an entirely different chain
/// nested in its body
/// (`fn(({ a }) => ({ b }) => { return g((x, …) => (y) => z); })`). Every argument of every
/// nested call routes through here, which is exactly the seam where the flag stops applying.
///
/// ⚠️ Only the CHAIN half stops here, and the asymmetry is the two halves' consumers rather
/// than an omission. `expand_last_arg_flat_params` — prettier's `removeLines` — is consumed
/// one level in, at the arrow's own body seam (`build_arrow_doc_wrapping`), which is where
/// prettier's single `print("body", args)` edge ends: the flag reaches the hugged argument
/// and travels only down an arrow-body spine, so nothing under a non-arrow body ever sees it
/// and this seam has nothing left to clear. `skip_arrow_chain` is read ABOVE any body, by the
/// chain-layout gate at the top of that same builder, so a nested argument would still enter
/// it under the outer flag — hence the clear here.
pub(in crate::printer::calls) fn build_printed_argument_doc(
    printer: &Printer<'_>,
    arg: &ast::Expression,
    build: impl FnOnce() -> DocId,
) -> DocId {
    let outer_skip = printer.skip_arrow_chain.replace(false);
    let doc = if is_curried_arrow_chain(printer.view, arg) {
        printer.build_with_arrow_chain_context(ArrowChainContext::CallArgOrBinaryish, build)
    } else {
        build()
    };
    printer.skip_arrow_chain.set(outer_skip);
    doc
}

/// Build argument docs split into head parts (with commas), last arg, and broken form
///
/// Used for patterns that keep short args inline with the last arg.
/// Returns (head_parts, last_arg_doc, all_args_broken) where:
/// - head_parts: all but last arg with ", " separators (includes inline block comments)
/// - last_arg_doc: the last argument doc
/// - all_args_broken: all args joined with comma_line() for fallback (includes inline block comments)
pub(in crate::printer::calls) fn build_args_split_last(
    arguments: &[ast::ExprId],
    printer: &Printer<'_>,
    paren_open: u32,
    has_comments: bool,
) -> (DocBuf, DocId, DocId) {
    let d = printer.d();
    // Build all args (using build_arg_expression_doc for argument-context parens on
    // assignments, and the indented binary/conditional layouts).
    //
    // A curried arrow-chain argument (`fn(x, (a) => (b) => …)`) routes through the
    // progressive call-arg chain layout — see [`build_printed_argument_doc`], which owns
    // that decision for every caller. (`should_use_arrow_chain_layout` still gates on
    // untyped, and on every comment sitting in a region the chain doc emits.)
    let arg_docs: DocBuf = arguments
        .iter()
        .enumerate()
        .map(|(i, _)| build_joined_argument_doc(printer, paren_open, arguments, i))
        .collect();

    // Leading comments between `(` and the first argument (e.g., /** @type {T} */).
    // Not handled by per-arg building — prepended to both head_parts and all_args_broken.
    // Zero-comment fast gate: the leading + per-gap inline block-comment lookups below
    // are skipped when the whole call has no comment (canonical reference:
    // build_params_doc_with_comments); the structural commas stay unconditional.
    let leading_comment_doc = if has_comments {
        printer
            .build_rhs_comments_glued_opt(paren_open, printer.view.expr(arguments[0]).span().start)
    } else {
        None
    };

    // Build head docs (all but last) with commas and inline block comments
    // Comments are placed relative to the comma based on their source position
    let mut head_parts = DocBuf::new();
    if let Some(lc) = leading_comment_doc {
        head_parts.push(lc);
    }

    // Each gap's comments as the two docs the break sits between — computed ONCE per gap
    // and read by both states below, because the two states describing the same gap
    // differently is how the broken-out one came to drop the after-comma half entirely.
    // Only the comma is structural; the gap scan is pure comment placement, so gate it.
    let gap_blocks: SmallVec<[(DocBuf, DocBuf); 4]> = if has_comments {
        arguments
            .windows(2)
            .map(|pair| {
                build_arg_gap_docs(
                    printer,
                    printer.view.expr(pair[0]).span().end,
                    printer.view.expr(pair[1]).span().start,
                )
            })
            .collect()
    } else {
        SmallVec::new()
    };

    for (i, doc) in arg_docs.iter().take(arg_docs.len() - 1).enumerate() {
        head_parts.push(*doc);

        // This state is measured flat, so the gap's separator is the space a collapsed
        // `line` renders as; the leading run's own soft `line` collapses with it.
        if let Some((through_comma, leading)) = gap_blocks.get(i) {
            head_parts.extend(through_comma.iter().copied());
            head_parts.push(d.text(" "));
            head_parts.extend(leading.iter().copied());
        } else {
            head_parts.push(d.text(", "));
        }
    }
    let last_arg_doc = arg_docs[arg_docs.len() - 1];

    // Build all_args_broken with the same comma-aware split.
    let mut all_args_parts = DocBuf::new();
    if let Some(lc) = leading_comment_doc {
        all_args_parts.push(lc);
    }

    for (i, doc) in arg_docs.iter().enumerate() {
        all_args_parts.push(*doc);

        if i + 1 < arg_docs.len() {
            // ⚠️ The gap is claimed by TWO emitters that must PARTITION it — everything
            // through the comma trails the previous argument, the leading run leads the
            // next. Emitting only one half here DROPPED every comment on the other side
            // whenever this state was the one selected (`fn(a, /* c */ (b), {})`), while
            // the head state printed it — the same gap, two answers, and only the losing
            // one reachable. Both halves now come from one call, placed together rather
            // than split across two iterations, so the break can only land between them.
            // `docs/comments.md` §The element-comma seam.
            if let Some((through_comma, leading)) = gap_blocks.get(i) {
                all_args_parts.extend(through_comma.iter().copied());
                all_args_parts.push(d.line());
                all_args_parts.extend(leading.iter().copied());
            } else {
                all_args_parts.push(d.comma_line());
            }
        }
    }
    let all_args_broken = d.concat(&all_args_parts);

    (head_parts, last_arg_doc, all_args_broken)
}

/// Prettier's `lastArg` — the hugged argument printed with `expandLastArg: true`, the
/// counterpart of [`build_printed_argument_doc`]'s `printedArguments` entry.
///
/// Two things follow from that flag, and this is the one place both are set:
///
/// - **no chain layout** (`skip_arrow_chain`), because `printArrowFunction` computes
///   `shouldPrintAsChain = !args.expandLastArg && …` — so a curried chain prints as a plain
///   run of `sig =>` with the terminal body hugged, and a long one simply fails on width;
/// - **flat parameters** (`expand_last_arg_flat_params`), prettier's `removeLines` over
///   `printFunctionParameters(…, expandArg)`, so a destructured head cannot shatter inside a
///   hug state and the ladder falls through to the broken-out one instead.
///
/// `build` stays a closure for the same reason [`build_printed_argument_doc`]'s does — the
/// callers disagree on which builder to run (`build_expression_doc` vs
/// `build_arg_expression_doc`).
///
/// ⚠️ **Only build this where a hug state actually renders the argument BROKEN.** It is a
/// second build of the argument, and a second build recurses into any call nested in the body
/// — 2^depth doc nodes (`fanout:audit`) unless the body is injected
/// ([`prebuild_expand_last_obj_array_body`](super::callback_body::prebuild_expand_last_obj_array_body)). That injection covers exactly the object/array
/// terminal, which is exactly where the middle state exists.
pub(in crate::printer::calls) fn build_expand_last_arg_doc(
    printer: &Printer<'_>,
    build: impl FnOnce() -> DocId,
) -> DocId {
    let prev_skip = printer.skip_arrow_chain.replace(true);
    let prev_flat = printer.expand_last_arg_flat_params.replace(true);
    let doc = build();
    printer.skip_arrow_chain.set(prev_skip);
    printer.expand_last_arg_flat_params.set(prev_flat);
    doc
}

/// The **flat-parameter** half of [`build_expand_last_arg_doc`] alone — for the chain's
/// forced-expansion loop, which renders a lone arrow argument's signature flat (prettier's
/// `expandLastArg` `removeLines`) while leaving its chain layout alone, and for the
/// expand-FIRST hug states ([`build_expand_first_arg_doc`](super::expand_first::build_expand_first_arg_doc), prettier's `expandFirstArg`),
/// whose broken-out state reads a printing of its own.
///
/// ⚠️ It **restores** the previous value rather than clearing, which is the difference between
/// a scoped flag and a global one: an outer hug can still hold the flag when this layout runs
/// beneath it — on an arrow-body spine, or inside a signature the outer hug is building — and
/// a bare `set(false)` on the way out silently unhugs everything the outer printing had left
/// to do. Same save/restore shape as [`build_expand_last_arg_doc`].
///
/// ⚠️ **Flattening is only safe where the layout cannot fall through.** This loop is the
/// terminal one — its argument already sits on its own broken-out line, so the remaining break
/// belongs after `=>` and never inside the parameter list. A layout with a state ladder must
/// NOT reuse this: a flat signature that overflows has no break candidate left, which is
/// exactly the bug the own-line-post-arrow state carried while it flattened its one printing
/// (`build_arrow_gap_break_ladder`).
pub(in crate::printer::calls) fn build_flat_params_arg_doc(
    printer: &Printer<'_>,
    build: impl FnOnce() -> DocId,
) -> DocId {
    let prev_flat = printer.expand_last_arg_flat_params.replace(true);
    let doc = build();
    printer.expand_last_arg_flat_params.set(prev_flat);
    doc
}

/// The `expandLastArg` printing of a call's last argument — what [`build_joined_argument_doc`]
/// prints as `printedArguments`, printed instead as prettier's `lastArg` — under `inject`.
///
/// The hug state of a [break-forcing block-terminal chain](super::classify::is_break_forcing_block_chain) last
/// argument reads it, with the chain's [pre-built body](super::callback_body::prebuild_block_chain_body) as
/// `inject`: the plain-call / `new` expand-last arm and the member chain's block-callback arm
/// both build it here, so the two cannot drift on which printing their hug reads.
pub(in crate::printer::calls) fn build_expanded_last_argument_doc(
    printer: &Printer<'_>,
    paren_open: u32,
    args: &[ast::ExprId],
    inject: Option<(u32, DocId)>,
) -> DocId {
    let last = args.len() - 1;
    printer.with_arrow_body_inject(inject, || {
        build_expand_last_arg_doc(printer, || {
            printer.build_arg_item_doc(paren_open, args, last)
        })
    })
}

/// The expand-last layout for an arrow with an **object / array terminal** — the head
/// arguments stay inline and the terminal expands internally
/// (`fn(arg, (x) => ({⏎\ta: x⏎}))`), through any number of curried heads.
///
/// One body for the plain-call / `new` printer and the member-chain one, which had drifted
/// into two copies of the same four steps. Everything here is load-bearing and was stated
/// twice before:
///
/// - the **willBreak bail** must precede the second printing below, since only the two states
///   past it read one (prettier's `if (headArgs.some(willBreak)) return allArgsBrokenOut()`).
///   The plain-call caller has already answered it for every arm, so there it is provably
///   false — the ask lives here so a caller cannot reach the ladder without it;
/// - both hug states read the argument's **`expandLastArg`** printing
///   ([`build_expand_last_arg_doc`]), never its `printedArguments` one — wrapping the chain
///   doc in `group_break` would break the chain's own heads and the truncated `fits` walk
///   would then hug a chain prettier breaks out on width;
/// - the pre-built terminal body is **re-injected** around that printing, so the second build
///   costs signatures rather than the whole subtree (`fanout:audit`).
///
/// `build` is the caller's argument builder — `build_expression_doc` vs
/// `build_arg_expression_doc`, the one thing the two sites still disagree on. (The
/// expand-FIRST family no longer does: it builds every argument in argument context.)
pub(in crate::printer::calls) fn build_expand_last_obj_array_doc(
    printer: &Printer<'_>,
    opener: ArgOpener,
    obj_reuse: Option<(u32, DocId)>,
    head_parts: &[DocId],
    all_args_broken: DocId,
    build: impl FnOnce() -> DocId,
) -> DocId {
    let d = printer.d();
    if let Some(bail) = opener.expand_all_if_head_breaks(d, head_parts, all_args_broken) {
        return bail;
    }
    let expanded =
        printer.with_arrow_body_inject(obj_reuse, || build_expand_last_arg_doc(printer, build));
    opener.inline_hug_or_expand_all(d, head_parts, expanded, all_args_broken)
}
