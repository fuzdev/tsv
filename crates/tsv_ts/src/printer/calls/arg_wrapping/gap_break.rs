// A last-argument arrow whose `=>`-to-body gap breaks, and the comments that refuse an arrow's reassembled hug.

use super::broken_body::BrokenBodyClose;
use super::callback_body::{build_arrow_body_like_arrow, prebuild_expand_last_obj_array_body};
use super::classify::{could_expand_arrow_arg, terminal_arrow};
use super::last_arg::{build_expand_last_arg_doc, build_printed_argument_doc};
use super::lone_arg::HugArgDocs;
use super::opener::ArgOpener;
use crate::ast;
use crate::printer::Printer;
use crate::printer::expressions::functions::{
    arrow_signature_has_breaking_comments, arrow_signature_refuses_hug, arrow_token_end,
};
use tsv_lang::Span;
use tsv_lang::doc::arena::{DocArena, DocId};

/// A last-argument arrow whose `=>`→body gap **breaks**, plus the body doc that answering
/// the question produced — see [`last_arg_arrow_gap_break`].
pub(in crate::printer::calls) struct ArrowGapBreak {
    /// The terminal body, pre-built while answering the gap question, for the caller to arm
    /// ([`Printer::with_arrow_body_inject`]) around the state's two printings — the same
    /// injection those printings would have built for themselves, so answering costs no
    /// build of its own. `None` for a shape [`prebuild_arrow_gap_break_body`] does not
    /// reproduce, where the ladder degenerates to one printing.
    pub(in crate::printer::calls) inject: Option<(u32, DocId)>,
    /// Where the call's `)` goes after the dropped body: prettier's `trailingSpace` softline
    /// is withheld from a terminal arrow that holds a comment, gluing `)` to the body's last
    /// line ([`BrokenBodyClose`]).
    close: BrokenBodyClose,
}

impl ArrowGapBreak {
    /// The `expandLastArg` printing of `last` without the pair a region keeps around it, and
    /// the close that prints that pair ([`BrokenBodyClose::around`]): the `)` drops below the
    /// body with the call's. `None` where no pair is kept, or no prebuild covers the body.
    fn build_in_own_pair(
        &self,
        printer: &Printer<'_>,
        last: &ast::Expression,
    ) -> Option<(DocId, BrokenBodyClose)> {
        if self.inject.is_none() || !printer.relational_sibling_pair_is_kept(last) {
            return None;
        }
        let expanded = printer.with_arrow_body_inject(self.inject, || {
            build_expand_last_arg_doc(printer, || printer.build_expression_doc(last))
        });
        Some((expanded, self.close.around(printer, last)))
    }
}

