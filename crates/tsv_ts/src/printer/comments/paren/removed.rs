// Removed-pair comments: kept-pair reprints, operator promotion, removed-paren prepends, and value
// paren line-comment shells.

use super::super::{CommentSpacing, Printer, RunLeadingBlank};
use crate::ast;
use crate::printer::expressions::operators::SeqLayout;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// The comments between an expression's end and a following `)`, as ready-to-append
    /// separator+comment parts, plus whether they force the broken `(⏎\texpr // c⏎)` frame.
    ///
    /// **A printer that synthesizes its own `(`…`)` owns this gap** — no enclosing emitter
    /// can see between those parens, so a comment left unclaimed here is DROPPED, not
    /// relocated. Both such printers call this: the stripped-paren restorer below and
    /// `build_comment_bound_pair_doc`, which lacked the gap entirely
    /// (`parenthesized/jsdoc_cast_trailing_paren_comment`).
    ///
    /// The separator is newline-aware — a comment the author put on a new line relative to
    /// the *previous item* (the expression, or the prior comment) breaks; otherwise it
    /// trails inline. Tracking the previous item rather than `expr_end` keeps a same-line
    /// group together (`x⏎ /* a */ // b`) while stopping a line comment that follows
    /// another comment from being swallowed by it. In the inline case every comment is a
    /// same-line block comment, so the rule collapses to a plain space.
    ///
    /// Returns `None` when the gap is empty, so callers keep their no-comment fast path.
    pub(crate) fn trailing_paren_comment_parts(
        &self,
        expr_end: u32,
        boundary_end: u32,
    ) -> Option<(DocBuf, bool)> {
        if !self.has_trailing_paren_comments(expr_end, boundary_end) {
            return None;
        }
        let d = self.d();

        // A line comment runs to end-of-line, an own-line block comment was authored on
        // its own line, and a multi-line block spans lines of its own — in every case the
        // shell already occupies more than one line, and a shell that breaks expands
        // rather than gluing its content to the `(` (the same rule
        // `build_expanded_parenthesized_union_opt` states for a breaking paren). Without
        // the `multiline` term the two authorings of one comment disagreed: `(⏎\tx // c⏎)`
        // expanded while `(x /* m1⏎m2 */)` stayed glued, at the same gap and for the same
        // reason.
        let needs_break = self
            .comments_to_emit_between(expr_end, boundary_end)
            .any(|c| {
                !c.is_block || c.multiline || self.has_newline_between(expr_end, c.span.start)
            });

        let mut parts = DocBuf::new();
        let mut prev_end = expr_end;
        for comment in self.comments_to_emit_between(expr_end, boundary_end) {
            if self.has_newline_between(prev_end, comment.span.start) {
                parts.push(d.hardline());
            } else {
                parts.push(d.text(" "));
            }
            parts.push(self.build_comment_doc(comment));
            prev_end = comment.span.end;
        }
        Some((parts, needs_break))
    }

    /// Build expression doc re-adding the stripped grouping parens around trailing
    /// comments, producing `(expr /* c */)` or `(\n\texpr // c\n)`.
    ///
    /// Used where stripping the parens would relocate the comment — arrow bodies
    /// (prettier moves the comment into the params) and other non-sequence operands
    /// with an own-line/line trailing comment. Keeping the parens preserves the
    /// comment where the user wrote it. (Sequence operands take the dedicated
    /// `build_sequence_doc_value` path, which keeps the comment inside the sequence's
    /// own parens instead of adding a second pair.)
    pub(in crate::printer) fn build_expression_doc_keep_paren_comments(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        layout: SeqLayout,
    ) -> DocId {
        let expr_end = expr.span().end;

        // A sequence self-parenthesizes, so it takes the shared arm rather than the
        // paren-restoring path below — `build_expression_doc` would emit its parens and
        // this method would re-wrap them (`() => ((1, 2, 3) /* c */)`). `layout` is the
        // caller's: an arrow body hangs its operands, the ASI-shell operands align.
        if let ast::ExpressionKind::SequenceExpression(seq) = &expr.kind {
            return self.build_shell_sequence_doc(*seq, expr.span, expr_end, boundary_end, layout);
        }

        // The pair's run opens where the value's PRINTED content ends: a comment written last
        // in a stripped shell down its right spine (`(a + (b // c⏎) // d⏎)`) is this pair's
        // to print, ahead of the run written after the shell, as the bare spelling
        // `(a + b // c⏎// d⏎)` prints it. Left to the value, a `//` there deferred past the `)`,
        // behind the inline run, where the two welded onto one line. Every caller reaches
        // this arm with a comment already past the value, so the shell is retained either way.
        let gap = self.pair_trailing_gap_start(expr);
        let inner =
            self.with_claimed_right_spine_run(gap, expr_end, || self.build_expression_doc(expr));
        self.build_kept_paren_shell_doc(inner, gap, boundary_end)
            .unwrap_or(inner)
    }

    /// The RETAINED shell's rendering: the value inside the pair the author wrote, with
    /// the operand→`)` run behind it — inline where the run is a same-line block, on the
    /// operand's own indented line where a `//` or an own-line comment forces the pair
    /// open ([`Self::trailing_paren_comment_parts`] decides which).
    ///
    /// `inner` is whatever renders the value at this position, so the ordinary expression
    /// doc and a frozen verbatim slice share one rendering rather than two. `None` says
    /// the gap holds nothing to emit, leaving the caller its own bare form.
    pub(super) fn build_kept_paren_shell_doc(
        &self,
        inner: DocId,
        expr_end: u32,
        boundary_end: u32,
    ) -> Option<DocId> {
        let d = self.d();
        let (comment_parts, needs_break) =
            self.trailing_paren_comment_parts(expr_end, boundary_end)?;

        Some(if needs_break {
            let mut indent_parts: DocBuf = smallvec![d.hardline(), inner];
            indent_parts.extend(comment_parts);
            d.concat(&[
                d.text("("),
                d.indent(d.concat(&indent_parts)),
                d.hardline(),
                d.text(")"),
            ])
        } else {
            let mut parts: DocBuf = smallvec![d.text("("), inner];
            parts.extend(comment_parts);
            parts.push(d.text(")"));
            d.concat(&parts)
        })
    }

    /// [`Self::build_kept_paren_shell_doc`] over a FROZEN value's verbatim slice — the
    /// retained arm of [`Self::build_shell_value_doc`] and the frozen sequence's own
    /// required pair, which is the same emission.
    ///
    /// The pair is unconditional here, unlike the unfrozen twin's bare fallback: every
    /// path that reaches this one prints a `)` in the output (the position's clarity pair,
    /// or the sequence's required one), so a gap that turns out to hold nothing to emit
    /// still owes the parens.
    ///
    /// The **arrow body** asks it directly rather than through [`Self::build_shell_value_doc`]:
    /// its retained-paren arm reassembles the body itself
    /// ([`Printer::build_arrow_expression_body`]), and answering that gap with a bare
    /// `parens()` would leave it with no emitter and DROP the comment inside it
    /// (`docs/comments.md` hazard 4). One emitter, so the frozen and unfrozen forms of every
    /// retained shell keep agreeing about where the comment renders.
    pub(crate) fn build_frozen_kept_paren_doc(&self, frozen: Span, boundary_end: u32) -> DocId {
        let inner = self.build_frozen_node_doc(frozen);
        self.build_kept_paren_shell_doc(inner, frozen.end, boundary_end)
            .unwrap_or_else(|| self.d().parens(inner))
    }

    /// Promote block comments that appear before an assignment operator to the LHS.
    ///
    /// In `a /* comment */ = b`, the comment is between `left.span().end` and `right.span().start`
    /// but positioned before the `=` in source. Prettier places such comments before the operator,
    /// so we promote them to the LHS doc.
    ///
    /// Returns the promoted comments doc (with leading space) and the new RHS comment start
    /// position, or None if no comments need promoting.
    ///
    /// **Block comments only** — the ones that can sit inline before the operator. A
    /// comment that cannot (a `//`, or a multiline block the author broke after)
    /// stays put and takes the operator's tail with it onto a continuation line;
    /// that gap is answered by [`Printer::build_operator_value_continuation`], which
    /// the caller consults first. Emitting such a comment here would swallow the
    /// operator into it; leaving it to the RHS emitter would relocate it *past* the
    /// operator.
    ///
    /// `op_pos` is the operator's offset, found once by the caller
    /// ([`Printer::find_operator_in_source`]) and shared with that gate.
    pub(crate) fn promote_comments_before_operator(
        &self,
        start: u32,
        op_pos: u32,
    ) -> Option<(DocId, u32)> {
        let d = self.d();
        // Collect block comments that appear before the operator
        let mut promoted_parts = DocBuf::new();
        let mut last_promoted_end = start;
        for comment in self.comments_to_emit_between(start, op_pos) {
            if comment.is_block {
                promoted_parts.push(d.text(" "));
                promoted_parts.push(self.build_comment_doc(comment));
                last_promoted_end = comment.span.end;
            }
        }

        if promoted_parts.is_empty() {
            None
        } else {
            Some((d.concat(&promoted_parts), last_promoted_end))
        }
    }

    /// Find the position of an operator string between two positions, skipping
    /// whitespace and comments in the source.
    ///
    /// The multi-byte sibling of [`Printer::find_equals_position`] (a bare `=`, with a
    /// midpoint fallback rather than `None`); both step over comments through
    /// [`tsv_lang::source_scan::skip_comment`], so a `//` or `/* */` in the gap can
    /// never hide the operator behind its text.
    pub(crate) fn find_operator_in_source(
        &self,
        start: u32,
        end: u32,
        operator: &str,
    ) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let op_bytes = operator.as_bytes();
        let op_len = op_bytes.len();
        let end_usize = end as usize;
        let mut i = start as usize;

        while i + op_len <= end_usize {
            if let Some(past_comment) = tsv_lang::source_scan::skip_comment(bytes, i, end_usize) {
                i = past_comment;
                continue;
            }
            if &bytes[i..i + op_len] == op_bytes {
                return Some(i as u32);
            }
            i += 1;
        }
        None
    }

    /// Prepend comments from removed parentheses to a doc.
    ///
    /// When parentheses are removed during parsing (e.g., `(/* comment */ expr)` becomes `expr`),
    /// the expression's span extends to include the removed parens. Comments between
    /// `outer_start` (the paren) and `inner_start` (the expression) need to be preserved.
    ///
    /// Returns the original doc unchanged if no comments or if `outer_start >= inner_start`.
    ///
    /// `node` is the span of the expression whose hoist site this is — the key an armed
    /// left-spine claim names its claimer by ([`Self::removed_paren_comments_opt`]).
    #[inline]
    pub(crate) fn prepend_removed_paren_comments(
        &self,
        node: Span,
        outer_start: u32,
        inner_start: u32,
        doc: DocId,
    ) -> DocId {
        self.prepend_opt(
            self.removed_paren_comments_opt(node, outer_start, inner_start),
            doc,
        )
    }

    /// The run [`Self::prepend_removed_paren_comments`] prepends, on its own — for a
    /// caller that must place it around a doc it has not finished building (the root
    /// conditional, whose run goes OUTSIDE the group it wraps its test in: `docs/comments.md`
    /// §The left-spine shell run). `None` when the gap is empty or inverted, so the two
    /// spellings of the guard cannot drift.
    ///
    /// Under an armed left-spine claim ([`Printer::claimed_left_spine_run`]) the claimer's
    /// site — `node` is its span — prints the claim's whole region, and any other site
    /// prints only the part of its gap past the region, which the claimer already took.
    pub(crate) fn removed_paren_comments_opt(
        &self,
        node: Span,
        outer_start: u32,
        inner_start: u32,
    ) -> Option<DocId> {
        let mut outer_start = outer_start;
        if let Some(claim) = self.claimed_left_spine_run.get() {
            if claim.claimer == node {
                return self
                    .build_rhs_comments_opt(claim.region.start, claim.region.end.max(inner_start));
            }
            if claim.region.start <= outer_start && outer_start < claim.region.end {
                outer_start = claim.region.end;
            }
        }
        (outer_start < inner_start)
            .then(|| self.build_rhs_comments_opt(outer_start, inner_start))
            .flatten()
    }

    /// The retained-shell form for a **statement value** whose authored grouping parens
    /// hold a `//` — `export default (⏎\tx // c⏎)`, `export = (⏎\tx // c⏎)`.
    ///
    /// These positions print no pair of their own around the value, so without this the
    /// comment falls to the statement's terminator gap and defers past the `)` and the
    /// `;`, onto a line that may already hold a `//` — where the two merge into one
    /// comment. Only a **line** comment needs the shell: a block trails without ending
    /// its line, so its relocation past the `;` is lossless and stable, and tsv matches
    /// prettier there.
    ///
    /// Returns the shell and the position just past the retained `)`, which is where the
    /// caller's terminator-gap scan resumes. `None` leaves the caller's plain path alone —
    /// no authored paren, or no `//` inside one.
    pub(crate) fn build_value_paren_line_comment_shell(
        &self,
        value_doc: DocId,
        value_end: u32,
        span_end: u32,
    ) -> Option<(DocId, u32)> {
        let close = self.value_paren_line_comment_close(value_end, span_end)?;
        let shell = self.build_paren_operand_comment_doc(value_end, close, value_doc, ")")?;
        Some((shell, Self::past_grouping_close(close, span_end)))
    }

    /// Where the shell above closes, when it applies — the value's authored grouping `)`
    /// with a `//` inside it. Split out for the caller that must know the close *before*
    /// it can build the value doc (`export =` builds its value inside a keyword-header
    /// closure), so the two answer one question rather than two.
    pub(crate) fn value_paren_line_comment_close(
        &self,
        value_end: u32,
        span_end: u32,
    ) -> Option<u32> {
        let close = self.retained_grouping_close(value_end, span_end)?;
        self.has_line_comments_between(value_end, close)
            .then_some(close)
    }

    /// Where a caller's terminator-gap scan resumes: just past the retained `)`.
    pub(crate) fn past_grouping_close(close: u32, span_end: u32) -> u32 {
        close.saturating_add(1).min(span_end)
    }

    /// The one emitter for a comment the author wrote between a **parenthesized**
    /// operand and the `)` that closes its shell — `(x + y /* c */)!`,
    /// `(a?.b // c⏎)!`, `<T>(x /* c */)`.
    ///
    /// tsv keeps such a comment INSIDE the parens, where it was written; prettier
    /// relocates it past the `)` (cataloged as the non-null grouped-operand and
    /// angle-bracket assertion-operand divergences). Four constructs reach this gap and
    /// must answer it identically: the standalone non-null whose operand needs its
    /// parens (`build_ts_non_null_doc`'s needs-parens arm), the chain's parenthesized
    /// base (`ChainNode::Base`'s `paren_comment_end`), the required-paren positions
    /// that never enter a chain — a `new` callee and a template tag
    /// (`build_sealed_non_null_paren_doc`) — and the angle-bracket type assertion,
    /// whose own span is what ends at the `)` (`build_ts_type_assertion_doc`, which
    /// calls from each of its two return paths).
    ///
    /// Returns `None` when the gap holds nothing to emit, leaving the caller to
    /// render its own bare parens — which is what makes the retention the comment's
    /// doing: an empty gap still strips a redundant shell.
    ///
    /// A line-spanning run takes the expanded layout — a `//` cannot trail inline before
    /// the `)` (it would swallow it), and a multi-line block already makes the shell
    /// span lines, where a shell that breaks expands rather than gluing its operand to
    /// the `(` (the rule [`Self::trailing_paren_comment_parts`] states for the same
    /// gap) — so the operand goes multiline with the comment inside; a single-line block
    /// run trails `operand` inline. `operand` is UNSHAPED: the expanded layout is a shell
    /// of its own, so a caller whose operand takes a paren-body shape where it folds asks
    /// [`Self::build_shaped_owned_required_pair_doc`] instead. `close` is what follows the
    /// operand: `")"` where a separate node prints the `!` (or where nothing does),
    /// `")!"` where this doc owns it.
    pub(crate) fn build_paren_operand_comment_doc(
        &self,
        start: u32,
        end: u32,
        operand: DocId,
        close: &'static str,
    ) -> Option<DocId> {
        let d = self.d();
        if self.has_line_spanning_comments_to_emit_between(start, end) {
            // Every comment in this gap was authored AFTER the operand — there is no
            // next node for one to lead — so the whole run trails, in authored order,
            // on the anchored emitter (the layout is vertical: the closer's hardline
            // below ends every line, and flushes the run's deferred `//`s; a boundary
            // instead would end the line first, landing a blank before the closer).
            // A block-only run holding a multi-line block takes the same emitter: it
            // trails inline on the operand's line, and the closer drops below it.
            // A chain-gap classification here is a category error: its `leading_*`
            // buckets would hoist an own-line comment above the operand.
            return Some(self.build_trailing_run_expanded_shell_doc(start, end, operand, close));
        }
        if self.has_comments_to_emit_between(start, end) {
            let trailing = self.build_chain_block_comments_doc(start, end, CommentSpacing::Leading);
            return Some(d.concat(&[d.text("("), operand, trailing, d.text(close)]));
        }
        None
    }

    /// [`Self::build_paren_operand_comment_doc`]'s line-spanning arm — the expanded shell
    /// with `operand` one indent in and the trailing run anchored behind it — for a caller
    /// that has already asked whether the gap holds a line-spanning run.
    pub(in crate::printer) fn build_trailing_run_expanded_shell_doc(
        &self,
        start: u32,
        end: u32,
        operand: DocId,
        close: &'static str,
    ) -> DocId {
        let mut body = DocBuf::with_capacity(3);
        body.push(operand);
        self.push_anchored_trailing_run(&mut body, start, end, RunLeadingBlank::Keep);
        self.compose_expanded_shell_doc(None, &body, close)
    }
}
