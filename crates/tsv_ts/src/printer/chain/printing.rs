// Chain node and group printing for TypeScript member chain formatting
//
// This module handles rendering chain nodes and groups to Docs:
// - print_node: Basic node printing (with optional expansion flag)
// - print_group: Group printing (with optional expansion and comment skipping)

use super::types::{BaseParent, ChainGroup, ChainNode, NonNullGap, is_numeric_index};
use crate::ast::{self, Expression, ExpressionKind};
use crate::printer::expressions::ChainBaseTernary;
use crate::printer::ignore::FrozenOperandPair;
use crate::printer::needs_parens::is_numeric_literal;
use crate::printer::{
    ArrowChainContext, LeadingGlue, ParenContext, Printer, ShareTag, is_curried_arrow_chain,
    needs_parens,
};
use std::cell::Cell;
use tsv_lang::doc::{
    DocBuf,
    arena::{DocArena, DocId},
};
use tsv_lang::printing::has_blank_line_between_strict;
use tsv_lang::{Comment, Span};

//
// Node Printing
//

/// The layout a parenthesized chain base's pair gives its operand where the pair FOLDS —
/// the shell arms print the operand unshaped
/// ([`Printer::build_shaped_owned_required_pair_doc`]).
#[derive(Clone, Copy)]
enum BaseShape {
    /// The parens hug the operand — a function / arrow (its own body drives breaking,
    /// prettier never breaks after the `(` there), a ternary that does not expand and is not
    /// a non-computed member's direct operand, and a base that would hang but is led by a
    /// MULTI-LINE block.
    Hug,
    /// The parens stay bare outside and the operand hangs inside them
    /// ([`Printer::build_expanding_parens_body_doc`]), so the chain's conditionalGroup
    /// drives the break — every other base kind.
    Hang,
    /// A non-expanding ternary that is a non-computed member's DIRECT operand: its `?`/`:`
    /// arms hang under the `(` as the bare ternary does, and the `)` drops to its own line
    /// when they break — one group with them, so it never drops alone.
    TernaryDirect,
}

impl BaseShape {
    fn of(expr: &Expression, base_ternary: Option<ChainBaseTernary>, parent: BaseParent) -> Self {
        // A ternary base is decided before the kind match: it can never be an arrow /
        // function / binary, and its three shapes read better as one question than as a
        // guard clause wedged among the kind arms.
        if let Some(ternary) = base_ternary.filter(|t| !t.expands) {
            // Not one of prettier's `ancestorNameMap` value positions
            // (`shouldExtraIndentForConditionalExpression`) — a call argument, an array
            // element, a property value — so the `?`/`:` arms hang under the `(` as the bare
            // ternary does. Only when a non-computed member is the ternary's DIRECT parent
            // does the `)` additionally drop to its own line (prettier's `breakClosingParen`,
            // `!parent.computed`); a `!` in between is the parent instead, and a call or a
            // `[k]` after the base takes none, so there the `)` stays welded to the last arm.
            return if ternary.direct && matches!(parent, BaseParent::Member { .. }) {
                Self::TernaryDirect
            } else {
                Self::Hug
            };
        }
        match &expr.kind {
            // IIFE / function callee or arrow member-object: `(() => {...})().catch()`,
            // `(function () {})().p`. Matches the bare-callee path (`call_formatting.rs`),
            // which wraps with hugging parens.
            ExpressionKind::ArrowFunctionExpression(_) | ExpressionKind::FunctionExpression(_) => {
                Self::Hug
            }
            // Every other base kind — a binary of every operator family included, and a
            // ternary base that DOES expand.
            _ => Self::Hang,
        }
    }

    fn apply(self, printer: &Printer<'_>, content: DocId) -> DocId {
        let d = printer.arena();
        match self {
            Self::Hug => content,
            Self::Hang => printer.build_expanding_parens_body_doc(content),
            Self::TernaryDirect => d.group(d.concat(&[content, d.softline()])),
        }
    }
}