/// Does the last argument's arrow **break its `=>`→body gap**, dropping the body onto its
/// own line — and therefore the call's `)` with it, unless the arrow holds a dangling comment
/// ([`BrokenBodyClose`])?
///
/// Prettier decides this inside the arrow printer, above every argument layout:
/// `shouldPutBodyOnSameLine` opens with `!hasLeadingOwnLineComment(text, functionBody)`, so
/// such a comment drops the body below `=>` — and the branch that takes it appends
/// `trailingComma + trailingSpace`, where `trailingSpace` is a **softline under
/// `expandLastArg`** (`print/arrow-function.js`, `printArrowFunctionBody`). That softline is
/// the only thing that lands the call's `)` on its own line, and it is appended for **every
/// body kind** — block, object, array, arrow chain alike — which is why, *among the bodies
/// that reach that printing at all*, this question is asked of the gap and not of the body's
/// type.
///
/// ⚠️ **Which bodies reach it is still `couldExpandArg`'s answer** ([`could_expand_arrow_arg`],
/// the gate this opens with). `expandLastArg` is set by `shouldExpandLastArg`, so a member,
/// identifier, binary or template body never enters the arrow printer's hug branch: prettier
/// falls through to `printCallArguments`' default `group(contents)`, where the comment's own
/// forced break breaks every argument out. Answering the gap above that gate hugged a body
/// the same call expands when the comment is absent — the comment deciding a layout it has
/// nothing to do with (`calls/arrow_member_body_own_line_comment`).
///
/// ⚠️ **It is the gap's BREAK, not one spelling of it.** Prettier's `line` (which drops the
/// body) and its `trailingSpace` (which drops the `)`) sit in one group, so the two cannot
/// disagree; tsv's `)` is a separate state, and asking a NARROWER question than the arrow's
/// own is an F1 bug rather than a divergence — the body dropped, `))` stayed glued, and pass
/// 2 re-read the emitted break as an own-line comment and moved the `)`. So both of the
/// arrow's break arms are asked here: [`Printer::has_own_line_post_arrow_comment`] and
/// [`Printer::arrow_gap_broke_after_run`] (whose `will_break` half is answered against the
/// injection below — the very doc the arrow's hug arm will ask it of).
///
/// **The chain walks to the TERMINAL arrow.** `expandLastArg` turns off
/// `shouldPrintAsChain` (`!args.expandLastArg && body is Arrow`), so a curried argument is
/// printed as nested arrows and the softline is appended by the innermost one — the gap that
/// carries the comment in `fn(() => () =>⏎\t// c⏎\t({ a: 1 }))`.
pub(in crate::printer::calls) fn last_arg_arrow_gap_break(
    printer: &Printer<'_>,
    last_arg: &ast::Expression,
) -> Option<ArrowGapBreak> {
    let &ast::ExpressionKind::ArrowFunctionExpression(outer) = &last_arg.kind else {
        return None;
    };
    let outer = printer.view.arrow_fn(outer);
    // The softline is appended for every body KIND, but only inside a printing prettier
    // reaches with `expandLastArg` — which `shouldExpandLastArg` gates on `couldExpandArg`.
    // A body it would not expand (a member, an identifier, a binary, a template) never gets
    // that printing at all: prettier takes `printCallArguments`' default `group(contents)`,
    // which the comment's own forced break then breaks out ARGUMENT BY ARGUMENT. So the gap
    // question is asked below this gate, not above it — hugging a non-expandable body
    // because a comment happens to sit in its gap makes the comment decide a layout it has
    // nothing to do with, and contradicts the same call's own comment-free answer.
    if !could_expand_arrow_arg(printer.view, outer) {
        return None;
    }
    let (arrow, terminal_span) = terminal_arrow(printer.view, outer);
    let arrow_span = terminal_span.unwrap_or(last_arg.span);
    let sig_end = arrow_token_end(arrow);
    let body_start = arrow.body.span(printer.view).start;
    // The state renders the signature's head on the callee's line, so a signature that will
    // break refuses it as it refuses every other hug ([`arrow_signature_refuses_hug`]) — and
    // the call breaks every argument out, where the signature breaks on a line of its own.
    // Asked here, once for every callee spelling, and last: it builds a signature, which the
    // cheap gap questions spare every call whose gap does not break.
    let refused = || arrow_signature_refuses_hug(printer, outer, last_arg.span);
    if printer.has_own_line_post_arrow_comment(sig_end, body_start) {
        return (!refused()).then(|| ArrowGapBreak {
            inject: prebuild_arrow_gap_break_body(printer, Some(last_arg)),
            close: BrokenBodyClose::of(printer, arrow),
        });
    }
    // The broke-after arm costs a body doc, so it is asked last and behind its own cheap
    // geometry: the injection IS that body, and `will_break` on it is the same question
    // the hug arm asks of the same DocId once the caller arms it.
    printer.arrow_gap_broke_after_run(arrow, arrow_span, sig_end, body_start)?;
    let inject = prebuild_arrow_gap_break_body(printer, Some(last_arg))?;
    (printer.d().will_break(inject.1) && !refused()).then(|| ArrowGapBreak {
        inject: Some(inject),
        close: BrokenBodyClose::of(printer, arrow),
    })
}

