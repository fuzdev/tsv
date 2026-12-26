// Main call expression formatting logic
//
// Contains the primary `build_call_doc_with_wrapping` function that handles
// all the special cases for call expression formatting.

use super::super::{ParenContext, Printer, SecondTypeArgs};
use super::CalleeGap;
use super::arg_comments::{
    PartitionedComments, any_arg_empty_line, first_arg_has_any_comments,
    has_inter_argument_comments, has_trailing_comments_on_args,
    should_force_expansion_for_comments,
};
use super::arg_predicates::{
    arrow_body_is_call_through_non_null, hugs_as_container, is_function_composition_call,
    is_ternary_arrow_body, lone_arg_params_render_flat, mark_boolean_coercion_argument,
};
use super::arg_wrapping::{
    ArgOpener, append_type_args_with_gap_comments, arg_needs_soft_wrap,
    arrow_hug_refused_by_comments, build_arrow_call_body_states,
    build_arrow_gap_break_single_arg_doc, build_arrow_sig_doc, build_call_args_expanded,
    build_call_args_with_blank_lines, build_empty_args_doc, build_expand_first_arg_doc,
    build_hook_deps_args_doc, build_joined_argument_doc, build_printed_argument_doc,
    build_single_arrow_hug_doc, build_single_container_arg_doc, build_ternary_arrow_hug_ladder,
    could_expand_arrow_chain, first_arg_signature_refuses_expand_first, last_arg_arrow_gap_break,
    prebuild_expand_last_break_body, should_expand_first_arg, takes_hook_deps_layout,
    try_hug_multiline_template_arg, wrap_call_with_soft_breaks,
};
use super::expand_last::{ArgOwner, try_expand_last_arg};
use super::module_paths::{get_module_path_chain_break, is_module_path_no_break};
use super::test_patterns::{
    angular_test_wrapper, build_test_callee_flat_doc, test_call_flat_layout_applies,
    test_wrapper_flat_layout_applies,
};
use crate::ast;
use crate::printer::comments::ShareSite;
use crate::printer::expressions::functions::{
    arrow_signature_refuses_hug, callback_signature_refuses_hug,
};
use crate::printer::ignore::FrozenOperandPair;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Print a call expression: `foo()`, `obj.method(arg1, arg2)`
///
/// For method chains like `arr.filter().map()`, wraps with leading `.`:
/// ```javascript
/// arr
///     .filter(...)
///     .map(...)
/// ```
///
/// For standalone calls and simple method calls, wraps args when they exceed print_width:
/// ```javascript
/// fn(
///     arg1,
///     arg2,
/// )
/// assert.deepStrictEqual(
///     longArg1,
///     [1, 2],
/// )
/// ```
///
/// Built as a HEAD and an argument LIST, joined here, because the callee→`(` gap's pre-paren
/// half ([`super::CalleeGap::paren_split`]) hangs the whole list under its run — an
/// `indent(…)` has to wrap the list, so the list must exist as a doc of its own. (The `?.`
/// split needs no such thing: its tail is one token the head simply concatenates.) On the
/// unsplit path — every call with no `//` in that gap — the head is handed straight through
/// and the shape is unchanged.
///
/// Test function calls (`it`, `test.only`, `describe`, …) stay on one line even past the print
/// width — unless an argument carries a comment, which makes the call no test call at all, as in
/// prettier. Asked ONCE, here, and handed down: the flat CALLEE and the flat LAYOUT are two
/// halves of one decision, and a second [`test_call_flat_layout_applies`] call is a second
/// question that can answer differently.
pub(super) fn build_call_doc_with_wrapping(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
) -> DocId {
    let test_call_flat = test_call_flat_layout_applies(call, span, printer);
    build_call_doc_laid_out(printer, call, span, test_call_flat)
}

/// [`build_call_doc_with_wrapping`] past its test-call question, `test_call_flat` being the
/// answer: that function's own, or `true` for an Angular wrapper standing in a test call
/// ([`build_test_call_args_doc`]), which takes the flat layout from its parent and could not
/// ask for it here.
fn build_call_doc_laid_out(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
    test_call_flat: bool,
) -> DocId {
    let d = printer.d();
    let head = build_call_head(printer, call, span, test_call_flat);
    let Some((split_start, paren)) = head.gap.paren_split else {
        return build_call_args_doc(printer, call, span, head.doc, &head);
    };
    let args = build_call_args_doc(printer, call, span, d.empty(), &head);
    super::hang_args_under_split(printer, head.doc, (split_start, paren), args)
}

/// A call's **head**: everything printed before the argument list's `(` — the callee's own
/// doc, the required pair it may print, the `?.` a split gap puts behind it, and the type
/// arguments — plus the two decisions the argument side re-reads.
struct CallHead {
    /// The head's doc.
    doc: DocId,
    /// The one [`super::CalleeGap`] derivation both halves read.
    gap: CalleeGap,
    /// Whether the call takes the test-call flat layout — [`build_call_doc_laid_out`]'s answer,
    /// re-read by the layout and by the argument side's blank-line question.
    test_call_flat: bool,
    /// The argument list opens with `?.(` because the `?.` fused into it.
    fuse_optional: bool,
    /// This call is the callee of a call taking fewer arguments, so its default tail prints
    /// the list without a group ([`Printer::long_curried_target`]).
    ungroup_args: bool,
}

