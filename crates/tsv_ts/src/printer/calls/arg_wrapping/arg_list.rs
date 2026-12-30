// Whole argument lists: joined with their comments and blank lines, fully expanded, empty, and the hook-with-deps form.

use super::last_arg::build_printed_argument_doc;
use super::opener::{ArgOpener, wrap_call_with_hard_breaks_paren_line};
use crate::ast;
use crate::printer::calls::arg_comments::{
    any_arg_gap_has_comment_on_page, build_empty_args_parens_doc, emit_first_arg_leading_comments,
    emit_last_arg_trailing_comments,
};
use crate::printer::calls::arg_predicates::is_react_hook_call_with_deps_array;
use crate::printer::{CommentSpacing, Printer};
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Whether the arguments take prettier's React-hook deps-array layout
/// ([`build_hook_deps_args_doc`]) — the SHAPE question
/// ([`crate::printer::calls::arg_predicates::is_react_hook_call_with_deps_array`]) and its comment conjunct.
/// Every call-like printer asks it as its first argument-layout question, since that is
/// where `printCallArguments` asks it: above `anyArgEmptyLine` and above every specialized
/// layout. A question apart from the doc, so a call or `new` builds its opener only on a
/// yes: almost every call declines, and a built opener would sit unrendered in the arena.
///
/// `has_comments` is the caller's whole-argument-window gate, so a comment-free call never
/// pays the per-gap scan. Prettier's `hasComment` also reads a comment DANGLING on an
/// argument — in the callback's empty parameter list or behind it
/// ([`Printer::arrow_holds_dangling_comment`]), or alone in an empty deps array — which no
/// gap between the arguments holds ([`argument_holds_dangling_comment`]).
///
/// `import(…)` cannot use this — its AST carries `source` + `options` rather than a slice —
/// and asks [`crate::printer::calls::arg_predicates::is_hook_callback_with_deps`] with its own two
/// expressions instead.
///
/// Inlined to its argument count, so a call or `new` of any other count pays no call.
#[expect(
    clippy::inline_always,
    reason = "an argument-count test: a call would only wrap it"
)]
#[inline(always)]
pub(in crate::printer::calls) fn takes_hook_deps_layout(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
    paren_open: u32,
    call_end: u32,
    has_comments: bool,
) -> bool {
    matches!(args.len(), 2 | 3)
        && takes_hook_deps_layout_by_arguments(printer, args, paren_open, call_end, has_comments)
}

/// [`takes_hook_deps_layout`] past its argument count.
#[inline(never)]
fn takes_hook_deps_layout_by_arguments(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
    paren_open: u32,
    call_end: u32,
    has_comments: bool,
) -> bool {
    is_react_hook_call_with_deps_array(printer.view, args, || {
        has_comments
            && (any_arg_gap_has_comment_on_page(args, printer, paren_open, call_end)
                || args
                    .iter()
                    .any(|&arg| argument_holds_dangling_comment(printer, printer.view.expr(arg))))
    })
}

/// Whether `arg` holds a comment prettier attaches to it as a DANGLING comment, read **on
/// page**: an arrow's in its empty parameter list or between its signature and `=>`
/// ([`Printer::arrow_holds_dangling_comment`]), an empty array's between its brackets. A
/// comment beside an element is the element's, not the array's.
fn argument_holds_dangling_comment(printer: &Printer<'_>, arg: &ast::Expression) -> bool {
    match arg.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            printer.arrow_holds_dangling_comment(printer.view.arrow_fn(arrow))
        }
        ast::ExpressionKind::ArrayExpression(array) => {
            array.elements.is_empty()
                && printer.has_comments_on_page_between(arg.span.start, arg.span.end)
        }
        _ => false,
    }
}

/// The layout [`takes_hook_deps_layout`] answers for: every argument on the callee's line,
/// joined by `", "`, inside no group of its own — prettier builds literally
/// `["(", …, ", ", …, ")"]` there. Nothing here can break, so the callback's block body and
/// the deps array break on their own groups and the call never wraps around them. `prefix`
/// carries the callee-and-`(` for a call or `new` and the chain's own `(` / `?.(`.
///
/// ⚠️ Call only on a yes: it emits no gap comment, so an unguarded caller would drop one.
pub(in crate::printer::calls) fn build_hook_deps_args_doc(
    printer: &Printer<'_>,
    args: &[ast::ExprId],
    paren_open: u32,
    prefix: DocId,
) -> DocId {
    let d = printer.d();
    let mut parts = DocBuf::new();
    parts.push(prefix);
    for i in 0..args.len() {
        if i > 0 {
            parts.push(d.text(", "));
        }
        parts.push(build_joined_argument_doc(printer, paren_open, args, i));
    }
    parts.push(d.text(")"));
    d.concat(&parts)
}