/// Whether a comment sits in the arrow's body-end→arrow-end gap — an
/// author-parenthesized body's stripped `)` region, or (for an object body) the
/// grammar-required parens a hug layout synthesizes.
///
/// The other end of the arrow body from [`last_arg_arrow_gap_break`],
/// and asked for the same reason: **most** hug states reassemble the argument from a
/// signature doc and a body doc rather than printing the whole arrow, so they are blind to
/// this gap — a comment there reaches no emitter and is DROPPED. The arm must decline,
/// leaving the generic path to print the argument through the comment-aware body
/// cascade, which retains the parens and is also prettier's settled form for the
/// commented shape. **On page**, not to-emit: an owned comment still rides that region.
///
/// ⚠️ **The multi-argument object/array-terminal arms do NOT ask it**, and that is a rule
/// rather than an oversight: they render the argument's own `expandLastArg` printing
/// ([`build_expand_last_obj_array_doc`](super::last_arg::build_expand_last_obj_array_doc)), so the gap has an emitter there and the refusal
/// bought nothing. It cost two things. The *single*-argument twin of the same layout
/// (`build_block_arrow_hug_states`) never asked, so tsv hugged
/// `f((x) => ({ … } /* c */))` and broke every argument out for
/// `f(1, (x) => ({ … } /* c */))` — one construct answered two ways. And the broken-out form
/// was **not a fixed point**: with the object now written multi-line, the second pass reads it
/// as a source-multiline `group_break`, the `fits` walk stops at that break, and the inline
/// state wins — F1, from ordinary authored code. Both are pinned by
/// `calls/arrow_hugged_body_paren_comment_long_prettier_divergence`, whose
/// `unformatted_ours_compact` carries the one-line authoring the fixed point erases.
///
/// Asked last in each arm's guard, after the body kind, so an arrow heading for another
/// arm pays no comment lookup.
pub(in crate::printer::calls) fn arrow_body_tail_has_comments(
    printer: &Printer<'_>,
    span: Span,
    body_expr: &ast::Expression,
) -> bool {
    printer.has_comments_on_page_between(body_expr.span().end, span.end)
}

/// Does a comment make an expression-body arrow unusable by a **reassembling hug arm** —
/// one that prints a signature doc and a body doc rather than the arrow itself?
///
/// The two causes are independent and both fatal, so every such arm asks for both and the
/// pair is stated here once rather than spelled out at each:
///
/// - [`arrow_signature_has_breaking_comments`] — the hug renders the callee and the
///   signature's head on **one line**, which a break forced inside the signature makes
///   impossible;
/// - [`arrow_body_tail_has_comments`] — the reassembly skips the body-end→arrow-end gap, so
///   a comment there reaches no emitter and is DROPPED.
///
/// Different reasons, one consequence: the arm declines and the general path prints the
/// argument whole. They had drifted into six hand-spelled conjunctions across the three
/// argument printers, half of them wrapped in a call-level `has_comments &&` fast gate and
/// half bare — a shape where a new arm forgets one half and nothing says so. One arm still
/// asks only the tail question; see the TODO at the chain's forced-expansion ARRAY body.
///
/// ⚠️ **Only a REASSEMBLING arm may ask this pair.** An arm that renders the argument's own
/// `expandLastArg` printing asks the signature half alone — the tail half's whole argument is
/// the reassembly, and asking it there is a layout bug rather than caution
/// ([`arrow_body_tail_has_comments`]).
///
/// Ask it **after** the body kind, so an arrow heading for another arm pays no comment
/// lookup; a caller holding a call-level "any comment on page" flag may gate it on that too,
/// which is free — either question implies a comment inside the call's own window.
pub(in crate::printer::calls) fn arrow_hug_refused_by_comments(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
    body_expr: &ast::Expression,
) -> bool {
    arrow_signature_has_breaking_comments(printer, arrow, span)
        || arrow_body_tail_has_comments(printer, span, body_expr)
}