fn build_call_head(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
    test_call_flat: bool,
) -> CallHead {
    let d = printer.d();

    // Read before the callee is built, which re-arms the target for the callee's own span.
    let ungroup_args = printer.long_curried_target.get() == Some(span);

    let callee_expr = printer.view.expr(call.callee);

    // Two callee positions print a required pair that keeps BOTH its gaps inside it: an
    // IIFE (`paren_pair_keeps_leading_run` — prettier's `printCommentsForFunction` prints
    // a function/arrow callee's leading AND trailing comments within the parens) and a
    // sealed optional chain, where the pair is what stops the chain. ⚠️ ONE variable
    // answers it, because the two consumers below — the pair's own doc and the window
    // that opens past its `)` — must agree: a `trailing_gap` the doc does not emit is a
    // DROPPED comment, and the reverse is a double-print. The pair has to be the author's
    // own for a trailing gap to exist at all: `(fn /* t */)()` writes it around the
    // callee, `(/* t */ fn())` around the whole call, where the comment belongs to the
    // call and not to any pair printed here.
    //
    // The REQUIRED pair a callee prints when it takes one, as a shape — and with it the
    // builder its operand takes. Asked BEFORE the body is built, because a cast and a
    // binaryish callee each want an operand doc `build_expression_doc` does not give
    // ([`super::CalleeParens`]); `None` is the callee that needs no pair at all.
    let callee_parens = super::CalleeParens::of(
        printer,
        callee_expr,
        ParenContext::callee_of(call),
        call.type_args.map(|_| SecondTypeArgs::Expression),
    );
    // The pair's facts and every window that opens past its `)`, off ONE derivation
    // ([`super::CalleeGap`]).
    let gap = super::callee_gap(printer, call, span);
    let CalleeGap {
        owned_pair,
        trailing_gap,
        start: callee_gap_start,
        optional,
        paren_split: _,
    } = gap;

    // The flat callee is a break-free doc built straight from the chain parts, so a long
    // `it.skip` never breaks at its `.`. It replaces ONLY the callee's own doc, which is why
    // it is built HERE rather than in the layout branch: everything the general path wraps
    // around a callee — the removed-paren comments (`(/* c */ it)(…)`), the type arguments
    // and the gap before them (`it/* c */ <T>(…)`) — applies to it below. A branch that
    // returns a doc assembled from its own callee skips every one of those, `<T>` included.
    // The CALLEE's erased-paren freeze, over the region the `prepend_removed_paren_comments`
    // below emits (`(⏎// prettier-ignore⏎f⏎)(1)`) — the bare-callee twin of the chain base's
    // (`Printer::build_left_spine_operand_doc`).
    //
    // ⚠️ Only where the position prints NO pair of its own. A callee that takes a required
    // pair has that pair emitted around a doc the printer BUILDS (`CalleeParens`, the owned
    // pair), and a verbatim slice cannot be reached into — frozen there, a decorated class
    // expression came out as `@dec class {}()`, which does not parse. The coarser claim one
    // level out still honors the directive: it leads the whole statement, and the statement
    // freeze keeps the author's pair inside its slice.
    let callee_freezes = callee_parens.is_none() && !owned_pair;
    // A callee that is a call taking more arguments than this one prints its list without a
    // group (prettier's `isLongCurriedCallExpression`): armed for the callee build alone.
    let outer_target = super::callee_is_long_curried(printer.view, call).then(|| {
        printer
            .long_curried_target
            .replace(Some(callee_expr.span()))
    });
    // A comment in a shell below a pair the callee's left spine prints leads the whole
    // call (`Printer::left_spine_run_claim`); an owned pair keeps its run inside it. Armed
    // over the callee's build, where the sites below decline the region, and again over
    // this site's own prepend, which prints it.
    let claim = (!owned_pair)
        .then(|| {
            printer.left_spine_run_claim(span, span.start, callee_expr, || callee_parens.is_some())
        })
        .flatten();
    // The stripped-shell region down the callee's right edge belongs to the callee→arguments
    // gap, which opens at the callee's printed end ([`super::callee_printed_gap_start`], the
    // start every [`super::CalleeGap`] window takes): claimed, the callee's own trailing
    // emitters decline it. An owned pair prints its interior itself.
    let callee_claim_start = if owned_pair {
        trailing_gap.map_or_else(|| callee_expr.span().end, |(start, _)| start)
    } else {
        super::callee_printed_gap_start(printer, call)
    };
    let callee_doc =
        printer.with_claimed_right_spine_run(callee_claim_start, callee_expr.span().end, || {
            printer.with_left_spine_claim(claim, || {
                printer.build_left_spine_operand_doc_if(
                    callee_freezes,
                    span.start,
                    callee_expr,
                    FrozenOperandPair::position(ParenContext::callee_of(call)),
                    || {
                        test_call_flat
                            .then(|| build_test_callee_flat_doc(callee_expr, printer))
                            .flatten()
                            .unwrap_or_else(|| {
                                callee_parens.as_ref().map_or_else(
                                    // A `!` over a parenthesized optional chain keeps the pair
                                    // that seals it (`(a?.b())!()`): stripped, the call would
                                    // continue the chain and short-circuit with it.
                                    || {
                                        printer
                                            .build_sealed_non_null_paren_doc(callee_expr)
                                            .unwrap_or_else(|| {
                                                printer.build_expression_doc(callee_expr)
                                            })
                                    },
                                    |parens| {
                                        parens.build_body_doc(
                                            printer,
                                            printer.pair_gaps_are_comment_free(
                                                (span.start, callee_expr.span().start),
                                                trailing_gap,
                                            ),
                                        )
                                    },
                                )
                            })
                    },
                )
            })
        });
    if let Some(outer) = outer_target {
        printer.long_curried_target.set(outer);
    }

    let callee = if owned_pair {
        printer.build_owned_required_pair_doc(
            (span.start, callee_expr.span().start),
            trailing_gap,
            callee_doc,
            ")",
        )
    } else {
        // Wrap callee in parens if needed (e.g., ternary: `(a ? b : c)()`)
        // This must happen BEFORE adding removed-paren comments so comments stay outside
        let callee_doc = callee_parens
            .as_ref()
            .map_or(callee_doc, |parens| parens.build_doc(printer, callee_doc));
        // Check for comments between removed parentheses and callee
        // e.g., (/* comment */ foo)() has span.start at '(' and callee.span.start at 'foo'
        // The comment is in the range [span.start, callee.span.start) and needs to be preserved
        // Note: This happens AFTER parens wrapping so `(/* c */ (a ? b : c))()` -> `/* c */ (a ? b : c)()`
        printer.with_left_spine_claim(claim, || {
            printer.prepend_removed_paren_comments(
                span,
                span.start,
                callee_expr.span().start,
                callee_doc,
            )
        })
    };

    // Handle optional chaining. With an empty argument list and no explicit type arguments
    // `?.` fuses into the list's own `?.(` instead of gluing onto the callee, so the whole
    // callee→`(` gap lands BEFORE it — the side prettier picks, and the member-chain
    // printer's answer to the same gap (`build_chain_args_empty`). Otherwise the `?.` is a
    // position with two writable sides, this call prints it, and `optional_callee_gap_doc`
    // emits the callee-side half of the gap in front of it; the argument side's own half is
    // already past `gap.start`. Both spellings are states of one derivation
    // ([`CalleeGap::optional`]) rather than two `call.optional` tests.
    let fuse_optional = optional.fused();
    let callee = match super::optional_callee_gap_doc(printer, gap) {
        Some(optional_doc) => d.concat(&[callee, optional_doc]),
        None => callee,
    };

    // Combine callee with type arguments (`fn<T>`), preserving comments in the gap
    // e.g., `fn/* c1 */ <string>()` — comment between callee and `<`
    let callee = append_type_args_with_gap_comments(
        printer,
        callee,
        callee_gap_start,
        call.type_arguments(printer.view),
    );

    CallHead {
        doc: callee,
        gap,
        test_call_flat,
        fuse_optional,
        ungroup_args,
    }
}

