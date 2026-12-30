// The hug for a sole multiline template argument.

use crate::ast;
use crate::ast::AstView;
use crate::printer::{Printer, is_multiline_template_expression};
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::has_newline_before_position;

/// Whether the sole-multiline-template hug applies — [`try_hug_multiline_template_arg`]'s
/// whole guard set, named because the call DISPATCHER has to ask the same question one level
/// up (a memberish callee is routed into the chain printer before any argument layout is
/// consulted, and this rule outranks that routing in prettier).
///
/// `gap_start` is where the `(` follows, per each family's convention — see
/// [`try_hug_multiline_template_arg`].
pub(in crate::printer::calls) fn multiline_template_hug_applies(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
    gap_start: u32,
) -> bool {
    is_sole_multiline_template_arg(printer.view, args)
        // Prettier's `isTemplateOnItsOwnLine`: a template the author put on a line of its
        // own declines, and the caller falls through to the expanded layout.
        && !sole_template_on_its_own_line(
            printer,
            gap_start,
            printer.view.expr(args[0]).span().start,
        )
        // An honored directive in this gap DECLINES the hug — the parameter list's answer to
        // the same question (`docs/conformance_prettier_ignore.md` §On parameter lists: "a
        // lone huggable parameter expands rather than hugging, because a hug would pull the
        // directive off its own line and make it inert"). The hug is a flat concat with no
        // line of its own to put the run on, so the directive would land on the `(`'s —
        // inert — and the freeze this very gap grants would be gone on pass 2. Prettier hugs
        // and stays frozen (its directive lookup is attachment-based, not line-based), so
        // the expanded form is a cataloged divergence rather than a match.
        //
        // Not implied by the newline test above: the directive's own trailing newline puts
        // the template on a fresh line only when nothing else follows it, and
        // `` fn(⏎// prettier-ignore⏎/* x */ `a⏎b`) `` glues a SECOND comment to the backtick.
        && printer.args_frozen_span(gap_start, args, 0).is_none()
}

/// Prettier's `isTemplateOnItsOwnLine` for a sole multiline template argument, read at the
/// rule's FIXED POINT: whether the template starts a line of its own, asked of what the
/// chosen layout PRINTS ahead of the backtick rather than of the source alone.
///
/// Prettier asks the source — a newline between the backtick and the last thing before it
/// — and with no comment in the `(`-line gap that is a fixed point both ways: the hug
/// prints the backtick behind the `(`, the expanded list on a line of its own. A comment
/// run in the gap breaks that, because what precedes the backtick in the OUTPUT is the
/// run's last separator, which the source test never reads:
///
/// - hugged behind a run that ends its line (a `//`, an own-line block — often one the
///   printer relocated from the callee→`(` gap or out of a stripped shell:
///   `` x()⏎/* c */⏎(`⏎`) ``, `` a(// c⏎(`⏎`)) ``), the backtick lands on a line of its own
///   and the next pass expands;
/// - expanded behind a run that glues to the backtick (a block glued to a stripped `(`
///   whose newline the source test read: `` a(/* c */ (⏎`a⏎b`)) ``), the backtick follows
///   the comment and the next pass hugs.
///
/// Prettier takes those two passes; tsv answers with the layout whose output reads as
/// itself. The authored answer stands when its own layout is stable — or when neither is,
/// where no answer converges. Each layout's last separator is its emitter's own decision
/// ([`Printer::rhs_comments_glued_tail_separator`] for the hug,
/// [`Printer::leading_run_tail_separator`] in the argument list's stripped-paren mode for
/// the expanded list), and a comment OWNED by the template is glued to it in both.
///
/// The one definition, asked by every spelling of the hug: the plain call and `new`
/// ([`multiline_template_hug_applies`]), the member chain's redirect preempt and the chain's
/// own link, whose hug prints the plain call's run.
pub(in crate::printer) fn sole_template_on_its_own_line(
    printer: &Printer<'_>,
    gap_start: u32,
    template_start: u32,
) -> bool {
    let authored = has_newline_before_position(printer.source, template_start);
    if !printer.has_comments_on_page_between(gap_start, template_start) {
        return authored;
    }
    sole_template_on_its_own_line_commented(printer, gap_start, template_start, authored)
}

/// [`sole_template_on_its_own_line`] past its comment gate.
#[inline(never)]
fn sole_template_on_its_own_line_commented(
    printer: &Printer<'_>,
    gap_start: u32,
    template_start: u32,
    authored: bool,
) -> bool {
    use crate::printer::comments::{LeadingGlue, LeadingSeparator};
    let owned_last = printer
        .comments_on_page_between(gap_start, template_start)
        .last()
        .is_some_and(|c| c.owned_by_node);
    let (hug_glued, list_glued) = if owned_last {
        (true, true)
    } else {
        let list_glued = printer
            .leading_run_tail_separator(
                printer.comments_to_emit_between(gap_start, template_start),
                template_start,
                LeadingGlue::AdjacentStrippedParen,
            )
            .is_some_and(|(separator, _)| separator == LeadingSeparator::Space);
        let hug_glued = printer.rhs_comments_glued_tail_separator(gap_start, template_start)
            == Some(LeadingSeparator::Space);
        (hug_glued, list_glued)
    };
    if authored {
        // Expanded unless its output glues the backtick back and the hug's keeps it glued.
        !(list_glued && hug_glued)
    } else {
        // Hugged unless its output strands the backtick and the expanded list's keeps it so.
        !hug_glued && !list_glued
    }
}