/// Print a single chain node
///
/// Parameters:
/// - `node`: The chain node to print
/// - `printer`: The printer implementation
/// - `expanded`: If true, use forced call expansion (hardlines)
/// - `skip_comments`: If true, skip comments for member nodes (used when comments
///   are handled separately by add_comments_and_break)
pub(super) fn print_node_inner<'a>(
    node: &ChainNode<'a>,
    printer: &Printer<'_>,
    expanded: bool,
    skip_comments: bool,
) -> DocId {
    let d = printer.arena();
    match node {
        ChainNode::Base {
            expr,
            needs_parens,
            paren_leading_start,
            paren_comment_end,
            followed_by_non_null,
            parent,
        } => {
            // The base's erased-paren freeze, armed by the chain seam
            // (`chain::analysis::build_linearized_chain_doc`): the verbatim slice stands in
            // for the base's doc, and the pair this position may print closes around it
            // exactly as it does around a built one.
            let base_start = expr.span().start;
            let base_end = expr.span().end;
            // The pair's trailing gap, one reading for both the frozen and the unfrozen
            // arm; lazy, since only a base that prints a pair asks. The window it opens is
            // documented at the unfrozen emitter call below, with the rest of the pair's
            // gap reading.
            let trailing_gap = || {
                paren_comment_end.map(|end| (base_end, end)).or_else(|| {
                    printer.owned_pair_trailing_gap(base_end, paren_leading_start.is_some())
                })
            };
            if let Some(frozen) = printer.frozen_chain_base_span(expr) {
                let slice = printer.build_frozen_expression_doc(expr, frozen);
                // A base that OWNS its leading gap prints a pair that SURVIVES, and the
                // directive sits INSIDE it — the same emitter the unfrozen arm reaches
                // below, so the author's own line is kept where the reparse reads it again.
                // Routing past it instead DROPPED the run (`docs/comments.md` hazard 4:
                // the freeze arm emits only the base's own doc, so nothing runs the pair's
                // gap lookup) and the directive vanished from the output.
                if let Some(paren_start) = *paren_leading_start {
                    return printer.build_owned_required_pair_doc(
                        (paren_start, base_start),
                        trailing_gap(),
                        slice,
                        ")",
                    );
                }
                // A base a `!` follows keeps the comment from its stripped parens inside the
                // pair it requires (`(a + b /* c */)!.m`), as the unfrozen arm below prints it:
                // the region lies past the slice, and the `!` node prints nothing of it
                // ([`NonNullGap::InsideOperandParens`]).
                if paren_comment_end.is_some() {
                    return printer.build_owned_required_pair_doc(
                        (base_start, base_start),
                        trailing_gap(),
                        slice,
                        ")",
                    );
                }
                // The enclosing statement's own pair rides outside the slice, for the reason
                // [`Printer::build_left_spine_operand_doc_if`] gives: a frozen base is exactly
                // the node an expression statement wraps so its line does not open with `{` /
                // `function` / `class`, and the slice replaces the builder that reads that
                // target (`({b:  1}).k;` would otherwise print `{b:  1}.k;`, which does not
                // parse). `required` carries the node's own verdict: a chain base holds one
                // the free function cannot reproduce ([`FrozenOperandPair::Position`]).
                return printer.wrap_frozen_position_pair(
                    expr,
                    FrozenOperandPair::Position {
                        ctx: ParenContext::ChainBase,
                        required: *needs_parens,
                    },
                    slice,
                );
            }
            if *needs_parens {
                // Every layout candidate of the chain prints its base, so the pair and the
                // base inside it are built once and shared, as the unparenthesized arm below
                // shares its base: a base holding the next level's chain
                // (`!(!(…).b().c()).b().c()`) otherwise rebuilt every level below it per
                // candidate, three builds a level. Everything this arm reads at this node is
                // its position in its chain, the same in every candidate — the
                // expanding-ternary verdict included, a fact about the ternary that no
                // candidate's build can change ([`Printer::mark_ternary_extra_indent`]) — so
                // one key serves them all.
                let key = printer.chain_share_key(expr, ShareTag::ChainParenBase);
                printer.chain_shared_doc(key, || {
                    let base_ternary = printer.chain_base_ternary(expr);
                    // Resolved once, for the callee-chain gate below and the emitter. The window
                    // it opens is documented at the emitter call below, with the rest of the
                    // pair's gap reading.
                    let trailing_gap = trailing_gap();
                    // The pair's trailing run opens at the base's printed end when the gap holds a
                    // comment ([`Printer::pair_trailing_gap_start`]), so a comment written last in
                    // a stripped shell down the base's right edge prints ahead of the run written
                    // after that shell (`(a + (b // c⏎) /* x */ // d⏎)!.m`); claimed below from
                    // the base's own trailing emitters, which deferred it behind the run. A lone
                    // such comment keeps trailing the statement — except in a pair that keeps its
                    // interior (an IIFE callee, `(() => a + (b // c⏎))().m`, or a member's
                    // object in a pair a comparison region keeps), where it is that
                    // interior, printed inside the `)` as the bare spelling's is
                    // ([`Printer::owned_pair_printed_trailing_gap`]). A frozen base returned above.
                    let keeps_interior = !*followed_by_non_null
                        && (paren_leading_start.is_some() || paren_comment_end.is_some());
                    let trailing_gap = trailing_gap.map(|(start, end)| {
                        if keeps_interior || printer.has_comments_to_emit_between(start, end) {
                            (printer.pair_trailing_gap_start(expr), end)
                        } else {
                            (start, end)
                        }
                    });
                    let claim_start = trailing_gap.map_or(base_end, |(start, _)| start);
                    // A curried arrow chain that IS a callee (`paren_leading_start`, as below)
                    // takes prettier's callee shape, exactly as the bare-callee path gives it
                    // ([`crate::printer::ArrowChainContext::Callee`]) — and on the same terms: that
                    // shape opens the pair from inside the operand's doc, so a comment in either
                    // of the pair's gaps leaves the pair to the shell builders instead.
                    let callee_chain = is_curried_arrow_chain(printer.view, expr)
                        && paren_leading_start.is_some_and(|start| {
                            printer.pair_gaps_are_comment_free((start, base_start), trailing_gap)
                        });
                    // The plain expression doc, memoized lazily: the expanded shells print it,
                    // and so does the fold for every base but a binary one, whose fold builds
                    // the chain-for-parens operand doc instead — eager, a parenthesized binary
                    // base paid two full doc builds for one rendered doc, and a base nesting
                    // another (`a == (a == (…)!.b)!.b`) compounded it to 2^depth.
                    let inner_memo = Cell::new(None);
                    let inner = || -> DocId {
                        if let Some(doc) = inner_memo.get() {
                            return doc;
                        }
                        let doc = if callee_chain {
                            printer
                                .build_with_arrow_chain_context(ArrowChainContext::Callee, || {
                                    printer.build_expression_doc(expr)
                                })
                        } else if let (
                            ExpressionKind::ConditionalExpression(cond),
                            BaseParent::Call,
                        ) = (&expr.kind, *parent)
                        {
                            // A ternary callee indents its branches' binaries, as the
                            // bare-callee path's does ([`Printer::build_callee_conditional_doc`]).
                            printer.build_callee_conditional_doc(cond, expr)
                        } else {
                            printer.build_expression_doc(expr)
                        };
                        inner_memo.set(Some(doc));
                        doc
                    };
                    // A MULTI-LINE block the base OWNS prints just inside the pair's `(`,
                    // outside the base's own group
                    // ([`Printer::build_value_with_outermost_owned_comment`]) — the pair's
                    // leading run is built on the **to emit** axis, which skips an owned
                    // comment, so the two partition the gap rather than competing for it.
                    //
                    // ⚠️ EVERY body the emitter can print takes the claim, each built inside
                    // its own claim scope (`docs/comments.md` hazard 1): the emitter builds
                    // whichever its arm needs, lazily, and a body built outside the scope
                    // would hold the suppressed doc `inner`'s memo already caches, with
                    // nothing printing the comment.
                    let claimed = |build: &dyn Fn() -> DocId| {
                        printer.build_value_with_outermost_owned_comment(expr, build)
                    };
                    let leading_gap = (paren_leading_start.unwrap_or(base_start), base_start);
                    // A base whose folded content OPENS with a multi-line block — the
                    // claim's, or a lone glued one the fold leads with — hugs where it would
                    // hang: the block's body cannot print flat, so inside the hang it would
                    // break the parens open even where the operand fits, and an operand that
                    // breaks below it keeps the block on the `(` line, as the bare callee does
                    // and prettier does at both. Read from the source, so the reparse — which
                    // finds the same block glued to the operand — answers it the same way.
                    // The `)`-dropping ternary keeps its shape: it has no indent of its own
                    // after the `(`, so the block simply rides outside its group (below).
                    //
                    // TODO: a keyword-led base (`await`, a unary, `<T>x`) has no left-spine
                    // child at its start, so the claim misses its owned block, which the node
                    // prints inside the hang — such a base still hangs, even where it fits.
                    let multiline_lead = printer.value_claims_outermost_owned_comment(expr)
                        || printer
                            .comments_to_emit_between(leading_gap.0, leading_gap.1)
                            .any(|comment| comment.multiline)
                        || printer.kept_shell_opens_on_multiline_comment(expr);
                    let shape = match BaseShape::of(expr, base_ternary, *parent) {
                        BaseShape::Hang if multiline_lead => BaseShape::Hug,
                        shape => shape,
                    };
                    // A block run in a pair a comparison region keeps is glued to the object,
                    // wherever the author broke the lines around it: a name owns the comment
                    // ahead of it, so the glued form is its own fixed point. A run an outer
                    // site claimed prints there, as the shell builder below reads it.
                    let kept_start = printer
                        .past_claimed_left_spine_run(leading_gap.0)
                        .min(leading_gap.1);
                    let kept_lead = (printer.region_keeps_shell(expr)
                        && !printer
                            .has_line_spanning_comments_to_emit_between(kept_start, leading_gap.1)
                        && !trailing_gap.is_some_and(|(start, end)| {
                            printer.has_line_spanning_comments_to_emit_between(start, end)
                        }))
                    .then(|| {
                        printer.build_inline_comments_between_doc_trailing_space_opt(
                            kept_start,
                            leading_gap.1,
                        )
                    })
                    .flatten();
                    let leading_gap = match kept_lead {
                        Some(_) => (base_start, base_start),
                        None => leading_gap,
                    };
                    // A base that OWNS its leading gap emits it here, inside the pair —
                    // nothing else can reach between a surviving `(` and the base
                    // (`prepend_removed_paren_comments` at the chain's own head hoists the
                    // run out in front of the pair, the one cell of the family that did).
                    // The trailing half is the comment from the stripped grouping parens
                    // before the `)` (`(x + y /* c */)!.foo`) — prettier relocates it past
                    // the `)`; tsv keeps it where the author wrote it. The `!` itself is
                    // the next node, so this doc closes at the `)`.
                    //
                    // `paren_comment_end` is the linearizer's, set where a non-null's `!`
                    // bounds the region; an IIFE base's pair carries no `!`, so its `)` is
                    // read from the source through the shared seam — the same answer the
                    // bare-callee path takes for the same pair. Keyed on
                    // `paren_leading_start`, which is what says this base IS a callee: an
                    // arrow that is merely a member OBJECT (`(() => 1 /* c */).p`) prints
                    // the same pair but its trailing gap belongs to the member seam, and
                    // claiming it here double-printed the comment.
                    printer.with_claimed_right_spine_run(claim_start, base_end, || {
                        printer.build_shaped_owned_required_pair_doc(
                            leading_gap,
                            trailing_gap,
                            || claimed(&inner),
                            |lead, trailing| {
                                // The `)`-dropping group is the ternary's own layout, so both the
                                // lead and the claimed block ride OUTSIDE it, where a multi-line
                                // one's forced break cannot reach the `)`'s softline — inside, it
                                // dropped the `)` even where the ternary fits. (A ternary base never
                                // keeps a leading run inside its pair — that run hoists in front — so
                                // `lead` is empty here and only the claimed block moves.)
                                if let BaseShape::TernaryDirect = shape {
                                    // The `)`'s softline joins the ternary's OWN group, as
                                    // prettier's `breakClosingParen` sits inside the group its
                                    // `printTernary` builds: the `)` can drop only with the
                                    // `?`/`:` arms. Wrapped around that group instead, it made
                                    // a second one, so where the line ran past the width
                                    // while the ternary alone still fit on the `(` line only
                                    // the `)` dropped. A ternary whose doc is not that bare
                                    // group (a stripped test shell's run leading it) keeps
                                    // its own group inside this one.
                                    let body = claimed(&|| {
                                        shape.apply(
                                            printer,
                                            printer.concat_pair_runs(
                                                None,
                                                d.unwrap_group(inner()),
                                                trailing,
                                            ),
                                        )
                                    });
                                    return printer.concat_pair_runs(lead, body, None);
                                }
                                // The chain-for-parens operand doc for a binary base, so the whole
                                // operand chain is what stays flat. Every operator family —
                                // arithmetic, logical (`&&`/`||`), and nullish (`??`) — is laid
                                // out identically: a logical base skipping it would break at its
                                // own operators instead, welding the closing `).member` onto the
                                // last operand. See conformance_prettier_ts.md §TypeScript
                                // (Parenthesized binary member base).
                                // Hugged, nothing wraps it in the hang it is built for, so a
                                // hugged binary takes its plain doc.
                                let content = claimed(&|| match (&expr.kind, shape) {
                                    (ExpressionKind::BinaryExpression(binary), BaseShape::Hang) => {
                                        printer.build_binary_chain_for_parens(binary, expr.span)
                                    }
                                    _ => inner(),
                                });
                                shape.apply(
                                    printer,
                                    printer.concat_pair_runs(lead.or(kept_lead), content, trailing),
                                )
                            },
                            ")",
                        )
                    })
                })
            } else {
                // Every layout candidate of the chain prints its base, so it is built once and
                // shared ([`ShareTag::ChainBase`]): a base that holds a chain of its own (a tag
                // over a call, `` a`t`.o(…)`t` ``) otherwise rebuilt it per candidate, three
                // builds a level. A leaf base — most of them — costs less to build than to
                // record.
                let leaf = matches!(
                    expr.kind,
                    ExpressionKind::Identifier(_)
                        | ExpressionKind::Literal(_)
                        | ExpressionKind::ThisExpression(_)
                );
                let key = if leaf {
                    None
                } else {
                    printer.chain_share_key(expr, ShareTag::ChainBase)
                };
                // A base the next node's `!` follows is that `!`'s bare operand, as the
                // standalone non-null's is ([`Printer::with_tight_follower_operand`]).
                printer.chain_shared_doc(key, || {
                    if *followed_by_non_null {
                        printer.with_tight_follower_operand(expr.span(), || {
                            printer.build_expression_doc(expr)
                        })
                    } else if is_numeric_literal(expr)
                        && *parent == (BaseParent::Member { optional: false })
                    {
                        printer.build_number_ahead_of_dot_doc(expr)
                    } else {
                        printer.build_expression_doc(expr)
                    }
                })
            }
        }

        ChainNode::Call { call, span, facts } => {
            if expanded {
                printer.print_call_args_expanded(call, *span, *facts)
            } else {
                printer.print_call_args(call, *span, *facts)
            }
        }

        ChainNode::Member {
            property,
            optional,
            object_end,
            property_start,
            paren_gap_skip,
        } => print_member_access(
            printer,
            *property,
            MemberSpans {
                name_start: *property_start,
                object_end: *object_end,
                property_start: *property_start,
                paren_gap_skip: *paren_gap_skip,
            },
            *optional,
            false,
            skip_comments,
        ),

        ChainNode::PrivateMember {
            property,
            optional,
            object_end,
            property_start,
            name_start,
            paren_gap_skip,
        } => print_member_access(
            printer,
            *property,
            MemberSpans {
                name_start: *name_start,
                object_end: *object_end,
                property_start: *property_start,
                paren_gap_skip: *paren_gap_skip,
            },
            *optional,
            true,
            skip_comments,
        ),

        ChainNode::ComputedMember {
            expr,
            optional,
            object_end,
            bracket_end,
            paren_gap_skip,
        } => {
            // A computed member index is `[ Expression ]` — an assignment expression
            // there is parenthesized for clarity (`arr[(x = 0)]`, `obj?.[(x = 0)]`),
            // matching Prettier and the object/class computed-key paths. Inside a
            // for-header init, an `in` binary is wrapped too (`for (x = arr[(a in b)];
            // …)`) — the brackets make the bare `in` reachable here, unlike a chain
            // base/callee whose parens are structurally mandatory. The pair the author wrote
            // around a comparison stays where a comma-list region keeps it
            // (`fn(a < b, c[(d > e)])`), and none is added to a bare one: the brackets close
            // ahead of any follower (`fn(a < b, c[d > <U>x])`). A sequence
            // self-parenthesizes via `build_sequence_doc`.
            let in_pair = needs_parens(
                printer.view,
                expr,
                ParenContext::ComputedPropertyKey,
                printer.in_for_init(),
            ) || printer.region_adds_pair(expr);
            let inner = printer.build_around_relational_sibling_pair(expr, || {
                let raw_inner = printer.build_expression_doc_claiming_outermost(expr);
                if in_pair {
                    d.parens(raw_inner)
                } else {
                    raw_inner
                }
            });

            // Debug-only witness for the `is_poorly_breakable_chain` assert: a break the
            // index forces is the index's own (see `Printer::computed_index_breaks`).
            #[cfg(debug_assertions)]
            if d.will_break(inner) {
                printer.computed_index_breaks.set(true);
            }

            let open = if *optional { "?.[" } else { "[" };
            // A numeric index keeps its brackets flat (prettier's `isNumericLiteral`
            // carve-out); every other index gets a breakable group.
            let breakable = !is_numeric_index(expr);

            // Chain-level zero-comment gate: a comment-free chain span has no comment in
            // or around these brackets, so emit the `[…]` / `?.[…]` directly — skipping
            // find_bracket_position (a source scan) and every pre/inside-bracket comment
            // classification. Those paths all collapse to the same bracket doc around
            // `inner` when the range is comment-free.
            if !printer.chain_has_comments() {
                return computed_lookup_doc(printer, open, inner, breakable);
            }

            let prop_span = printer.get_property_span(expr);

            // Find the opening bracket position by scanning from object_end,
            // skipping over comments to find the actual `[` (or `?.[` for optional)
            let bracket = find_computed_bracket(printer.get_source(), *object_end, prop_span.start);

            // An inert directive between the `?.` and the `[` prints there
            // ([`after_dot_run_start`]), so the `?.` parts from its bracket around the run.
            let after_dot = after_dot_run_start(printer, *object_end, bracket.open);
            let open = if after_dot.is_some() { "[" } else { open };

            // A line comment inside the brackets (before the index, or after it before
            // `]`) forces the whole bracket to break so the `//` can't swallow the index
            // or `]` — the block-only paths below would drop it (content loss). Prettier
            // relocates the comment before the expression instead.
            let bracket_doc = if let Some(broken) = printer
                .build_computed_member_line_comment_bracket(
                    open,
                    bracket,
                    prop_span.start,
                    prop_span.end,
                    *bracket_end,
                    inner,
                ) {
                broken
            } else {
                // Block comments inside brackets: [/* c */ key] and [key /* c */]
                // No same-line filter because when the input is already broken across
                // lines, the comment may be on a different line from the bracket opening
                // (e.g., `?.[` on one line, `/** @type {string} */ d` on the next).
                let leading_comments_doc = printer.build_chain_block_comments_doc(
                    bracket.inside,
                    prop_span.start,
                    crate::printer::CommentSpacing::Trailing,
                );
                let trailing_comments_doc = printer.build_chain_block_comments_doc(
                    prop_span.end,
                    *bracket_end,
                    crate::printer::CommentSpacing::Leading,
                );

                let inner_with_comments =
                    d.concat(&[leading_comments_doc, inner, trailing_comments_doc]);

                // Block comments inside the brackets (e.g. `?.[/** @type {string} */ d]`)
                // must be able to break onto their own line, so they override the numeric
                // carve-out — a bare `[0]` stays flat, but `[/* c */ 0]` gets the group:
                //   obj.chain?.[
                //       /** @type {string} */ d
                //   ]
                let has_inside_comments = printer
                    .has_comments_on_page_between(bracket.inside, prop_span.start)
                    || printer.has_comments_on_page_between(prop_span.end, *bracket_end);
                computed_lookup_doc(
                    printer,
                    open,
                    inner_with_comments,
                    breakable || has_inside_comments,
                )
            };

            let bracket_doc = match after_dot {
                Some(run_start) => d.concat(&[
                    d.text("?."),
                    build_after_dot_run_doc(printer, run_start, bracket.open),
                    bracket_doc,
                ]),
                None => bracket_doc,
            };

            // The chain builder owns the gap between the object and the `[`
            // (`node_comment_gap`), up to an after-dot run, and has already emitted its
            // comments ahead of this node's line break, so emitting them again here would
            // duplicate them.
            if skip_comments {
                return bracket_doc;
            }

            // Comments between object and `[` stay OUTSIDE brackets
            // (comments between `[` and the index went INSIDE, above)
            // An after-dot run is `bracket_doc`'s, so the gap classified here ends where it starts.
            let gap_end = after_dot.unwrap_or(bracket.open);
            let pre_bracket = printer.classify_chain_gap(*object_end, gap_end, *paren_gap_skip);

            // A LINE comment in this gap must end its line. Reaching here means no chain
            // builder owned the gap (`skip_comments` would be set): the chain's TRAILING
            // group prints with no chain-level break of its own, and a numeric-literal
            // index is the one member kind the grouping otherwise glues into the
            // preceding group — a `//` in its gap makes it start a group
            // (`group_chain_nodes`), so it arrives here as that trailing group's node.
            // Emit through the shared forced-break path, the single definition of how a
            // chain gap renders — the same one the group and member-only paths use. The
            // `line_suffix` route below (correct for a block comment, which can sit
            // inline) would instead defer the `//` to end of line: `a.b()[0]; // c`,
            // relocating it past the brackets AND the `;`, and merging consecutive ones
            // onto one line where the first `//` swallows the rest.
            if pre_bracket.has_line_comments() {
                let mut parts = DocBuf::new();
                push_gap_comments_and_break(
                    &mut parts,
                    printer,
                    *object_end,
                    bracket.open,
                    *paren_gap_skip,
                );
                parts.push(bracket_doc);
                return d.concat(&parts);
            }

            // Block comments before the bracket split at the first one the author gave
            // its own line, and the ADVANCING classification above already made that
            // split: the trailing run — each comment continuing the line the object or
            // the previous comment ended on — stays inline (`a /* c */[0]`,
            // `a /* m1⏎m2 */ /* c6 */[0]`); the own-line remainder takes the same
            // forced-break path as a `//` in this gap, each comment keeping its own
            // line with the bracket on the next, ANCHORED past the trailing run so the
            // break's blank scan never crosses an emitted comment's bytes. Prettier
            // hoists an own-line block out to lead the whole expression instead
            // (reordering it past a trailing one) — see
            // expressions/member/computed_pre_bracket_block_comment_prettier_divergence.
            let glued_doc = printer.build_trailing_block_doc(&pre_bracket.trailing_block);
            if !pre_bracket.leading_block.is_empty() {
                let anchor = pre_bracket
                    .trailing_block
                    .last()
                    .map_or(*object_end, |c| c.span.end);
                let mut parts = DocBuf::new();
                parts.push(glued_doc);
                // The own-line remainder is the classification's own leading run, not a
                // rescan from the anchor: a widened gap's stripped-paren prefix holds
                // comments AHEAD of the trailing run in source, which a scan starting
                // past it never reaches.
                push_break_and_leading_run(
                    &mut parts,
                    printer,
                    anchor,
                    bracket.open,
                    &pre_bracket.leading_in_source_order(),
                );
                parts.push(bracket_doc);
                return d.concat(&parts);
            }

            d.concat(&[glued_doc, bracket_doc])
        }

        // A comment between the operand and the `!` (`aaa /* c */!.bbb`) is this node's
        // to print — nothing else scans the region, and the chain builder can't take it
        // the way it takes a member's gap, since a `!` may never start a line
        // (`[no LineTerminator here]`). Prettier keeps it here too, in the same slot the
        // non-chain arm of `build_ts_non_null_doc` already emits (`p?.q /* c */!`).
        // Block-only, which is sound because the linearizer routes a `//` in this gap
        // to the retained-shell base instead — see `NonNullGap::Bang`.
        ChainNode::NonNull {
            gap:
                NonNullGap::Bang {
                    operand_end,
                    bang_end,
                },
        } if printer.chain_has_comments() => {
            let comments = printer.build_chain_block_comments_doc(
                *operand_end,
                *bang_end,
                crate::printer::CommentSpacing::Leading,
            );
            d.concat(&[comments, d.text("!")])
        }

        ChainNode::NonNull { .. } => d.text("!"),
    }
}