/// The argument-list half of [`build_call_doc_with_wrapping`], `callee` being the head it
/// hangs off — the real head on the unsplit path, an empty doc when the pre-paren half of
/// the callee→`(` gap has taken it, so the wrapper can hang this whole doc under the run.
///
/// `callee` is a parameter rather than read off `head`, and every arm below takes it from
/// here: that is what makes the empty-head contract unforgettable — an arm assembling its own
/// callee would print it twice on the split path, or drop it on the unsplit one. `head` is
/// still passed for the two decisions the argument side re-reads (`gap`, the flat-layout and
/// `?.`-fusion verdicts), never for its doc.
fn build_call_args_doc(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
    callee: DocId,
    head: &CallHead,
) -> DocId {
    let arguments = printer.view.expr_list(call.arguments);
    let d = printer.d();
    let &CallHead {
        gap,
        test_call_flat,
        fuse_optional,
        ungroup_args,
        ..
    } = head;
    let callee_gap_start = gap.start;

    // Empty args: just `fn()` or `fn<T>()`, preserving dangling comments
    if call.arguments.is_empty() {
        let after_type_args = call
            .type_arguments(printer.view)
            .map_or(callee_gap_start, |ta| ta.span.end);
        return build_empty_args_doc(printer, callee, after_type_args, span.end, fuse_optional);
    }

    let paren_open = gap.paren_open(printer.view, call);

    // A `Boolean()` coercion's argument is a `shouldNotIndent` position (`key === "arguments"
    // && isBooleanTypeCoercion(parent)`, `shouldNotIndent` in `print/binaryish.js`): its binary chain takes no
    // continuation indent, the argument list already supplying the level, exactly as the
    // `!!()` coercion it mirrors. Marked ONCE here, ahead of every layout below, because they
    // all reach the argument through the shared `build_arg_expression_doc`, which reads the
    // mark — a per-arm spelling left every arm but the default list blind. The member-chain
    // printer marks at the same point of its own entry, so a chain HEAD answers alike.
    mark_boolean_coercion_argument(printer, call);
    printer.mark_relational_sibling_authored_pairs(arguments.iter().copied().map(Some));

    // Single template literal argument with embedded newlines on the same line as `(` — hug
    // it. A template on its own line declines and falls through to the layouts below, whose
    // `will_break` guards see the template's own newline.
    //
    // ⚠️ ABOVE the comment paths, which is prettier's own position and not a preference:
    // `isTemplateLiteralSingleArg` is the FIRST thing `printCallExpression` asks, above the
    // member chain and above `printCallArguments` entirely, so the rule is
    // comment-INDEPENDENT there — `` fn(/* c */ `a⏎b`) `` hugs. Asking it below
    // `try_single_arg_comment_paths` let any leading comment defeat the hug, which is a
    // divergence on its own AND the reason the gap emitter inside the hug could not be added
    // alone: emitting the run inline gave prettier's form on pass 1 and re-expanded on pass 2,
    // because the relocated comment then leads the argument and the comment path claims it
    // again. The `new` twin and the member chain already hugged past a leading comment, so
    // this is the plain call joining them rather than a third answer.
    if let Some(doc) =
        try_hug_multiline_template_arg(printer, callee, arguments, paren_open, span.end)
    {
        return doc;
    }

    // Single-argument comment paths: leading line comments (multi-line expansion)
    // and inline block comments. Own-line trailing comments defer to the general
    // comment path, so this returns `None` and the caller falls through.
    if call.arguments.len() == 1
        && let Some(doc) = try_single_arg_comment_paths(printer, call, span, callee, paren_open)
    {
        return doc;
    }

    // The test-call flat layout, whose break-free callee `callee` already carries (built
    // at the top, so the type arguments and the removed-paren comments wrap it there).
    if test_call_flat {
        // Check for trailing comments on last arg. The empty-args case returned
        // above, so `arguments` is non-empty here and `.last()` is always `Some`.
        #[expect(clippy::unreachable)] // empty args already returned above ⇒ last() is Some
        let Some(last_arg) = printer.view.opt_expr(arguments.last().copied()) else {
            unreachable!("a test call requires arguments");
        };
        let paren_close = span.end;

        let mut parts: DocBuf =
            smallvec![callee, d.text("("), build_test_call_args_doc(printer, call)];

        // The last-arg→`)` gap, per the canonical trailing-run rule: a block inline
        // before the `)`, a `//` deferred past it (the flat test-call quirk — prettier
        // relocates it to `}); // c` too, pinned by `calls/trailing_comment_edge_cases`),
        // an own-line comment keeping its own line inside the suffix. The returned
        // must-break is deliberately ignored: the deferred run escapes the flat call by
        // design here, and the flush at the statement's own break ends its line.
        printer.push_trailing_comments_in_range(&mut parts, last_arg.span().end, paren_close);
        parts.push(d.text(")"));

        return d.concat(&parts);
    }

    // Whole-call comment-presence gate: one binary search over the entire argument
    // window. Every per-argument comment sub-query below (the leading / inter-arg /
    // trailing predicates, each O(n) over args, plus the general comment path) lies
    // within [paren_open, call_span.end], so when the call has no comment they are
    // provably all false/empty — skip them. Canonical reference:
    // build_params_doc_with_comments.
    // Counts owned comments: this asks whether the argument window puts any comment text on
    // the page (a *layout* question), not who emits it — see `has_comments_on_page_between`.
    let call_has_comments = printer.has_comments_on_page_between(paren_open, span.end);

    // Prettier's React-hook deps-array layout — the FIRST thing `printCallArguments` asks,
    // above `anyArgEmptyLine` and every specialized layout, so an author blank between the
    // callback and the deps array collapses here rather than forcing the arguments out.
    if takes_hook_deps_layout(printer, arguments, paren_open, span.end, call_has_comments) {
        let opener = d.concat(&[callee, d.text("(")]);
        return build_hook_deps_args_doc(printer, arguments, paren_open, opener);
    }

    // A trailing LINE comment on an argument (`fn(a, // c⏎ b)`) rules out every layout
    // below that would have to place the arguments itself: each joins them with `", "` or
    // hugs them, and a comment running to EOL can't survive either — so they all decline
    // and the call falls through to the comment-aware paths. Computed once: it is pure in
    // `(call, printer)`, six arms ask it, and each ask walks the arguments with a binary
    // search per gap. (`build_call_with_arg_comments` hoists the same predicate for the
    // same reason.) The `call_has_comments` conjunct keeps a comment-free call at the one
    // window-wide binary search above.
    let arg_trailing_line_comment =
        call_has_comments && has_trailing_comments_on_args(call, span, printer);

    // Prettier's `anyArgEmptyLine` (`print/call-arguments.js`): an author blank line in ANY
    // inter-argument gap forces `allArgsBrokenOut()` — and that test sits ABOVE
    // `shouldExpandFirstArg` / `shouldExpandLastArg`, so the blank defeats every specialized
    // layout rather than being asked about after one has been chosen. Asking it only
    // at the bottom of this dispatcher, below every early return, would let the blank survive a
    // plain argument list and be silently eaten by each hug / expand / composition path — the
    // blank-DROP class (docs/blank_audit.md), invisible to every gate but a prettier compare.
    // Hoisted here as a DECLINE conjunct on those arms rather than as an early return, so a
    // call whose gaps also hold comments still reaches `build_call_with_arg_comments` (which
    // owns the blank question for a commented gap) — the same shape as
    // `arg_trailing_line_comment` above, and what keeps `build_call_args_with_blank_lines`'s
    // "no inter-arg comments here" invariant true.
    //
    // ⚠️ A **test call has no `anyArgEmptyLine`**: prettier's `printCallExpression` takes its
    // `isTestCall` branch unconditionally and joins the arguments itself, so
    // `printCallArguments` (and with it `anyArgEmptyLine`) is never reached for one. A call
    // whose argument carries a comment is no test call (`test_call_args_comment_free`), so it
    // keeps the blank; the comment stays on the page on every pass, so both passes agree.
    let any_arg_empty_line = !test_call_flat && any_arg_empty_line(arguments, printer);

    // A trailing BLOCK comment on the last argument — the block twin of the predicate above,
    // disqualifying the hug arms the same way. Computed here rather than at the first hug
    // because the blank gate below hands it to `build_call_with_arg_comments`; it is pure and
    // already short-circuited by `call_has_comments`, so hoisting it costs nothing.
    let has_trailing_block_comment = call_has_comments
        && printer
            .view
            .expr_list(call.arguments)
            .last()
            .is_some_and(|last_arg| {
                printer
                    .comments_on_page_between(printer.view.expr(*last_arg).span().end, span.end)
                    .any(|c| c.is_block)
            });

    // Prettier's POSITION for `anyArgEmptyLine` — it short-circuits to `allArgsBrokenOut()`
    // above every specialized layout. ONE site rather than a decline conjunct on each arm, so
    // a layout added below cannot forget to ask; the two forms are equivalent because every
    // arm this jumps over is either single-argument (a blank needs two arguments to sit
    // between, so the question is vacuous there) or would have declined on the blank anyway.
    //
    // WHICH builder owns it is the gaps' answer, not this gate's: a commented gap belongs to
    // `build_call_with_arg_comments`, which carries the blank through its own per-gap
    // emitters, and only a comment-free one reaches `build_call_args_with_blank_lines` —
    // whose "no inter-argument comments here" invariant is exactly what this fallback states.
    if any_arg_empty_line {
        return build_call_with_arg_comments(
            printer,
            call,
            span,
            callee,
            paren_open,
            has_trailing_block_comment,
            call_has_comments,
        )
        .unwrap_or_else(|| {
            build_call_args_with_blank_lines(printer, callee, arguments, paren_open, span.end)
        });
    }

    // Module path calls that should not break at arguments (e.g., require.resolve)
    // Keep the call on one line; let assignment/parent break instead
    if is_module_path_no_break(call, printer) && !arg_trailing_line_comment {
        return d.concat(&[
            callee,
            d.text("("),
            d.join(
                printer
                    .view
                    .expr_list(call.arguments)
                    .iter()
                    .map(|arg| printer.build_expression_doc(printer.view.expr(*arg))),
                ", ",
            ),
            d.text(")"),
        ]);
    }

    // Module path calls (require.resolve.paths, import.meta.resolve) break at chain
    // rather than at arguments, keeping the path on the same line as the method
    if let Some((base_expr, method_name)) =
        get_module_path_chain_break(call, printer).filter(|_| !arg_trailing_line_comment)
    {
        let base_doc = printer.build_expression_doc(base_expr);
        let method_doc = printer.identifier_name_doc(method_name);
        let arg_doc = printer.build_expression_doc(printer.view.expr(arguments[0]));

        // Format: base\n\t.method(arg)
        // When it fits on one line, don't break
        return d.group(d.concat(&[
            base_doc,
            d.indent_softline(d.concat(&[
                d.text("."),
                method_doc,
                d.text("("),
                arg_doc,
                d.text(")"),
            ])),
        ]));
    }

    // Single function argument: "hugged" formatting
    // - Block arrows stay hugged if first line fits, wrap if it doesn't
    // - Expression arrows use width-aware group (wrap when exceeds line limit)
    // Skip hugging if there are trailing comments - let comment handling block handle it
    if call.arguments.len() == 1
        && !arg_trailing_line_comment
        && !has_trailing_block_comment
        && let Some(doc) = try_single_arg_hug(printer, call, callee)
    {
        return doc;
    }

    // No arm here for an argument carrying its own newline — a line-continuation string, a
    // multiline template. Prettier has no container-level predicate for one either: it
    // prints such a literal through `replaceEndOfLine`, whose `literalline` carries a
    // `breakParent`, and the expansion is `propagateBreaks` alone. tsv's counterparts are
    // the `will_break` guards each layout below already asks — `expand_all_if_head_breaks`
    // in the expand-last ladder, `build_expand_first_arg_doc`'s tail scan, and
    // `ArgOpener::wrap_soft` on the default path — which is why a source-scanning
    // twin ahead of them could only pre-empt the hug prettier keeps.

    // Function composition pattern: when any argument is a call containing a callback
    // e.g., fn(arr.map((x) => x), b) → fn(\n\tarr.map((x) => x),\n\tb,\n)
    // Prettier's isFunctionCompositionArgs: 2+ args, any arg is call with function/arrow inside
    // Skip if there are trailing comments - let the comment handling code deal with expansion
    if is_function_composition_call(printer, span, arguments) && !arg_trailing_line_comment {
        return build_call_args_expanded(
            printer,
            ArgOpener::callee(d, callee),
            arguments,
            paren_open,
            span.end,
        );
    }

    // "Expand first arg" pattern: when first arg is a function with block body
    // and remaining args are short, hug the function and put tail args after closing }
    // e.g., setTimeout(() => { tick(); }, 100);
    // The inline tail can carry neither a comment running to EOL nor one leading the first
    // argument. Named rather than inlined, matching the `new` twin.
    // The first argument's own signature refusing the hug is asked last, behind the shape
    // test: it builds that signature.
    let expand_first_blocked = arg_trailing_line_comment
        || (call_has_comments && first_arg_has_any_comments(arguments, printer, paren_open));
    if should_expand_first_arg(printer, arguments)
        && !expand_first_blocked
        && !first_arg_signature_refuses_expand_first(printer, arguments)
    {
        return build_expand_first_arg_doc(
            printer,
            ArgOpener::callee(d, callee),
            arguments,
            paren_open,
            span.end,
        );
    }

    // No all-arrows arm here: `is_function_composition_call` above already covers it.
    // 2+ arguments that are ALL arrows means `function_count > 1`, which that predicate
    // short-circuits `true` on, and both arms decline on the same
    // `arg_trailing_line_comment` — so an arrow-only arm below it can never be reached.
    //
    // Prettier's `shouldExpandLastArg`, shared with the `new` printer (one
    // `printCallArguments` prints both). Must come BEFORE the comment-handling path below:
    // an inline block comment ahead of the first argument (`fn(/* c */ a, b, {…})`) would
    // otherwise take that path, which has no expand-last layout, and `build_args_split_last`
    // already handles such a comment correctly. Returns `None` when the guard fails, so the
    // caller falls through.
    if let Some(doc) = try_expand_last_arg(
        printer,
        arguments,
        callee,
        paren_open,
        span.end,
        call_has_comments,
        ArgOwner::Call,
    ) {
        return doc;
    }

    // Comment-handling path: leading, inter-argument, or trailing comments on the
    // arguments. Returns `None` when there are no such comments, so the caller
    // falls through to the blank-line / default layout below.
    if let Some(doc) = build_call_with_arg_comments(
        printer,
        call,
        span,
        callee,
        paren_open,
        has_trailing_block_comment,
        call_has_comments,
    ) {
        return doc;
    }

    // Build args with line separators (one per line when broken). A `Boolean()` coercion's
    // argument goes flat here through the mark set at the top of this function, not through
    // a builder named at this site.
    let arg_parts = d.join_doc(
        arguments.iter().map(|arg| {
            // This is prettier's `printedArguments` — printed with no `expandLastArg`, so a
            // curried chain takes the progressive layout (`build_printed_argument_doc`).
            build_printed_argument_doc(printer, printer.view.expr(*arg), || {
                printer.build_arg_expression_doc(printer.view.expr(*arg))
            })
        }),
        d.comma_line(),
    );

    // Prettier: group(contents, { shouldBreak: printedArguments.some(willBreak) }) —
    // `ArgOpener::wrap_soft` carries the flag, and its doc says why it is not redundant.
    //
    // This still handles block functions before the last arg (`fn((x) => { body }, aaa)`)
    // without the old has_block_function_before_last check, which was too aggressive — it
    // forced hardlines for empty block bodies like `async () => {}`, preventing calls like
    // `fn([], 3, async () => {}, aaa)` from staying on one line.
    //
    // A long-curried call's list takes no group at all: prettier returns the bare contents,
    // so the list breaks with the group around it — the outer call's.
    if ungroup_args {
        return ArgOpener::callee(d, callee).soft_list(d, arg_parts);
    }
    wrap_call_with_soft_breaks(d, callee, arg_parts)
}