/// Build argument docs joined with breaks, preserving inter-argument comments.
///
/// Like `join_doc(args, separator)` but handles leading/trailing comments
/// between arguments. Used by expansion paths (all-arrows, function composition)
/// that would otherwise lose comments with simple `join_doc`.
///
/// `join` picks the separator style and says whether the `(`→first-argument gap is this
/// builder's to emit. `paren_close` bounds the
/// LAST argument's trailing gap, and `paren_line` receives the `(`-line comment run (see
/// [`emit_first_arg_leading_comments`]) — a non-empty run obliges the caller to wrap with
/// [`wrap_call_with_hard_breaks_paren_line`].
pub(in crate::printer::calls) fn build_args_joined_with_comments(
    printer: &Printer<'_>,
    arguments: &[ast::ExprId],
    paren_open: u32,
    paren_close: u32,
    join: ArgsJoin,
    paren_line: &mut DocBuf,
) -> DocId {
    let d = printer.d();
    let mut parts = DocBuf::new();
    let use_hardline = join.use_hardline();

    // Leading comments before first arg (e.g., `fn(/* c */ arg)`)
    let first_arg_start = printer.view.expr(arguments[0]).span().start;
    if !matches!(join, ArgsJoin::HardlineLeadingGapEmitted) {
        emit_first_arg_leading_comments(
            printer,
            paren_line,
            &mut parts,
            paren_open,
            first_arg_start,
        );
    }

    let no_comment_sep = if use_hardline {
        d.comma_hardline()
    } else {
        d.comma_line()
    };

    // Whether the gap just closed — between `arguments[i - 1]` and `arguments[i]` — carries an
    // author blank line. Computed once at the bottom of the previous iteration (the no-comment
    // branch below) and reused here, since the top of this iteration and that bottom look at
    // the same gap under the same no-comment guard. Stays `false` for every join but
    // [`ArgsJoin::HardlinePreserveBlanks`].
    let mut prev_gap_has_blank = false;
    for (i, arg) in arguments.iter().enumerate() {
        // The preserved blank is emitted at the TOP of the next iteration, not at the bottom of
        // the previous one, so it lands after the comma rather than before it. Nothing to emit
        // in the gap, but a comment can still physically *be* there — an owned annotation
        // leading this argument. `prev_gap_has_blank` was measured with `blank_scan_end`, so
        // the annotation's own newlines don't read as a blank line yet an authored blank
        // *before* it is kept.
        if prev_gap_has_blank
            && i > 0
            && !printer.has_comments_to_emit_between(
                printer.view.expr(arguments[i - 1]).span().end,
                printer.view.expr(*arg).span().start,
            )
        {
            parts.push(d.literalline());
            parts.push(d.hardline());
        }

        parts.push(build_joined_argument_doc(printer, paren_open, arguments, i));

        if i < arguments.len() - 1 {
            let next_arg_start = printer.view.expr(arguments[i + 1]).span().start;

            if printer.inter_arg_gap_has_comments(printer.view.expr(*arg), next_arg_start) {
                let interior = printer.arg_paren_interior(paren_open, arguments, i);
                let gap = printer.open_inter_arg_gap(
                    &mut parts,
                    printer.view.expr(*arg),
                    interior,
                    next_arg_start,
                );
                // The gap's `forces_expansion` obligation is the callers': the soft-join
                // callers are unreachable when any spread interior forces expansion —
                // their earlier trailing-comment arms, keyed on
                // `any_paren_interior_forces_expansion`, return first — and every
                // other join is hardline.
                debug_assert!(!gap.forces_expansion || use_hardline);
                // A commented gap's blank is comment-aware (routed, so a comment's own
                // newlines don't read as one) and rides here rather than at the next
                // iteration's top, whose guard skips a gap that holds a comment.
                // Behind a spread's stripped-paren interior the run past the `)` follows the
                // interior on lines of its own, where an author blank below it survives in
                // every layout, as it does when the run is a leading one.
                if (join.preserves_blanks() || gap.comments.is_behind_interior())
                    && gap.comments.has_blank_line_in_gap(printer)
                {
                    parts.push(d.literalline());
                }
                // A line comment runs to EOL → hard-break; otherwise honor the caller's style.
                parts.push(if gap.comments.has_trailing_line() || use_hardline {
                    d.hardline()
                } else {
                    d.line()
                });
                // hugging after-comma + own-line comments lead the next arg (`C`).
                gap.comments
                    .emit_leading_comments_inline_aware(&mut parts, printer);
                prev_gap_has_blank = false;
            } else if join.preserves_blanks() {
                // Split from `no_comment_sep`: the comma is emitted now and the break is
                // DEFERRED to the next iteration's top, which owns the blank's own pair.
                parts.push(d.text(","));
                let arg_end = printer.view.expr(*arg).span().end;
                prev_gap_has_blank = printer.arg_gap_holds_blank(
                    printer.view.expr(*arg),
                    printer.blank_scan_end(arg_end, next_arg_start),
                );
                if !prev_gap_has_blank {
                    parts.push(d.hardline());
                }
            } else {
                parts.push(no_comment_sep);
            }
        } else {
            // The LAST argument's gap to `)` is this builder's too — the counterpart to
            // `open_inter_arg_gap` above. These layouts are reached by force-expansion
            // triggers (function composition, the expand-first fallback) that preempt the
            // callers' own comment-aware paths, so nothing else emits it and the loss is
            // total.
            let interior = printer.arg_paren_interior(paren_open, arguments, i);
            emit_last_arg_trailing_comments(
                printer,
                &mut parts,
                printer.view.expr(*arg),
                interior,
                paren_close,
            );
        }
    }

    d.concat(&parts)
}