/// Print a single chain node (normal mode)
pub(super) fn print_node<'a>(node: &ChainNode<'a>, printer: &Printer<'_>) -> DocId {
    print_node_inner(node, printer, false, false)
}

//
// Group Printing
//

/// Print a single chain group
pub(super) fn print_group<'a>(group: &ChainGroup<'a>, printer: &Printer<'_>) -> DocId {
    print_group_inner(group, printer, false, false)
}

/// Print a chain group with forced call expansion
pub(super) fn print_group_expanded<'a>(group: &ChainGroup<'a>, printer: &Printer<'_>) -> DocId {
    print_group_inner(group, printer, true, false)
}

/// Print a chain group, skipping block comments for the first member node
///
/// Used by ChainPartsBuilder in expanded path where `add_comments_and_break`
/// already handles comments for the first member (emitting before the line break).
pub(super) fn print_group_skip_first_comments<'a>(
    group: &ChainGroup<'a>,
    printer: &Printer<'_>,
) -> DocId {
    print_group_inner(group, printer, false, true)
}

/// Print a chain group with forced call expansion, skipping block comments for the first member
pub(super) fn print_group_expanded_skip_first_comments<'a>(
    group: &ChainGroup<'a>,
    printer: &Printer<'_>,
) -> DocId {
    print_group_inner(group, printer, true, true)
}

