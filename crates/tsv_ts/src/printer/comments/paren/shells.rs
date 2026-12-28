// Shell docs: collapsed grouping closes, the ASI operand shell, expanded shells, required and
// owned pairs, and shell operands.

use super::super::{CommentSpacing, Printer, RunLeadingBlank};
use super::{
    AsiOperandShell, AsiShellKind, AsiShellPlan, ReparsedRun, next_significant_byte,
    paren_shell_close_after, shell_content_end,
};
use crate::ast;
use crate::printer::ParenContext;
use crate::printer::expressions::operators::{SeqEdgeHost, SeqLayout};
use crate::printer::ignore::FrozenOperandPair;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::find_char_skipping_comments;

impl<'a> Printer<'a> {
    /// The **outermost** grouping `)` a self-parenthesizing value's shells collapse into.
    ///
    /// A sequence supplies its own required parens, so the printer emits ONE pair where
    /// the source may hold several — those parens plus every redundant shell the parser
    /// stripped around them. The single emitted `)` stands in for all of them, and no
    /// enclosing emitter can see inside a paren pair
    /// ([`Self::trailing_paren_comment_parts`]), so every comment up to the LAST close
    /// has to be emitted inside. Scanning to the FIRST one bounded the range at the
    /// innermost paren and dropped the comment that sits past it outright
    /// (`const k = ((a, b) /* c */);` → `const k = (a, b);`).
    ///
    /// The walk steps over `)` and trivia only, so it stops at the shell run's end rather
    /// than at the caller's boundary — an enclosing construct's own `)` is unreachable
    /// even where that boundary is loose (an `as` cast's operand shell, whose boundary
    /// spans the keyword and its type).
    ///
    /// `None` when the gap holds no `)` at all, leaving the caller its own fallback.
    pub(in crate::printer) fn collapsed_grouping_close(
        &self,
        expr_end: u32,
        boundary_end: u32,
    ) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let mut i = expr_end;
        let mut close = None;
        while let Some(pos) = self.next_significant_byte(i, boundary_end) {
            if bytes[pos] != b')' {
                break;
            }
            close = Some(pos as u32);
            i = pos as u32 + 1;
        }
        close
    }

    /// A sequence value sitting inside a stripped grouping shell: its own required parens
    /// ARE the pair the printer emits, and a trailing comment stays inside them
    /// (`const x = (a, b /* c */)`) rather than floating out after `)` or doubling the
    /// shell ([`Printer::build_sequence_doc_value`], prettier #19263).
    ///
    /// The one seam both shell builders route through, because locating that pair's close
    /// is one question with one answer: they held separate copies of the scan and both
    /// were wrong the same way, dropping the comment of a doubly-shelled value at every
    /// position they serve (`const k = ((a, b) /* c */);`, `() => ((a, b) /* c */)`).
    ///
    /// The `boundary_end` fallback is defensive: a value only reaches a *shell* builder
    /// with a grouping pair around it in source, so the walk has a `)` to find. The
    /// restricted-production site answers this differently and keeps its own scan —
    /// there a bare `return a, b;` has no pair at all, and sweeping to the boundary
    /// would pull the statement's own terminator-gap comments inside the parens.
    pub(super) fn build_shell_sequence_doc(
        &self,
        seq: ast::SequenceExpression,
        span: Span,
        expr_end: u32,
        boundary_end: u32,
        layout: SeqLayout,
    ) -> DocId {
        let grouping_close = self
            .collapsed_grouping_close(expr_end, boundary_end)
            .unwrap_or(boundary_end);
        self.build_sequence_doc_value(seq, span, grouping_close, layout)
    }

    /// The index of the next byte that is neither whitespace nor a comment, at or after
    /// `start` and before `end`; `None` when the range holds nothing else (the free
    /// [`next_significant_byte`], which says why a literal is not stepped over).
    ///
    /// The "what actually comes next in the source?" step both shell questions ask —
    /// [`Self::collapsed_grouping_close`] takes it once per `)`, and
    /// [`Self::shell_meets_statement_terminator`] once. A comment occupies bytes even
    /// where nothing emits it, so a walk that stepped over whitespace alone would stop
    /// on the `/` and answer about the wrong token.
    pub(in crate::printer) fn next_significant_byte(&self, start: u32, end: u32) -> Option<usize> {
        next_significant_byte(self.source, start, end)
    }

    /// Whether a comment in `[expr_end, boundary_end)` forces the operand's grouping
    /// parens to **survive**, at a gap the grammar marks `[no LineTerminator here]`.
    ///
    /// Two gaps qualify, and both are ASI-sensitive: an `as`/`satisfies` cast's
    /// operand→keyword gap and a postfix `++`/`--`'s operand→operator gap (tsc breaks
    /// out of each construct on `scanner.hasPrecedingLineBreak()`). A comment that
    /// occupies more than one line — a `//`, which runs to end of line, or a multi-line
    /// block — therefore cannot be inlined here, because inlining **rewrites the
    /// program**: the `//` swallows the tail (`(1 // c⏎) as const;` → `1 // c as const;`,
    /// which parses as a bare `1`), and the multi-line block puts a real line break
    /// before the keyword (output that does not reparse at all).
    ///
    /// Such a comment can only ever have been authored *inside* a grouping paren shell,
    /// since the bare form is unparseable — so the shell is what holds it in place, and
    /// stripping it is not available the way it is at the sibling keyword→value gaps
    /// ([`Self::build_expression_doc_with_paren_comments`]). A shell is redundant only
    /// when the stripped form can still express the comment's position.
    ///
    /// A single-line block comment inlines as before (`x /* c */ as A`, `x /* c */++`),
    /// matching prettier. Finding the `)` is what keeps this keyed on a real shell, and
    /// the window it bounds — the pair's INTERIOR, not the caller's whole gap — is the
    /// one this question is about: only a comment the pair actually HOLDS can need the
    /// pair kept, and a comment past the `)` belongs to the enclosing gap
    /// ([`Self::append_shell_outside_run`]).
    ///
    /// The multi-line predicate is asked LAST: the two steps before it are a binary
    /// search over `self.comments` and a short source walk, both false on nearly every
    /// cast and update in a real file.
    pub(crate) fn asi_gap_needs_parens(&self, expr_end: u32, boundary_end: u32) -> bool {
        if !self.has_comments_on_page_between(expr_end, boundary_end) {
            return false;
        }
        let Some(close) = self.collapsed_grouping_close(expr_end, boundary_end) else {
            return false;
        };
        self.has_line_spanning_comments_to_emit_between(expr_end, close)
    }

    /// Whether a REDUNDANT shell's leading gap holds a comment the operand OWNS whose own
    /// text spans a line — the second way that shell becomes load-bearing.
    ///
    /// The gap's ordinary trigger is a comment it EMITS, which stripping would drop
    /// outright. An owned comment is never dropped — it travels inside the operand's doc —
    /// so it needs no shell for its own sake. It needs one for ASI's: a `MultiLineComment`
    /// holding a `LineTerminator` *is* one for the syntactic grammar (ecma262 sec-comments),
    /// so stripping the shell puts a line terminator immediately before an `as` / `satisfies`
    /// keyword or a postfix `++`, none of which may start a line — and where the cast sits in
    /// a restricted production, before that keyword's argument as well
    /// (`throw (/* a⏎b */ a) as B;` printed bare is a DEAD document). It is the same
    /// question [`Self::asi_gap_needs_parens`] answers on the trailing side, asked on the
    /// leading one, so the `//` spelling and this one keep one shell between them.
    ///
    /// ⚠️ **Only where the pair is REDUNDANT.** A pair the operand needs anyway already holds
    /// the comment and prints flat around it (`const a = (/* c⏎d */ b + c + d) as T;`,
    /// `typescript/syntax/comments/required_pair_multiline_leading_comment_prettier_divergence`);
    /// retaining there would expand a pair that is not the ASI question at all. A SEQUENCE is
    /// the case `needs_parens` cannot answer for us — it reports false because the sequence's
    /// own printer emits the pair rather than because there is none — so it is named.
    fn redundant_shell_holds_line_spanning_owned_comment(
        &self,
        leading_start: u32,
        expr: &ast::Expression,
        operand_ctx: ParenContext,
    ) -> bool {
        // A SEQUENCE's own parens ARE the grouping — `needs_parens` says false because the
        // sequence's printer emits them itself, not because the pair is redundant — so the
        // comment is already inside a pair that prints flat around it and nothing is at risk
        // (`const s1 = (/* c⏎d */ b, c) as T;`).
        !matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_))
            && !self.needs_parens(expr, operand_ctx)
            && self
                .comments_in_source_between(leading_start, expr.span().start)
                .any(|c| c.multiline)
    }

    /// What [`Self::build_asi_operand_shell_doc`] does with an operand's grouping shell,
    /// decided without building a doc — the one decision the builder and the call-argument
    /// hug gate ([`Self::cast_shell_run_leads`]) both read, so the gate cannot answer a
    /// shell the builder keeps as one it strips.
    pub(crate) fn asi_operand_shell_plan(
        &self,
        node_start: u32,
        expr: &ast::Expression,
        boundary_end: u32,
        operand_ctx: ParenContext,
    ) -> AsiShellPlan {
        let expr_start = expr.span().start;
        let open = find_char_skipping_comments(
            self.source.as_bytes(),
            node_start as usize,
            expr_start as usize,
            b'(',
        )
        .map(|p| p as u32);

        let leading_start = open.map_or(node_start, |p| p + 1);
        let has_leading = open.is_some()
            && (self.has_comments_to_emit_between(leading_start, expr_start)
                || self.redundant_shell_holds_line_spanning_owned_comment(
                    leading_start,
                    expr,
                    operand_ctx,
                ));
        // The trailing gap opens where the operand's doc stops printing, which for a
        // sequence is its last operand ([`shell_content_end`]) — or its own end where a
        // directive in the leading gap freezes it whole, since the slice holds the shell
        // erased from that operand and the comments in it.
        let frozen = self
            .left_spine_operand_frozen_span(leading_start, expr)
            .is_some();
        let expr_end = if frozen {
            expr.span().end
        } else {
            shell_content_end(self.view, expr)
        };
        let needs_trailing = self.asi_gap_needs_parens(expr_end, boundary_end);
        // The leading run ends where the operand's text begins: past a sequence's leading edge,
        // whose comments print in this gap too (`(/* c */⏎(/* d */⏎a), b) as T`). They make no
        // shell of their own, since with no run ahead of it the sequence's envelope floats the
        // edge out ahead of its pair, so `has_leading` asks the shell's own gap alone, and only
        // a shell with such a run asks for the edge: an enclosing claim may hold any other.
        let edge = match &expr.kind {
            ast::ExpressionKind::SequenceExpression(seq) if !frozen && has_leading => {
                Some(self.sequence_leading_edge(*seq, expr.span, SeqEdgeHost::OperandShell))
            }
            _ => None,
        };
        let run_end = edge.map_or(expr_start, |edge| edge.end);
        let kind = if !has_leading && !needs_trailing {
            AsiShellKind::Bare
        } else if !needs_trailing
            && self.leading_run_reparses_owned(leading_start, run_end, ReparsedRun::SingleLine)
        {
            if matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_)) {
                AsiShellKind::SequencePair
            } else {
                AsiShellKind::BareRun
            }
        } else {
            AsiShellKind::Shell
        };
        AsiShellPlan {
            kind,
            leading_start,
            open,
            expr_end,
            has_leading,
            edge,
        }
    }

    /// The operand of an ASI-sensitive gap (an `as`/`satisfies` keyword, a postfix
    /// `++`/`--`) rendered inside the grouping-paren shell that holds its comments,
    /// emitting **both** of the shell's gaps — `(`→operand and operand→`)`.
    ///
    /// `None` when no shell needs keeping, so the caller falls through to its ordinary
    /// inline path.
    ///
    /// The trailing gap is what makes the shell load-bearing ([`Self::asi_gap_needs_parens`]):
    /// the keyword may not start a line, so a comment spanning lines has nowhere else to go.
    /// The **leading** gap keeps the shell for a different reason — nothing else emits it.
    /// A comment there that is neither glued to the operand (which would make it
    /// `owned_by_node`, printed from the operand's own doc) nor inside the operand's span
    /// belongs to no node at all, so stripping the shell **drops** it outright
    /// (`( // c⏎x) as A` → `x as A`, the comment gone). Retaining on either gap is one
    /// rule for one shell rather than two half-rules that disagree about `( // b⏎x // c⏎)`.
    ///
    /// A **sequence** operand's own required parens are the grouping, so re-wrapping
    /// would double them: with no leading run it delegates to the value builder, which
    /// keeps the trailing run inside the pair
    /// ([`Self::build_expression_doc_keep_paren_comments`]); with one, the pair is built
    /// HERE — the leading gap is the pair's and the value builder's window opens at the
    /// operand, so delegating dropped the run outright (`(// c⏎x, y) as A` →
    /// `(x, y) as A`). The sequence rides the expanded shell BARE
    /// ([`Printer::build_sequence_doc_bare`]), the same one-shell-for-both-gaps layering
    /// every required pair in the family takes, and the run takes in the comments on the
    /// sequence's own leading edge ([`Printer::sequence_leading_edge`]).
    ///
    /// ⚠️ `boundary_end` is the KEYWORD / operator, so the gap it bounds spans the pair's
    /// `)` and holds **two** runs: the pair's own trailing run and, past the `)`, the
    /// enclosing gap's. The shell claims the whole window, so it emits both — the first
    /// inside the pair, the second after `close` — and the split is
    /// [`Self::collapsed_grouping_close`], the same `)` every window that opens after an
    /// operand takes its start from (`docs/comments.md` hazard 3). Emitting the window as
    /// one run instead would have carried the outside comment *into* the parens, and the
    /// all-or-nothing gate that preceded this dropped both runs outright.
    ///
    /// ⚠️ **Whether the shell exists may not turn on OWNERSHIP**, which is what the third
    /// answer ([`AsiOperandShell::Bare`] carrying a run) is for. A single-line block the
    /// author glued to a paren the printer strips (`(/* c */ (x)) as A`) is not owned — no
    /// node begins at that `(` — so the EMIT axis sees it and the shell above would open
    /// for it; but the shell's own output glues the comment to the operand, where the
    /// reparse OWNS it, the emit axis goes blind, and the second pass prints the bare form
    /// ([`Self::leading_run_reparses_owned`]). So that run takes the bare form at
    /// once: the caller prints it ahead of the operand, inside any pair the operand needs —
    /// the bytes the owned spelling `(/* c */ x) as A` already reaches. Returning the run
    /// rather than `None` is what keeps the gap's one emitter from forgetting it: the gap
    /// "belongs to no node at all", so a caller that drops the run DROPS the comment.
    pub(crate) fn build_asi_operand_shell_doc(
        &self,
        node_start: u32,
        expr: &ast::Expression,
        boundary_end: u32,
        operand_ctx: ParenContext,
    ) -> AsiOperandShell {
        let plan = self.asi_operand_shell_plan(node_start, expr, boundary_end, operand_ctx);
        self.build_planned_asi_operand_shell_doc(plan, expr, boundary_end)
    }

    /// [`Self::build_asi_operand_shell_doc`] past its decision, for a caller that has
    /// already asked [`Self::asi_operand_shell_plan`].
    pub(crate) fn build_planned_asi_operand_shell_doc(
        &self,
        plan: AsiShellPlan,
        expr: &ast::Expression,
        boundary_end: u32,
    ) -> AsiOperandShell {
        let AsiShellPlan {
            kind,
            leading_start,
            open,
            expr_end,
            has_leading,
            edge,
        } = plan;
        let run_end = edge.map_or_else(|| expr.span().start, |edge| edge.end);
        if kind == AsiShellKind::Bare {
            return AsiOperandShell::Bare(None);
        }
        // A shell the TRAILING gap keeps holds this run either way — glued inside it, the
        // comment is owned on the reparse and the same shell prints the same bytes.
        if matches!(kind, AsiShellKind::BareRun | AsiShellKind::SequencePair) {
            let run =
                self.build_inline_comments_between_doc_trailing_space_opt(leading_start, run_end);
            // A SEQUENCE's own pair is the one that survives, and the run is inside it —
            // ahead of the first operand, where the reparse's owner prints it. Left to the
            // caller it would lead the sequence's `(` instead, a form that holds only until
            // the cast takes a pair of its own (`y && (/* c */ (a, b) as T)` hoists the
            // comment out of that pair on the next pass). So this state composes the pair
            // itself, flat, with the operands riding bare — the expanded shell's layering.
            if kind == AsiShellKind::SequencePair
                && let (ast::ExpressionKind::SequenceExpression(seq), Some(run), Some(edge)) =
                    (&expr.kind, run, edge)
            {
                let d = self.d();
                let mut pair: DocBuf = smallvec![
                    d.text("("),
                    run,
                    self.build_sequence_doc_bare(*seq, expr.span, expr_end, edge),
                    d.text(")"),
                ];
                // The operand→keyword window holds single-line blocks at most here (the
                // trailing gap needed no shell), and the sequence's own envelope floats
                // those out past its `)` — so they trail the pair, wherever the author
                // put them relative to the closers this state collapses.
                if let Some(trailing) =
                    self.build_inline_comments_between_doc_opt(expr_end, boundary_end)
                {
                    pair.push(trailing);
                }
                return AsiOperandShell::Shell(d.concat(&pair));
            }
            return AsiOperandShell::Bare(run);
        }

        // The pair's `)` splits the window into the run it holds and the run the
        // enclosing gap holds. `None` is the shell kept for its LEADING run alone with no
        // `)` reachable past the operand, where the whole window is the pair's. The
        // interior window ends PAST the `)` (`close + 1`) — it is what proves a pair is
        // there, and [`Self::has_trailing_paren_comments`] looks for it inside the range
        // it is given.
        let close = self.collapsed_grouping_close(expr_end, boundary_end);
        let inner_end = close.map_or(boundary_end, |c| c + 1);

        if matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_)) && !has_leading {
            let seq =
                self.build_expression_doc_keep_paren_comments(expr, inner_end, SeqLayout::Aligned);
            return AsiOperandShell::Shell(self.append_shell_outside_run(seq, close, boundary_end));
        }

        // The opening-delimiter rule at this shell's `(`: a `//` the author glued to it
        // keeps that line ([`Self::split_located_paren_glued_run`]), as at every other
        // opening delimiter. The doc carries its own leading space.
        let (paren_trailing, run_start) =
            self.split_located_paren_glued_run(leading_start, open, run_end);
        let leading_run = self.build_rhs_comments_opt(run_start, run_end);

        // The pair's interior run opens where the operand's PRINTED content ends
        // ([`Printer::pair_trailing_gap_start`]), so a comment written last in a stripped shell
        // down its right spine prints ahead of the run written after that shell, in source
        // order. Not for a sequence: its run already opens at its last operand's end
        // (`expr_end`), ahead of that operand's stripped shell, where the walk would stop at the
        // sequence's own span end and skip the shell's comment — dropped. Nor for a FROZEN
        // operand, whose slice prints its shells and their comments verbatim — widened there,
        // the claimed comment printed twice; the plan's `expr_end` is a frozen sequence's own
        // end for the same reason. A pair kept for its leading run alone ends the
        // operand's line inside it either way, so the stripped shell's `//` lands there
        // whichever emitter prints it.
        let frozen = self.left_spine_operand_frozen_span(leading_start, expr);
        let gap = match &expr.kind {
            ast::ExpressionKind::SequenceExpression(_) => expr_end,
            _ if frozen.is_some() => expr_end,
            _ => self.pair_trailing_gap_start(expr),
        };
        let mut body = DocBuf::new();
        if let Some(run) = leading_run {
            body.push(run);
        }
        // The shell's `(` is the statement's first token whenever the statement's leftmost
        // node is inside the operand, so it already discharges what the expression-statement
        // wrap exists for — keeping the statement from starting with `{` / `function` /
        // `class`. Withholding the target stops the operand adding a second pair inside this
        // one (`(⏎\t({ a: 1 }) // c⏎) as const`). Withheld for the operand's build alone: the
        // statement's leftmost node may sit outside this shell and be built after it
        // (`(let)[(b // c⏎)++].d().e().f()`).
        let operand = self.with_expr_stmt_paren_target(None, || match &expr.kind {
            // Bare: the shell composed below IS the sequence's required pair. Its own
            // printer takes the owned-comment claim ([`Self::build_sequence_doc_bare`] →
            // the run form), so this arm needs none. A directive in the run just emitted
            // freezes the sequence as it does any operand (below), its slice bare inside the
            // shell too — so not through [`Printer::build_frozen_expression_doc`], which adds
            // the pair a sequence owes elsewhere.
            ast::ExpressionKind::SequenceExpression(seq) => match edge {
                Some(edge) => self.build_sequence_doc_bare(*seq, expr.span, expr_end, edge),
                None => self.build_frozen_node_doc(expr.span),
            },
            // A MULTI-LINE block the operand OWNS prints just inside this shell's `(`,
            // outside the operand's own group
            // ([`Printer::build_value_with_outermost_owned_comment`]). This shell is the
            // required pair at the seams that reach it, so it owes the family's rule like
            // every other emitter of one — and it is the arm the plain
            // `(/* c⏎d */ x) as T` path never reaches, since the shell is built only when
            // the gap holds a comment the EMIT axis can see (an un-owned run member) or
            // the operand→keyword gap needs the parens for ASI.
            // An alone-on-line format-ignore directive in the run just emitted freezes the
            // operand ([`Printer::build_left_spine_operand_doc`]): this pair is RETAINED, so
            // the directive keeps the line the author gave it inside it and the reparse
            // reads it in the very same place — a first pass that did not freeze would
            // normalize the author's bytes and then hold that form for good.
            _ => self.with_claimed_right_spine_run(gap, expr_end, || {
                self.build_left_spine_operand_doc(
                    leading_start,
                    expr,
                    FrozenOperandPair::Emitted,
                    || self.build_expression_doc_claiming_outermost(expr),
                )
            }),
        });
        body.push(operand);
        if let Some((trailing, _needs_break)) = self.trailing_paren_comment_parts(gap, inner_end) {
            body.extend(trailing);
        }

        let shell = self.compose_expanded_shell_doc(paren_trailing, &body, ")");
        AsiOperandShell::Shell(self.append_shell_outside_run(shell, close, boundary_end))
    }

    /// Whether a paren pair's leading gap holds exactly the run the REPARSE would hand to
    /// the operand: one single-line block comment the author glued to what follows it,
    /// with nothing between it and the operand's first token but the grouping `(`s the
    /// printer strips (and whatever whitespace the author left inside them).
    ///
    /// Printed, that comment lands glued to the operand, which is the parser's ownership
    /// rule (`bind_leading_comment`) — so the next pass finds no comment this gap EMITS, and
    /// whatever the gap decides for it now has to be what the owned spelling gets then, or
    /// the two passes disagree. Every pair whose rendering turns on "does this gap emit a
    /// comment" asks it: the ASI operand shell ([`Self::build_asi_operand_shell_doc`]) and
    /// the required pairs' expand-or-fold ([`Self::build_required_pair_leading_shell_doc`]).
    ///
    /// The glue is the comment's own ([`Self::comment_hugs_next`]), never a distance to the
    /// operand: a line break the author put INSIDE a stripped `(` is erased with it, so
    /// `(/* c */ (⏎x))` reaches the operand glued all the same. Deliberately no wider: a
    /// second comment in the gap stays emit-visible on the reparse too (only the LAST one
    /// can glue to the operand), and a comment the author broke after is not glued at all —
    /// each of those is stable as it stands.
    ///
    /// A MULTI-LINE block is the one shape the two callers answer differently, which is
    /// what `lines` says. At the ASI shell it keeps the shell
    /// ([`Self::redundant_shell_holds_line_spanning_owned_comment`]: an owned multi-line
    /// block is a line terminator ahead of the operand), so it does not fold there
    /// ([`ReparsedRun::SingleLine`]). A REQUIRED pair prints the glued block glued to the
    /// operand whatever its line count, and the reparse owns it and folds — so the
    /// interior newline the shell gate counts is the comment's own, not the run's, and the
    /// shell was a first pass the second one undid ([`ReparsedRun::AnyLines`]).
    fn leading_run_reparses_owned(
        &self,
        gap_start: u32,
        operand_start: u32,
        lines: ReparsedRun,
    ) -> bool {
        let mut run = self.comments_in_source_between(gap_start, operand_start);
        let (Some(comment), None) = (run.next(), run.next()) else {
            return false;
        };
        comment.is_block
            && (!comment.multiline || lines == ReparsedRun::AnyLines)
            && !comment.owned_by_node
            && self.comment_hugs_next(comment)
    }

    /// Append the run written PAST a shell's `)` — the enclosing gap's, not the pair's —
    /// inline before the keyword / operator the caller adds next.
    ///
    /// Both arms of [`Self::build_asi_operand_shell_doc`] need it, and for the same
    /// reason: the shell claims the whole `[operand_end, keyword)` window, so whatever it
    /// does not emit is DROPPED. Only a single-line block can be here — anything
    /// occupying a second line would put a line terminator before an ASI-sensitive token,
    /// which is unparseable — so this is the same emitter the shell-LESS path uses for
    /// the whole gap, and the two agree on the one shape they share.
    fn append_shell_outside_run(
        &self,
        shell: DocId,
        close: Option<u32>,
        boundary_end: u32,
    ) -> DocId {
        let Some(start) = close.map(|c| c + 1).filter(|&start| {
            start < boundary_end && self.has_comments_to_emit_between(start, boundary_end)
        }) else {
            return shell;
        };
        self.d().concat(&[
            shell,
            self.build_inline_comments_between_doc(start, boundary_end),
        ])
    }

    /// The expanded paren-shell rendering every shell emitter shares — the
    /// leading-gap builders (via [`Self::build_leading_run_expanded_shell_doc`])
    /// and the anchored trailing-run shell
    /// ([`Self::build_paren_operand_comment_doc`]'s line arm): `( // c` when the
    /// author glued a `//` to the `(` (the comment runs to end of line and the
    /// indent's hardline supplies the break, so nothing following it is
    /// swallowed; the space is the glued split's), the body one indent in, the
    /// closer back out on its own line. `close` is `")"` where a separate node
    /// prints what follows, `")!"` where this doc owns the non-null's `!`.
    pub(in crate::printer) fn compose_expanded_shell_doc(
        &self,
        paren_trailing: Option<DocId>,
        body: &DocBuf,
        close: &'static str,
    ) -> DocId {
        let d = self.d();
        let open_doc = match paren_trailing {
            Some(comment) => d.concat(&[d.text("("), comment]),
            None => d.text("("),
        };
        d.concat(&[
            open_doc,
            d.indent_hardline(d.concat(body)),
            d.hardline(),
            d.text(close),
        ])
    }

    /// The family's expanded shell for a LEADING run — the one emission every
    /// required-pair leading gap shares: split the `(`-glued `//` (the
    /// opening-delimiter rule), emit the rest of the run above the operand with
    /// its authored own-line placements kept, close with `close`. Callers: the
    /// assignment-target / instantiation-head operand shell
    /// ([`Self::build_shell_operand_doc`]), the non-null's needs-parens arm, and
    /// the sealed optional chain (both `build_ts_non_null_doc` /
    /// `build_sealed_non_null_paren_doc`, whose `close` is `")!"`).
    ///
    /// A commented TRAILING gap rides the SAME shell rather than a second one — the
    /// pair is already expanded, so the operand→`)` run simply follows the operand
    /// inside it ([`Self::push_shell_trailing_run`]). Declining instead and folding both
    /// runs flat, which is what a shell that bailed on a commented trailing gap forced,
    /// left the one authoring that commented both gaps rendering with no shell at all:
    /// the `//` glued to a `(` that never broke, the operand at the ENCLOSING indent,
    /// and the `)` welded to it — the family's shape at neither gap, and prettier's at
    /// neither either.
    fn build_leading_run_expanded_shell_doc(
        &self,
        gap_start: u32,
        operand_start: u32,
        trailing_gap: Option<(u32, u32)>,
        inner_doc: DocId,
        close: &'static str,
    ) -> DocId {
        let (paren_trailing, run_start) =
            self.split_open_delimiter_glued_run(gap_start, operand_start);
        let mut body = DocBuf::new();
        if let Some(run) = self.build_rhs_comments_opt(run_start, operand_start) {
            body.push(run);
        }
        body.push(inner_doc);
        if let Some((start, end)) = trailing_gap {
            self.push_shell_trailing_run(&mut body, start, end);
        }
        self.compose_expanded_shell_doc(paren_trailing, &body, close)
    }

    /// The operand→`)` run inside a pair the LEADING run already expanded — the same
    /// two arms [`Self::build_paren_operand_comment_doc`] takes when it builds the shell
    /// itself, minus the shell (this body is already inside one).
    ///
    /// A `//` takes the anchored emitter, since every comment here was authored AFTER
    /// the operand and the closer's hardline below ends the line the run defers onto; a
    /// block-only run trails the operand inline.
    fn push_shell_trailing_run(&self, body: &mut DocBuf, start: u32, end: u32) {
        if self.has_line_comments_between(start, end) {
            self.push_anchored_trailing_run(body, start, end, RunLeadingBlank::Keep);
        } else if self.has_comments_to_emit_between(start, end) {
            body.push(self.build_chain_block_comments_doc(start, end, CommentSpacing::Leading));
        }
    }

    /// The family's answer for a REQUIRED pair's LEADING gap — the one rule every
    /// position that prints such a pair asks, rather than five spellings of it.
    ///
    /// `Some` is the expanded shell ([`Self::build_leading_run_expanded_shell_doc`]):
    /// the run occupies a line, so the `(`-glued `//` keeps the `(` line, the operand
    /// takes one indent and `close` comes back out. `None` says this gap does not take
    /// the shell and the caller folds the run flat above the operand instead — the run
    /// fits on one line (a glued single-line block run), which is the only reason left,
    /// and the one run whose newlines are not its own folds with it
    /// ([`Self::leading_run_reparses_owned`]).
    ///
    /// `trailing_gap` is `[operand_end, boundary_end)`, `None` at a position whose pair
    /// has no trailing gap of its own. A commented one does NOT decline the shell: it
    /// rides inside it, after the operand.
    pub(in crate::printer) fn build_required_pair_leading_shell_doc(
        &self,
        gap_start: u32,
        operand_start: u32,
        trailing_gap: Option<(u32, u32)>,
        inner: DocId,
        close: &'static str,
    ) -> Option<DocId> {
        self.required_pair_takes_leading_shell(gap_start, operand_start)
            .then(|| {
                self.build_leading_run_expanded_shell_doc(
                    gap_start,
                    operand_start,
                    trailing_gap,
                    inner,
                    close,
                )
            })
    }

    /// The gate of [`Self::build_required_pair_leading_shell_doc`], for a caller that builds
    /// the shell's body only once the shell is known to be taken
    /// ([`Self::build_shaped_owned_required_pair_doc`]).
    fn required_pair_takes_leading_shell(&self, gap_start: u32, operand_start: u32) -> bool {
        self.has_comments_to_emit_between(gap_start, operand_start)
            && self.has_newline_between(gap_start, operand_start)
            // A newline AROUND a glued block — ahead of it, inside a `(` stripped from
            // behind it, or inside the block itself — is not the run's: the expanded shell
            // would print the comment glued to the operand, which the reparse owns and folds.
            && !self.leading_run_reparses_owned(gap_start, operand_start, ReparsedRun::AnyLines)
    }

    /// The index just past the `)` that closes a REQUIRED pair around an operand
    /// ending at `operand_end`, when the author wrote that pair — `None` when the next
    /// thing in the source is something else (a `(` of an argument list, a `` ` ``),
    /// which means the pair this position prints is tsv's own and the source has no
    /// trailing gap inside it.
    ///
    /// The distinction is load-bearing: `(fn /* t */)()` writes the pair around the
    /// callee and the comment is INSIDE it, while `(/* t */ fn())` writes it around the
    /// whole call and the comment belongs to the call, not to a pair the callee prints.
    pub(in crate::printer) fn paren_shell_close_after(&self, operand_end: u32) -> Option<u32> {
        paren_shell_close_after(self.source, operand_end)
    }

    /// The operand→`)` gap a REQUIRED pair owns, when the pair KEEPS ITS INTERIOR at
    /// this position **and** the author wrote it.
    ///
    /// Both halves matter. `keeps_interior` is the **position's** answer — a pair keeps
    /// its interior at a function/arrow callee or tag (prettier's
    /// `printCommentsForFunction` covers leading and trailing alike) and at a **sealed
    /// optional chain**, where the pair is what stops the chain and both formatters keep
    /// the comment between the operand and the `)`. It is deliberately a parameter and
    /// never re-derived from the operand's KIND here: a kind is a property of the
    /// subtree and holds wherever that subtree appears, while a gap belongs to exactly
    /// one seam, which is a property of the position — `(() => 1 /* c */).p` prints the
    /// same pair as an IIFE callee but its trailing gap is the member seam's, and
    /// claiming it here double-printed the comment. The position-shaped predicates are
    /// [`chain_paren_leading_gap`](crate::printer::chain::chain_paren_leading_gap)'s
    /// family, and the leading half reads the same ones.
    /// The second half is the author's pair, since `(fn /* t */)()` writes it around the
    /// callee while `(/* t */ fn())` writes it around the whole call, where the comment
    /// belongs to the call and to no pair printed here
    /// ([`paren_shell_close_after`]).
    ///
    /// Every window that opens AFTER the operand — the type-argument gap, an argument
    /// list's own leading scan, a tag→`` ` `` gap, a member seam's `object_end` — takes
    /// its start from the returned `)` rather than from the operand's span end, so a
    /// comment emitted inside the parens is not emitted a second time outside them
    /// (`docs/comments.md` hazard 3).
    pub(in crate::printer) fn owned_pair_trailing_gap(
        &self,
        operand_end: u32,
        keeps_interior: bool,
    ) -> Option<(u32, u32)> {
        keeps_interior
            .then(|| self.paren_shell_close_after(operand_end))
            .flatten()
            .map(|close| (operand_end, close))
    }

    /// [`Self::owned_pair_trailing_gap`] opened at `operand`'s printed end
    /// ([`Self::pair_trailing_gap_start`]): a comment written last in a stripped shell down
    /// the operand's right edge (`(() => a + (b // c⏎))()`) is the pair's interior, printed
    /// inside the `)` as the bare spelling's is (`(() => a + b // c⏎)()`), ahead of anything
    /// written after the pair. The caller claims `[gap.0, operand end)` from the operand's
    /// own trailing emitters ([`Self::with_claimed_right_spine_run`]). Precondition: the
    /// operand is built here, not frozen — a frozen slice prints its shells verbatim, and the
    /// claim would print them again. The callers meet it: at a plain call or tag, a directive
    /// inside the callee's or tag's own `(` freezes nothing.
    pub(in crate::printer) fn owned_pair_printed_trailing_gap(
        &self,
        operand: &ast::Expression,
        keeps_interior: bool,
    ) -> Option<(u32, u32)> {
        self.owned_pair_trailing_gap(operand.span().end, keeps_interior)
            .map(|(_, close)| (self.pair_trailing_gap_start(operand), close))
    }

    /// Whether neither gap of a paren pair holds a comment on the page: `leading` is the
    /// `(`→operand window, `trailing` the operand→`)` one (`None` where the pair has no
    /// trailing gap of its own). What a callee pair's caller hands
    /// `CalleeParens::build_body_doc`, and the chain base's twin of it — a curried arrow
    /// chain's callee shape opens the pair from inside the operand's doc, so a comment in
    /// either gap leaves the pair to the shell builders.
    pub(in crate::printer) fn pair_gaps_are_comment_free(
        &self,
        leading: (u32, u32),
        trailing: Option<(u32, u32)>,
    ) -> bool {
        !self.has_comments_on_page_between(leading.0, leading.1)
            && trailing.is_none_or(|(start, end)| !self.has_comments_on_page_between(start, end))
    }

    /// Where the window AFTER an operand opens: past the `)` of a pair that emitted its
    /// own trailing gap, or the operand's own span end where there is no such pair.
    ///
    /// `trailing_gap` is that operand's [`Self::owned_pair_trailing_gap`], passed in
    /// rather than re-derived so the offset and the claim come off ONE lookup. The one
    /// spelling of it, so the three positions that print such a pair — the bare callee,
    /// a member chain's callee, a tagged template's tag — and every window they open
    /// (type arguments, an argument list's leading scan, the tag→`` ` `` gap) cannot
    /// disagree about where the pair ends.
    pub(in crate::printer) fn gap_start_after_owned_pair(
        operand_end: u32,
        trailing_gap: Option<(u32, u32)>,
    ) -> u32 {
        trailing_gap.map_or(operand_end, |(_, close)| close)
    }

    /// A REQUIRED pair that owns BOTH of its gaps — `(`→operand and operand→`)` — around an
    /// operand with one rendering: the frozen chain base, the bare IIFE callee, a tagged
    /// template's function tag, the sealed `new` callee / tag
    /// ([`Self::build_sealed_non_null_paren_doc`]). The unshaped form of
    /// [`Self::build_shaped_owned_required_pair_doc`], which carries the layering.
    pub(in crate::printer) fn build_owned_required_pair_doc(
        &self,
        leading_gap: (u32, u32),
        trailing_gap: Option<(u32, u32)>,
        body: DocId,
        close: &'static str,
    ) -> DocId {
        self.build_shaped_owned_required_pair_doc(
            leading_gap,
            trailing_gap,
            || body,
            |lead, trailing| self.concat_pair_runs(lead, body, trailing),
            close,
        )
    }

    /// `content` between a folded pair's leading run and its inline trailing run — the
    /// unshaped fold every [`Self::build_shaped_owned_required_pair_doc`] caller shares.
    pub(in crate::printer) fn concat_pair_runs(
        &self,
        lead: Option<DocId>,
        content: DocId,
        trailing: Option<DocId>,
    ) -> DocId {
        match (lead, trailing) {
            (None, None) => content,
            (Some(lead), None) => self.d().concat(&[lead, content]),
            (None, Some(trailing)) => self.d().concat(&[content, trailing]),
            (Some(lead), Some(trailing)) => self.d().concat(&[lead, content, trailing]),
        }
    }

    /// A REQUIRED pair that owns BOTH of its gaps — `(`→operand and operand→`)` — where the
    /// position may SHAPE the operand's folded rendering (the chain's sealed / IIFE base:
    /// the expanding-parens hang, a ternary's `)`-dropping group).
    ///
    /// The one emission for every position where the pair the printer emits is the
    /// author's own and nothing outside it can reach between the parens. Layering, which is
    /// the family's convention rather than this function's choice:
    ///
    /// - a leading run that occupies a line takes the expanded shell
    ///   ([`Self::build_required_pair_leading_shell_doc`]) — and a commented TRAILING
    ///   gap rides that SAME shell, after the operand, rather than declining it;
    /// - otherwise the leading run folds flat above the operand, and a line-spanning
    ///   TRAILING run then builds the shell around that
    ///   ([`Self::build_trailing_run_expanded_shell_doc`]), while an inline block run
    ///   trails the operand inside the shape;
    /// - with neither, the pair is bare.
    ///
    /// The leading run is read past an armed left-spine claim
    /// ([`Self::past_claimed_left_spine_run`]): a comment the claimer moved out of a stripped
    /// shell stands ahead of the whole expression, not in this pair too.
    ///
    /// So exactly ONE shell is built however many of the two gaps hold comments. Two
    /// nest; none leaves the `//` glued to a `(` that never breaks and the operand at
    /// the enclosing indent.
    ///
    /// ⚠️ **A shape is a shell too, which is why this function — not its caller — decides
    /// which arm gets which body.** The expanding-parens hang is a paren-body layout of its
    /// own (`group([indent([softline, x]), softline])`), so the two expanded shells print
    /// `plain`, the operand's UNSHAPED doc: inside a hard-expanded shell no width is left
    /// to decide, and a hang nested there breaks with the body into a blank line plus a
    /// second indent on each side, which the next pass keeps as an author blank — a
    /// format that grew a line per pass. The fold is the one arm that keeps the shape, and
    /// the shape goes OUTSIDE the runs: `fold_shaped` receives the folded leading run and an
    /// inline (block-only) trailing run and returns `shape(concat([lead, content, trailing]))`,
    /// so a breaking hang carries the lead down onto the operand's line with it, and the
    /// trailing block stays beside the operand's last line. Left outside the hang, the lead
    /// stayed on the `(` line with a newline behind it, and the reparse read that as a run
    /// occupying a line and took the shell. `plain` is lazy — built only by a shell, so a
    /// caller whose folded content is a different doc (a binary base's chain-for-parens)
    /// never pays for both.
    pub(in crate::printer) fn build_shaped_owned_required_pair_doc(
        &self,
        leading_gap: (u32, u32),
        trailing_gap: Option<(u32, u32)>,
        plain: impl FnOnce() -> DocId,
        fold_shaped: impl FnOnce(Option<DocId>, Option<DocId>) -> DocId,
        close: &'static str,
    ) -> DocId {
        let d = self.d();
        let (gap_start, operand_start) = leading_gap;
        let gap_start = self
            .past_claimed_left_spine_run(gap_start)
            .min(operand_start);
        if self.required_pair_takes_leading_shell(gap_start, operand_start) {
            return self.build_leading_run_expanded_shell_doc(
                gap_start,
                operand_start,
                trailing_gap,
                plain(),
                close,
            );
        }
        let lead = || self.build_rhs_comments_opt(gap_start, operand_start);
        let mut trailing = None;
        if let Some((start, end)) = trailing_gap {
            if self.has_line_spanning_comments_to_emit_between(start, end) {
                // The trailing emitter's line arm is the other expanded shell, so it takes
                // the unshaped body too.
                let body = plain();
                let body = lead().map_or(body, |lead| d.concat(&[lead, body]));
                return self.build_trailing_run_expanded_shell_doc(start, end, body, close);
            } else if self.has_comments_to_emit_between(start, end) {
                // An inline block run trails the operand INSIDE the shape, as the lead leads
                // it: appended past a breaking hang, it landed behind the hang's closing
                // break, at the pair's own column plus a space.
                trailing =
                    Some(self.build_chain_block_comments_doc(start, end, CommentSpacing::Leading));
            }
        }
        d.concat(&[d.text("("), fold_shaped(lead(), trailing), d.text(close)])
    }

    /// An operand in a position that prints a REQUIRED pair around some operand
    /// kinds, with the node's `^`→operand gap emitted — the whole operand doc for
    /// an assignment expression's / assignment pattern's target
    /// ([`ParenContext::AssignmentTarget`]) and an instantiation expression's head
    /// ([`ParenContext::InstantiationExpression`]).
    ///
    /// The gap is `[node_start, operand.span().start)`, `node_start` being the
    /// enclosing node's own start — for a parenthesized operand, its authored `(`.
    /// Nothing else emits it: a comment there that is not glued to the operand
    /// (which would make it `owned_by_node`, printed from the operand's own doc)
    /// belongs to no node, so the bare `"(" + operand + ")"` spelling DROPPED it
    /// outright (`( // c⏎x as T) = 1;` → `(x as T) = 1;`).
    ///
    /// Where the position REQUIRES the pair — a type-assertion target (`x as T = 1;`
    /// is a parse error), an arrow instantiation head — the pair prints whatever the
    /// comment does, and tsv keeps the run INSIDE it, where the author wrote it;
    /// prettier hoists it out in front, re-binding it from the operand to the whole
    /// statement (cataloged: conformance_prettier_ts_comments.md §Comment
    /// relocation, "Assignment-target shell, leading comment"). A run that occupies
    /// a line — a `//`, an own-line block — expands the pair, with the `( // c` glue
    /// and the author's own-line placements kept
    /// ([`Self::build_asi_operand_shell_doc`]'s rendering one construct over); a
    /// glued single-line block run stays flat.
    ///
    /// Any other operand's pair is REDUNDANT and strips (`(// c⏎x) = 1;`,
    /// `(// c⏎fn)<string>;`), and the stripped form still expresses the run's
    /// position — it leads the statement, exactly where prettier lands it.
    pub(in crate::printer) fn build_shell_operand_doc(
        &self,
        node_start: u32,
        target: &ast::Expression,
        context: ParenContext,
    ) -> DocId {
        self.build_shell_operand_doc_with(node_start, target, context, || {
            self.build_expression_doc(target)
        })
    }

    /// [`Self::build_shell_operand_doc`] over the operand's doc from `build` — for an
    /// operand its position prints in a role of its own (a compound assignment's literal
    /// left, [`Printer::build_compound_target_doc`]), with the shell's gaps unchanged.
    pub(in crate::printer) fn build_shell_operand_doc_with(
        &self,
        node_start: u32,
        target: &ast::Expression,
        context: ParenContext,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let d = self.d();
        let target_start = target.span().start;
        let needs_parens = self.needs_parens(target, context);
        // Zero-comment fast gate, emit-keyed on purpose: the layouts below differ
        // only in where EMITTED comments render — an owned (target-glued) block
        // prints identically inside the flat pair from the target's own doc, and
        // never asks the pair to expand.
        if !self.has_comments_to_emit_between(node_start, target_start) {
            let inner = build();
            return if needs_parens { d.parens(inner) } else { inner };
        }
        let open = find_char_skipping_comments(
            self.source.as_bytes(),
            node_start as usize,
            target_start as usize,
            b'(',
        )
        .map(|p| p as u32);
        let leading_start = open.map_or(node_start, |p| p + 1);
        // A comment that occupies a line expands the pair, on the family's shared
        // rule. The read is in-source over the whole gap, which cannot over-fire:
        // the gate above already found a comment to emit (a comment-free author
        // break never reaches here), a `//` always ends its line, and an own-line
        // block carries its break. This position's pair encloses the operand alone,
        // so it has no trailing gap to yield the shell to.
        //
        // The operand is built ONCE for whichever layout takes it: handed to the shell
        // eagerly and rebuilt for the flat tail when the shell declined, it cost two builds
        // a level, 2^depth for a commented pair nested in itself (`(/*c*/(…a)<T>)<T>`).
        let inner = build();
        if needs_parens
            && let Some(shell) = self.build_required_pair_leading_shell_doc(
                leading_start,
                target_start,
                None,
                inner,
                ")",
            )
        {
            return shell;
        }
        // The flat tail serves both regimes: a glued-block run leads the operand —
        // inside the pair where one prints, ahead of the bare operand where the
        // stripped run leads the statement (and there a line comment's hardline
        // separator is what keeps the statement after it on its own line). The bare
        // operand of an instantiation and a bare assignment target are left-spine hoist
        // sites, so they decline a region an enclosing claimer prints (`await ((// c⏎a))<T>`,
        // `fn((// c⏎a).b = 1)`). The span names no claimer.
        let lead = self.removed_paren_comments_opt(
            Span::new(node_start, target.span().end),
            leading_start,
            target_start,
        );
        let core = match lead {
            Some(lead) => d.concat(&[lead, inner]),
            None => inner,
        };
        if needs_parens { d.parens(core) } else { core }
    }
}
