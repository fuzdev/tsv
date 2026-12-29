// Sequence expression docs: float-out envelopes, tight and floated runs, line-comment runs.

use super::{
    SeqEdgeHost, SeqEnvelopeRun, SeqLayout, SeqLeadingEdge, SeqParens, SeqTrailing,
    sequence_operand_run,
};
use crate::ast::{self, Expression, ExpressionKind};
use crate::printer::comments::{CommentSpacing, printed_left_spine_step};
use crate::printer::{CommentVec, Printer};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};

/// A comma gap between two operands, split between the one ahead of it and the next.
struct SequenceGap {
    /// Where the gap opens: the end of the operand ahead of it.
    start: u32,
    /// Where that operand's trailing claim ends, and the next operand's leading run opens.
    split: u32,
    /// The gap's comma, looked up only where the gap holds a comment.
    comma: Option<u32>,
    /// The run past the comma that stays on its line ([`Printer::comma_line_run_end`]), as a
    /// span opening just past the comma.
    run: Option<Span>,
}

impl<'a> Printer<'a> {
    /// Build a Doc for a sequence expression
    ///
    /// Redundantly-parenthesized operand comments anchored to the sequence's
    /// outer *edges* float OUT of the sequence parens, matching prettier's fixed
    /// point: a leading comment on the first operand (`((/* c */ x), y)`) is
    /// emitted before the opening `(` (`/* c */ (x, y)`) and a trailing comment
    /// on the last operand (`(x, (y /* c */))`) after the closing `)`
    /// (`(x, y) /* c */`). Each floated comment keeps its source line-treatment —
    /// own-line (hardline) when a newline separates it from the operand, inline
    /// (space) otherwise. Preserving the line-treatment is what makes the float
    /// idempotent even when the sequence is nested inside surrounding comments (a
    /// naive always-inline float re-collapses on the second pass).
    /// See operand_edge_comment_prettier_divergence.
    ///
    /// Interior operand comments (between two operands) stay stripped + inline on
    /// the comma-gap path below and match prettier — see operand_comments.
    ///
    /// This is the statement/throw/call-argument default (the comment floats out).
    /// Value positions (return / variable init / assignment RHS / arrow body)
    /// instead keep the last operand's trailing comment INSIDE the parens — see
    /// [`Self::build_sequence_doc_value`].
    ///
    /// `layout` is the orthogonal [`SeqLayout`] axis — the caller's position decides it,
    /// since tsv has no parent pointer to read it from.
    pub(in crate::printer) fn build_sequence_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        layout: SeqLayout,
    ) -> DocId {
        // Float-out path: the last operand's trailing comment is the caller's job
        // (it lives in the stripped grouping-paren gap, outside `span`), so the
        // in-sequence trailing scan stops at `span.end`.
        let parens = SeqParens::FloatOut { held: None };
        self.build_sequence_doc_inner(seq, span, span.end, parens, layout)
    }

    /// A `yield` or unary operator's operand: a sequence there hangs inside its pair
    /// ([`SeqLayout::Hanging`], prettier's `printSequenceExpression` arm for a sequence
    /// that is the argument of a `return`, `throw`, `yield` or unary operator), every other
    /// operand prints as anywhere. The owned leading comment seam is this caller's, since
    /// `build_sequence_doc` is not `build_expression_doc`.
    ///
    /// Not in a Svelte template expression (`{#if !(a, b)}`, embedded or a braced head with
    /// no hang to offer), whose sequences keep the layout the host gives them: a hanging `)`
    /// in a block head drops the head's `}` onto a line of its own.
    // TODO: a template value position (`{x = !(a, b)}`) could take the hanging layout too,
    // as prettier's estree printer gives it there; no fixture has the authoring yet.
    pub(in crate::printer) fn build_hanging_sequence_operand_doc(
        &self,
        operand: &Expression,
    ) -> DocId {
        if let ExpressionKind::SequenceExpression(seq) = &operand.kind
            && self.embed.mode == tsv_lang::LayoutMode::Standalone
            && !self.embed.jsdoc_cast_cannot_hang
        {
            let doc = self.build_sequence_doc(*seq, operand.span, SeqLayout::Hanging);
            self.prepend_owned_leading_comment(operand, doc)
        } else {
            self.build_expression_doc(operand)
        }
    }

    /// Bare variant: the comma-joined operands **without** the sequence's own
    /// wrapping parens (and without the paren-gap edge-comment floats). Used where an
    /// enclosing construct already supplies the required grouping parens and owns the
    /// edge gaps, the leading one included: the comments between the sequence's start and its
    /// first operand's text (a shell on that operand's left spine holds them) are the caller's
    /// to print, through its own leading gap's emitter, up to `edge.end`
    /// ([`Self::sequence_leading_edge`]).
    ///
    /// Four kinds of caller supply the pair: a restricted-production (`return` / `throw` /
    /// `yield` / `yield*`) argument forced into the hanging `kw (⏎ // c⏎ body⏎)` form by a
    /// leading own-line comment ([`Self::build_restricted_production_paren_doc`]), a
    /// comment-bound pair (a JSDoc cast's, a glued block's), a value shell kept open for its
    /// trailing comment, and an ASI-sensitive operand's shell
    /// ([`Self::build_asi_operand_shell_doc`]). Self-parenthesizing there would double the
    /// parens (`return (⏎ (a, b)⏎)`); prettier keeps the sequence bare inside the one pair
    /// the comment break already needs.
    ///
    /// [`SeqLayout::Aligned`] is not a choice here: the enclosing construct has already
    /// emitted the hanging geometry (its `(`, indent and softlines), so the operands only
    /// have to join.
    ///
    /// `trailing_end` bounds the LINE-COMMENT gate alone — bare mode emits nothing past the
    /// last operand, so it says how far the region this builder must break for reaches. A
    /// caller that prints the trailing run BESIDE the operands (the hanging pair's, which
    /// glues it to the last operand) hands `seq.span.end` and takes the break; one that
    /// prints it BELOW them, on the shell's own line, hands the position its own gap opens
    /// at, so a `//` it will print itself does not also split the run
    /// ([`Printer::build_kept_paren_shell_doc`] — the operands settle flat on the second
    /// pass either way, so counting it here costs the first pass its fixed point). A position
    /// ahead of the last operand's end is where the caller's gap opens: the shells from there on
    /// are its to print, and the operands' own emitters decline them.
    pub(in crate::printer) fn build_sequence_doc_bare(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        trailing_end: u32,
        edge: SeqLeadingEdge,
    ) -> DocId {
        let parens = SeqParens::Bare(edge);
        self.build_sequence_doc_inner(seq, span, trailing_end, parens, SeqLayout::Aligned)
    }

    /// How the comments on the leading edge of a sequence printed bare are split between the
    /// construct around it and its own builder ([`SeqLeadingEdge`]): `span` is the sequence's,
    /// and `host` says where the construct puts its share.
    ///
    /// The construct prints the edge through its own gap's emitter, as one run with the
    /// comments it already owns ahead of the sequence, so the answer is a position and a claim,
    /// never a built doc: two docs would split one run's separators, and a layout decided
    /// before anything is built ([`Printer::asi_operand_shell_plan`]) has none to read.
    ///
    /// The run reaches past the first operand's own start where a shell below it holds a
    /// comment (`((/* c */⏎a).b, c)`): left to that operand's hoist site it would print inside
    /// the sequence's group, where its line break splits the operands. The claim
    /// ([`Printer::left_spine_run_claim`]) takes it from there. No claim over a shell holding a
    /// type cast's comment, which the operand's sites keep, nor where a directive in the edge
    /// freezes the first operand, whose slice holds its shells.
    pub(in crate::printer) fn sequence_leading_edge(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        host: SeqEdgeHost,
    ) -> SeqLeadingEdge {
        let head = self.view.expr(self.view.expr_list(seq.expressions)[0]);
        let head_start = head.span().start;
        // An enclosing construct's claim stops at a pair that prints, and every host prints one
        // around the sequence.
        debug_assert_eq!(
            self.past_claimed_left_spine_run(span.start),
            span.start,
            "an enclosing claim covers the edge of a sequence printed bare"
        );
        let in_shell = matches!(host, SeqEdgeHost::OperandShell);
        let head_in_pair = in_shell && self.sequence_head_opens_pair(seq, head);

        if (head_in_pair || matches!(host, SeqEdgeHost::AheadOfPair))
            && let Some(cast) = self
                .comments_to_emit_between(span.start, head_start)
                .find(|c| self.is_unbound_cast_comment(c))
        {
            return SeqLeadingEdge {
                end: cast.span.start,
                held: Some(Span::new(cast.span.start, head_start)),
                claim: None,
            };
        }
        // Keyed on an empty span at the sequence's start, which no node has: every site below
        // must decline the region.
        let claims_below = !matches!(host, SeqEdgeHost::CastPair)
            && !self.member_gap_frozen(span.start, head_start);
        let claim = claims_below
            .then(|| {
                let claimer = Span::new(span.start, span.start);
                self.left_spine_run_claim(claimer, head_start, head, || true)
            })
            .flatten()
            .filter(|claim| {
                matches!(host, SeqEdgeHost::HangingPair)
                    || !self
                        .comments_to_emit_between(claim.region.start, claim.region.end)
                        .any(|c| self.is_unbound_cast_comment(c))
            });
        let end = match claim {
            Some(claim) => claim.region.end,
            // A block glued to the operand's first token prints with it, inside the operand's
            // pair or one further down its left spine (`(/* c */ function () {})()`): the
            // construct's gap ends ahead of it.
            None if head_in_pair || (in_shell && self.left_spine_prints_pair(head)) => self
                .owned_leading_comment_at(head_start)
                .map(|c| c.span.start)
                .filter(|start| *start >= span.start)
                .unwrap_or(head_start),
            None => head_start,
        };
        SeqLeadingEdge {
            end,
            held: None,
            claim,
        }
    }

    /// Whether the first operand of `seq`, `head`, opens on a pair of its own: a nested
    /// sequence's, or the one its position adds ([`Self::sequence_operand_takes_pair`]). Asked
    /// ahead of the sequence's build, so the pairs a comparison region keeps are marked first.
    fn sequence_head_opens_pair(&self, seq: ast::SequenceExpression, head: &Expression) -> bool {
        self.mark_relational_sibling_authored_pairs(
            self.view
                .expr_list(seq.expressions)
                .iter()
                .copied()
                .map(Some),
        );
        matches!(head.kind, ExpressionKind::SequenceExpression(_))
            || self.sequence_operand_takes_pair(head)
    }

    /// Whether a pair the printer adds down `expr`'s left spine is the first token it prints
    /// ([`printed_left_spine_step`]).
    fn left_spine_prints_pair(&self, expr: &Expression) -> bool {
        let mut node = expr;
        while let Some((child, parenthesized)) =
            printed_left_spine_step(self.view, node, self.in_for_init.get())
        {
            if parenthesized {
                return true;
            }
            node = child;
        }
        false
    }

    /// Whether a sequence prints a pair around its operand `expr`: one a comparison region
    /// keeps, or an assignment's clarity pair.
    fn sequence_operand_takes_pair(&self, expr: &Expression) -> bool {
        self.sequence_operand_pair_is_kept(expr)
            || (matches!(expr.kind, ExpressionKind::AssignmentExpression(_))
                && !self.region_withholds_pair(expr))
    }

    /// The run a sequence's first operand prints against itself ([`SeqLeadingEdge::held`]):
    /// glued, whatever line the author broke, since the operand is what the comment stands
    /// ahead of and any pair between the two would be cast. A `//` in the run, or a
    /// format-ignore directive, keeps its line.
    fn build_held_leading_run_opt(&self, held: Span) -> Option<DocId> {
        if self
            .comments_to_emit_between(held.start, held.end)
            .any(|c| !c.is_block || self.is_honored_directive(c))
        {
            self.build_rhs_comments_opt(held.start, held.end)
        } else {
            self.build_inline_comments_between_doc_trailing_space_opt(held.start, held.end)
        }
    }

    /// Value-position variant: a trailing comment on the last operand stays
    /// **inside** the parens (`return (a, b /* c */)` / `const x = (a, b // c)`)
    /// rather than floating out after `)`. Prettier keeps sequence/assignment
    /// trailing comments inside the added parens in value positions (return arg,
    /// variable init, assignment RHS) — its #19263 — while floating them out in
    /// statement / throw / call-argument positions. Callers in value positions use
    /// this; everything else uses [`Self::build_sequence_doc`].
    ///
    /// `trailing_end` is where the stripped grouping `)` sits (the comment between
    /// the last operand and it must be kept inside) — the caller finds it because
    /// it falls *outside* `seq.span` (the grouping parens aren't part of the node).
    pub(in crate::printer) fn build_sequence_doc_value(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        trailing_end: u32,
        layout: SeqLayout,
    ) -> DocId {
        self.build_sequence_doc_inner(seq, span, trailing_end, SeqParens::KeepInside, layout)
    }

    /// The doc for sequence operand `i` — the freeze-aware twin of the plain
    /// `build_expression_doc`, shared by both sequence layouts so neither spells the
    /// dispatch (nor the assignment-paren rule) itself.
    ///
    /// **Rule A** over the operand list: an own-line directive in the gap after the
    /// previous operand's comma freezes the FOLLOWING operand over its own node span, and
    /// the separating `,` stays parent-owned. The FIRST operand's gap is the sequence's own
    /// erased-paren region instead ([`Printer::left_spine_operand_frozen_span`]): a directive
    /// the author wrote inside grouping parens the parser dropped sits between the sequence's
    /// span start and that operand's, which is inside the node and so invisible to the
    /// enclosing value head. A directive ahead of the whole node is that head's question
    /// ([`Printer::value_head_frozen_span`]).
    ///
    /// The assignment clarity parens are the printer's, not the author's, so they land
    /// OUTSIDE the frozen slice, exactly as an argument's do
    /// ([`Printer::build_frozen_arg_doc`]); a nested sequence operand's own grouping parens
    /// are re-synthesized by [`Printer::build_frozen_expression_doc`], since slicing the
    /// node span alone would drop them and change what the operand means.
    ///
    /// The first operand prints the run `parens` holds for it ([`SeqParens::held`]) directly
    /// ahead of its text, inside every pair that opens there: this one, a nested sequence's,
    /// and that sequence's first operand's.
    fn build_sequence_operand_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        i: usize,
        parens: SeqParens,
    ) -> DocId {
        let d = self.d();
        let expr = self.view.expr(self.view.expr_list(seq.expressions)[i]);
        let frozen = if i > 0 {
            self.gap_frozen_span(
                self.view
                    .expr(self.view.expr_list(seq.expressions)[i - 1])
                    .span()
                    .end,
                expr.span(),
            )
        } else {
            self.left_spine_operand_frozen_span(span.start, expr)
        };
        // A later operand's MULTI-LINE owned comment is claimed here, outside the operand's own
        // group: the comma gap's run is emitted on the to-emit axis and never sees it, so claimed
        // by the innermost node its hard break explodes an operand prettier keeps flat
        // (`(a, // x⏎/* y⏎*/ b ? c : d)`). The first operand's is the run builders' claim
        // ([`Printer::build_doc_with_outermost_owned_comment_at`]), which the `Hanging` line-comment
        // twin declines on purpose.
        let region_pair = self.sequence_operand_pair_is_kept(expr);
        let in_pair = self.sequence_operand_takes_pair(expr);
        let held = parens.held().filter(|_| i == 0);
        if let Some(frozen) = frozen {
            let core = match held.and_then(|held| self.build_held_leading_run_opt(held)) {
                Some(run) => {
                    let slice = d.concat(&[run, self.build_frozen_node_doc(frozen)]);
                    if matches!(expr.kind, ExpressionKind::SequenceExpression(_)) {
                        d.parens(slice)
                    } else {
                        slice
                    }
                }
                None => self.build_frozen_expression_doc(expr, frozen),
            };
            return if in_pair { d.parens(core) } else { core };
        }
        let build = || match (held, &expr.kind) {
            (None, _) if i == 0 => self.build_expression_doc(expr),
            (None, _) => self.build_expression_doc_claiming_outermost(expr),
            (Some(_), ExpressionKind::SequenceExpression(nested)) => self.build_sequence_doc_inner(
                *nested,
                expr.span,
                expr.span.end,
                SeqParens::FloatOut { held },
                SeqLayout::Aligned,
            ),
            (Some(held), _) => {
                let run = self.build_held_leading_run_opt(held);
                self.prepend_opt(run, self.build_expression_doc(expr))
            }
        };
        if !in_pair {
            return build();
        }
        if !region_pair {
            return d.parens(build());
        }
        // A region's pair stands between the operand's stripped shells and the comma gaps, as
        // at a list element's ([`Printer::build_list_value_pair_doc`]).
        self.build_pair_between_edge_runs(expr, || d.parens(build()))
    }

    /// Shape a comma-joined operand run per [`SeqLayout`] — prettier's three arms in one
    /// place, shared by the block-comment path and its line-comment twin so the two cannot
    /// answer the geometry differently. The parens (when there are any) sit outside the
    /// group, as prettier's do: they are added by the paren machinery, not by
    /// `printSequenceExpression`.
    ///
    /// `first_end` is where the FIRST operand's docs end in `inner` (the index of its `,`),
    /// and only `Indented` reads it — but it is why that arm cannot be spelled
    /// `group(indent(run))`. ⚠️ **An `indent` reaches every line inside it, including the
    /// ones an operand breaks ITSELF.** Prettier indents per continuation
    /// (`[first, ",", indent([line, next]), …]`), so a first operand that breaks internally
    /// — an assignment with a ternary RHS, `((a = b ? c : fn()), …)` — keeps its own lines at
    /// the base column. Wrapping the whole run instead pushed them one level in, which
    /// `prettier/tests/format/js/sequence-break/break.js` is the standing check for.
    pub(in crate::printer) fn build_sequence_layout_doc(
        &self,
        inner: &[DocId],
        first_end: usize,
        layout: SeqLayout,
    ) -> DocId {
        let d = self.d();
        match layout {
            SeqLayout::Aligned => d.group(d.concat(inner)),
            SeqLayout::Indented => {
                let (first, rest) = inner.split_at(first_end.min(inner.len()));
                d.group(d.concat(&[d.concat(first), d.indent(d.concat(rest))]))
            }
            // The expanding-parens body every other paren pair that drops its content onto
            // its own lines already uses — the shape, not a copy of it.
            SeqLayout::Hanging => self.build_expanding_parens_body_doc(d.concat(inner)),
        }
    }

    /// Wrap a built operand run in the sequence's own paren ENVELOPE: the first operand's
    /// leading-edge comments floated out before `(`, the run, `)`, and the last operand's
    /// trailing-edge comments floated out after it.
    ///
    /// The two builders differ only in how they assemble the run — the envelope around it is
    /// one question with one answer, so they share this rather than each spelling it. That is
    /// the standing hazard in a pair of parallel printers: the halves that look incidental are
    /// where they drift.
    ///
    /// `SeqParens::Bare` has no envelope at all: the enclosing construct supplies the parens
    /// and owns both edge gaps. `KeepInside` keeps the trailing comments inside the run (the
    /// caller has already appended them), so only the float-out mode reaches the epilogue.
    ///
    /// `float_run` is the trailing run the float-out mode CLAIMED for this envelope
    /// ([`Self::sequence_float_run`], [`Self::sequence_tight_run`]), printed in place of the
    /// last operand's own trailing gap; with none, an enclosing float claim that already
    /// holds that gap prints it.
    fn build_sequence_envelope_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        body: DocId,
        parens: SeqParens,
        float_run: Option<SeqEnvelopeRun>,
    ) -> DocId {
        if matches!(parens, SeqParens::Bare(_)) {
            return body;
        }
        let d = self.d();
        let (run_start, run_end) = sequence_operand_run(self.view, seq);
        let mut parts = DocBuf::with_capacity(4);
        // Under its own left-spine claim the envelope floats the whole claimed region;
        // under an enclosing one it floats only what lies past that region, which the
        // enclosing claimer prints.
        let (float_start, float_end) = match self.claimed_left_spine_run.get() {
            Some(claim) if claim.claimer == span => (span.start, claim.region.end.max(run_start)),
            _ => (self.past_claimed_left_spine_run(span.start), run_start),
        };
        if float_start < float_end {
            self.append_floated_leading_comments(&mut parts, float_start, float_end);
        }
        parts.push(d.text("("));
        parts.push(body);
        parts.push(d.text(")"));
        if let Some(SeqEnvelopeRun::Shell(run)) = float_run {
            // The bare spelling's fixed point: the follower's own retained shell, the run
            // after the sequence's `)` and inside the shell's.
            let pair = d.concat(&parts);
            return self.build_trailing_run_expanded_shell_doc(run.start, run.end, pair, ")");
        }
        if let Some(SeqEnvelopeRun::Float(run)) = float_run {
            // The claimed run defers a `//` or an own-line comment past the `)` as the bare
            // spelling's does, and the flush-scoped break holds it there: it forces only the
            // group whose line opportunity follows the comment (a statement header's closer,
            // a ternary's `?`, a call's `)`), so the comment ends its line inside the
            // construct it was written in, and the operand run, which closed before it, stays
            // flat.
            if self.append_trailing_paren_comments(&mut parts, run.start, run.end) {
                parts.push(d.flush_break());
            }
        } else if !matches!(parens, SeqParens::KeepInside)
            && !self
                .claimed_right_spine_run
                .get()
                .is_some_and(|claim| claim.start <= run_end && span.end <= claim.end)
        {
            // Same-line block comments stay inline (`(x, y) /* c */`); own-line block
            // comments defer via `line_suffix` (`append_trailing_paren_comments`) so they
            // land past the enclosing comma/semicolon — where they re-parse to, keeping the
            // float idempotent.
            self.append_trailing_paren_comments(&mut parts, run_end, span.end);
        }
        d.concat(&parts)
    }

    fn build_sequence_doc_inner(
        &self,
        seq: ast::SequenceExpression,
        seq_span: Span,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
    ) -> DocId {
        // The envelope is a pair the first operand prints inside, so a comment in a shell
        // on that operand's left spine leads the whole sequence, floated out ahead of the
        // `(` with the edge (`Printer::left_spine_run_claim`). `Bare` prints no envelope: the
        // run is its caller's, and so is the claim over it ([`Self::sequence_leading_edge`]).
        let claim = match (parens, self.view.expr_list(seq.expressions).first()) {
            (SeqParens::Bare(edge), _) => edge.claim,
            (_, None) => None,
            (_, Some(first)) => {
                self.left_spine_run_claim(seq_span, seq_span.start, self.view.expr(*first), || true)
            }
        };
        self.with_left_spine_claim(claim, || {
            self.build_sequence_doc_claimed(seq, seq_span, trailing_end, parens, layout)
        })
    }

    /// [`Self::build_sequence_doc_inner`] under its left-spine claim.
    fn build_sequence_doc_claimed(
        &self,
        seq: ast::SequenceExpression,
        seq_span: Span,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
    ) -> DocId {
        self.mark_relational_sibling_authored_pairs(
            self.view
                .expr_list(seq.expressions)
                .iter()
                .copied()
                .map(Some),
        );
        // Where this builder's comment scans open: the FIRST OPERAND, never `seq_span.start`.
        // The leading edge between the two — the grouping `(` the parser stripped from that
        // operand, and any comment inside it — is emitted by someone else in every mode:
        // the envelope floats it out ahead of the pair it prints
        // (`append_floated_leading_comments`, the self-parenthesizing modes), and in `Bare`
        // mode the enclosing construct supplies the pair and emits the edge ahead of the
        // operand run (`Self::sequence_leading_edge`), or the first operand prints the part
        // held for it inside its own pair (`SeqLeadingEdge::held`). So a `//` on that
        // edge must not force the operands apart for a comment this builder never prints:
        // `(⏎// c⏎a), b;` floated the comment out and still broke the operands, which the
        // reparse — the comment now ahead of the statement — printed flat (F1);
        // `return (⏎// c⏎a), b` settles on `a, b` the same way.
        let (interior_start, last_operand_end) = sequence_operand_run(self.view, seq);
        // A claimed left-spine region is the envelope's to float — or the enclosing
        // claimer's to print — so it no more breaks the operands than the edge does.
        let scan_start = match self.claimed_left_spine_run.get() {
            Some(claim) if claim.claimer == seq_span => claim.region.end.max(interior_start),
            _ => self.past_claimed_left_spine_run(interior_start),
        };
        // Line comments anywhere up to `trailing_end` (incl. the last operand's
        // trailing comment, which lives outside `seq_span` in value positions) need
        // break handling so the comment isn't swallowed by the following comma/operand
        // or the closing `)`.
        // Axis-free: the rule looks only at LINE comments, and ownership binds only a block
        // comment (`owned ⇒ is_block`), so skipping and counting give the same answer.
        // An honored directive routes here too, whatever its spelling: the flat path below
        // emits an inter-operand comment inline before its operand, which would glue an
        // own-line block directive onto the operand's line — an inert placement, so the
        // freeze would be lost on the second pass.
        //
        // In float-out mode the scan stops where the operands' PRINTED content ends
        // ([`Self::sequence_printed_end`]): the stripped shells past it, the last operand's
        // and those down its right spine and its nested sequences' last operands, print
        // after the `)` ([`Self::sequence_float_run`]), so no comment there splits the run,
        // exactly as none in the bare spelling's own grouping gap does.
        let float_out = matches!(parens, SeqParens::FloatOut { .. });
        // The right-spine walk is asked only of a sequence holding a comment: with none, the
        // scan bound and both claims below are moot.
        let printed_end = if matches!(parens, SeqParens::Bare(_))
            || !self.has_comments_to_emit_between(interior_start, trailing_end.max(seq_span.end))
        {
            last_operand_end
        } else {
            self.sequence_printed_end(seq)
        };
        let scan_end = if float_out {
            trailing_end.min(printed_end)
        } else {
            trailing_end
        };
        let float_run = float_out
            .then(|| {
                self.sequence_float_run(seq_span, printed_end)
                    .map(SeqEnvelopeRun::Float)
                    .or_else(|| {
                        self.sequence_tight_run(seq, seq_span)
                            .map(SeqEnvelopeRun::Shell)
                    })
            })
            .flatten();
        // A value position keeps the run INSIDE the pair (prettier #19263), and the stripped
        // shells down the last operand hold it where the bare spelling's own grouping gap
        // does: the pair claims them, so the operand's trailing emitters decline them, and
        // the run prints from the operands' printed end as the bare spelling's gap does
        // ([`Printer::shell_trailing_gap_start`] hands this builder that gap).
        let inside_run = matches!(parens, SeqParens::KeepInside)
            .then(|| self.sequence_inside_run(printed_end, last_operand_end))
            .flatten();
        let last_operand_end = inside_run.map_or(last_operand_end, |run| run.start);
        // A sequence printed bare emits nothing past its operands: from `trailing_end` on, its
        // caller's gap prints those shells, so the operands' own emitters decline them too.
        let caller_run = (matches!(parens, SeqParens::Bare(_)) && trailing_end < last_operand_end)
            .then(|| Span::new(trailing_end, last_operand_end));
        let outer_claim = float_run
            .map(SeqEnvelopeRun::span)
            .or(inside_run)
            .or(caller_run)
            .map(|run| self.claimed_right_spine_run.replace(Some(run)));
        let doc = if self
            .comments_to_emit_between(scan_start, scan_end)
            .any(|c| !c.is_block || self.is_honored_directive(c))
        {
            self.build_sequence_doc_with_line_comments(
                seq,
                seq_span,
                trailing_end,
                parens,
                layout,
                SeqTrailing {
                    float_run,
                    run_end: last_operand_end,
                },
            )
        } else {
            self.build_sequence_doc_block_path(
                seq,
                seq_span,
                interior_start,
                last_operand_end,
                trailing_end,
                parens,
                layout,
                float_run,
            )
        };
        if let Some(outer) = outer_claim {
            self.claimed_right_spine_run.set(outer);
        }
        doc
    }

    /// Where a float-out sequence's operands' PRINTED content ends: down its last operand,
    /// through any nested sequence's last operand (each prints its own envelope, whose
    /// trailing run floats the same way), then down that operand's right spine
    /// ([`Printer::right_spine_printed_end`]). The stripped shells past it close at the
    /// sequence's own end, with nothing but `)`s and trivia between. The walk stops at an
    /// operand a format-ignore directive in its comma gap freezes, whose slice prints its own
    /// shells ([`Printer::gap_frozen_span`], the predicate the operand's own build asks).
    pub(in crate::printer) fn sequence_printed_end(&self, seq: ast::SequenceExpression) -> u32 {
        let mut seq = seq;
        loop {
            let [.., before, last] = self.view.expr_list(seq.expressions) else {
                return self
                    .view
                    .expr_list(seq.expressions)
                    .last()
                    .map_or(0, |e| self.view.expr(*e).span().end);
            };
            let (before, last) = (self.view.expr(*before), self.view.expr(*last));
            self.mark_sequence_region_ahead_of_build(seq);
            if self.member_gap_frozen(before.span().end, last.span().start) {
                return last.span().end;
            }
            match &last.kind {
                ExpressionKind::SequenceExpression(inner) => seq = *inner,
                _ => return self.right_spine_printed_end(last),
            }
        }
    }

    /// The trailing run a float-out sequence's envelope CLAIMS and prints after its `)`:
    /// `[printed_end, span.end)` ([`Self::sequence_printed_end`]), when it holds a line
    /// comment, or only blocks on the operand's line, and no enclosing claim already owns
    /// it.
    ///
    /// The bare spelling `(a, b // c⏎)` has its comment in the sequence's own grouping gap,
    /// outside the node, where at a float-out position the enclosing construct prints it
    /// after the `)` and ends its line inside that construct (at a value position the pair
    /// keeps it inside instead, [`Self::sequence_inside_run`]). The shell spelling `(a, (b // c⏎))` has it inside the
    /// node, in the last operand's stripped shell; the two are the same program and the same
    /// comment position once the shell strips, so the envelope prints the claimed run the
    /// same way, flush-scoped ([`Self::build_sequence_envelope_doc`]), and every emitter
    /// below declines it: the last operand's trailing emitters and a nested sequence's
    /// envelope. A same-line block takes the same place, after the `)` the envelope adds,
    /// where the reparse reads it ([`Printer::minted_pair_trailing_region`] is the binary
    /// operand's and the cast's form of that rule). A run with an own-line block and no `//`
    /// is left where the operand's emitters print it: deferred past a ternary's `?` from the
    /// envelope, the block would print at the envelope's indent, where its reparse reads it
    /// as the test's own trailing comment and prints it elsewhere.
    fn sequence_float_run(&self, span: Span, printed_end: u32) -> Option<Span> {
        if printed_end >= span.end
            || !self.has_comments_to_emit_between(printed_end, span.end)
            || self
                .claimed_right_spine_run
                .get()
                .is_some_and(|claim| claim.start <= printed_end && span.end <= claim.end)
        {
            return None;
        }
        // Ahead of a token that must share the `)`'s line, a multi-line block printed after
        // the `)` would end the expression before it: the cast's keyword rule
        // ([`MintedPairFollower::Keyword`]), at a sequence a cast, a non-null operator or a
        // postfix update follows.
        if self.is_tight_follower_operand(span)
            && self
                .comments_to_emit_between(printed_end, span.end)
                .any(|c| c.multiline)
        {
            return None;
        }
        let mut prev_end = printed_end;
        let claims = self.has_line_comments_between(printed_end, span.end)
            || self
                .comments_to_emit_between(printed_end, span.end)
                .all(|c| {
                    // Past the arm above every comment here is a block.
                    let glued = !self.comment_has_newline_between(prev_end, c.span.start);
                    prev_end = c.span.end;
                    glued
                });
        claims.then(|| Span::new(printed_end, span.end))
    }

    /// Where the trailing run of a sequence that is the operand of a prefix operator, `await`
    /// or `yield` opens, when that operator's own pair prints it: the run a float-out envelope
    /// would claim ([`Self::sequence_float_run`]), where its first comment is a block on the
    /// operands' line. `void (a, (b /* x */))` is then `void ((a, b) /* x */)`, the form of the
    /// bare spelling `void (a, b /* x */)`, whose block the operator's pair already holds.
    ///
    /// Floated past the sequence's `)` with no pair around it (`void (a, b) /* x */`), the block
    /// reads back past the operator, at the statement's `;` or in an enclosing gap. A run that
    /// OPENS with a `//` or an own-line comment never prints there: the envelope defers it past
    /// the line, where its reparse keeps it. Once a block opens the run the rest of it stays
    /// behind the block (`/* x */ // y`).
    ///
    /// Only a **direct** sequence operand: an inner operator's, or a construct's between the
    /// two, has its own pair for the run.
    pub(super) fn sequence_operand_shell_run(&self, operand: &Expression) -> Option<u32> {
        let ExpressionKind::SequenceExpression(seq) = &operand.kind else {
            return None;
        };
        let span = operand.span();
        if !self.has_comments_to_emit_between(span.start, span.end) {
            return None;
        }
        let start = self.sequence_printed_end(*seq);
        let run = self.sequence_float_run(span, start)?;
        let first = self.comments_to_emit_between(run.start, run.end).next()?;
        (first.is_block && !self.comment_has_newline_between(run.start, first.span.start))
            .then_some(start)
    }

    /// The envelope's own trailing region, `[last_operand_end, span.end)` — the stripped
    /// shells past the last operand — holding a multi-line block ahead of a token that must
    /// share the `)`'s line. The token is the follower of
    /// a parent whose operand this sequence IS ([`Self::is_tight_follower_operand`]), never
    /// one past an enclosing construct's `)` or a line break. The envelope prints the region
    /// inside a shell of its own ([`SeqEnvelopeRun::Shell`]), where its line break ends no
    /// expression: the bare spelling's fixed point. A comment before `last_operand_end` is
    /// the last operand's, printed inside the envelope.
    // TODO: a nested last-operand sequence's region (`x = (a, (b2, (b /* x⏎ */)))!`) is its
    // own envelope's, which prints the block inside this one's pair: it parses, but the
    // second pass reads the block in this region and adds the shell. Taking the nested
    // region here instead moves the cast and update spellings to two passes: their second
    // puts the block back inside the pair.
    fn sequence_tight_run(&self, seq: ast::SequenceExpression, span: Span) -> Option<Span> {
        if !self.is_tight_follower_operand(span) {
            return None;
        }
        let (_, last_operand_end) = sequence_operand_run(self.view, seq);
        // No enclosing claim reaches a marked sequence's region: the right-spine walks stop at
        // every follower, and the one pair that claims past its operand (the cast's) never
        // holds a sequence, whose own pair prints first; a unary it holds (`(-f<T>) as T`)
        // ends its operand before any sequence.
        debug_assert!(
            !self
                .claimed_right_spine_run
                .get()
                .is_some_and(|claim| claim.start <= last_operand_end && span.end <= claim.end),
            "a claim covers a tight-follower sequence's trailing region"
        );
        (last_operand_end < span.end && self.trailing_run_breaks_inline(last_operand_end, span.end))
            .then(|| Span::new(last_operand_end, span.end))
    }

    /// Whether [`Printer::append_trailing_paren_comments`] would print a multi-line block of
    /// `[start, end)` INLINE, where its line break lands ahead of whatever follows: before
    /// the run defers (a `//` or an own-line comment opens the deferral, and everything
    /// behind it rides past the enclosing line's end with it). Mirrors that emitter's
    /// inline-versus-defer split, which must move with it. A `//` needs no arm of its own:
    /// it is no multi-line block, and every comment after it opens a line.
    fn trailing_run_breaks_inline(&self, start: u32, end: u32) -> bool {
        let mut prev_end = start;
        for c in self.comments_to_emit_between(start, end) {
            if self.comment_has_newline_between(prev_end, c.span.start) {
                return false;
            }
            if c.multiline {
                return true;
            }
            prev_end = c.span.end;
        }
        false
    }

    /// Builds under `operand` as the operand of a parent that prints a token right behind
    /// it which must share its line ([`Printer::tight_follower_operand`]).
    pub(in crate::printer) fn with_tight_follower_operand<T>(
        &self,
        operand: Span,
        build: impl FnOnce() -> T,
    ) -> T {
        let saved = self.tight_follower_operand.replace(Some(operand));
        let out = build();
        self.tight_follower_operand.set(saved);
        out
    }

    /// Whether the expression at `span` is the operand of a parent that prints a token right
    /// behind it which must share its line ([`Self::with_tight_follower_operand`]).
    pub(in crate::printer) fn is_tight_follower_operand(&self, span: Span) -> bool {
        self.tight_follower_operand.get() == Some(span)
    }

    /// The keep-inside counterpart of [`Self::sequence_float_run`]: the stripped shells
    /// between the operands' printed end and the last operand's end, `[printed_end,
    /// last_operand_end)`, when they hold a comment and no enclosing claim already owns
    /// them. The keep-inside pair prints them as its own trailing gap, inside the `)`.
    fn sequence_inside_run(&self, printed_end: u32, last_operand_end: u32) -> Option<Span> {
        (printed_end < last_operand_end
            && self.has_comments_to_emit_between(printed_end, last_operand_end)
            && !self
                .claimed_right_spine_run
                .get()
                .is_some_and(|claim| claim.start <= printed_end && last_operand_end <= claim.end))
        .then(|| Span::new(printed_end, last_operand_end))
    }

    /// The block-comment path of [`Self::build_sequence_doc_claimed`]: no line comment
    /// splits the operand run.
    #[expect(clippy::too_many_arguments)] // the run's source bounds travel beside its span
    fn build_sequence_doc_block_path(
        &self,
        seq: ast::SequenceExpression,
        seq_span: Span,
        interior_start: u32,
        last_operand_end: u32,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
        float_run: Option<SeqEnvelopeRun>,
    ) -> DocId {
        // A MULTI-LINE block the FIRST operand OWNS prints ahead of the run, outside the
        // layout's group — inside the envelope's `(`, where the author wrote it. Left
        // inside, its body forces the layout group and the operands break one per line
        // where prettier keeps them on one. The **span-keyed** form
        // ([`Printer::build_doc_with_outermost_owned_comment_at`]): the pair here is the
        // sequence's OWN envelope, so there is no enclosing operand node to key on.
        //
        // ⚠️ Below the line-comment branch on purpose, and the twin takes the SAME claim over
        // its own run ([`Self::build_sequence_doc_with_line_comments`]) — one claim per run
        // builder, never one above the branch for both. The two build different runs, and a
        // claim hoisted above the branch would suppress the first operand's own print for a
        // run this closure never assembles.
        let body = self.build_doc_with_outermost_owned_comment_at(
            seq_span.start,
            self.sequence_owned_claim_child(seq, parens),
            || {
                self.build_sequence_operand_run_doc(
                    seq,
                    seq_span,
                    interior_start,
                    last_operand_end,
                    trailing_end,
                    parens,
                    layout,
                )
            },
        );
        self.build_sequence_envelope_doc(seq, seq_span, body, parens, float_run)
    }

    /// The operand a run builder's claim over a multi-line owned block takes that block from
    /// ([`Printer::build_doc_with_outermost_owned_comment_at`]): the first, or none where that
    /// operand prints a held run ahead of its text ([`SeqParens::held`]), or in a pair the
    /// printer adds ([`Self::sequence_operand_takes_pair`]). Printed outside the operand, the
    /// block would trade places with the run, which it comes after, and would stand ahead of the
    /// pair, where the next pass reads it as the whole sequence's.
    fn sequence_owned_claim_child(
        &self,
        seq: ast::SequenceExpression,
        parens: SeqParens,
    ) -> Option<&Expression> {
        let first = self.view.expr_list(seq.expressions).first().copied();
        self.view
            .opt_expr(first.filter(|_| parens.held().is_none()))
            .filter(|first| !self.sequence_operand_takes_pair(first))
    }

    /// The comma-joined operand RUN a sequence's block-comment path builds — the layout's
    /// group, without the paren envelope around it ([`Self::build_sequence_envelope_doc`]).
    ///
    /// Extracted so the owned-comment claim at the call site wraps a named call: the claim
    /// has to cover the whole run build (its suppression is what stops the first operand
    /// printing the comment itself), and inlining the loop into that closure buried it two
    /// levels in. The line-comment twin assembles its own run and takes no claim.
    #[expect(clippy::too_many_arguments)] // the run's four source bounds travel beside its span
    fn build_sequence_operand_run_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        interior_start: u32,
        last_operand_end: u32,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
    ) -> DocId {
        let keep_trailing_inside = matches!(parens, SeqParens::KeepInside);
        let d = self.d();
        let n = seq.expressions.len();
        // The comma-joined operand run the layout shapes; the parens and the floated edge
        // comments around it are the envelope's (`build_sequence_envelope_doc`).
        let mut inner = DocBuf::with_capacity(n * 3);

        // Whole-sequence comment gate: the inter-operand gaps (after/before each comma)
        // all lie within `span`, so with no comment there, every per-operand gap is
        // empty. Skip the per-operand comma scans + the `empty()` comment children on the
        // comment-free common path. Byte-identical (the line-comment path already branched
        // off above, so a present comment here is a block, handled by the full path).
        let seq_has_comments = self.has_comments_to_emit_between(interior_start, span.end);

        // Where the first operand's docs end — the continuation indent starts here, never
        // at the run's own start (see `build_sequence_layout_doc`).
        let mut first_end = 0;
        let mut prev_operand = None;
        for (i, expr) in self.view.expr_list(seq.expressions).iter().enumerate() {
            let is_last = i + 1 == n;
            let expr_start = self.view.expr(*expr).span().start;
            let expr_end = self.view.expr(*expr).span().end;

            if i > 0 {
                if i == 1 {
                    first_end = inner.len();
                }
                // `,` + `line`, prettier's `join([",", line], …)`: the operands break one per
                // line once they no longer fit, which is what keeps a sequence inside the
                // print width. A flat `", "` here made every sequence unbreakable.
                if seq_has_comments {
                    let prev_end = self
                        .view
                        .expr(self.view.expr_list(seq.expressions)[i - 1])
                        .span()
                        .end;
                    // The comma keeps the run the author left on its line. Every comment
                    // ahead of it printed there, behind the previous operand, so the gap is
                    // asked from the comma.
                    let comma = self.find_comma_after(prev_end);
                    let resume = self
                        .push_comma_and_line_run(
                            &mut inner,
                            prev_operand,
                            comma.unwrap_or(prev_end),
                            expr_start,
                        )
                        .or_else(|| comma.map(|comma| comma + 1));
                    inner.push(d.line());
                    // Leading comments of this operand: the rest of the gap after the comma.
                    // Redundant operand parens are stripped, so a comment the user wrote
                    // inside them (`(/* c */ b)`) is preserved inline before the operand.
                    if let Some(resume) = resume {
                        inner.push(self.build_comments_between(
                            resume,
                            expr_start,
                            CommentSpacing::Trailing,
                        ));
                    }
                } else {
                    inner.push(d.text(","));
                    inner.push(d.line());
                }
            }

            let operand = self.build_sequence_operand_doc(seq, span, i, parens);
            inner.push(operand);
            prev_operand = Some(operand);

            // Trailing comments of this operand: the gap before the next comma.
            if seq_has_comments
                && !is_last
                && let Some(comma) = self.find_comma_after(expr_end)
            {
                inner.push(self.build_comments_between(expr_end, comma, CommentSpacing::Leading));
            }
        }
        if keep_trailing_inside {
            // Value position: a same-line block comment stays INSIDE before `)`
            // (`(a, b /* c */)`). Block-only path, so the comments are blocks. The
            // comment lives between the last operand and the grouping `)`
            // (`trailing_end`), outside `span`. Inside `inner`, so a hanging layout's
            // closing softline lands after it rather than between operand and comment.
            // Same emitter as the line-comment builder's arm, not a second spelling of it:
            // [`Printer::build_trailing_comment_doc`]'s block branch IS the `" "` + comment
            // pair this used to hand-roll, and a hand-rolled copy is how the two arms of one
            // rule come to disagree.
            for comment in self.comments_to_emit_between(last_operand_end, trailing_end) {
                inner.push(self.build_trailing_comment_doc(comment));
            }
        }

        self.build_sequence_layout_doc(&inner, first_end, layout)
    }

    /// Emit the first operand's leading-edge comments, floated out before the
    /// sequence's opening `(`, preserving each comment's source line-treatment:
    /// own-line (a newline before the operand) → hardline, inline → space. The
    /// spacing follows each comment and is sized by the gap to the next token (the
    /// following comment, else the operand at `operand_start`). On re-parse these
    /// land in the enclosing context's leading-comment domain, which emits the
    /// same own-line/inline treatment — so the float is idempotent.
    ///
    /// Also a kept value shell's, for the edge of the sequence it prints bare
    /// ([`Printer::build_shell_value_doc`]): the pair is the shell's, and the run leads it as it
    /// leads the envelope.
    pub(in crate::printer) fn append_floated_leading_comments(
        &self,
        parts: &mut DocBuf,
        start: u32,
        operand_start: u32,
    ) {
        let d = self.d();
        let comments: CommentVec<'_> = self
            .comments_to_emit_between(start, operand_start)
            .collect();
        for (i, comment) in comments.iter().enumerate() {
            parts.push(self.build_comment_doc(comment));
            let next = comments.get(i + 1).map_or(operand_start, |c| c.span.start);
            // Comment-adjacency read (real even in canonical mode): a line comment
            // always has a newline before the next token, and gluing content after
            // its inline emission would swallow it.
            if self.comment_has_newline_between(comment.span.end, next) {
                parts.push(d.hardline());
            } else {
                parts.push(d.text(" "));
            }
        }
    }

    /// Sequence layout used when the sequence contains a line comment, which forces
    /// a multiline break so the comment isn't swallowed by the following comma or
    /// operand. Mirrors prettier's `group(join([",", line], parts))`: each comma gap
    /// is partitioned by line — a comment with no newline before it *trails* the
    /// preceding operand (a same-line block stays inline before the comma; a line
    /// comment defers past the comma via `line_suffix`, rendering at end-of-line);
    /// an own-line comment *leads* the next operand on its own line. A `break_parent`
    /// forces the group (and any enclosing call/arg group) to break.
    ///
    /// The outer-edge comments — leading on the first operand, trailing on the last —
    /// still float OUT of the parens via the same helpers as the block-comment path
    /// (`append_floated_leading_comments` / `append_trailing_paren_comments`).
    ///
    /// The geometry is the caller's [`SeqLayout`], the same axis the block path takes — a
    /// forced break doesn't change WHICH layout the position is, only that it happens. Under
    /// `Aligned` a deferred trailing `//` rides its `line_suffix` past the `)` and the
    /// enclosing `;` (`(aa,⏎bb); // c`); under `Hanging` the closing softline flushes it
    /// inside (`return (⏎aa,⏎bb // c⏎);`) — both prettier's, from one rule.
    /// Where an operand gap's same-line TRAILING run ENDS: the start of the first comment
    /// that begins its own line, or that opens a run past the `comma` glued to the next
    /// operand ([`Self::comment_hugs_next_item`], which leads that operand whole); `next_start`
    /// when neither is there.
    ///
    /// **One position, read by both sides of the split** — the previous operand's trailing
    /// emitter takes `[gap_start, here)` and the next operand's leading emitter takes
    /// `[here, next_start)`, so together they PARTITION the gap. The two ran ~40 lines and
    /// one loop iteration apart, each walking the same comments and re-deriving the same
    /// boundary; that is the shape an unclaimed comment (a DROP) or a doubly-claimed one (a
    /// DOUBLE-PRINT) comes out of (`docs/comments.md` §The element-comma seam). Stating it
    /// once is what makes the partition structural.
    ///
    /// Own-line-ness is a SOURCE question asked against the PREVIOUS COMMENT's end, never
    /// the operand's, so a glued chain (`a /* c1 */ /* c2 */, b`) stays one run. The claim
    /// is a prefix by construction: comments are disjoint and ordered, so once one begins
    /// its own line every later one in the gap does too.
    ///
    /// Not [`Self::trailing_claim_end`], whose rule looks FORWARD (does this comment's glue
    /// chain reach the next item's line?) — the statement-gap seam's question, and a
    /// different answer on the same bytes.
    ///
    /// Not asked of a gap whose comma keeps a run on its line ([`Self::sequence_gap`]).
    fn sequence_gap_trailing_end(
        &self,
        gap_start: u32,
        comma: Option<u32>,
        next_start: u32,
    ) -> u32 {
        let mut pos = gap_start;
        for comment in self.comments_to_emit_between(gap_start, next_start) {
            // Comment-adjacency read (real even in canonical mode).
            if self.comment_has_newline_between(pos, comment.span.start)
                || (comma.is_some_and(|comma| comment.span.start > comma)
                    && self.comment_hugs_next_item(comment, next_start))
            {
                return comment.span.start;
            }
            pos = comment.span.end;
        }
        next_start
    }

    /// Split the comma gap behind an operand, once its doc (`operand`) is built. The answer
    /// is carried to the next operand, which prints the gap's other half.
    fn sequence_gap(&self, operand: DocId, start: u32, next_start: u32) -> SequenceGap {
        let comma = self
            .has_comments_to_emit_between(start, next_start)
            .then(|| self.find_comma_in_range(start, next_start))
            .flatten();
        let run = comma.and_then(|comma| {
            let end = self.comma_line_run_end(Some(operand), start, comma, next_start)?;
            Some(Span::new(comma + 1, end))
        });
        SequenceGap {
            start,
            split: run.map_or_else(
                || self.sequence_gap_trailing_end(start, comma, next_start),
                |run| run.end,
            ),
            comma,
            run,
        }
    }

    /// The comments of `gap` that lead the operand at `operand_start`, when a `//` breaks the
    /// sequence: a block run glued to the operand leads it on its line, whole
    /// ([`Self::comment_hugs_next_item`]), and in any other run each comment takes a line of
    /// its own. A run ends where its line does, at a `//` or a newline, and the next one is
    /// asked anew.
    ///
    /// Not [`Self::push_leading_comment_run`], which would join the glued comments of a run that
    /// is not glued to the operand. When the `//` that breaks the sequence ends up behind the
    /// `)`, the next pass reads the sequence without it and lays such a run out another way.
    fn push_sequence_leading_run(&self, parts: &mut DocBuf, gap: &SequenceGap, operand_start: u32) {
        let d = self.d();
        // Whether the run at hand is glued to the operand, asked of its first block.
        let mut glued = None;
        let mut prev_end = gap.split;
        for comment in self.comments_to_emit_between(gap.split, operand_start) {
            if !comment.is_block || self.comment_has_newline_between(prev_end, comment.span.start) {
                glued = None;
            }
            prev_end = comment.span.end;
            let hugs = comment.is_block
                && *glued.get_or_insert_with(|| {
                    gap.comma.is_some_and(|comma| comment.span.start > comma)
                        && self.comment_hugs_next_item(comment, operand_start)
                });
            parts.push(self.build_comment_doc(comment));
            parts.push(if hugs { d.text(" ") } else { d.hardline() });
        }
    }

    fn build_sequence_doc_with_line_comments(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
        trailing: SeqTrailing,
    ) -> DocId {
        // The claim the block path takes, at the twin that shares the question
        // ([`Printer::build_doc_with_outermost_owned_comment_at`]). Without it the twin
        // leaves a multi-line owned block inside the layout group and breaks the operands,
        // while the NEXT pass — the `//` now deferred past the `)`, so the block path runs
        // — keeps them flat: an F1 wobble at a fixed point neither formatter has (prettier
        // settles flat too). The twin prepends nothing of its own, so the claim has to wrap
        // its whole run build exactly as the block path's does.
        //
        // ⚠️ **Not under [`SeqLayout::Hanging`]**, whose run has no group of its own: the
        // layout IS the expanding-parens body ([`Printer::build_expanding_parens_body_doc`]),
        // so the claim would lift the comment out of the `(`-softline and weld it to the `(`
        // line, where prettier puts it one indent in — and the next pass, reading it from
        // there, lays the operands out differently again. The break this claim exists to
        // prevent is not reachable there either: with no operand group to force, the body's
        // own break is the layout's to make.
        let body = if matches!(layout, SeqLayout::Hanging) {
            self.build_sequence_line_comment_run_doc(
                seq,
                span,
                trailing_end,
                parens,
                layout,
                trailing.run_end,
            )
        } else {
            self.build_doc_with_outermost_owned_comment_at(
                span.start,
                self.sequence_owned_claim_child(seq, parens),
                || {
                    self.build_sequence_line_comment_run_doc(
                        seq,
                        span,
                        trailing_end,
                        parens,
                        layout,
                        trailing.run_end,
                    )
                },
            )
        };
        self.build_sequence_envelope_doc(seq, span, body, parens, trailing.float_run)
    }

    /// The comma-joined operand RUN the line-comment twin builds — the layout's group,
    /// without the paren envelope ([`Self::build_sequence_envelope_doc`]).
    ///
    /// Split from its caller for the same reason the block path's run is
    /// ([`Self::build_sequence_operand_run_doc`]): the owned-comment claim has to cover the
    /// whole build, and the two paths must answer that the same way.
    ///
    /// `run_end` is where the operands' own content ends for the trailing-gap question: the
    /// last operand's end, or, under a keep-inside claim, the operands' printed end
    /// ([`Self::sequence_inside_run`]), from which the claimed shells print as the gap.
    fn build_sequence_line_comment_run_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        trailing_end: u32,
        parens: SeqParens,
        layout: SeqLayout,
        run_end: u32,
    ) -> DocId {
        let expressions = self.view.expr_list(seq.expressions);
        let keep_trailing_inside = matches!(parens, SeqParens::KeepInside);
        let d = self.d();
        let n = seq.expressions.len();

        // Where the run's own break is an OBLIGATION and where it is only the enclosing
        // construct's. A `//` in an operand GAP has to force the operands apart — it flushes
        // at that gap's comma, and welding the next operand onto its line would swallow it.
        // A `//` in the LAST operand's trailing gap has no such claim: it runs to
        // end-of-line, so no layout puts it between two operands, and every line it can
        // render on lies past the `)`. Splitting the run for it is a break the reparse cannot
        // reproduce (the comment is gone from the parens by then), which is exactly the
        // `format ∘ format ≠ format` the flush-scoped break exists to avoid — so that case
        // states its break as [`DocArena::flush_break`] below, forcing only the group that
        // owns the next line opportunity AFTER the comment. An enclosing construct that must
        // break still does (a call argument keeps the comment on its own last line, a
        // `Hanging` closer takes it inside the parens); the operand run, with no line left
        // before the `)`, stays flat and reaches the shared fixed point in ONE pass.
        // Prettier splits here iff its comment ATTACHMENT lands inside the sequence — on the
        // last operand where the pair is the statement's own, on the sequence where a token
        // of the enclosing expression follows the `)` — a distinction the detached model has
        // no read on, so the one answer costs a first-pass match on the bare spelling
        // (`conformance_prettier_ts.md` §TypeScript, Sequence trailing line-comment
        // convergence). The separators stay `line`s either way, so width still breaks the run.
        let (run_start, _) = sequence_operand_run(self.view, seq);
        let trailing_run_only = keep_trailing_inside
            && !self.has_line_comments_between(run_start, run_end)
            && self.has_line_comments_between(run_end, trailing_end);

        // Build per-operand docs (own-line leading + core + same-line trailing), joined by
        // `,` + line inside a group — forced to break by the flag here, or, in the
        // trailing-run-only case, left to the flush below and to width. `first_end` is where
        // the first operand's docs end, for the layout's continuation indent.
        let mut inner: DocBuf = if trailing_run_only {
            smallvec![]
        } else {
            smallvec![d.break_parent()]
        };
        let mut first_end = 0;
        // The gap behind the previous operand, split when that operand was built.
        let mut next_gap: Option<SequenceGap> = None;
        for (i, expr) in expressions.iter().enumerate() {
            let is_last = i + 1 == n;
            let expr_start = self.view.expr(*expr).span().start;
            let expr_end = self.view.expr(*expr).span().end;
            let mut od = DocBuf::new();

            // The previous comma gap, split at the one position both of its emitters read
            // ([`Self::sequence_gap`]): its same-line prefix trailed the previous operand and
            // was emitted there, and everything from the first own-line comment, or the first
            // of a run glued to THIS operand, leads it.
            let prev_gap = next_gap.take();
            if let Some(gap) = &prev_gap {
                self.push_sequence_leading_run(&mut od, gap, expr_start);
            }

            let operand = self.build_sequence_operand_doc(seq, span, i, parens);
            od.push(operand);

            // Same-line comments in the next comma gap trail this operand: a block
            // stays inline before the comma; a line comment defers via `line_suffix`
            // so it renders after the comma at end-of-line. A run that ends the comma's own
            // line is printed behind that comma, below. The rest of that gap leads the next
            // operand, which claims it from the same split position.
            if !is_last {
                let next_start = self.view.expr(expressions[i + 1]).span().start;
                let gap = self.sequence_gap(operand, expr_end, next_start);
                let inline_end = gap.run.map_or(gap.split, |run| run.start);
                for comment in self.comments_to_emit_between(expr_end, inline_end) {
                    od.push(self.build_trailing_comment_doc(comment));
                }
                next_gap = Some(gap);
            } else if keep_trailing_inside {
                // Value position: the last operand's trailing comment trails the operand — a
                // block inline, a line comment via `line_suffix`. Whether the `//` lands
                // inside the parens is then the LAYOUT's answer, not this branch's: a
                // `Hanging` closing softline flushes it inside (`b // c` then `)` on its own
                // line), an `Aligned` one has no break left before `)`, so it rides out past
                // the `);` — which is prettier's split too. The comment lives up to the
                // grouping `)` (`trailing_end`), outside `span`.
                for comment in self.comments_to_emit_between(run_end.min(expr_end), trailing_end) {
                    od.push(self.build_trailing_comment_doc(comment));
                }
                // The run's flush-scoped break, standing where the `break_parent` above would
                // have (see the gate). It sits AFTER the run so the operand separators are
                // measured before it is armed — that ordering is the whole rule: those lines
                // stay flat, and only a line opportunity past the comment is forced.
                if trailing_run_only {
                    od.push(d.flush_break());
                }
            }

            if let Some(gap) = prev_gap {
                if i == 1 {
                    first_end = inner.len();
                }
                inner.push(d.text(","));
                if let Some(run) = gap.run {
                    self.push_inline_block_run(&mut inner, run.start, run.end);
                }
                // The separator is where the previous operand's deferred trailing run
                // FLUSHES, so a `//` in that run makes this break an obligation rather than
                // a break point ([`Printer::obligated_break`], which carries the rule). The
                // `break_parent` above states this run's geometry as a group FLAG, and
                // `remove_lines` drops it — leaving the deferred `//` to ride past every
                // remaining operand, the `)`, and the whitespace-sensitive element the head
                // sits in (`{#each (a // c⏎, b) as x}` inside a `<pre>`, where the comment
                // lands after `</pre>` as page text). The question is asked of the gap this
                // separator sits in, over exactly the run that gap's trailing emitter
                // claimed — never carried across an iteration from where it was emitted.
                let flushes_line_comment = self.has_line_comments_between(gap.start, gap.split);
                // A run kept on the comma's line owes the break too: flattened, the operand or
                // the comments that lead it would join the run's line, and the next pass would
                // read the run as theirs. Not where only a trailing `//` brought the sequence
                // here and nothing leads the operand: its separators are left to width.
                let ends_comma_line = gap.run.is_some()
                    && (!trailing_run_only
                        || self.has_comments_to_emit_between(gap.split, expr_start));
                inner.push(self.obligated_break(flushes_line_comment || ends_comma_line, d.line()));
            }
            inner.push(d.concat(&od));
        }

        let body = self.build_sequence_layout_doc(&inner, first_end, layout);
        if keep_trailing_inside && matches!(layout, SeqLayout::Hanging) {
            // The pair keeps the last operand's `//`, which flushes at the closing softline.
            // The boundary says so in the doc: nothing is held past the `)`, whatever a caller
            // prints there ([`Printer::comma_line_run_end`]), and a flattened head keeps the
            // comment inside too.
            return d.concat(&[body, d.line_suffix_boundary()]);
        }
        body
    }
}
