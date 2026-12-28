// Import expression and meta property printing
//
// Handles:
// - Dynamic import: `import('module')`, `import('module', options)`
// - Meta properties: `import.meta`, `new.target`

use super::super::Printer;
use super::super::comments::ParenLeadingValue;
use super::arg_comments::{ArgBlankScan, PartitionedComments, should_force_expansion_for_comments};
use super::arg_predicates::{is_expandable_object, is_hook_callback_with_deps};
use super::arg_wrapping::try_hug_multiline_template_arg;
use crate::ast;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::{DocArena, DocId};

/// The HEAD of a (possibly phased) dynamic import — `import` plus the phase (`.source` /
/// `.defer`) when there is one, everything before the `(` — plus the offset where the
/// caller's leading-comment scan must begin.
///
/// The `(` is the layout's, not the head's: it is what a call and a `new` hand their own
/// argument builders as the callee, so the multiline-template hug — the one layout here
/// that owns its `(` — can take the same shared builder they do.
///
/// A phased import is a dotted pair (`import` `.` `source`), so both gaps around its dot
/// are positions an author can comment in; the shared printer emits them. Baking the
/// pair into one fixed text (`"import.source("`) scans neither and drops what's there.
///
/// The returned offset is the **head's end** — just past `import`, or past the phase
/// word — deliberately *before* the `(` rather than after it. The caller scans from
/// there to the first argument, so that one range covers both the head→`(` gap and the
/// `(`→argument gap, and every comment in the opening reaches the caller's emitter
/// exactly as before. `span.start + import_open(phase).len()` could not: it assumes the
/// opening is contiguous, so a comment inside it shifts the real `(` past that offset
/// and the scan starts mid-comment, missing it. That was the drop.
fn build_import_head_doc(
    printer: &Printer<'_>,
    import_expr: &ast::ImportExpression,
    import_expr_span: Span,
) -> (DocId, u32) {
    let d = printer.d();
    let start = import_expr_span.start;
    let import_end = start + "import".len() as u32;
    // Bounds every scan below: the first argument is the next real token, and no `(` or
    // phase word of this import's own lies past it.
    let source_start = printer.view.expr(import_expr.source).span().start;

    // The head (`import`, plus `.source` / `.defer`) and where it ends in source.
    let (head, head_end) = match import_expr.phase.map(ast::ImportPhase::as_str) {
        None => (d.text("import"), import_end),
        Some(word) => match printer.find_keyword_in_range(import_end, source_start, word) {
            Some(word_start) => (
                printer.build_dotted_pair_doc(
                    d.text("import"),
                    d.text(word),
                    import_end,
                    word_start,
                ),
                word_start + word.len() as u32,
            ),
            None => {
                // Only reachable on a synthetic span: the parser set the phase by
                // reading this very word out of the source.
                debug_assert!(
                    false,
                    "phased import has no `{word}` in source[{import_end}..{source_start}]"
                );
                (d.text("import"), import_end)
            }
        },
    };

    (head, head_end)
}

/// The import-argument shell, in whichever of its two shapes the layout calls for: the
/// forced-multiline one (`<open>` + the `(`-line run + hardline-indented `inner` +
/// hardline + `)`) whenever a line comment, an own-line comment or an author blank forces
/// the parens open, else the breakable group (`<open>` + softline-indented `inner` +
/// softline + `)`) that stays inline when it fits.
///
/// One function rather than two because the shape and the `(`-line run are the same fact:
/// a run pulled onto the `(` line can only be emitted where the shell is already committed
/// to breaking ([`Printer::build_paren_leading_value_doc`] reports the pull *as* a forced
/// break), and a `//` in it would swallow the arguments anywhere else. Stating that as
/// `force_break || !paren_line.is_empty()` **enforces** it; the two-function form could
/// only assert it, and a `debug_assert` that elides in release turns a broken invariant
/// into a silently DROPPED comment.
fn wrap_import_args(
    d: &DocArena,
    open: DocId,
    paren_line: &[DocId],
    inner: DocId,
    force_break: bool,
) -> DocId {
    if force_break || !paren_line.is_empty() {
        d.concat(&[
            open,
            d.concat(paren_line),
            d.indent_hardline(inner),
            d.hardline(),
            d.text(")"),
        ])
    } else {
        d.group(d.concat(&[open, d.indent_softline(inner), d.softline(), d.text(")")]))
    }
}