/// Internal implementation for printing a chain group
fn print_group_inner<'a>(
    group: &ChainGroup<'a>,
    printer: &Printer<'_>,
    expanded: bool,
    skip_first_comments: bool,
) -> DocId {
    let d = printer.arena();
    let doc =
        if printer.chain_ungroups_args.get() && group.nodes.iter().any(ChainNode::ungroups_args) {
            print_curried_group(group, printer, expanded, skip_first_comments)
        } else {
            d.concat_iter(
                group
                    .nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| print_group_node(n, i, printer, expanded, skip_first_comments)),
            )
        };
    // A call whose argument list breaks for a run an argument deferred — at the argument
    // or in a list nested inside it ([`Printer::span_holds_forced_list_break`]) — is a
    // group that breaks, as it is on the
    // reparse, where the comment sits in the argument's comma gap: every question the
    // chain asks of its flat groups — `will_break`, and the one-line state's measure,
    // which a broken group ends at its first line — then reads it the way the reparse
    // does, and the chain keeps the one-line state
    // (`o.aaaa().bbbb(⏎\tx + y, // c⏎\t1⏎)`) instead of expanding for it.
    if !expanded && group_forces_list_break(group, printer) {
        return d.group_break(doc);
    }
    doc
}

/// One node of a group, `i` its position there — the comment skip applies to the first
/// member node alone.
#[inline]
fn print_group_node(
    node: &ChainNode<'_>,
    i: usize,
    printer: &Printer<'_>,
    expanded: bool,
    skip_first_comments: bool,
) -> DocId {
    let skip_comments = skip_first_comments && i == 0 && node.is_member();
    print_node_inner(node, printer, expanded, skip_comments)
}

