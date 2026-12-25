// States that drop an arrow's body to its own line, and where the call's `)` goes after it.

use super::arrow_sig::{
    build_hugged_arrow_sig_doc, prepend_arrow_body_comments, prepend_hugged_arrow_body_comments,
};
use super::opener::ArgOpener;
use crate::ast;
use crate::printer::Printer;
use crate::printer::calls::arg_predicates::arrow_body_has_leading_own_line_comment;
use tsv_lang::doc::arena::{DocArena, DocId};

/// Build the "break body" state for expand-last-arg with an expression arrow.
///
/// Layout: `opener + head_parts + sig => \n  body\n)` — the head arguments stay inline and
/// only the last argument's body breaks after its `=>`.
///
/// `conditional_body` keeps the space after `=>` that a ternary body's break leaves at the
/// line end, which the renderer trims but a `fits` measurement counts: prettier prints such a
/// body as `" ", group([ifBreak("", "("), indent([softline, body]), …])`
/// (`printArrowFunctionBody`'s `shouldAddParensIfNotBreak` arm), so a `…, (a) =>` line of
/// exactly the print width does not fit there. Every other body breaks with no space
/// (`indent([line, body])`).
///
/// `close` is where the call's `)` goes ([`BrokenBodyClose`]).
#[inline]
fn build_break_body_state(
    d: &DocArena,
    opener: ArgOpener,
    head_parts: &[DocId],
    sig_doc: DocId,
    body_doc: DocId,
    conditional_body: bool,
    close: BrokenBodyClose,
) -> DocId {
    d.concat(&[
        opener.open,
        d.concat(head_parts),
        close.pair_open(d),
        sig_doc,
        d.text(arrow_before_broken_body(conditional_body)),
        d.indent_hardline(body_doc),
        close.doc(d),
    ])
}

/// Where the call's `)` goes when its last argument, an arrow, breaks its body below the
/// `=>`: on a line of its own, or glued to the body's last line.
///
/// Prettier's `printArrowFunctionBody` ends an `expandLastArg` arrow's broken body with a
/// `softline` that drops the `)` to its own line — only when the arrow carries no comment
/// (`!hasComment(node)`). The comments it can carry there are its dangling ones
/// ([`Printer::arrow_holds_dangling_comment`]), so `fn(a, () /* c */ =>⏎\tb());` keeps the
/// `)` on the body's line.
///
/// A pair a comma-list region keeps around the arrow ([`Self::around`]) closes at the same
/// place, ahead of the call's `)` (`fn(a < b, (() =>⏎\tc > d ? e : f⏎));`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::printer::calls) struct BrokenBodyClose {
    /// Whether the `)` takes a line of its own (`⏎)`) or follows the body (`b())`).
    own_line: bool,
    /// Whether the arrow prints inside a pair of its own, which the state prints with it.
    pair: bool,
}

impl BrokenBodyClose {
    /// The close for the last argument `arrow`.
    pub(in crate::printer::calls) fn of(
        printer: &Printer<'_>,
        arrow: &ast::ArrowFunctionExpression,
    ) -> Self {
        Self {
            own_line: !printer.arrow_holds_dangling_comment(arrow),
            pair: false,
        }
    }

    /// This close for a state that prints the argument `arg` from its signature and body
    /// rather than whole, so that the pair a region keeps around it is the state's to print.
    pub(in crate::printer::calls) fn around(
        self,
        printer: &Printer<'_>,
        arg: &ast::Expression,
    ) -> Self {
        Self {
            pair: printer.relational_sibling_pair_is_kept(arg),
            ..self
        }
    }

    /// The `(` of the argument's own pair, ahead of its signature.
    pub(super) fn pair_open(self, d: &DocArena) -> DocId {
        if self.pair { d.text("(") } else { d.empty() }
    }

    pub(super) fn doc(self, d: &DocArena) -> DocId {
        let close = d.text(if self.pair { "))" } else { ")" });
        if self.own_line {
            d.concat(&[d.hardline(), close])
        } else {
            close
        }
    }
}

