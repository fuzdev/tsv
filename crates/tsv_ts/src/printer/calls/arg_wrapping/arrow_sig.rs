// A callback arrow's signature doc, and the comments between its `=>` and body.

use crate::ast;
use crate::printer::Printer;
use crate::printer::expressions::functions::{arrow_signature_refuses_hug, arrow_token_end};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Build an arrow function signature doc for a call-argument state.
///
/// Does NOT include the ` =>` — the caller adds that, which is why the signature→`=>` gap
/// is claimed here (see [`Printer::append_pre_arrow_comments`]).
///
/// One builder for both shapes. An untyped arrow keeps its "no break points" property from
/// `remove_lines` rather than from a second builder: the hand-rolled twin that used to
/// serve it joined its parameters with a bare `", "` and asked no gap anything, so **every**
/// comment in the list was dropped (`fn((a /* c */, b) => …)`, and the leading / later /
/// last positions alike) while the plain arrow and the member chain printed them — the
/// `docs/comments.md` hazard-4 shape, down to its empty arm being comment-aware and its
/// non-empty arm not. Flattening loses nothing the twin kept: a `//` here is a parse error
/// (`[no LineTerminator here]` precedes `=>`), and a multiline block renders inline either
/// way — it merely stays flatter than prettier, which expands the whole call around it,
/// a layout divergence this shape already had while the comment was being dropped.
pub(in crate::printer::calls) fn build_arrow_sig_doc(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> DocId {
    let d = printer.d();
    // The signature→`=>` gap rides inside the group, exactly as the plain arrow path
    // composes it. Without it this reassembly drops every comment there — the states
    // that print it emit `" =>"` themselves, so no other emitter can reach the gap.
    let sig = printer.append_pre_arrow_comments(
        arrow,
        span,
        printer.build_arrow_signature_doc(arrow, span),
    );
    // ⚠️ The two arms are NOT interchangeable, and a green fixture suite does not say they
    // are: `remove_lines` and `group` differ inside an outer FLAT `fits` walk, which no
    // fixture here reaches. This keeps each arm's historical layout exactly — the fix above
    // is the gap claim, not the break policy.
    //
    // An empty list holding a comment takes the grouped arm too: prettier's
    // `printFunctionParameters` returns an empty list ahead of its `removeLines`, so a
    // dangling `//` keeps its own line (`(⏎\t// c⏎) =>`) where `remove_lines` welded it to
    // the `(` and left the `)` at the line start.
    let sig = if arrow_has_return_or_type_params(arrow)
        || printer.arrow_empty_params_hold_comments(arrow)
    {
        d.group(sig)
    } else {
        d.remove_lines(sig)
    };
    // Every call-argument state that reassembles an arrow from signature + body starts
    // here, and none of them route the arrow through `build_expression_doc` — so this is
    // the only place its owned leading comment can be claimed. An owned comment nothing
    // prints is a *dropped* comment (`f(/** @param {any} n */ (n) => g(n))`), so the
    // claim must live on the same seam the reassembly does. See `comments/owned.rs`.
    printer.prepend_owned_leading_comment_at(span.start, sig)
}

/// The signature a reassembling hug state prints ([`build_arrow_sig_doc`]), or `None` when
/// the signature refuses the hug ([`arrow_signature_refuses_hug`]).
///
/// The states print the signature flattened on the callee's line, so a signature that will
/// break has no state here: printed there it would either collapse the break the author
/// wrote or break mid-hug. The caller's ladder is left with the all-broken-out state, which
/// prints the argument whole — and nothing is built for a signature no state prints. The one
/// break that is not refused is a comment in an empty parameter list, which prettier's
/// bailout never reads: the signature keeps it on its own line and the ladder hugs the
/// argument broken open ([`build_break_body_ladder`](super::broken_body::build_break_body_ladder)).
pub(in crate::printer::calls) fn build_hugged_arrow_sig_doc(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> Option<DocId> {
    (!arrow_signature_refuses_hug(printer, arrow, span))
        .then(|| build_arrow_sig_doc(printer, arrow, span))
}

/// Prepend any comments between arrow `=>` and body expression to `body_doc`, for a state
/// that puts the body BELOW `=>` (`(sig =>\n  body,\n)`).
///
/// When call argument paths build `sig_doc` and `body_doc` separately, comments between
/// `=>` and the body are not part of either doc. This finds them and prepends to
/// `body_doc`, returning it unchanged if none exist. A state that keeps the body on the
/// `=>` line takes [`prepend_hugged_arrow_body_comments`] instead.
pub(in crate::printer::calls) fn prepend_arrow_body_comments(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    body_start: u32,
    body_doc: DocId,
) -> DocId {
    let arrow_end = arrow_token_end(arrow);

    // A run the author broke AFTER keeps that break. The body sits below `=>` in every state
    // this doc reaches, and there prettier's leading comment that ends its line
    // (`hasLeadingOwnLineComment`) prints the `line` after it in the group the `=>` break
    // broke, so it breaks too (`(a) =>⏎\t/* c */⏎\ta ? b : c`) — whatever the body does,
    // where the arrow's own arms ask whether the break is forced
    // (`Printer::break_or_hang_after_operator_run_doc`) because their body may stay on the
    // `=>` line. Glued, the run welded onto the body (`/* c */ a ? b : c`), a form the next
    // pass reads as a comment that does not end its line — and measures the `=>` line
    // differently ([`arrow_body_has_leading_own_line_comment`]).
    //
    // The author blank after the run answers as at every other arrow host (the default
    // layout's dispatch, `Printer::build_arrow_expression_body`'s non-hug arms): a run no
    // comment of which owns its line ([`Printer::value_gap_soft_broke_after_run`]) whose
    // break is not forced ([`Printer::broke_after_run_break_is_forced`]) takes the soft
    // half ([`Printer::push_leading_run_with_soft_line`]), whose `line` yields the blank.
    // Here that `line` always renders broken — its group is pre-broken, since this state
    // already put the body below `=>` — so the comment keeps its own line and the blank
    // goes, as `const v = (a) => /* c */⏎⏎body` does. A forced break, or a comment that
    // owns its line, takes the forced emitter, which keeps the blank.
    if let Some(run) = printer.value_gap_soft_broke_after_run(arrow_end, body_start)
        && !printer.broke_after_run_break_is_forced(&run, body_doc)
    {
        let d = printer.d();
        let mut parts = DocBuf::new();
        printer.push_leading_run_with_soft_line(&mut parts, &run);
        return d.concat(&[d.group_break(d.concat(&parts)), body_doc]);
    }
    if let Some(run) = printer.broke_after_value_leading_run(arrow_end, body_start) {
        return printer.leading_run_before_breaking_value_doc(&run, body_start, body_doc);
    }
    prepend_hugged_arrow_body_comments(printer, arrow, body_start, body_doc)
}

/// Prepend the `=>`→body gap's comments to a body that stays on the `=>` line — the member
/// chain's hugged `(sig => <body>)` state. Glued: a single-line block hugged to `=>` stays
/// with the body across a source newline, matching the main arrow-body path
/// (`has_own_line_post_arrow_comment`) and prettier.
///
/// ⚠️ **Never the forced run of [`prepend_arrow_body_comments`].** Its hardlines break AFTER
/// the comment while this state keeps `=> /* c */` on the head line, so the body landed at the
/// statement's indent (`map((item) => /* c */⏎⏎({`), a form the next pass reads as the
/// gap-break state and prints differently — `blanks:audit` found it.
pub(in crate::printer::calls) fn prepend_hugged_arrow_body_comments(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    body_start: u32,
    body_doc: DocId,
) -> DocId {
    let arrow_end = arrow_token_end(arrow);
    if let Some(lc) = printer.build_rhs_comments_glued_opt(arrow_end, body_start) {
        printer.d().concat(&[lc, body_doc])
    } else {
        body_doc
    }
}

/// Check if an arrow function has a return type or type parameters.
///
/// These are the parts that need real break points, so an arrow carrying either takes the
/// grouped signature in a call-argument state while the rest take the flattened one
/// ([`build_arrow_sig_doc`]). A param-level type annotation does NOT count: it introduces
/// no break point of its own, so a params-only-typed arrow renders identically either way.
fn arrow_has_return_or_type_params(arrow: &ast::ArrowFunctionExpression) -> bool {
    arrow.return_type.is_some() || arrow.type_parameters.is_some()
}