/// The arguments of a call in the test-call flat layout, joined with `", "` and no break.
///
/// **The callback's own parameter list stays flat.** Prettier reaches the same place from
/// the other side — its parameter printers ask `isTestCall` of the function's PARENT
/// (`isParametersInTestCall`) — and tsv's printer has no parent link, so the call sets
/// a one-shot flag on the way down instead ([`Printer::test_call_flat_params`]). In a test call
/// whose argument 1 is no Angular wrapper, that argument is the callback
/// ([`super::test_patterns::is_test_call`]); its type-parameter builders peek the flag and its
/// value-parameter builder spends it before building anything nested, so nothing below
/// the callback's own signature sees it.
/// The `set` per argument (rather than only at index 1) keeps the flag from surviving
/// an argument that never consumed it.
///
/// Keyed on the flat LAYOUT and not on `is_test_call`, deliberately: the
/// flat-parameter licence is the overrunning line's, and a call whose argument carries a
/// comment is no test call at all (`test_call_args_comment_free`, prettier's
/// `isTestCall`), so its callback's parameters break on width like any other call's, as
/// prettier's do too. Both boundaries are
/// pinned by `tests/fixtures/typescript/expressions/calls/test_call_expanded_params_long`;
/// reasoning in docs/conformance_prettier.md §Print Width Philosophy.
///
/// **An Angular wrapper** (`it('…', fakeAsync(() => {…}))`, `beforeEach(inject(…))`) takes the
/// flat layout itself where it holds one callback ([`test_wrapper_flat_layout_applies`]), and
/// its callback never sees the flag: prettier's parameter printers ask `isTestCall` of the
/// wrapper without the wrapper's own parent, which is what would make it one, so the callback's
/// parameters break on width. The wrapper's layout is handed to its builder as an argument for
/// the same reason a flag won't do — a wrapper anywhere else is an ordinary call.
///
/// Out of line: only a test call pays for this frame, not every call the printer nests through.
#[inline(never)]
fn build_test_call_args_doc(printer: &Printer<'_>, call: &ast::CallExpression) -> DocId {
    let d = printer.d();
    let arg_docs: DocBuf = printer
        .view
        .expr_list(call.arguments)
        .iter()
        .enumerate()
        .map(|(i, arg)| {
            let arg = printer.view.expr(*arg);
            let wrapper = angular_test_wrapper(arg, printer);
            printer
                .test_call_flat_params
                .set(i == 1 && wrapper.is_none());
            match wrapper {
                Some(wrapper) if test_wrapper_flat_layout_applies(wrapper, arg.span(), printer) => {
                    build_call_doc_laid_out(printer, wrapper, arg.span(), true)
                }
                _ => printer.build_expression_doc(arg),
            }
        })
        .collect();
    printer.test_call_flat_params.set(false);
    d.join_doc(arg_docs, d.text(", "))
}