/// An import call's **options** argument — its already-built doc plus the source bounds
/// the two comment gaps around it are measured from.
///
/// A struct rather than a tuple because both consumers of
/// [`build_import_args_comment_layout`] hand it three values that are trivially
/// swappable at a call site (`start`/`end` are both `u32`).
#[derive(Clone, Copy)]
pub(in crate::printer) struct ImportOptionsArg {
    pub doc: DocId,
    pub start: u32,
    pub end: u32,
    /// Where the scan for the author's blank behind the specifier starts
    /// ([`Printer::arg_blank_scan`]).
    pub blank_scan: ArgBlankScan,
}

/// The `import(…)` argument body for every input the plain layouts cannot print — a
/// comment in any of the three gaps the arguments open (`(`→specifier,
/// specifier→options, last argument→`)`) or an author blank line between the two
/// arguments — and `None` when the region holds neither, leaving the caller its own
/// layout.
///
/// ⚠️ **Shared by the dynamic-import EXPRESSION and the TS import TYPE**
/// ([`build_import_expression_doc`], [`Printer::build_import_type_call_doc`]). The two
/// constructs are the same `import(<specifier>[, <options>])` shape and prettier answers
/// every gap in them identically — including at the width boundary, where a trailing
/// comment breaks the parens in both while a bare over-width specifier hangs off the `=`
/// in both. Stating the rule once is what keeps them in step: the type-level printer
/// began as a stripped-down mirror of this one and silently DROPPED every own-line
/// comment before `)`, every comment in the options gaps, and the author blank between
/// the arguments — content loss no gate could see, because the type-level shapes had no
/// fixture and the corpus has no import type carrying a comment.
///
/// What stays with each caller is only what genuinely differs: the `open` doc (the
/// expression's phase-aware `import.source(` head vs the type's fixed `import(`), each
/// argument's own doc, and the **clean-region** layout — the expression's expand-last-arg
/// conditional group, the type's flat concat.
pub(in crate::printer) fn build_import_args_comment_layout(
    printer: &Printer<'_>,
    open: DocId,
    source: &ParenLeadingValue,
    source_end: u32,
    options: Option<ImportOptionsArg>,
    paren_close: u32,
) -> Option<DocId> {
    let d = printer.d();
    // The `(`→specifier gap's three answers travel together — the run the `(` line keeps,
    // the specifier with the rest of its leading run, and the break that run reports —
    // because one call produced all three and no caller can supply them separately.
    let (paren_line, source_doc, leading_forces_break) = (
        source.paren_line.as_slice(),
        source.value,
        source.forces_break,
    );

    let Some(options) = options else {
        // Sole argument: everything between it and `)` is its trailing region.
        if printer.has_comments_to_emit_between(source_end, paren_close) {
            // A last-item→`)` gap, comma or not: the claim is the source reading
            // (`for_closer_gap`). The delimiter reading is blind to every byte no argument
            // span covers, and a preceding comment's `*/` is one — so a comment the author
            // glued behind it read as own-line and dangled below the argument, splitting a
            // pair written as one (`docs/comments.md` §Own-line-ness is a SOURCE question).
            let pc = PartitionedComments::for_closer_gap(printer, source_end, paren_close);

            // Trailing region after the arg: same-line block/line comments inline, then
            // own-line comments each on their own line (dangling — import takes no
            // trailing comma). Without the dangling pass, own-line comments are dropped.
            let mut parts = smallvec![source_doc];
            pc.emit_last_arg_comments(&mut parts, printer);
            let inner = d.concat(&parts);

            // A line comment (runs to EOL), any own-line comment, or an own-line leading
            // comment before the source forces the multiline layout; a lone same-line
            // block stays inline and breaks only on width. (variable.rs special-cases
            // the assignment break.)
            return Some(wrap_import_args(
                d,
                open,
                paren_line,
                inner,
                pc.forces_closer_break() || leading_forces_break,
            ));
        }

        // Own-line leading comment: force hardline layout to preserve comment position.
        // Prettier's printLeadingComment() keeps own-line comments on their own line.
        return leading_forces_break
            .then(|| wrap_import_args(d, open, paren_line, source_doc, true));
    };

    let has_inter_comments = printer.has_comments_on_page_between(source_end, options.start);
    let has_trailing_comments = printer.has_comments_to_emit_between(options.end, paren_close);
    // A blank line in the source→options gap (with no comment there) is preserved like
    // every other argument gap; the comment case re-derives it comment-aware below.
    let inter_blank_no_comments =
        !has_inter_comments && printer.blank_follows_arg(options.blank_scan, options.start);

    // All comment cases — plus a blank-line gap — share one layout: a comment in the
    // inter-argument gap (source→options), which the plain layouts never examine and
    // would otherwise drop (content loss); a trailing comment after options; or an
    // own-line comment before the source (`leading_forces_break`). Route both gaps
    // through the unified argument-comment helpers, so the respect-the-newline rule (a
    // hugging block leads the next arg; a stranded block stays on the comma line) is
    // inherited rather than re-implemented, and bypass the caller's expand-last-arg
    // conditional group — matching prettier disabling shouldExpandLastArg whenever an
    // argument carries a comment.
    if !(leading_forces_break
        || has_inter_comments
        || has_trailing_comments
        || inter_blank_no_comments)
    {
        return None;
    }

    let mut inter = PartitionedComments::for_routed_arg_gap(printer, source_end, options.start);
    inter.blank_scan = options.blank_scan;

    // Source arg + comma: before-comma blocks trail the source; stranded after-comma
    // blocks and line comments follow the comma.
    let mut head = smallvec![source_doc];
    inter.emit_trailing_comments_around_comma(&mut head, printer);

    // Blank line in the gap, comment-aware once routed (so a comment's own newlines
    // don't read as a blank line).
    let inter_blank =
        inter_blank_no_comments || (has_inter_comments && inter.has_blank_line_in_gap(printer));

    // Leading comments (own-line + hugged after-comma) lead the options arg; its
    // trailing region follows: same-line block/line comments inline, then own-line
    // comments each on their own line (dangling — import takes no trailing comma).
    let mut tail = DocBuf::new();
    inter.emit_leading_comments_inline_aware(&mut tail, printer);
    tail.push(options.doc);
    // The options argument's gap holds the list's own comma, so it takes the item
    // reading like every other last-argument gap (`emit_last_arg_trailing_comments`).
    let trailing = PartitionedComments::for_closer_gap(printer, options.end, paren_close);
    trailing.emit_last_arg_comments(&mut tail, printer);

    // A line comment (runs to EOL), an own-line comment (leading before source, in
    // the gap, or dangling after options), or a blank line forces the multiline
    // layout; inline blocks (hugging / before-comma / same-line trailing) leave the
    // group free to stay inline and break only on width.
    let force_break = leading_forces_break
        || inter_blank
        || trailing.forces_closer_break()
        || should_force_expansion_for_comments(printer, source_end, options.start);

    // The source→options separator: a blank line when the author left one (a blank
    // line always forces the break), else a hardline when broken, else a soft `line`.
    let sep = if inter_blank {
        d.concat(&[d.literalline(), d.hardline()])
    } else if force_break {
        d.hardline()
    } else {
        d.line()
    };

    let body = d.concat(&[d.concat(&head), sep, d.concat(&tail)]);
    Some(wrap_import_args(d, open, paren_line, body, force_break))
}