/// Assemble the single `expandLastArg` state
/// [`last_arg_arrow_gap_break`] selects: the head arguments stay inline, the
/// last one breaks, and prettier's `trailingSpace` softline drops `)` to its own line
/// (`fn(a, () =>⏎\t// c⏎\t({ b: 1 })⏎);`). The hug states glue `))` onto the body line,
/// which prettier emits only when the terminal arrow holds a dangling comment and the
/// softline is withheld (`fn(a, () /* c */ =>⏎\t// d⏎\tb(1));`) — `close`, the
/// [`BrokenBodyClose`] the gate computed.
///
/// ⚠️ **The pair must be asked BEFORE the hug states, not selected among them.** The
/// comment's forced break truncates the `fits()` walk (tsv has no `propagateBreaks`, so a
/// `conditional_group` measures a state flat to its first hardline), which then reports the
/// hug as fitting — the wrong state, chosen on a measurement that stopped at the comment.
/// Split from the predicate so a caller can ask the cheap comment question first and build
/// the argument doc only on the rare arm that needs it: a second build of an argument
/// recurses into any call nested in its body, so an eager one costs 2^depth doc nodes.
///
/// One rule for all six sites — the single-argument hug and the multi-argument expand-last
/// of each of the three call-argument printers — because they have drifted apart on exactly
/// this kind of arm before. `head_parts` is empty at the single-argument sites.
///
/// ⚠️ **It is a STATE, not a layout — the ladder below is what makes it one.** Prettier does
/// not have a state for this shape at all: the own-line comment merely lands a hardline
/// inside the `expandLastArg` printing, which stays inside `printCallArguments`'
/// `conditionalGroup` and therefore keeps `allArgsBrokenOut()` behind it. See
/// [`build_arrow_gap_break_ladder`], which every caller takes instead of this.
fn build_arrow_gap_break_state(
    d: &DocArena,
    opener: ArgOpener,
    head_parts: &[DocId],
    last_arg_doc: DocId,
    close: BrokenBodyClose,
) -> DocId {
    d.group_break(d.concat(&[
        opener.open,
        d.concat(head_parts),
        close.pair_open(d),
        d.group_break(last_arg_doc),
        close.doc(d),
    ]))
}

/// The own-line-post-arrow **ladder**: that state, then `allArgsBrokenOut()`.
///
/// The fallback is the whole point. The state renders the signature on the callee's line, and
/// with a hardline waiting in the body the `fits()` walk stops right after it — so the only
/// thing measured IS that signature, and a signature too wide for the line has nowhere to go
/// without a second state. tsv had none, and the two spellings of "nowhere to go" were both
/// wrong: where the signature stayed breakable it **shattered in place**
/// (`fn(({⏎\ta,⏎\tb⏎}) =>⏎\t// c⏎\t…)`), and where a caller had flattened it
/// (`build_flat_params_arg_doc`) it simply **overflowed**, printing past the print width with
/// no break candidate left. Prettier does neither: its `allArgsBrokenOut()` drops the whole
/// argument to its own line and the signature then breaks there if it still must. Pinned by
/// `calls/arrow_object_body_own_line_comment_long`.
///
/// ⚠️ **The two states read the two PRINTINGS, and both halves are load-bearing.** The state
/// takes the `expandLastArg` one, whose parameters are flat — without that, `fits()` reaches
/// the signature's first parameter `line` (a plain `group` inherits BREAK mode from the
/// state's own `group_break`, prettier's `fits` rule) and stops there, so the state is
/// selected on a measurement that never saw the signature's width and the parameters shatter
/// in place. The fallback takes the `printedArguments` one, whose parameters can still break
/// once the argument has a line of its own. Handing either state the other's doc reproduces
/// one of the two bugs exactly.
fn build_arrow_gap_break_ladder(
    d: &DocArena,
    opener: ArgOpener,
    head_parts: &[DocId],
    expanded_last_arg_doc: DocId,
    all_args_broken: DocId,
    close: BrokenBodyClose,
) -> DocId {
    opener.ladder(
        d,
        &[
            build_arrow_gap_break_state(d, opener, head_parts, expanded_last_arg_doc, close),
            opener.expand_all_state(d, all_args_broken),
        ],
    )
}