/// Whether the last argument `last` is an arrow whose empty parameter list holds a comment
/// ([`Printer::arrow_empty_params_enclose_comments`]), the head of a curried chain included,
/// or a function expression whose empty parameter list holds one (`function (/* c */) {`) —
/// the one signature the hug prints breakable, so it takes `ArgOpener::inline_hug_or_expand_all`.
///
/// `printFunctionParameters` returns such a list ahead of its `removeLines`, so prettier's
/// `group(lastArg, { shouldBreak: true })` state is measured only to that list's opening
/// softline and hugs whenever `fn(a, (` fits, the list breaking open around its comment
/// (`fn(a, (⏎\t/* c */⏎) => {`). The inline state measures the whole signature flat and so
/// breaks every argument out where prettier hugs. A curried chain hugs in its `lastArg`
/// printing (`fn(a, (⏎\t/* c */⏎) => (b) => {`). Shared by the plain-call / `new` arm
/// (`try_expand_last_arg`) and the member chain's (`build_chain_args_multi`).
pub(in crate::printer::calls) fn last_arg_empty_params_hold_comment_hug(
    printer: &Printer<'_>,
    last: &ast::Expression,
) -> bool {
    let arrow = match last.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => printer.view.arrow_fn(arrow),
        ast::ExpressionKind::FunctionExpression(func) => {
            let func = printer.view.fn_expr(func);
            return func.params.is_empty()
                && printer
                    .find_closing_paren(func.params_start, func.body.span.start)
                    .is_some_and(|after_paren| {
                        printer.has_comments_on_page_between(func.params_start, after_paren - 1)
                    });
        }
        _ => return false,
    };
    printer.arrow_empty_params_enclose_comments(arrow)
}

/// The `=>` an arrow argument prints ahead of a body that breaks onto the next line: with the
/// trailing space for a ternary body ([`build_break_body_state`]), which the renderer trims at
/// the break but a `fits` measurement of the `=>` line counts.
#[inline]
const fn arrow_before_broken_body(conditional_body: bool) -> &'static str {
    if conditional_body { " => " } else { " =>" }
}

/// The expand-last ladder for a last argument that is an expression arrow whose body BREAKS
/// after the `=>` — a call (through a trailing `!`) or a ternary: inline → break body →
/// expand all (`fn({ a: 1 }, (x) =>⏎\tcall(x, …)⏎)`).
///
/// One body for the plain-call / `new` printer and the member-chain one, which had drifted
/// into two copies of the same ladder. The pieces a caller genuinely owns are its `opener`,
/// its already-built signature and body docs, and the two argument docs the states read; the
/// rest is stated once.
///
/// The flat state is dropped when the last argument's own doc will break — prettier's rule,
/// and not an optimization: `fits()` would select it (its first line is short) but it prints
/// the wrong closing brackets (`}));` instead of `}),⏎)`).
///
/// `sig_doc` is [`build_hugged_arrow_sig_doc`]'s: `None` for a signature that refuses the
/// hug, which leaves only the all-broken-out state, prettier's `ArgExpansionBailout`.
/// `conditional_body` is whether the body is a ternary and `close` where the call's `)` goes
/// ([`build_break_body_state`]).
#[expect(
    clippy::too_many_arguments,
    reason = "the ladder's pieces are each the caller's own; a struct would only rename them"
)]
pub(in crate::printer::calls) fn build_break_body_ladder(
    d: &DocArena,
    opener: ArgOpener,
    head_parts: &[DocId],
    sig_doc: Option<DocId>,
    body_doc: DocId,
    conditional_body: bool,
    close: BrokenBodyClose,
    last_arg_doc: DocId,
    all_args_broken: DocId,
) -> DocId {
    let Some(sig_doc) = sig_doc else {
        return opener.expand_all(d, all_args_broken);
    };
    let state_expand_all = opener.expand_all_state(d, all_args_broken);
    if d.will_break(last_arg_doc) {
        // A break the body does not carry is the signature's own — a comment in an empty
        // parameter list, the one forced break a hugged signature keeps
        // ([`build_arrow_sig_doc`]). Prettier hugs the argument broken open
        // (`group(lastArg, { shouldBreak: true })`), so the comment keeps its line and the
        // body decides its own break below it; the break-body state would force one.
        let state_hug = if d.will_break(body_doc) {
            build_break_body_state(
                d,
                opener,
                head_parts,
                sig_doc,
                body_doc,
                conditional_body,
                close,
            )
        } else {
            opener.hug(d, head_parts, last_arg_doc)
        };
        return opener.ladder(d, &[state_hug, state_expand_all]);
    }
    let state_break_body = build_break_body_state(
        d,
        opener,
        head_parts,
        sig_doc,
        body_doc,
        conditional_body,
        close,
    );
    opener.ladder(
        d,
        &[
            opener.inline(d, head_parts, last_arg_doc),
            state_break_body,
            state_expand_all,
        ],
    )
}