/// The forced-expansion argument layout the call and `new` hardline arms share (function
/// composition, all-arrows, the expand-first fallback, and every ladder's all-args-broken
/// state): one argument per line with the gap comments preserved, wrapped in the call's
/// hard-broken parens.
pub(in crate::printer::calls) fn build_call_args_expanded(
    printer: &Printer<'_>,
    opener: ArgOpener,
    arguments: &[ast::ExprId],
    paren_open: u32,
    paren_close: u32,
) -> DocId {
    let mut paren_line = DocBuf::new();
    let args = build_args_joined_with_comments(
        printer,
        arguments,
        paren_open,
        paren_close,
        ArgsJoin::Hardline,
        &mut paren_line,
    );
    opener.wrap_hard_broken(printer.d(), &paren_line, args)
}

/// How [`build_args_joined_with_comments`] separates arguments, and who owns the
/// `(`→first-argument gap.
#[derive(Clone, Copy)]
pub(in crate::printer::calls) enum ArgsJoin {
    /// Hardline separators — forced expansion, one argument per line.
    Hardline,
    /// [`Self::Hardline`], but the caller has already emitted the `(`→first-argument gap
    /// itself (the `new` paren-line-prefix path does), so this builder must not print it a
    /// second time. A variant rather than a narrowed `paren_open`, because `paren_open`
    /// also anchors the first argument's FREEZE window: a directive alone on its line
    /// inside an already-emitted gap still freezes the first argument, and passing the
    /// first argument's own start as `paren_open` would leave that window empty.
    HardlineLeadingGapEmitted,
    /// [`Self::Hardline`], but an author blank line in a gap is PRESERVED rather than
    /// collapsed — prettier's `anyArgEmptyLine` layout, reached through
    /// [`build_call_args_with_blank_lines`]. A separate variant rather than a `bool`
    /// parameter because it is the same axis as the other three: how the arguments separate.
    HardlinePreserveBlanks,
    /// Soft-line separators — break only when the enclosing group breaks. A trailing line
    /// comment in a gap still forces a hardline.
    SoftLine,
}

impl ArgsJoin {
    fn use_hardline(self) -> bool {
        !matches!(self, Self::SoftLine)
    }

    /// Whether an author blank line in a gap survives. Only [`Self::HardlinePreserveBlanks`]
    /// keeps it; every other layout is reached by a force-expansion trigger that has no
    /// author blank to preserve in the first place.
    fn preserves_blanks(self) -> bool {
        matches!(self, Self::HardlinePreserveBlanks)
    }
}