/// The two printings [`build_arrow_gap_break_ladder`]'s states read, for the two
/// **single-argument** sites (the plain call's and `new`'s lone-arrow hug).
///
/// Unlike `build_arrow_hug_arg_docs` this always pays for both, because here the states are
/// told apart for **every** body kind rather than only at an object/array terminal — a block
/// or call body shatters its parameters exactly as an object one does. The object/array body
/// injection is still armed around the pair, so that shape stays linear; the rest costs one
/// extra traversal of the argument, which is what prettier pays unconditionally
/// (`printedArguments` beside `printedExpanded`).
///
/// `inject` is [`ArrowGapBreak::inject`] — the body the gate already built to answer its own
/// width half, handed in rather than rebuilt here.
fn build_arrow_gap_break_arg_docs(
    printer: &Printer<'_>,
    inject: Option<(u32, DocId)>,
    arg: &ast::Expression,
    build: impl Fn() -> DocId,
) -> HugArgDocs {
    let Some(inject) = inject else {
        let one = build_printed_argument_doc(printer, arg, &build);
        return HugArgDocs {
            expanded: one,
            printed: one,
        };
    };
    printer.with_arrow_body_inject(Some(inject), || HugArgDocs {
        printed: build_printed_argument_doc(printer, arg, &build),
        expanded: build_expand_last_arg_doc(printer, &build),
    })
}

/// The `expandLastArg` printing the own-line-post-arrow state reads, for the two
/// **multi-argument** sites — whose `printedArguments` docs already exist from
/// `build_args_split_last`, so only this second one is left to build.
///
/// `inject` is [`prebuild_arrow_gap_break_body`]'s answer, armed by the caller around
/// `build_args_split_last` as well so the body is built once and shared. When it is `None` no
/// prebuild covers the shape, and the caller's single printing is returned instead: the ladder
/// degenerates to one doc rather than paying a 2^depth second build.
fn build_arrow_gap_break_expanded(
    printer: &Printer<'_>,
    inject: Option<(u32, DocId)>,
    printed: DocId,
    build: impl FnOnce() -> DocId,
) -> DocId {
    if inject.is_none() {
        return printed;
    }
    printer.with_arrow_body_inject(inject, || build_expand_last_arg_doc(printer, build))
}

/// The whole gap-break layout for a **lone** argument — the entry point all three
/// single-argument printers take (plain call, `new`, member chain).
///
/// Three near-copies of these four lines, one per printer, is the standing
/// hazard `arg_wrapping/` exists to hold: the three trees answer argument layout separately and
/// drift. They differ only in what a caller genuinely owns — its `opener`, its argument
/// builder, and whether it has a leading run to prepend — so those are the parameters and the
/// rest is stated once.
pub(in crate::printer::calls) fn build_arrow_gap_break_single_arg_doc(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arg: &ast::Expression,
    gap_break: &ArrowGapBreak,
    leading: Option<DocId>,
    build: impl Fn() -> DocId,
) -> DocId {
    let d = printer.d();
    let mut docs = build_arrow_gap_break_arg_docs(printer, gap_break.inject, arg, build);
    // A leading run stands ahead of the pair, so there the argument keeps printing both.
    let pair = leading
        .is_none()
        .then(|| gap_break.build_in_own_pair(printer, arg))
        .flatten();
    let close = match pair {
        Some((expanded, close)) => {
            docs.expanded = expanded;
            close
        }
        None => gap_break.close,
    };
    let docs = docs.with_leading(d, leading);
    build_arrow_gap_break_ladder(d, opener, &[], docs.expanded, docs.printed, close)
}