/// The shape half of [`multiline_template_hug_applies`] — the argument list is one
/// multiline template — which reads the arguments alone.
///
/// Separate so a caller that would have to *derive* the gap position before it could ask
/// the whole question (the call dispatcher resolves a callee gap for it) can ask this
/// first: nearly no call has the shape, and a call without it is answered here.
///
/// Inlined at each ask, the parser's among them (`call_may_print_whole`, which prices a
/// chain link for the depth limit): the test is the argument count and one kind test, and
/// with [`is_multiline_template_expression`] inlined into it a plain `#[inline]` leaves it
/// out of line there, a call for each link priced.
#[expect(
    clippy::inline_always,
    reason = "an argument-count and kind test: a call would only wrap it"
)]
#[inline(always)]
pub(in crate::printer::calls) fn is_sole_multiline_template_arg(
    view: AstView<'_>,
    args: &[ast::ExprId],
) -> bool {
    matches!(args, [arg] if is_multiline_template_expression(view, view.expr(*arg)))
}

/// Single multiline-template argument on the same line as `(` — hug it,
/// keeping trailing comments as a line suffix.
///
/// Prettier has source-position-dependent behavior (isTemplateOnItsOwnLine):
/// - Hugged: `` fn(`line1\nline2`) `` → keep inline (no groups)
/// - Expanded: template on its own line → returns None so the caller falls
///   through to the ordinary argument layouts, which break on the template's own
///   newline through their `will_break` guards.
///
/// `gap_start` opens the `(`-line gap — the position after the callee and its type
/// arguments, i.e. the same `paren_open` every other argument seam scans from. The gap
/// spans the `(` itself, so a comment the author wrote on either side of it
/// (`` fn/* c */(`…`) ``, `` fn(/* c */ `…`) ``) lands in the one region and takes the one
/// emitter; prettier reaches the same place from the other side, attaching both spellings
/// as the argument's own leading comments.
///
/// ⚠️ A `//` CAN be in that gap, and the tempting argument that it cannot is one comment
/// short: a line comment ends its line, but the hug's own test asks only what precedes the
/// BACKTICK, so `` fn(// c⏎/* x */ `a⏎b`) `` glues a second comment to the template and the
/// hug still fires. The leading-run emitter handles it (`//` takes a hardline separator, so
/// it keeps its line and swallows nothing) — but a caller must not assume this gap is
/// block-only. It is the same near-miss the honored-directive conjunct in
/// [`multiline_template_hug_applies`] documents, and the same one that makes a chain callee's
/// DEFERRED `//` weld here (see `calls/mod.rs`'s bypass, which declines for it).
///
/// Inlined to the argument list's shape, which nearly no call has.
#[expect(
    clippy::inline_always,
    reason = "an argument-count and kind test: a call would only wrap it"
)]
#[inline(always)]
pub(in crate::printer::calls) fn try_hug_multiline_template_arg(
    printer: &Printer<'_>,
    callee: DocId,
    args: &[ast::ExprId],
    gap_start: u32,
    paren_close: u32,
) -> Option<DocId> {
    if !is_sole_multiline_template_arg(printer.view, args) {
        return None;
    }
    hug_multiline_template_arg(printer, callee, args, gap_start, paren_close)
}

/// [`try_hug_multiline_template_arg`] past the argument list's shape.
#[inline(never)]
fn hug_multiline_template_arg(
    printer: &Printer<'_>,
    callee: DocId,
    args: &[ast::ExprId],
    gap_start: u32,
    paren_close: u32,
) -> Option<DocId> {
    if !multiline_template_hug_applies(printer, args, gap_start) {
        return None;
    }
    let template_start = printer.view.expr(args[0]).span().start;
    let d = printer.d();
    // Argument context, matching what the member chain's twin arm splices — a no-op for a
    // template either way, and the shape the rule is stated in.
    let arg_doc = printer.build_arg_expression_doc(printer.view.expr(args[0]));
    let mut parts: DocBuf = smallvec![callee, d.text("(")];
    // The `(`-line gap. Emitted here or DROPPED — this builder reassembles the call from
    // two texts plus the argument's doc, so nothing outside can see in (hazard 4 in
    // docs/comments.md). An OWNED comment (one the author glued to the backtick) rides
    // `arg_doc` instead and the emitter returns `None` for it, which is what keeps the two
    // from double-printing the same bytes.
    if let Some(leading) = printer.build_rhs_comments_glued_opt(gap_start, template_start) {
        parts.push(leading);
    }
    parts.push(arg_doc);
    // The template→`)` gap, per the canonical trailing-run rule: a block inline before
    // the `)`, a `//` deferred past it (the hug keeps the call flat, so the suffix
    // flushes at the statement's own break — `` fn(`…`); // c ``, matching prettier),
    // an own-line comment keeping its own line inside the suffix. Must-break ignored:
    // the hug is the point of this path.
    printer.push_trailing_comments_in_range(
        &mut parts,
        printer.view.expr(args[0]).span().end,
        paren_close,
    );
    parts.push(d.text(")"));
    Some(d.concat(&parts))
}