/// Build a Doc for a dynamic import expression: `import('module')` or `import('module', options)`
///
/// Uses "expand last arg" pattern when options is an object:
/// - First arg stays on same line as `import(`
/// - Only the options object expands with its properties indented
pub(super) fn build_import_expression_doc(
    printer: &Printer<'_>,
    import_expr: &ast::ImportExpression,
    span: Span,
) -> DocId {
    let d = printer.d();

    // The head — `import` plus any phase (`.source` / `.defer`) — built once and threaded
    // into every wrapper below with the `(` appended. It also reports where the
    // leading-comment scan starts: the head's end, so the scan spans the `(` and catches a
    // comment on either side of it (`import /* c */ ('m')`, `import(/* @vite-ignore */ m)`).
    // Own-line comments force the parens to break; `leading_forces_break` drives that below.
    let (head, leading_scan_start) = build_import_head_doc(printer, import_expr, span);

    // The head→`(` gap's pre-paren half ([`super::CalleeGap::paren_split`]) — a `//` written
    // there trails the head and the whole argument list hangs under it, exactly as at a call
    // and a `new`. This is where `import()` STOPS matching prettier: prettier attaches such a
    // comment to the following node — `import` has no preceding node for it to trail — and
    // relocates it inside the parens. tsv answers the gap by POSITION at all three keywords
    // instead, which is the point (`docs/conformance_prettier_ts_comments.md` §Comment
    // relocation, the callee→`(` entries).
    if let Some((split_start, paren)) = super::paren_split_for_outlined(
        printer,
        leading_scan_start,
        std::slice::from_ref(&import_expr.source),
    ) {
        // The argument side opens AT the `(`, so its scans no longer see the half the head
        // has taken.
        let args = build_import_args_doc(printer, import_expr, span, d.empty(), paren);
        return super::hang_args_under_split(printer, head, (split_start, paren), args);
    }
    build_import_args_doc(printer, import_expr, span, head, leading_scan_start)
}