/// The three-state ladder a **lone** arrow argument with a TERNARY body selects among:
/// flat with the grammar-clarifying parens (`map((x) => (x ? y : z))`), the body broken after
/// `=>` with the parens dropped, then the argument on its own line, printed whole as
/// prettier's broken-out argument prints it (`map(⏎\t(x) => (x ? y : z)⏎)`, the parameters
/// breaking first when the `=>` line overflows: `(⏎\t\tx…⏎\t) => (x ? y : z)`). The break
/// state's `=>` line is measured with the space a ternary body leaves where prettier leaves
/// one (`flat_pair`, below; [`arrow_before_broken_body`]), so a `map((x) =>` line of exactly
/// the print width breaks the argument out as prettier does.
///
/// The third parallel copy of this sat one per printer. What a caller owns is its `opener`,
/// its signature and body docs, and `printed`, the whole argument as its argument builder
/// prints it. A forced break in the BODY drops the flat state: `fits()` would otherwise pick
/// it on a truncated measurement and then print the parens around an already-broken body.
///
/// The question is asked of the body, never the whole arrow: a break the signature carries is
/// not one the break state answers. Read off the whole arrow it selected the break state on a
/// break the state then collapsed, and the collapsed output took the flat state on the next
/// pass. Every caller refuses a signature that will break ([`arrow_signature_refuses_hug`](crate::printer::expressions::functions::arrow_signature_refuses_hug)),
/// so the call breaks every argument out with the argument printed whole — all but the one
/// break a hugged signature keeps, a comment in an empty parameter list
/// ([`build_arrow_sig_doc`](super::arrow_sig::build_arrow_sig_doc)), which the flat state prints on its own line as prettier's hug
/// does (`fn((⏎\t// c⏎) => (a ? b : c))`).
///
/// `flat_pair` is whether the flat state takes those parens — and whether the break state's
/// `=>` line counts the space prettier leaves before them: not for a body whose leftmost token
/// takes its own pair (`({}).x ? b : c`,
/// [`has_leftmost_arrow_body_parens`](crate::printer::expressions::functions::has_leftmost_arrow_body_parens))
/// or one a comma-list region leaves bare ([`Printer::arrow_body_takes_ternary_pair`]). Nor
/// is the space counted when a comment in the `=>`→body gap ends its line
/// ([`arrow_body_has_leading_own_line_comment`]): prettier then breaks the body below `=>`
/// with none.
pub(in crate::printer::calls) fn build_ternary_arrow_hug_ladder(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arrow: &ast::ArrowFunctionExpression,
    body_expr: &ast::Expression,
    sig_doc: DocId,
    body_doc: DocId,
    printed: impl FnOnce() -> DocId,
) -> DocId {
    let d = printer.d();
    let flat_pair = printer.arrow_body_takes_ternary_pair(body_expr);
    let prefix = opener.open;
    let body_start = body_expr.span().start;
    // All broken: the argument drops to its own line, printed WHOLE as prettier's
    // broken-out argument prints it (`printedArguments`) — its own printer decides whether
    // the parameters break, whether the body stays on the `=>` line in its parens or breaks
    // below it, and where a comment run in the `=>`→body gap goes. The state an enclosing
    // break mode falls through to. The body is the one already built for the states above,
    // INJECTED into the whole-arrow build rather than built again
    // ([`Printer::with_arrow_body_inject`], as [`build_arrow_call_body_states`] does): a
    // ternary branch holding another lone ternary-body arrow argument would otherwise build
    // its body twice per level, O(2^depth).
    let whole = printer.with_arrow_body_inject(Some((body_start, body_doc)), printed);
    let state_all_broken = d.concat(&[
        prefix,
        d.indent(d.concat(&[d.hardline(), whole])),
        d.hardline(),
        d.text(")"),
    ]);
    // The `=>`→body gap's comments, composed per state: glued where the body stays on the
    // `=>` line, a run the author broke after keeping its line where the body sits below
    // ([`prepend_arrow_body_comments`]).
    let body_below = prepend_arrow_body_comments(printer, arrow, body_start, body_doc);
    let body_doc = prepend_hugged_arrow_body_comments(printer, arrow, body_start, body_doc);
    // The arrow with its body broken after `=>`, whose measured `=>` line keeps the space a
    // ternary body's break leaves ([`arrow_before_broken_body`]).
    let arrow_before = arrow_before_broken_body(
        flat_pair && !arrow_body_has_leading_own_line_comment(printer, arrow, body_expr),
    );
    let arrow_broken = d.concat(&[sig_doc, d.text(arrow_before), d.indent_hardline(body_below)]);
    // Break: the hardline breaks after `=>`, and `)` drops to its own line unless the arrow
    // holds a dangling comment ([`BrokenBodyClose`]). No trailing comma (trailingComma: 'none').
    let state_break = d.concat(&[
        prefix,
        arrow_broken,
        BrokenBodyClose::of(printer, arrow).doc(d),
    ]);
    if d.will_break(body_doc) {
        // No flat state, but the break state still falls through to the argument on its own
        // line: a `callee((sig) =>` line too wide to hug breaks the argument out, as prettier's
        // `conditionalGroup` does past its hugged state.
        return opener.ladder(d, &[state_break, state_all_broken]);
    }
    // The arrow on one line: the parens the grammar wants around a ternary body.
    let arrow_flat = if flat_pair {
        d.concat(&[sig_doc, d.text(" => ("), body_doc, d.text(")")])
    } else {
        d.concat(&[sig_doc, d.text(" => "), body_doc])
    };
    // Flat: the arrow, then the call's own `)`.
    let state_flat = d.concat(&[prefix, arrow_flat, d.text(")")]);
    opener.ladder(d, &[state_flat, state_break, state_all_broken])
}