/// A group holding a long-curried call ([`ChainNode::ungroups_args`]), each call on a call
/// closing a group over the group's nodes before it — prettier's `group(contents)` for a
/// call whose callee is a call (`printCallExpression`); in a curried run on a plain callee,
/// the chain's one group, that is everything before the call. A bare argument list breaks
/// with the nearest group around it, so in `f(a, b, c)(d, e)(g)` the inner two lists break
/// together only when the prefix through `(d, e)` does not fit, and the last list breaks
/// alone when it does.
///
/// A call some enclosing `printMemberChain` swallowed (not
/// [`ChainCall::own_call_layout`](super::types::ChainCall::own_call_layout)) closes no
/// group: its `rec` prints the arguments straight after the callee.
///
/// Out of line: the group printer is on the expression recursion cycle, and this rare shape
/// must add nothing to its frame.
#[inline(never)]
fn print_curried_group(
    group: &ChainGroup<'_>,
    printer: &Printer<'_>,
    expanded: bool,
    skip_first_comments: bool,
) -> DocId {
    let d = printer.arena();
    let mut parts = DocBuf::new();
    for (i, node) in group.nodes.iter().enumerate() {
        let doc = print_group_node(node, i, printer, expanded, skip_first_comments);
        let closes_group = i > 0
            && group.nodes[i - 1].is_call()
            && matches!(node, ChainNode::Call { facts, .. } if facts.own_call_layout);
        if closes_group {
            let prefix = d.concat(&parts);
            parts.clear();
            parts.push(d.group(d.concat(&[prefix, doc])));
        } else {
            parts.push(doc);
        }
    }
    d.concat(&parts)
}

/// Whether a call in `group` has an argument holding a list element that breaks its list
/// ([`Printer::span_holds_forced_list_break`]).
fn group_forces_list_break(group: &ChainGroup<'_>, printer: &Printer<'_>) -> bool {
    !printer.forced_list_elements.borrow().is_empty()
        && group
            .nodes
            .iter()
            .filter_map(ChainNode::as_call_expression)
            .flat_map(|call| printer.view.expr_list(call.arguments).iter())
            .any(|arg| printer.span_holds_forced_list_break(printer.view.expr(*arg).span()))
}

//
// Member Access Printing
//

/// Wrap a plain `.prop` lookup in its own break point — Prettier's
/// `printMemberExpression` (member.js): `group(indent([softline, lookup]))`.
///
/// The lookup hugs the previous line's end when it fits there and drops to its
/// own indented line otherwise, each lookup wrapping only its own break point —
/// so a base that breaks internally still keeps its lookups glued to the `)`/`}`
/// it ends on. The per-member counterpart of [`computed_lookup_doc`], which
/// breaks *inside* its brackets instead.
pub(super) fn member_lookup_group(d: &DocArena, lookup: DocId) -> DocId {
    d.group(d.indent(d.concat(&[d.softline(), lookup])))
}

/// Build a computed member lookup — Prettier's `printMemberLookup` (member.js):
/// `group([open, indent([softline, index]), softline, "]"])`.
///
/// The brackets are where a computed access sheds width. Prettier never places a break
/// point *before* the `[` (`printMemberExpression`'s `shouldInline` includes
/// `node.computed`), so callers must keep the lookup glued to the object — see
/// [`ChainNode::is_dot_lookup`] in the member-only builder. A non-breakable lookup (`breakable ==
/// false`, the numeric-index carve-out) has no break point at all, and so overflows the
/// print width rather than splitting.
fn computed_lookup_doc(
    printer: &Printer<'_>,
    open: &'static str,
    index: DocId,
    breakable: bool,
) -> DocId {
    let d = printer.arena();
    if !breakable {
        return d.concat(&[d.text(open), index, d.text("]")]);
    }
    let indented = d.indent(d.concat(&[d.softline(), index]));
    d.group(d.concat(&[d.text(open), indented, d.softline(), d.text("]")]))
}

/// Source positions for a member-access chain node.
struct MemberSpans {
    /// Start of the property name (a `#`-private name anchors past the `#`).
    name_start: u32,
    /// End of the object expression (start of the object→property gap).
    object_end: u32,
    /// Start of the property (end of the object→property gap).
    property_start: u32,
    /// The hole in that gap, when it was widened over a stripped grouping paren —
    /// see [`ChainNode::paren_gap_skip`].
    paren_gap_skip: Option<Span>,
}

/// Print a member access (shared logic for Member and PrivateMember)
///
/// Emits comments before the member access:
/// - Block comments inline (e.g., `a /* comment */.b`)
/// - Line comments via line_suffix (deferred to the end of the line)
///
/// The `line_suffix` deferral can only be lossless for ONE `//` with nothing else
/// reaching its line end, so the layout keeps it reachable in exactly one place: the
/// chain's TRAILING member (the sanctioned collapse, `fn().bar; // c` —
/// `has_comments_forcing_expansion` names the exceptions). Every other member with a
/// `//` in its gap starts a chain group (`group_chain_nodes`) and prints through the
/// chain-level gap emitters with `skip_comments` set — the expanded path's
/// `add_comments_and_break` handles the first member of each rest group.
fn print_member_access(
    printer: &Printer<'_>,
    property: ast::IdentName,
    spans: MemberSpans,
    optional: bool,
    is_private: bool,
    skip_comments: bool,
) -> DocId {
    let d = printer.arena();
    // Build member doc without format! allocation — span-identity source slice
    // (or the escaped name's pooled text)
    let prop_doc = printer.ident_doc(property, spans.name_start);
    // An inert directive after the `.` prints there when the break emitter owns the rest of
    // the gap ([`after_dot_run_start`]), whose own-line run ends the object's line. Without
    // `skip_comments` this printer owns the whole gap and prints it on the object's line
    // (blocks inline, `//`s deferred to the line's end), where nothing ends that line and the
    // directive stays inert as written, so there is no run.
    let after_dot = if skip_comments {
        after_dot_run_start(printer, spans.object_end, spans.property_start)
    } else {
        None
    };
    let member_doc = match (after_dot, optional, is_private) {
        (None, false, false) => d.concat(&[d.text("."), prop_doc]),
        (None, true, false) => d.concat(&[d.text("?."), prop_doc]),
        (None, false, true) => d.concat(&[d.text(".#"), prop_doc]),
        (None, true, true) => d.concat(&[d.text("?.#"), prop_doc]),
        (Some(run_start), ..) => build_member_with_after_dot_run(
            printer,
            prop_doc,
            optional,
            is_private,
            run_start,
            spans.property_start,
        ),
    };

    if skip_comments {
        return member_doc;
    }

    // Chain-level zero-comment gate: when the whole chain span is comment-free (the
    // common case), no member gap can carry a comment — each gap (object_end,
    // property_start) lies within the chain span — so skip the per-member
    // classification and its 5-child comment concat entirely. Byte-identical: an empty
    // classification renders every comment slot to nothing, leaving just member_doc.
    if !printer.chain_has_comments() {
        return member_doc;
    }

    // Classify all comments in the range between object and property
    let classified =
        printer.classify_chain_gap(spans.object_end, spans.property_start, spans.paren_gap_skip);

    // Trailing block comments: same line as previous element (e.g., `method() /* c */.prop`)
    let trailing_block = printer.build_trailing_block_doc(&classified.trailing_block);

    // Line comments (both trailing and leading) get moved to end of line via line_suffix
    // — the trailing member's sanctioned deferral (see the doc comment above).
    let trailing_line = printer.build_deferred_line_comments_doc(&classified.trailing_line);
    let leading_line = printer.build_deferred_line_comments_doc(&classified.leading_line);

    // Leading block comments on their own line - emit inline (rare case)
    let leading_block = printer.build_trailing_block_doc(&classified.leading_block);

    d.concat(&[
        trailing_block,
        trailing_line,
        leading_block,
        leading_line,
        member_doc,
    ])
}