/// The doc for argument `i` of a joined-argument layout: the verbatim slice when an
/// own-line format-ignore directive in its gap freezes it (Rule A), else the ordinary
/// argument-context builder — so a binary/logical chain (or conditional) keeps its
/// continuation indent and an assignment gets clarity parens.
///
/// Every layout in this family builds its arguments the same way, expand-first's
/// broken-out fallback included; a plain-builder spelling there was how it and the chain's
/// twin came to disagree on a breaking binary tail's continuation indent.
///
/// Every layout that reaches here is a **broken-out** one — nothing in this family
/// hugs an argument onto the callee's line — so the build goes through
/// [`build_printed_argument_doc`]; a curried chain that skipped the progressive layout
/// here would keep its heads welded to the first one. Rule A still wins inside it:
/// a frozen argument is a verbatim source slice, which no layout context can reach,
/// so the wrapper is inert on that arm.
pub(in crate::printer::calls) fn build_joined_argument_doc(
    printer: &Printer<'_>,
    paren_open: u32,
    args: &[ast::ExprId],
    i: usize,
) -> DocId {
    build_printed_argument_doc(printer, printer.view.expr(args[i]), || {
        printer.build_arg_item_doc(paren_open, args, i)
    })
}

/// Append type arguments (`fn<T>`, `new Foo<K, V>`) to a callee doc, preserving
/// comments in the gap between the callee and `<`.
///
/// Uses `build_name_to_type_params_comments` for safe line comment handling.
pub(in crate::printer::calls) fn append_type_args_with_gap_comments(
    printer: &Printer<'_>,
    callee: DocId,
    callee_end: u32,
    type_arguments: Option<&ast::TSTypeParameterInstantiation>,
) -> DocId {
    let d = printer.d();
    match type_arguments {
        Some(ta) => {
            let ta_doc = printer.build_type_parameter_instantiation_doc(ta);
            match printer.build_name_to_type_params_comments_opt(
                callee_end,
                ta.span.start,
                CommentSpacing::Trailing,
            ) {
                Some(comments_doc) => d.concat(&[callee, comments_doc, ta_doc]),
                None => d.concat(&[callee, ta_doc]),
            }
        }
        None => callee,
    }
}

/// Build the doc for a call/new with no arguments (`fn()`, `new Foo<K, V>()`),
/// preserving dangling comments before the `(` and inside the empty parens.
///
/// `after_type_args` is the position after the type arguments (or the callee
/// when there are none); the actual `(` is located to separate pre-paren
/// comments from inside-paren comments, e.g. `fn<string> /* c */()`. `optional`
/// fuses `?.` into the list's opening (`call /* c */?.()`), so a gap comment
/// stays before it — the same `?.(` prefix the member-chain path passes.
pub(in crate::printer::calls) fn build_empty_args_doc(
    printer: &Printer<'_>,
    callee: DocId,
    after_type_args: u32,
    paren_close: u32,
    optional: bool,
) -> DocId {
    let d = printer.d();
    let prefix = if optional { d.text("?.(") } else { d.text("(") };
    d.concat(&[
        callee,
        build_empty_args_parens_doc(printer, after_type_args, paren_close, prefix),
    ])
}

/// Build a call/new whose arguments have blank lines between them (hardline expansion,
/// preserving at most one blank line per gap): `callee(\n\targ1,\n\n\targ2\n)` — prettier's
/// `allArgsBrokenOut()` under `anyArgEmptyLine`.
///
/// The exact shape of [`build_call_args_expanded`], differing only in the two arguments that
/// say so: [`ArgsJoin::HardlinePreserveBlanks`] instead of [`ArgsJoin::Hardline`]. It was a
/// hand-rolled second copy of [`build_args_joined_with_comments`]'s per-argument loop until
/// the blank seams moved into that loop — which is where they belong, because the loop owns
/// all four gap questions (the `(`→first-argument run, each inter-argument gap's comments,
/// that gap's blank, and the last argument's run to `)`), and a second copy meant each new
/// answer had to be written twice or silently diverge. It still owns the WRAP for its own
/// reason: the `(`-line comment run must not escape as an out-param a caller could forget to
/// inject.
///
/// Both edge gaps are the shared loop's — emitted there or DROPPED, the hazard-4 shape in
/// docs/comments.md. Reachable from the `new` cascade, whose comment paths do not preempt
/// this one the way the plain call's do; `blanks:audit` found the `(`→first-argument half by
/// injecting a blank line beside a leading comment.
pub(in crate::printer::calls) fn build_call_args_with_blank_lines(
    printer: &Printer<'_>,
    callee: DocId,
    args: &[ast::ExprId],
    paren_open: u32,
    paren_close: u32,
) -> DocId {
    let mut paren_line = DocBuf::new();
    let args_doc = build_args_joined_with_comments(
        printer,
        args,
        paren_open,
        paren_close,
        ArgsJoin::HardlinePreserveBlanks,
        &mut paren_line,
    );
    wrap_call_with_hard_breaks_paren_line(printer.d(), callee, &paren_line, args_doc)
}