/// The same layout for the **multi-argument** sites, whose `printedArguments` docs already
/// exist from `build_args_split_last` — so the caller passes them in and only the second
/// printing is built here.
///
/// The head-break bail is prettier's `if (headArgs.some(willBreak)) return allArgsBrokenOut()`,
/// and it belongs here rather than at each caller for the same reason the ladder does: it is
/// one rule about this layout. A caller that already asked it (the plain-call/`new` expand-last
/// path asks it for every arm below this one too) simply gets the same answer twice, which
/// `will_break` is a memoized lookup for.
#[expect(
    clippy::too_many_arguments,
    reason = "the ladder's pieces are each the caller's own; a struct would only rename them"
)]
pub(in crate::printer::calls) fn build_arrow_gap_break_multi_arg_doc(
    printer: &Printer<'_>,
    opener: ArgOpener,
    gap_break: &ArrowGapBreak,
    head_parts: &[DocId],
    printed_last_arg_doc: DocId,
    all_args_broken: DocId,
    last: &ast::Expression,
    build: impl FnOnce() -> DocId,
) -> DocId {
    let d = printer.d();
    if let Some(bail) = opener.expand_all_if_head_breaks(d, head_parts, all_args_broken) {
        return bail;
    }
    // The state reads the `expandLastArg` printing (flat parameters) and the fallback the
    // `printedArguments` one — see [`build_arrow_gap_break_ladder`] for why neither can stand
    // in for the other.
    let (expanded, close) = gap_break
        .build_in_own_pair(printer, last)
        .unwrap_or_else(|| {
            let expanded = build_arrow_gap_break_expanded(
                printer,
                gap_break.inject,
                printed_last_arg_doc,
                build,
            );
            (expanded, gap_break.close)
        });
    build_arrow_gap_break_ladder(d, opener, head_parts, expanded, all_args_broken, close)
}

/// The body an own-line-post-arrow argument can have **pre-built and injected**, so its two
/// printings cost signatures rather than the whole subtree — `None` when no prebuild
/// reproduces what the body's own builder would emit, in which case the caller must fall back
/// to ONE printing (the ladder then degenerates, exactly as
/// `build_arrow_hug_arg_docs` does for the shapes it cannot inject).
///
/// The route is what makes this wider than its siblings: an own-line comment in the `=>`→body
/// gap sends **every** expression body through `build_arrow_body_doc_with_leading`, which
/// consults the injection above any body-kind branch. So the terminal is claimed by whichever
/// prebuild reproduces that branch — the object/array one adds the grammar's parens, the
/// block one is the block builder itself, and a **leftmost-object** expression (an object
/// behind a cast, a member access, …) is built through the same leftmost-pair seam
/// ([`Printer::build_arrow_arg_body_doc`]) the body's own builder asks first. A **ternary**
/// needs no exclusion on this route
/// even though it takes `if_break` layout parens elsewhere — the own-line run that selects
/// this whole state is a forced break, and `build_arrow_body_doc_with_leading`'s conditional
/// arm answers a breaking body with the NO-parens form, which is exactly the bare doc.
///
/// ⚠️ **Cost, not taste.** Without an injection the second printing rebuilds the argument's
/// whole subtree, so a nest of these shapes goes 2^depth — `fanout:audit`'s
/// `ts_nested_arrow_own_line_comment_block` measured 204,783 doc nodes at depth 12 before the
/// block hook existed.
fn prebuild_arrow_gap_break_body(
    printer: &Printer<'_>,
    last_arg: Option<&ast::Expression>,
) -> Option<(u32, DocId)> {
    if let Some(obj) = prebuild_expand_last_obj_array_body(printer, last_arg) {
        return Some(obj);
    }
    let &ast::ExpressionKind::ArrowFunctionExpression(arrow) = &(last_arg?).kind else {
        return None;
    };
    // The TERMINAL arrow's body, for the same reason every other hug question walks there:
    // under `expandLastArg` a curried argument is a plain run of signatures ending in it.
    match &terminal_arrow(printer.view, printer.view.arrow_fn(arrow))
        .0
        .body
    {
        ast::ArrowFunctionBody::BlockStatement(block) => {
            Some((block.span.start, printer.arrow_block_body_doc(block)))
        }
        ast::ArrowFunctionBody::Expression(body) => Some((
            printer.view.expr(*body).span().start,
            build_arrow_body_like_arrow(printer, printer.view.expr(*body)),
        )),
    }
}