/// Close the lone argument's `argument`→`)` gap.
///
/// Every branch of [`try_single_arg_comment_paths`] opens a gap *before* the argument, and
/// each one owes the gap *after* it — the branches are chosen on what leads the argument,
/// but they all print the whole `(…)`. `has_own_line_trailing_comment` has already routed
/// every own-line comment in this gap to the general path, so what reaches here is
/// same-line blocks, which stay on the argument's line.
///
/// One emitter because a branch that forgot it printed the gap it opened and dropped the
/// one it closed (`f(⏎// c⏎a /* t */)` → `f(⏎// c⏎a)`).
fn push_lone_arg_trailing_comments(
    printer: &Printer<'_>,
    parts: &mut DocBuf,
    arg_end: u32,
    paren_close: u32,
) {
    if let Some(trailing) = printer.build_inline_comments_between_doc_opt(arg_end, paren_close) {
        parts.push(trailing);
    }
}

/// Single-argument comment paths for the `(`→argument gap: a gap a comment forces open (a
/// line comment, or a block that owns its line) takes the expanded layout with the
/// delimiter-line pull, and a block-only gap leads the argument as one run inside the soft
/// wrap. Returns `None` when the gap holds no comment — or the argument has own-line
/// trailing comments, which defer to the general comment path — so the caller falls through.
fn try_single_arg_comment_paths(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
    callee: DocId,
    paren_open: u32,
) -> Option<DocId> {
    let arguments = printer.view.expr_list(call.arguments);
    let d = printer.d();
    let first_arg = printer.view.expr(arguments[0]);
    let arg_start = first_arg.span().start;
    let arg_end = first_arg.span().end;
    let paren_close = span.end;
    // Both paths below need a comment between the `(` and the argument.
    if printer.gap_known_comment_free(paren_open, arg_start) {
        return None;
    }

    // Own-line trailing comments after the arg (any line comment, or a block
    // comment on a line below the arg) aren't handled by the single-arg
    // branches below — defer to the general comment path (which emits them
    // after the last arg, no trailing comma). Same-line inline trailing block
    // comments (e.g. `fn(/* c */ a /* t */)`) stay on this fast path.
    // A spread's span runs through its stripped `)`, so the own-line comments its interior
    // leaves to the parent ([`Printer::paren_interior_own_line_comments`]) sit inside the
    // argument, where the gap scan cannot see them; only the general path prints that share.
    let has_own_line_trailing_comment = printer
        .comments_on_page_between(arg_end, paren_close)
        .any(|c| !c.is_block || !printer.is_same_line(arg_end, c.span.start))
        || !printer
            .paren_interior_own_line_comments(printer.printed_paren_interior(first_arg))
            .is_empty();

    // A line comment, or a block comment that owns its line, forces the list open — the gap
    // question `new` and the member chain ask too. Such a gap takes the expanded layout
    // below, which answers the delimiter-line question as every sibling does
    // (`docs/comments.md` §The delimiter-line question): a comment on the `(` line stays
    // there, and the rest leads the argument, each own-line comment on its own line.
    //
    // ⚠️ **Not `has_line_comments` alone.** A block that owns its line forces the break
    // exactly as a `//` does, and the hug branch below — whose glued emitter joins a block to
    // what follows even across a newline — MERGED comments the author put on separate lines
    // (`fn(/* c1 */⏎/* c2 */⏎a)` → `fn(⏎/* c1 */ /* c2 */⏎a⏎)`, then `fn(/* c1 */ /* c2 */ a)`
    // on the next pass) and welded a glued pair below one (`/* c2 */ /* c3 */⏎{` →
    // `/* c2 */ /* c3 */ {`), a form prettier's own output reached on its first tsv pass.
    let forces_expansion = should_force_expansion_for_comments(printer, paren_open, arg_start);
    if forces_expansion && !has_own_line_trailing_comment {
        // Multi-line format: fn( // comment\n\targ,\n)
        // Comments trailing the `(` on its own line stay there (a divergence from
        // prettier, which relocates them to their own line); own-line comments
        // stay on their own lines before the arg. See conformance_prettier_ts_comments.md
        // §Comment relocation (Call open paren `(`).
        let mut paren_line_prefix = DocBuf::new();
        let mut inner = DocBuf::new();
        // Own-line comments each take their own line (author blanks preserved); a
        // block that hugs the arg stays inline with it (`/* b */ a`).
        PartitionedComments::new(printer, paren_open, arg_start).emit_pulled_gap(
            &mut paren_line_prefix,
            &mut inner,
            printer,
        );
        // Use the argument-context builder so a binary/logical chain (or conditional)
        // takes the ARGUMENT group structure — matching the no-leading-comment path.
        // (Both builders indent the continuation; they differ in whether a forced break
        // reaches every operand — see `Printer::build_list_value_doc_uncached`.)
        // An own-line directive in the gap freezes the argument verbatim (Rule A);
        // this branch already keeps such a comment on its own line.
        inner.push(build_joined_argument_doc(printer, paren_open, arguments, 0));
        push_lone_arg_trailing_comments(printer, &mut inner, arg_end, paren_close);

        return Some(d.concat(&[
            callee,
            d.text("("),
            d.concat(&paren_line_prefix),
            d.indent_hardline(d.concat(&inner)),
            d.hardline(),
            d.text(")"),
        ]));
    }

    // A block comment before the lone argument — **owned or not** — defeats the
    // argument hug, exactly as prettier's `couldExpandArg` refuses to hug an arg
    // whose leading comment sits before it. This is an **on-page** question (does a
    // comment occupy the page here), not a *to-emit* one: an owned comment (a JSDoc
    // cast / any glued block comment) travels inside the argument's own doc, so it
    // isn't emitted here, but it still forces the expansion — a to-emit gate would
    // go blind to it and wrongly hug.
    //
    // The run itself is the gap's one leading run (`PartitionedComments::emit_unpulled_gap`,
    // which states why a glue emitter here is the bug class): it prints only the non-owned
    // comments — an owned one rides on the argument's doc, so
    // `fn(/** @type {A} */ /** @type {B} */ expr)` keeps its glued space — and an author blank's
    // hardline opens the call. No comment here owns its line: such a gap took the expanded
    // branch above.
    if printer.has_comments_on_page_between(paren_open, arg_start) && !has_own_line_trailing_comment
    {
        let mut parts: DocBuf = DocBuf::new();
        PartitionedComments::new(printer, paren_open, arg_start)
            .emit_unpulled_gap(&mut parts, printer);
        // Argument-context builder so a binary/logical chain gets its
        // continuation indent (matches the no-comment path); see the leading
        // line-comment branch above for the same reasoning. A directive alone on its
        // line freezes the argument (Rule A) — only the BLOCK spelling reaches here
        // (a line comment routes to the branch above).
        parts.push(build_joined_argument_doc(printer, paren_open, arguments, 0));
        push_lone_arg_trailing_comments(printer, &mut parts, arg_end, paren_close);

        // Soft-break wrapping so the outer call can expand when content exceeds print
        // width — e.g., fn(/** @type {T} */ call(long_args)) →
        // fn(\n\t/** @type {T} */ call(\n\t\tlong_args,\n\t),\n). An arg that breaks
        // internally (multiline content) breaks this group with it, which is already
        // the expanded form — no separate hard-break arm.
        return Some(wrap_call_with_soft_breaks(d, callee, d.concat(&parts)));
    }

    None
}