/// The ladder for a **lone** arrow argument whose expression body is a call (through a
/// trailing `!`): the plain-call and `new` spellings of the member chain's call-body arm.
///
/// Prettier's expand-last ladder for one argument: flat, the signature hugged with the body
/// broken after `=>` (`callee((sig) =>⏎\tbody⏎)`), then `allArgsBrokenOut()` — the argument
/// on its own line, which is what a signature too wide for the `callee(` line falls through
/// to. One ladder with the call's other expand-last spellings ([`build_break_body_ladder`]),
/// which also drops the flat state when the argument will break.
///
/// Two printings, as prettier's: the hug states reassemble the signature and the body, and
/// the broken-out state prints the whole argument. The body is built ONCE and injected into
/// the whole-argument build ([`prebuild_expand_last_break_body`](super::callback_body::prebuild_expand_last_break_body)): building it in both
/// recursed into itself for a call-bodied arrow whose body is another such call
/// (`a(x => b(y => …))`), making the doc-node count O(2^depth). A commented argument is
/// injected too — one comment in the innermost body puts every enclosing argument's span on
/// page, so skipping it there rebuilt every level twice; the comment positions that need a
/// different composition never reach this arm (`arrow_hug_refused_by_comments`).
///
/// `body_reuse` is that prebuild, which the caller takes as the last test of its gate — the
/// prebuild takes every call body, so it never declines there. `printed`
/// builds the whole argument as the caller's argument builder prints it.
pub(in crate::printer::calls) fn build_arrow_call_body_states(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arg: &ast::Expression,
    arrow: &ast::ArrowFunctionExpression,
    body_expr: &ast::Expression,
    body_reuse: (u32, DocId),
    printed: impl FnOnce() -> DocId,
) -> DocId {
    let d = printer.d();
    let arrow_doc = printer.with_arrow_body_inject(Some(body_reuse), printed);
    let (_, body_doc) = body_reuse;
    let body_doc = prepend_arrow_body_comments(printer, arrow, body_expr.span().start, body_doc);
    let sig_doc = build_hugged_arrow_sig_doc(printer, arrow, arg.span);
    build_break_body_ladder(
        d,
        opener,
        &[],
        sig_doc,
        body_doc,
        false,
        BrokenBodyClose::of(printer, arrow),
        arrow_doc,
        arrow_doc,
    )
}