/// The argument half of [`build_import_expression_doc`] — `head` is what it hangs off, an
/// empty doc when the head→`(` gap's pre-paren half has taken it.
fn build_import_args_doc(
    printer: &Printer<'_>,
    import_expr: &ast::ImportExpression,
    span: Span,
    head: DocId,
    leading_scan_start: u32,
) -> DocId {
    let source = printer.view.expr(import_expr.source);
    let d = printer.d();
    let source_start = source.span().start;

    // Single multiline-template specifier on the `(` line — hug it, through the same
    // builder the plain call, `new` and the member chain take. Prettier reaches it the same
    // way: `isTemplateLiteralSingleArg` is asked at the top of `printCallExpression`, whose
    // node list has `ImportExpression` in it, so the rule is one rule across all four
    // spellings rather than a call-only special case. `options.is_none()` is this node's
    // spelling of the shared `args.len() == 1` — an import's arguments are two named fields,
    // not a slice.
    if import_expr.options.is_none()
        && let Some(doc) = try_hug_multiline_template_arg(
            printer,
            head,
            std::slice::from_ref(&import_expr.source),
            leading_scan_start,
            span.end,
        )
    {
        return doc;
    }

    let open = d.concat(&[head, d.text("(")]);

    // The two arguments are a comma list like a call's, so the list owner's authored-pair
    // rule reaches them too ([`Printer::mark_relational_sibling_authored_pairs`]): where
    // the source holds a `<` and the options a closer, each keeps its pair. Marked ahead of
    // either argument's build, as every list owner marks.
    printer.mark_relational_sibling_authored_pairs(
        [Some(import_expr.source), import_expr.options].into_iter(),
    );

    // Rule A over the two arguments: `import()`'s source and options are an argument list
    // like any other, so an own-line directive in the head→source gap (which spans the
    // `(`, matching the leading-comment scan above it) or in the source→options gap
    // freezes the argument that follows it. The two items are named fields rather than a
    // slice, so each asks the seam with its own gap anchor, `gap_start`.
    //
    // Parenthesize an `in` argument inside a for-header init (`for (a = import(m,
    // (b in c));…)`); a no-op elsewhere. Dynamic-import args are hand-rolled here
    // rather than routed through `needs_parens(Argument)`, so apply the rule directly —
    // and the kept comparison pair beside it. The frozen arm asks `needs_parens(Argument)`,
    // which answers both. One builder for the two arguments, so neither can miss a pair the
    // other takes.
    let build_arg_doc = |gap_start: u32, arg: &ast::Expression| {
        if let Some(frozen) = printer.gap_frozen_span(gap_start, arg.span()) {
            return printer.build_frozen_arg_doc(arg, frozen);
        }
        printer.build_in_relational_sibling_pair(arg, || {
            printer.wrap_for_init_in(arg, printer.build_expression_doc_claiming_outermost(arg))
        })
    };
    let raw_source_doc = build_arg_doc(leading_scan_start, source);
    // The `(`→specifier gap splits three ways: the run the `(` line keeps, the run that
    // leads the specifier, and whether the parens must open.
    let leading =
        printer.build_paren_leading_value_doc(leading_scan_start, source_start, raw_source_doc);
    let source_doc = leading.value;

    let source_end = source.span().end;
    let paren_close = span.end;

    let options_arg = import_expr.options.map(|options| {
        let options = printer.view.expr(options);
        ImportOptionsArg {
            doc: build_arg_doc(source_end, options),
            start: options.span().start,
            end: options.span().end,
            // An assignment is the one argument whose pair this list leaves off, unless a
            // region keeps it or a directive froze it.
            blank_scan: if !matches!(source.kind, ast::ExpressionKind::AssignmentExpression(_))
                || printer.relational_sibling_pair_is_kept(source)
                || printer
                    .gap_frozen_span(leading_scan_start, source.span())
                    .is_some()
            {
                printer.arg_blank_scan(source)
            } else {
                ArgBlankScan::behind(source_end)
            },
        }
    });

    // Every comment gap, and the author blank between the arguments, is answered by the
    // shared layout — the same one the TS import TYPE takes, so the two constructs can't
    // drift. `None` means the region is clean and the plain layouts below apply.
    if let Some(doc) = build_import_args_comment_layout(
        printer,
        open,
        &leading,
        source_end,
        options_arg,
        paren_close,
    ) {
        return doc;
    }

    // Zipped rather than matched separately: the two are `Some` together by construction
    // (`options_arg` is built from this very field), and pairing them says so without a
    // second arm that could only be reached by breaking that.
    let Some((options, options_doc)) = import_expr
        .options
        .as_ref()
        .zip(options_arg.map(|options| options.doc))
    else {
        // Group with softline break points so the outer import() can break when the
        // line exceeds print width, matching Prettier's call-arg expansion. Without
        // this, only the inner arg's groups can break (e.g., `import(fn(\n  'long',\n))`
        // instead of the correct `import(\n  fn('long')\n)`).
        return wrap_import_args(d, open, &[], source_doc, false);
    };

    // Prettier's React-hook deps-array layout, which `ImportExpression` reaches through the
    // same `printCallArguments` as a call: a zero-parameter block arrow plus an array
    // literal stays flat. The comment conjunct is asked of the `(`→specifier gap only —
    // every other gap's comment already routed through the shared comment layout above.
    if is_hook_callback_with_deps(printer.view, source, printer.view.expr(*options))
        && !printer.has_comments_on_page_between(leading_scan_start, source_start)
    {
        return d.concat(&[open, source_doc, d.text(", "), options_doc, d.text(")")]);
    }

    if is_expandable_object(printer.view.expr(*options)) {
        // Three-state conditional group matching Prettier's expand-last-arg:
        // State 0: all flat — import('source', {with: {type: 'json'}})
        // State 1: expand-last — import('source', {\n\twith: ...\n})
        // State 2: expand-all — import(\n\t'source',\n\t{...}\n)
        let state_flat = d.concat(&[open, source_doc, d.text(", "), options_doc, d.text(")")]);

        let expanded_options = d.group_break(options_doc);
        let state_expand_last = d.concat(&[
            open,
            source_doc,
            d.text(", "),
            expanded_options,
            d.text(")"),
        ]);

        let arg_parts = d.join_doc([source_doc, options_doc], d.comma_line());
        let state_expand_all = d.concat(&[
            open,
            d.indent_softline(arg_parts),
            d.softline(),
            d.text(")"),
        ]);

        d.conditional_group(&[state_flat, state_expand_last, state_expand_all])
    } else {
        // Standard group wrapping for non-expandable options
        let arg_parts = d.join_doc([source_doc, options_doc], d.comma_line());
        wrap_import_args(d, open, &[], arg_parts, false)
    }
}

/// Build a Doc for a meta property: `import.meta`, `new.target`
///
/// A meta property is a dotted pair of names, so it delegates to the shared
/// [`Printer::build_dotted_pair_doc`] — which emits both gaps around the `.`, the
/// positions an author can comment in (`new /* c */.target`, `new./* c */ target`).
/// A qualified name (`ns.Type`) is the same shape and shares that printer.
pub(super) fn build_meta_property_doc(printer: &Printer<'_>, meta: &ast::MetaProperty) -> DocId {
    printer.build_dotted_pair_doc(
        printer.identifier_name_doc(&meta.meta),
        printer.identifier_name_doc(&meta.property),
        meta.meta.span.end,
        meta.property.span.start,
    )
}