/// Single huggable argument: the "hug" layout cascade (block/expression arrows,
/// function expressions, object/array literals, short literals). Returns `None`
/// for long/multiline literals and other non-arrow arguments that should fall
/// through to standard wrapping.
fn try_single_arg_hug(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    callee: DocId,
) -> Option<DocId> {
    let arguments = printer.view.expr_list(call.arguments);
    let d = printer.d();
    let arg = printer.view.expr(arguments[0]);

    // Non-huggable arguments: use soft-break wrapping so outer call can break first
    // (call expressions, member expressions, new expressions, identifiers, conditionals)
    if arg_needs_soft_wrap(arg) {
        let arg_doc = printer.build_arg_expression_doc(arg);
        return Some(wrap_call_with_soft_breaks(d, callee, arg_doc));
    }

    // A broken `=>`→body gap keeps the arrow start on the `callee(` line and breaks the
    // closing paren onto its own. **Above the match**, because the rule is the gap's and not
    // the arms' body-kind split — the one body question it does owe, prettier's
    // `couldExpandArg`, the helper applies itself ([`last_arg_arrow_gap_break`]) — asking it
    // inside the block-arrow arm left every other body kind to the arms below, which are
    // body-keyed and answer this gap not at all: a call or ternary body took its own
    // reassembling layout and printed the signature past the print width with no state to
    // fall through to (`calls/arrow_object_body_own_line_comment_long`).
    //
    // A signature that will break still wins: that layout renders the signature's head on the
    // callee's line, which the break makes impossible, so the helper refuses the state for
    // every callee spelling and the block-arrow arm's own refusal keeps it.
    if let ast::ExpressionKind::ArrowFunctionExpression(_) = &arg.kind
        && let Some(gap_break) = last_arg_arrow_gap_break(printer, arg)
    {
        return Some(build_arrow_gap_break_single_arg_doc(
            printer,
            ArgOpener::callee(d, callee),
            arg,
            &gap_break,
            None,
            || printer.build_expression_doc(arg),
        ));
    }

    match &arg.kind {
        // Block arrow (or expandable arrow chain): use conditional_group to let Doc decide hug vs wrap
        //
        // Expandable arrow chains: `() => () => { block }`, `() => () => ({obj})`
        // are treated identically to block-body arrows. Matches prettier's
        // couldExpandArg recursive check with arrowChainRecursion=true.
        &ast::ExpressionKind::ArrowFunctionExpression(arrow)
            if !printer.view.arrow_fn(arrow).body.is_expression()
                || could_expand_arrow_chain(printer.view, printer.view.arrow_fn(arrow)) =>
        {
            return Some(build_block_arrow_hug_states(
                printer,
                callee,
                printer.view.arrow_fn(arrow),
                arg.span,
                arg,
            ));
        }

        // Regular function expression: the shared lone-argument ladder
        // ([`ArgOpener::lone_hug_ladder`]). Its middle state is what lets a long PARAMETER
        // list break while `callee(function name(` stays on one line
        // (`prettier/tests/format/js/last-argument-expansion/overflow.js`).
        //
        // A signature that refuses the hug refuses it outright: every hug state renders the
        // callee and the signature's head on one line, which the break makes impossible.
        ast::ExpressionKind::FunctionExpression(_) => {
            let arg_doc = printer.build_expression_doc(arg);
            let opener = ArgOpener::callee(d, callee);
            if callback_signature_refuses_hug(printer, arg, 1) {
                return Some(opener.wrap_soft(d, arg_doc));
            }
            return Some(opener.lone_hug_ladder(
                d,
                arg_doc,
                lone_arg_params_render_flat(printer.view, arg),
            ));
        }

        // Object/array literals, and type assertions wrapping them or an expandable function
        // — the shared arm, so the `new` twin cannot answer either half differently
        // ([`build_single_container_arg_doc`]).
        _ if hugs_as_container(arg, printer) => {
            return Some(build_single_container_arg_doc(printer, callee, arg));
        }

        // No arm for a lone LITERAL argument: prettier has none either
        // (`printCallArguments` ends at its soft-break group for every non-hug argument), so
        // a literal falls through to `wrap_call_with_soft_breaks` like any other. ⚠️ A hug
        // keyed on a short literal used to live here, and it was prettier's 25-char
        // `LONE_SHORT_ARGUMENT_THRESHOLD_RATE` read at the wrong layer: that threshold is the
        // ASSIGNMENT layout's (`isPoorlyBreakableMemberOrCallChain`, tsv's
        // `is_poorly_breakable_chain`, pinned by `calls/string_arg_long`), which chooses
        // between breaking at the operator and breaking the call — it never says the call has
        // NO break point. Spelling it here emitted a group-free, line-free doc, so
        // `fn('short')` could not break at all once nothing above it could: a statement-position
        // call ran past the print width (`calls/literal_arg_statement_long`), and so did a
        // template interpolation whose source spans lines, where `${` hugs a non-qualifying
        // expression and the call is the only thing left that can break
        // (`literals/template/interpolation_call_newline_long`).

        // Expression arrow whose body is neither a block nor expandable — an object or array
        // body cannot reach here, since [`could_expand_arrow_chain`] claims it for the first
        // arm above. (Probed: 0 hits over 15.5k real files and the whole fixture suite, which
        // is what the guard's complement already says.)
        &ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = printer.view.arrow_fn(arrow);
            if let ast::ArrowFunctionBody::Expression(body_expr) = &arrow.body {
                // Expandable body (ternary): use conditional parens
                // Prettier's "expand last arg" pattern:
                // - Flat: `map((x) => (x ? y : z))` - parens prevent `<=` ambiguity
                // - Break: `map((x) =>\n  x ? y : z,)` - no parens, indented
                // Prettier's couldExpandArg keys on the body type and looks
                // through the return-type annotation, so typed-return arrows
                // (`(x): T => …`) are eligible too.
                // The reassembling arm's refusal pair (`arrow_hug_refused_by_comments`): a
                // break forced inside the signature this conditional-group cannot honor, and
                // a comment on the body's tail — every state below reassembles the argument
                // from a signature and a body doc, synthesizing its own parens around the
                // ternary, so such a comment reaches no emitter. A signature that will break
                // refuses too: the states print it flattened, and none prints the argument
                // whole, so the call breaks every argument out below.
                if is_ternary_arrow_body(printer.view.expr(*body_expr))
                    && !arrow_hug_refused_by_comments(
                        printer,
                        arrow,
                        arg.span,
                        printer.view.expr(*body_expr),
                    )
                    && !arrow_signature_refuses_hug(printer, arrow, arg.span)
                {
                    return Some(build_ternary_arrow_hug_states(
                        printer,
                        callee,
                        arg,
                        arrow,
                        printer.view.expr(*body_expr),
                    ));
                }
            }
            // Other expression arrows: fall through to wrap
        }

        // Other arguments: fall through to standard handling
        _ => {}
    }

    // Wrap callback with width-aware breaking
    if let &ast::ExpressionKind::ArrowFunctionExpression(arrow) =
        &printer.view.expr(arguments[0]).kind
    {
        let arrow = printer.view.arrow_fn(arrow);
        if let ast::ArrowFunctionBody::Expression(body_expr) = &arrow.body {
            // Prettier keeps `fn((x) =>` together (sig on opening line) when the
            // body is a call expression (looking through a trailing non-null `!`,
            // per prettier's `stripChainElementWrappers`). couldExpandArg keys on
            // the body type and ignores the return-type annotation, so typed-return
            // arrows (`(x): T => call()`) hug too.
            if arrow_body_is_call_through_non_null(printer.view, printer.view.expr(*body_expr))
                // The reassembling arm's refusal pair — a break forced inside the signature
                // invalidates this hug exactly as it does the object/array one above, and so
                // does a comment on the body's own tail, which the states this builds
                // reassemble past (`arrow_hug_refused_by_comments`).
                && !arrow_hug_refused_by_comments(printer, arrow, arg.span, printer.view.expr(*body_expr))
                // The body is built once and shared by every state (see the ladder's doc) —
                // last, because it builds.
                && let Some(body_reuse) = prebuild_expand_last_break_body(printer, Some(arg))
            {
                return Some(build_arrow_call_body_states(
                    printer,
                    ArgOpener::callee(d, callee),
                    arg,
                    arrow,
                    printer.view.expr(*body_expr),
                    body_reuse,
                    || printer.build_expression_doc(arg),
                ));
            }
            // Other expression types: fall through to standard wrapping
        }
        // Block arrow or non-call expression body: standard wrapping.
        // Nothing here hugs, so this is prettier's `printedArguments` shape — a curried
        // chain takes the progressive layout (`build_printed_argument_doc`).
        let arg = &arguments[0];
        let arg_doc = build_printed_argument_doc(printer, printer.view.expr(*arg), || {
            printer.build_expression_doc(printer.view.expr(*arg))
        });
        return Some(wrap_call_with_soft_breaks(d, callee, arg_doc));
    }

    None
}