/// Check if a computed member node has block comments inside its brackets.
///
/// Used by the chain builder to route chains with inside-bracket comments
/// through the conditional_group path (instead of fill), so the bracket
/// content can break internally.
pub(super) fn has_inside_bracket_comments<'a>(node: &ChainNode<'a>, printer: &Printer<'_>) -> bool {
    if let ChainNode::ComputedMember {
        expr,
        object_end,
        bracket_end,
        ..
    } = node
    {
        let prop_span = printer.get_property_span(expr);
        let inside =
            find_computed_bracket(printer.get_source(), *object_end, prop_span.start).inside;
        // The interior runs to where the index STARTS PRINTING: a run in a stripped shell on
        // its left spine prints at the index's leading edge, inside the brackets, where the
        // shell-free spelling writes it (`a[i]⏎?.[(// c⏎y).p]` against `a[i]⏎?.[⏎// c⏎y.p]`).
        printer.has_comments_on_page_between(inside, printer.left_spine_printed_start(expr))
            || printer.has_comments_on_page_between(prop_span.end, *bracket_end)
    } else {
        false
    }
}

/// Find the position of `[` (or `?.[` for optional) in the source,
/// skipping over comments to avoid matching `[` inside comments.
///
/// For `?.[`, returns the position of `?` (the start of the optional chain syntax).
pub(in crate::printer) fn find_bracket_position(source: &str, start: u32, end: u32) -> u32 {
    find_computed_bracket(source, start, end).open
}

/// Where a computed lookup's bracket run opens, and where its interior begins.
///
/// ⚠️ **`inside` is derived from the `[` this scan actually found, never from `open`
/// plus a width keyed on the AST's `optional` flag.** The two are different questions:
/// `open` is the `?` only when `?.[` is written CONTIGUOUSLY — the author may space the
/// `?.` off its bracket (`obj ?. [ // c⏎i]`), and then `open` is the `[` itself. A
/// caller adding `3` for every optional lookup therefore started the interior scan
/// three bytes past that `[`, straight over a `//` written on the `[` line, and the
/// comment reached no emitter at all. Returning both positions from the one scan is
/// what keeps them from disagreeing.
#[derive(Debug, Clone, Copy)]
pub(super) struct ComputedBracket {
    /// Start of the lookup's token run: the `?` of a contiguous `?.[`, else the `[`.
    /// The chain-level gap before the lookup ends here, so a comment the author wrote
    /// between a spaced `?.` and its `[` still falls inside that gap.
    pub open: u32,
    /// Just past the `[` — where the bracket interior, and any comment in it, begins.
    pub inside: u32,
}

impl ComputedBracket {
    /// The `[` itself. Derived from [`Self::inside`], which the scan set from the real
    /// bracket — never from [`Self::open`], which is the `?` on a contiguous `?.[`. Where
    /// the scan found no bracket it is a byte ahead of the empty interior, which bounds
    /// no comment.
    pub(super) const fn bracket_pos(self) -> u32 {
        self.inside - 1
    }
}

pub(super) fn find_computed_bracket(source: &str, start: u32, end: u32) -> ComputedBracket {
    let bytes = source.as_bytes();
    let Some(bracket) = tsv_lang::source_scan::find_token_skipping_comments(
        bytes,
        start as usize,
        end as usize,
        b"[",
    ) else {
        // Not a parsed program's answer, see [`Printer::comma_between`]: the whole gap then
        // reads as ahead of the bracket and the interior as empty, so no comment is lost.
        return ComputedBracket {
            open: end,
            inside: end,
        };
    };
    // A contiguous `?.[` opens at the `?`. The two bytes ahead of the `[` are read as they
    // stand: a comment ending there ends on `*/` or on a line terminator, never on `?.`.
    let bracket = bracket as u32;
    let contiguous = bytes[start as usize..bracket as usize].ends_with(b"?.");
    ComputedBracket {
        open: if contiguous { bracket - 2 } else { bracket },
        inside: bracket + 1,
    }
}

//
// Helper Functions
//

/// Emit a chain gap's comments and the line break into `parts`, for the gap
/// between `object_end` and `property_start` (i.e. before a `.member`).
///
/// Order: trailing block comments (`prev /* c */`), trailing line comments (same
/// line, via `line_suffix`), the line break (blank-line aware), then the gap's
/// leading run in authored order on the shared leading-run emitter
/// (`push_leading_comment_run` — glue, inter-comment blanks and the break toward
/// the property are its separators; the blank ABOVE the run is this gap's own, a
/// between-segments blank). Uses single-pass classification (one binary search).
///
/// This is the single definition of "how a forced chain break renders the comments
/// in its gap", shared by the call-chain group path (the `ChainPartsBuilder` group path) and the
/// member-only breaking path, so the two cannot drift (the historical member-only
/// `line_suffix`-everything approach was exactly such a drift — it merged/reversed
/// consecutive mid-chain line comments).
// The same-line/later-line classification (`classify_comments` →
// `tsv_lang::ClassifiedComments`) is shared with `conditional.rs`
// split_pre_operator_comments and `calls/arg_comments.rs` PartitionedComments, so the
// "same-line trails, later-line breaks, never merge" rule lives in one place. Only the
// emission differs per shape — dot (here) / operator / comma — which is intentional
// (this dot path also owns the blank-line preservation ABOVE the leading run).
pub(super) fn push_gap_comments_and_break(
    parts: &mut DocBuf,
    printer: &Printer<'_>,
    object_end: u32,
    property_start: u32,
    paren_gap_skip: Option<Span>,
) {
    // Chain-level zero-comment gate: a comment-free chain span has no comment in this
    // gap (gap ⊆ span), so the only non-empty part below is the line break — the
    // classification and its four empty comment pushes collapse to nothing. Emit just
    // the break. Byte-identical (empty comment slots render to nothing).
    if !printer.chain_has_comments() {
        parts.push(build_chain_line_break(printer, object_end, property_start));
        return;
    }

    // Classify all comments in one pass (single binary search). An after-dot run is the
    // member printer's ([`after_dot_run_start`]), so the gap this emitter owns ends there.
    let gap_end =
        after_dot_run_start(printer, object_end, property_start).unwrap_or(property_start);
    let classified = printer.classify_chain_gap(object_end, gap_end, paren_gap_skip);

    // Trailing block comments (same line as previous element): `method() /* c */`
    parts.push(printer.build_trailing_block_doc(&classified.trailing_block));
    // Trailing line comments (same line as previous element), via line_suffix. No
    // boundary: the break below always fires (`build_chain_line_break` is a hardline
    // at minimum) and flushes the suffix itself. A boundary would flush AND end the
    // line, so the break that follows would land a blank line after the comment.
    parts.push(printer.build_deferred_line_comments_doc(&classified.trailing_line));
    push_break_and_leading_run(
        parts,
        printer,
        object_end,
        property_start,
        &classified.leading_in_source_order(),
    );
}