/// Build the hug/wrap states for a single block-body arrow (or expandable arrow
/// chain) argument: `callee((x) => { ... })`. Handles trailing-param-comment
/// forcing, object/array expression bodies, and the default 2-state hug/wrap.
fn build_block_arrow_hug_states(
    printer: &Printer<'_>,
    callee: DocId,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
    arg: &ast::Expression,
) -> DocId {
    let d = printer.d();
    let build = || printer.build_expression_doc(arg);

    // ⚠️ Both comment refusals are asked BEFORE the pair below and read only the
    // `printedArguments` printing — the pair is a second build of the argument, which
    // recurses into any call nested in its body ([`build_printed_argument_doc`]).

    // A signature that will break — a comment forcing it, or a break its own docs carry —
    // refuses the hug: every hug state renders the signature's head on the callee's line.
    // The list takes a group of its own: bare, its soft lines would take the mode the
    // enclosing doc renders in, and stay flat around the broken argument where a ladder
    // state prints flat (`run(() =>⏎fn((a, // c⏎b) => {…}))`).
    if arrow_signature_refuses_hug(printer, arrow, span) {
        let printed = build_printed_argument_doc(printer, arg, build);
        return wrap_call_with_soft_breaks(d, callee, printed);
    }

    // ⚠️ An own-line comment between `=>` and the body is NOT asked here — `try_single_arg_hug`
    // answers it above its whole body-kind match, because the rule is the gap's and not the
    // body's and the arms past this builder never asked it at all. The only way such a comment
    // reaches here is behind the signature-break refusal above, which returns first.

    // The two printings and the state ladder they feed, shared with the `new` and
    // member-chain single-argument arms — an object/array terminal gets the middle state that
    // expands it internally while the arrow stays hugged.
    build_single_arrow_hug_doc(
        printer,
        ArgOpener::callee(d, callee),
        arg,
        arrow,
        None,
        build,
    )
}

/// Build the 3-state expand-last layout for a single expression arrow with a
/// ternary body: `map((x) => (cond ? a : b))`. Flat keeps the parens; the break
/// states drop them and indent the body after `=>` (no trailing comma).
///
/// The ladder itself is [`build_ternary_arrow_hug_ladder`], shared with the `new` and
/// member-chain spellings of this same layout.
fn build_ternary_arrow_hug_states(
    printer: &Printer<'_>,
    callee: DocId,
    arg: &ast::Expression,
    arrow: &ast::ArrowFunctionExpression,
    body_expr: &ast::Expression,
) -> DocId {
    let d = printer.d();
    let sig_doc = build_arrow_sig_doc(printer, arrow, arg.span);

    // The body expression; the ladder prepends the comments between `=>` and the body
    let body_doc = printer.build_arrow_arg_body_doc(body_expr);

    build_ternary_arrow_hug_ladder(
        printer,
        ArgOpener::callee(d, callee),
        arrow,
        body_expr,
        sig_doc,
        body_doc,
        || printer.build_expression_doc(arg),
    )
}

/// Build the argument-list doc when the arguments carry comments (leading,
/// inter-argument, or trailing). Returns `None` when there are no such comments,
/// so the caller falls through to the blank-line / default layout.
fn build_call_with_arg_comments(
    printer: &Printer<'_>,
    call: &ast::CallExpression,
    span: Span,
    callee: DocId,
    paren_open: u32,
    has_trailing_block_comment: bool,
    call_has_comments: bool,
) -> Option<DocId> {
    let arguments = printer.view.expr_list(call.arguments);
    let d = printer.d();

    // Zero-comment fast gate: this path only fires when the argument list has
    // comments; with none, every check below is false and it returns None anyway,
    // so skip them (canonical reference: build_params_doc_with_comments).
    if !call_has_comments {
        return None;
    }

    // Check for any comments in arguments (leading, inter-argument, or trailing)
    let has_leading_comments = !call.arguments.is_empty()
        && printer
            .has_comments_to_emit_between(paren_open, printer.view.expr(arguments[0]).span().start);
    let has_inter_arg_comments = has_inter_argument_comments(call, printer);
    let has_trailing_arg_comments = has_trailing_comments_on_args(call, span, printer);
    // Also check for trailing block comments (has_trailing_comments_on_args only checks line comments)
    let has_any_trailing_comments = has_trailing_arg_comments || has_trailing_block_comment;

    // Check for own-line block comments after the last arg (before closing paren).
    // These need per-element handling to emit after the trailing comma.
    // A spread's stripped parens can leave one *before* the argument's own end, where no
    // scan here can reach it — that share is asked for by name, of every argument.
    let has_spread_paren_comments = printer.any_paren_interior_forces_expansion(arguments);
    let has_own_line_trailing_block =
        printer
            .view
            .expr_list(call.arguments)
            .last()
            .is_some_and(|last_arg| {
                let search_start = printer.view.expr(*last_arg).span().end;
                printer
                    .comments_on_page_between(search_start, span.end)
                    .any(|c| c.is_block && !printer.is_same_line(search_start, c.span.start))
            });

    if !(has_leading_comments
        || has_inter_arg_comments
        || has_any_trailing_comments
        || has_own_line_trailing_block
        || has_spread_paren_comments)
    {
        return None;
    }

    // Build arguments with leading and/or inter-argument comments
    let mut arg_parts = DocBuf::new();
    // Comments trailing the `(` on its own line, kept on the `(` line when the
    // call expands (divergence from prettier, which relocates them to their own
    // line). Injected after `(` in the force-expansion wrap below.
    let mut paren_line_prefix_parts: DocBuf = DocBuf::new();
    let mut force_expansion = false;

    for (i, arg) in arguments.iter().enumerate() {
        // Handle leading comments before first argument
        if i == 0 && has_leading_comments {
            let first_arg_start = printer.view.expr(*arg).span().start;

            if should_force_expansion_for_comments(printer, paren_open, first_arg_start) {
                force_expansion = true;
            }

            let gap_pc = PartitionedComments::new(printer, paren_open, first_arg_start);
            let has_paren_line = gap_pc.has_trailing_comments();

            // `PartitionedComments::pulls_to_delimiter_line`, spelled with the flag this
            // builder independently needs (it must record the forced expansion even where
            // nothing sits on the `(` line).
            if force_expansion && has_paren_line {
                // Comments trailing the `(` stay on the `(` line, author blank included;
                // the own-line set then leads the first arg via the shared emitter (a block
                // hugging the arg stays inline, own-line/line comments break, author blanks
                // preserved).
                gap_pc.emit_pulled_gap(&mut paren_line_prefix_parts, &mut arg_parts, printer);
            } else if !has_paren_line {
                // No comment on the `(` line → every gap comment leads the first
                // arg. Same shared emitter; it ends with the right separator before
                // the arg (space after a hug, hardline after an own-line comment).
                gap_pc.emit_leading_comments_inline_aware(&mut arg_parts, printer);
            } else {
                // A comment trails the `(` and nothing in the gap forces the list open, so the
                // run is block-only and no comment in it owns its line: the gap's one leading
                // run, whose author-blank hardline is the one separator that must also open the
                // list. Every builder of this gap shares that emitter
                // (`PartitionedComments::emit_unpulled_gap`, which states why a hand-rolled
                // separator here is the bug class).
                force_expansion |= gap_pc.emit_unpulled_gap(&mut arg_parts, printer);
            }
        }

        // Build the argument with the argument-context builder so a binary/logical
        // chain (or conditional) keeps its continuation indent — matching the
        // no-comment path (the single-arg comment path does the same via
        // build_arg_expression_doc). An own-line format-ignore directive in this
        // argument's gap freezes it verbatim (Rule A).
        arg_parts.push(build_joined_argument_doc(printer, paren_open, arguments, i));

        // Check for comments after this argument (before next arg or closing paren)
        if i < call.arguments.len() - 1 {
            let arg_end = printer.view.expr(*arg).span().end;
            let next_arg_start = printer.view.expr(arguments[i + 1]).span().start;

            // The gap after this argument, in the two regions that partition it: the
            // parent's share of a spread's stripped-paren interior and the ordinary
            // `[arg_end, next_arg_start)` scan. `open_inter_arg_gap` owns both — asking
            // only one of them (as an `if`/`else` over the two) drops the other.
            if printer.inter_arg_gap_has_comments(printer.view.expr(*arg), next_arg_start) {
                if should_force_expansion_for_comments(printer, arg_end, next_arg_start) {
                    force_expansion = true;
                }

                // Open the gap (reclassify hugging blocks, emit before/after-comma
                // trailing comments + the comma, then the interior's own-line blocks);
                // the separator + leading comments below finish it.
                let interior = printer.arg_paren_interior(paren_open, arguments, i);
                let gap = printer.open_inter_arg_gap(
                    &mut arg_parts,
                    printer.view.expr(*arg),
                    interior,
                    next_arg_start,
                );
                let pc = gap.comments;
                if gap.forces_expansion {
                    force_expansion = true;
                }

                let has_blank_line = pc.has_blank_line_in_gap(printer);
                if has_blank_line || pc.has_trailing_line() {
                    force_expansion = true;
                }
                if has_blank_line {
                    arg_parts.push(d.literalline());
                }
                // A line comment runs to EOL → hard-break; otherwise a soft line so a
                // block-only arg can still collapse inline.
                arg_parts.push(if pc.has_trailing_line() {
                    d.hardline()
                } else {
                    d.line()
                });

                // Leading: own-line comments + after-comma comments that hug the next arg
                // (`C`), emitted inline with it.
                pc.emit_leading_comments_inline_aware(&mut arg_parts, printer);
            } else {
                let has_blank_line =
                    printer.arg_gap_holds_blank(printer.view.expr(*arg), next_arg_start);
                if has_blank_line {
                    // No comments but blank line between args
                    force_expansion = true;
                    arg_parts.push(d.text(","));
                    arg_parts.push(d.literalline());
                    arg_parts.push(d.hardline());
                } else {
                    // No comments, just comma and line
                    arg_parts.push(d.comma_line());
                }
            }
        } else {
            // Last argument - trailing comments before the closing paren, in two
            // regions that partition it (see `emit_last_arg_trailing_comments`, which
            // states the same split for the builders that need no force-expansion
            // feedback): the parent's share of a spread's stripped-paren interior —
            // own-line comments the spread's own doc deliberately leaves behind, each a
            // sibling line the call cannot stay collapsed around — and the ordinary gap,
            // whose trailing run follows the share (`push_element_share_and_run`).
            // A same-line `//` the spread's own doc defers must flush INSIDE the call:
            // on a collapsed list the buffer drains past the `)` and the `;`,
            // re-binding the comment to the statement.
            let interior = printer.arg_paren_interior(paren_open, arguments, i);
            if printer.paren_interior_defers_line_comment(interior) {
                force_expansion = true;
            }
            // The ordinary gap, on the argument's own end. Widening this anchor to reach the
            // interior claims the spread's share a second time — the same-line blocks and
            // interior `//`s print twice. The last-argument gap holds the list's own comma
            // (`for_closer_gap`, never the delimiter reading) — see
            // `emit_last_arg_trailing_comments`, the shared path this loop mirrors so it can
            // feed `force_expansion`.
            let pc = PartitionedComments::for_closer_gap(
                printer,
                printer.view.expr(*arg).span().end,
                span.end,
            );

            // The trailing run, in source order: same-line blocks, then the same-line line
            // comment (via `line_suffix`). With no trailing comma emitted (trailingComma:
            // 'none'), a block that sat after the source comma simply trails the arg past
            // where the comma was. Blocks alone don't force expansion — width/source
            // newlines decide: fn({short} /* c */) stays inline, fn({long...} /* c */)
            // expands. A line comment always forces the CALL to expand: it runs to end of
            // line, and never counts toward width (prettier's `lineSuffix`), so the
            // argument's own group can stay inline while the call breaks.
            let share_pushed = printer.push_element_share_and_run(
                &mut arg_parts,
                interior,
                ShareSite::Closer,
                pc.trailing_run(),
            );
            let mut run_forces_expansion = pc.has_trailing_line();

            // Own-line comments (block or line) after the last arg, before the closing
            // paren — emitted each on its own line, with no trailing comma (trailingComma:
            // 'none').
            if !pc.leading.is_empty() {
                run_forces_expansion = true;
                pc.emit_dangling_comments(&mut arg_parts, printer);
            }
            if share_pushed || run_forces_expansion {
                force_expansion = true;
            }
        }
    }

    let arg_doc = d.concat(&arg_parts);

    // Force expansion if needed, otherwise allow collapsing.
    // Use a group with break_parent instead of literal hardlines to avoid
    // propagating breaks to parent (e.g., assignment) during fits().
    if force_expansion {
        // No trailing comma after the last arg (trailingComma: 'none').
        // Use hardlines for the expansion. An assigned call still lays out by width: the line
        // up to the `(` is what an enclosing `=` measures.
        // Wrap in group_break so line() separators between non-commented args
        // are forced to Break mode (newlines). Without this, when the call doc
        // is used as a body_doc inside chain_args or other contexts that render
        // in Flat mode, line() between args becomes a space instead of newline.
        return Some(d.concat(&[
            callee,
            d.text("("),
            d.concat(&paren_line_prefix_parts),
            d.group_break(d.concat(&[d.indent_hardline(arg_doc), d.hardline()])),
            d.text(")"),
        ]));
    }

    Some(wrap_call_with_soft_breaks(d, callee, arg_doc))
}