/// Where a lookup's AFTER-DOT run starts: the comments the author wrote behind the link's `.`
/// or `?.` and on its line, when they run on to an INERT format-ignore directive that the
/// gap's trailing run cannot take (`.b() // c⏎.// prettier-ignore⏎k`) — a comment printed on
/// a line of its own ends the object's line ([`tsv_lang::GapTrailScan`] reads the run
/// own-line), and the break emitter owns the gap. `None` for every other gap, and without a
/// scan in a document that holds no directive.
///
/// Printed own-line ahead of the `.` like the rest of the leading run, such a directive would
/// stand alone on its line, where the placement floor honors it on the next pass: the first
/// pass would freeze what the source did not. So the run — every own-line comment after the
/// `.`, the directive among them — prints where the author put it, behind the `.`
/// ([`build_after_dot_run_doc`]), still inert. A run that starts on a line of its own is the
/// ordinary leading run instead: its directive shares that line in the source, with the
/// lookup or another comment, and shares it in the output too, so it leads the link as a
/// plain block does (`a()?.⏎/* prettier-ignore */ [b]()`).
///
/// The break emitter ([`push_gap_comments_and_break`]) stops at the run's start, and the
/// lookup it breaks before prints the run: a member under `skip_comments`
/// (`print_member_access`), a computed lookup there and where it calls that emitter itself
/// ([`print_node_inner`]).
#[inline]
fn after_dot_run_start(printer: &Printer<'_>, object_end: u32, property_start: u32) -> Option<u32> {
    if !printer.has_format_ignore || !printer.chain_has_comments() {
        return None;
    }
    after_dot_run_start_scan(printer, object_end, property_start)
}

/// [`after_dot_run_start`] past its document-level gates.
#[cold]
#[inline(never)]
fn after_dot_run_start_scan(
    printer: &Printer<'_>,
    object_end: u32,
    property_start: u32,
) -> Option<u32> {
    let source = printer.get_source();
    let dot = tsv_lang::source_scan::find_char_skipping_comments(
        source.as_bytes(),
        object_end as usize,
        property_start as usize,
        b'.',
    )? as u32;
    let mut scan = printer.chain_gap_trail_scan(object_end);
    let mut run_start = None::<u32>;
    for c in printer.comments_in_source_between(object_end, property_start) {
        if printer.chain_gap_trail(&mut scan, c).trails() || c.span.start < dot {
            continue;
        }
        let start = match run_start {
            Some(start) => start,
            // On a line of its own the run leads the link, `.` and all, as it does ahead of it.
            None if tsv_lang::printing::has_newline_between(source, dot, c.span.start) => {
                return None;
            }
            None => c.span.start,
        };
        run_start = Some(start);
        if tsv_lang::is_format_ignore_directive(c.content(source))
            && !printer.directive_alone_on_line(c)
        {
            return Some(start);
        }
    }
    None
}

/// A member lookup with its after-dot run ([`after_dot_run_start`]) between the `.` and the
/// name; a private name's `#` stays glued to the name, after the run.
#[cold]
#[inline(never)]
fn build_member_with_after_dot_run(
    printer: &Printer<'_>,
    prop_doc: DocId,
    optional: bool,
    is_private: bool,
    run_start: u32,
    property_start: u32,
) -> DocId {
    let d = printer.arena();
    let run = build_after_dot_run_doc(printer, run_start, property_start);
    let dot = if optional { "?." } else { "." };
    let hash = if is_private { "#" } else { "" };
    d.concat(&[d.text(dot), run, d.text(hash), prop_doc])
}

/// The after-dot run in `[run_start, property_start)` ([`after_dot_run_start`]), glued to the
/// `.` as written: each comment, then a line break where a `//` ends its line or the source
/// breaks before what follows, else a space.
fn build_after_dot_run_doc(printer: &Printer<'_>, run_start: u32, property_start: u32) -> DocId {
    let d = printer.arena();
    let source = printer.get_source();
    let mut parts = DocBuf::new();
    let mut comments = printer
        .comments_in_source_between(run_start, property_start)
        .peekable();
    while let Some(c) = comments.next() {
        parts.push(printer.build_comment_doc(c));
        let next_start = comments.peek().map_or(property_start, |n| n.span.start);
        parts.push(
            if !c.is_block
                || tsv_lang::printing::has_newline_between(source, c.span.end, next_start)
            {
                d.hardline()
            } else {
                d.text(" ")
            },
        );
    }
    d.concat(&parts)
}

/// The half of [`push_gap_comments_and_break`] after the gap's trailing run: the line
/// break toward the property (`object_end` is where the break's blank scan starts), then
/// the gap's own-line run `leading`, in authored order.
///
/// Its own entry for the caller that has already emitted the trailing run and holds the
/// leading one from the same classification — the computed member's own-line remainder.
/// Re-classifying from past the trailing run there would lose every own-line comment
/// sitting AHEAD of it in source, which is where a widened gap's stripped-paren prefix
/// sits ([`ChainNode::paren_gap_skip`]).
fn push_break_and_leading_run(
    parts: &mut DocBuf,
    printer: &Printer<'_>,
    object_end: u32,
    property_start: u32,
    leading: &[&Comment],
) {
    // Line break with blank line preservation
    parts.push(build_chain_line_break(printer, object_end, property_start));

    // The gap's own-line run, in AUTHORED order, on the single leading-run emitter.
    // The kind-split buckets exist for the trailing half above (a block trails inline,
    // a `//` defers); emitted kind-by-kind here they regrouped an interleaved
    // authoring (`// c⏎/* d */` → `/* d */⏎// c`), split authored glue
    // (`/* d */ // e`, `/* d */ .member`) and dropped the author blank between two
    // comments — all separator questions `push_leading_comment_run` owns, including
    // the blank-preserving break toward the property.
    if let Some(first) = leading.first() {
        // The blank ABOVE the run's first comment is NOT the leading-run rule
        // (`RunLeadingBlank::Drop` — prettier's `printLeadingComment` has no emitter
        // for it): here it is a blank between chain SEGMENTS, which prettier's
        // member-chain group separator preserves, so this gap keeps it —
        // `build_chain_line_break` skipped blank detection because comments exist
        // (`calls/chained/blank_line_before_comment` pins it).
        if has_blank_line_between_strict(printer.get_source(), object_end, first.span.start) {
            parts.push(printer.arena().hardline());
        }
        printer.push_leading_comment_run(
            parts,
            leading.iter().copied(),
            property_start,
            LeadingGlue::AdjacentOwnLine,
        );
    }
}

/// The **chain-level** comment gap before a node — the source range whose comments the
/// chain builder owns, emitting them ahead of the line break it puts in front of the node.
///
/// For a computed member this stops at the `[` rather than running to the index: comments
/// *inside* the brackets belong to the bracket builder in [`print_node_inner`], so a chain
/// builder that scanned past the `[` would emit them a second time (and the arm's
/// boundary-less `line_suffix` copy would flush at the end of the line, merging consecutive
/// comments into one). The `[` scan is skipped on a comment-free chain, where every gap
/// query is empty regardless of the bound.
pub(super) fn node_comment_gap(node: &ChainNode<'_>, printer: &Printer<'_>) -> Option<(u32, u32)> {
    let (object_end, property_start) = node.comment_range()?;
    if matches!(node, ChainNode::ComputedMember { .. }) && printer.chain_has_comments() {
        let bracket_open = find_bracket_position(printer.get_source(), object_end, property_start);
        return Some((object_end, bracket_open));
    }
    Some((object_end, property_start))
}

/// The CHAIN's share of a node's comment gap ([`ChainNode::comment_range`]): the whole gap,
/// except a computed member's, which stops at its `[`.
///
/// The bracket interior is the lookup's own — the bracket emitter and the index's doc print it,
/// around the index — so a comment there is no chain gap comment: it neither starts a chain group
/// nor forces the chain open, and the lookup stays in the group prettier puts it in
/// (`x[⏎// c⏎y.p⏎]()` keeps its `[` on `x`'s line, as `x.f(⏎// c⏎a⏎).g()` keeps its `(`). Unlike
/// [`node_comment_gap`] it does not read `Printer::chain_has_comments`, so the grouping can ask
/// it; the `[` is located only for a computed member, and only when `f` would answer `true` over
/// the whole gap.
///
/// Asked of every member node a chain's grouping walks, where the gap is nearly always a
/// comment-free `.` — so the whole-gap ask is inline at each site, and only a computed member
/// whose gap answered `true` reaches the `[` scan.
#[expect(clippy::inline_always)]
#[inline(always)]
pub(super) fn chain_gap_share_any(
    node: &ChainNode<'_>,
    source: &str,
    mut f: impl FnMut(u32, u32) -> bool,
) -> bool {
    let Some(gap) = node.comment_range() else {
        return false;
    };
    if !chain_gap_any(gap, node.paren_gap_skip(), &mut f) {
        return false;
    }
    match node {
        ChainNode::ComputedMember {
            expr, object_end, ..
        } => {
            let open = find_bracket_position(source, *object_end, expr.span().start);
            chain_gap_any((gap.0, open), node.paren_gap_skip(), f)
        }
        _ => true,
    }
}

/// Whether a computed lookup's object→`[` gap holds a block comment its author gave its own
/// line — the split the bracket emitter makes of the gap in [`print_node_inner`]
/// (`pre_bracket.leading_block`), whose forced break puts the `[` on the next line.
///
/// The one definition of the computed half of the chain's comment-break rule, asked by the
/// grouping and the member-only builder ([`computed_node_gap_has_own_line_block`]) and by the
/// assignment layout's chain-break question (`Printer::has_breaking_comments_in_chain`), so
/// they cannot disagree about where the chain breaks. `property_start` is the index's start:
/// the gap read is the one up to the `[`, honoring `skip` ([`chain_gap_any`]); the whole-gap
/// existence test ahead of it is only a prefilter.
pub(in crate::printer) fn computed_gap_has_own_line_block(
    printer: &Printer<'_>,
    object_end: u32,
    property_start: u32,
    skip: Option<Span>,
) -> bool {
    chain_gap_any((object_end, property_start), skip, |start, end| {
        printer.has_comments_to_emit_between(start, end)
    }) && {
        let open = find_bracket_position(printer.get_source(), object_end, property_start);
        gap_has_own_line_block(printer, (object_end, open), skip)
    }
}

/// Whether a chain gap holds a block comment its author gave its own line, as the gap's own
/// emitters split it ([`Printer::classify_chain_gap`]).
fn gap_has_own_line_block(printer: &Printer<'_>, gap: (u32, u32), skip: Option<Span>) -> bool {
    !printer
        .classify_chain_gap(gap.0, gap.1, skip)
        .leading_block
        .is_empty()
}

/// [`gap_has_own_line_block`] asked of a `.prop` lookup's object→property gap: `false` for
/// every other node, a computed lookup having its own question
/// ([`computed_node_gap_has_own_line_block`]).
///
/// Read up to the gap's after-dot run ([`after_dot_run_start`]): that run prints behind the
/// `.`, so none of it stands on a line ahead of the lookup.
///
/// The gap is nearly always the `.` alone, which the existence test ahead of the
/// classification answers inline.
#[inline]
pub(super) fn dot_member_gap_has_own_line_block(
    node: &ChainNode<'_>,
    printer: &Printer<'_>,
) -> bool {
    let (ChainNode::Member {
        object_end,
        property_start,
        paren_gap_skip,
        ..
    }
    | ChainNode::PrivateMember {
        object_end,
        property_start,
        paren_gap_skip,
        ..
    }) = node
    else {
        return false;
    };
    let gap = (*object_end, *property_start);
    chain_gap_any(gap, *paren_gap_skip, |start, end| {
        printer.has_comments_to_emit_between(start, end)
    }) && {
        let end = after_dot_run_start(printer, gap.0, gap.1).unwrap_or(gap.1);
        gap_has_own_line_block(printer, (gap.0, end), *paren_gap_skip)
    }
}

/// [`computed_gap_has_own_line_block`] asked of a chain node: `false` for every node but a
/// computed lookup. Outlined: the chain's grouping and the member-only builder's comment test
/// ask it only once a node is known to be computed.
#[inline(never)]
pub(super) fn computed_node_gap_has_own_line_block(
    node: &ChainNode<'_>,
    printer: &Printer<'_>,
) -> bool {
    let ChainNode::ComputedMember {
        expr,
        object_end,
        paren_gap_skip,
        ..
    } = node
    else {
        return false;
    };
    computed_gap_has_own_line_block(printer, *object_end, expr.span().start, *paren_gap_skip)
}

/// Ask `f` about a chain node's comment gap while honoring the node's own
/// [`ChainNode::paren_gap_skip`] hole — the same region the EMITTER claims
/// ([`Printer::classify_chain_gap`]), so every question asked about a gap is asked about the
/// gap that gap actually owns.
///
/// A node linearization did not widen has no hole and this is exactly `f(start, end)`.
///
/// ⚠️ **The hole is the object subtree's whole span, and every comment in it is printed by
/// something else**: an inner chain node's own gap, a call's arguments, a computed lookup's
/// brackets, and — past the innermost widened claim — the chain HEAD's share
/// (`chain::analysis`'s `chain_head_comment_window`). A predicate that reads the widened
/// range whole therefore answers about comments this gap cannot see, and the answer is a
/// layout the same document does not get when the author writes one paren fewer: a `//`
/// above `((⟨⟩a).b).c(x)` force-expanded the chain, where `(⟨⟩a).b.c(x)` — one stripped
/// paren, so no widening at all — stays flat.
///
/// Every question over a chain gap routes here, with two stated exceptions. The EMITTER
/// ([`Printer::classify_chain_gap`]) keeps its own spelling because it builds a
/// `ClassifiedComments` rather than answering a `bool`, and an unconditional second classify
/// would cost every hole-less gap — the common case — for nothing. And
/// `super::builder::expansion`'s `trailing_member_gap_forces_expansion` keeps a continuous
/// scan, whose state must span both regions where this short-circuits between them: a widened
/// node is never the chain's TRAILING member, since `apply_paren_gaps` attributes a paren gap
/// to a member node already pushed when a LATER one is linearized, so that scan can never meet
/// a hole.
pub(super) fn chain_gap_any(
    gap: (u32, u32),
    skip: Option<Span>,
    mut f: impl FnMut(u32, u32) -> bool,
) -> bool {
    let (start, end) = gap;
    let Some(skip) = skip else {
        return f(start, end);
    };
    f(start, skip.start) || f(skip.end, end)
}

/// The chain-level comment gap before a group's first node — see [`node_comment_gap`].
pub(super) fn group_comment_gap(
    group: &ChainGroup<'_>,
    printer: &Printer<'_>,
) -> Option<(u32, u32)> {
    node_comment_gap(group.nodes.first()?, printer)
}

/// Build a line break doc with blank line preservation
///
/// Returns:
/// - `hardline` when no blank line in source
/// - `literalline + hardline` when blank line should be preserved
fn build_chain_line_break(printer: &Printer<'_>, object_end: u32, property_start: u32) -> DocId {
    let d = printer.arena();

    // Check for blank line preservation (only when no comments - comments handle their own spacing)
    // When there are comments between obj and property, the 2+ newlines (one before comment,
    // one after) should NOT be treated as a blank line.
    // Use strict check: verifies intermediate lines are truly blank (whitespace-only).
    // This avoids false positives when the parser strips grouping parens, leaving `)` between
    // newlines (e.g., `(fn({...}))\n.method()` → inner span ends before `)`, creating `\n)\n`).
    let source = printer.get_source();
    let has_comments = printer.has_comments_to_emit_between(object_end, property_start);

    if !has_comments && has_blank_line_between_strict(source, object_end, property_start) {
        // Preserve blank line: literalline (no indent) + hardline (with indent for next content)
        d.concat(&[d.literalline(), d.hardline()])
    } else {
        d.hardline()
    }
}
