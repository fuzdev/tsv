// Value shells: shell tails, for-clause shells, frozen and value shells, value-position parens,
// and stripped shell tails.

use super::super::{CommentSpacing, Printer};
use super::ShellTail;
use crate::ast;
use crate::printer::expressions::operators::{SeqEdgeHost, SeqLayout};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// Build expression doc, stripping a redundant grouping paren around a trailing
    /// comment and keeping the comment inline after the expression.
    ///
    /// When the parser strips parens from `(expr /* c */)`, comments between
    /// `expr.span().end` and `boundary_end` would be lost. For an inline same-line
    /// block comment we keep it trailing the expression (`expr /* c */`), matching
    /// prettier — stripping the redundant parens does not move the comment. Line /
    /// own-line comments need the parens (a bare line comment would swallow the
    /// following token), so those defer to `build_expression_doc_keep_paren_comments`.
    ///
    /// `position_parens` says the CALLING POSITION will parenthesize this value anyway
    /// (`const x = (a = b)`), which makes the shell **retained** rather than stripped —
    /// see [`Self::shell_value_keeps_own_parens`], the one predicate that answer is read
    /// through.
    ///
    /// Used for variable init, assignment RHS, and ternary branches. A `for` header's
    /// init declarator takes [`Self::build_for_init_value_doc`] instead — same handling,
    /// minus the statement-terminator deferral its `;` does not license; a value of one of
    /// these positions that IS a header clause's own gets that answer here, through
    /// [`Self::shell_closes_for_clause`].
    pub(crate) fn build_expression_doc_with_paren_comments(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        position_parens: bool,
    ) -> DocId {
        self.build_shell_value_doc(
            expr,
            boundary_end,
            self.shell_tail(boundary_end),
            position_parens,
            None,
        )
    }

    /// Which tail a value shell closing at `boundary_end` has, for the positions that do not
    /// name one ([`ShellTail`]).
    fn shell_tail(&self, boundary_end: u32) -> ShellTail {
        if self.shell_closes_for_clause(boundary_end) {
            ShellTail::ForClauseSeparator
        } else {
            ShellTail::StatementTerminator
        }
    }

    /// Whether a value shell closing at `boundary_end` is the one a `for` header CLAUSE ends
    /// at ([`Printer::for_clause_end`]).
    ///
    /// ⚠️ **One fact, two consequences, which is why the builder and its caller both ask
    /// it.** For the builder it is the tail: the `;` behind this shell separates clauses, so
    /// a trailing block stays inline instead of deferring out of the header (a `line_suffix`
    /// there drains past the loop's whole BODY, and the form it leaves is its own fixed
    /// point, so no gate sees it). For the caller it says the builder placed the header's
    /// `[~In]` pair ITSELF — inside the trailing comment, where the pair belongs
    /// (`a = ('k' in o) /* c */`) — so a position that wraps the shell's result again
    /// ([`Printer::wrap_for_init_in`] at the assignment RHS and the ternary branch) doubles
    /// it. Answering the two separately is how one site comes to print `((a in b))`.
    pub(crate) fn shell_closes_for_clause(&self, boundary_end: u32) -> bool {
        self.for_clause_end.get() == Some(boundary_end)
    }

    /// Whether the value shell closing at `boundary` has ALREADY supplied the `for` header's
    /// `[~In]` pair, so the position must not add one through
    /// [`Printer::wrap_for_init_in`] / [`Printer::wrap_frozen_for_init_in`].
    ///
    /// Two shapes, both stated by [`Printer::build_shell_value_doc`] and neither visible
    /// from the doc it hands back: it RETAINED the author's pair, which parenthesizes the
    /// `in` itself ([`Self::shell_value_keeps_own_parens`]), or the shell closes the header's
    /// own CLAUSE, where the builder places the pair inside the trailing comment
    /// ([`Self::shell_closes_for_clause`]) — a second pair outside it would read as the
    /// author's. Asked by the assignment RHS on both its frozen and unfrozen paths; a
    /// `boundary` of `None` is a position with no shell, which supplied nothing.
    pub(crate) fn shell_supplies_for_init_pair(
        &self,
        expr: &ast::Expression,
        boundary: Option<u32>,
    ) -> bool {
        boundary.is_some_and(|end| {
            self.shell_closes_for_clause(end) || self.shell_value_keeps_own_parens(expr, end, false)
        })
    }

    /// [`Self::build_expression_doc_with_paren_comments`] for a value the position froze
    /// (`prettier-ignore` in its `=`→value gap): the same shell, with the verbatim slice
    /// standing in for the expression doc.
    ///
    /// ⚠️ **The freeze does not take the value out of its shell.** The slice is the value's
    /// own node span, so the author's grouping parens lie OUTSIDE it and the gap between
    /// the slice and that `)` is the shell's, exactly as in the unfrozen form — a frozen
    /// arm that skipped this builder printed its own bare `parens()` and left that gap with
    /// no emitter at all, DROPPING every comment in it (`docs/comments.md` hazard 4; a
    /// printer that synthesizes its own `(`…`)` owns the gap inside it, per
    /// [`Self::trailing_paren_comment_parts`]). Routing through here is what keeps the
    /// frozen and unfrozen forms answering the gap identically — which shell is retained,
    /// where the comment renders, and when it defers past the terminator are all questions
    /// about the GAP, not about what renders between the parens.
    pub(crate) fn build_frozen_value_shell_doc(
        &self,
        expr: &ast::Expression,
        frozen: Span,
        boundary_end: u32,
        position_parens: bool,
    ) -> DocId {
        self.build_shell_value_doc(
            expr,
            boundary_end,
            self.shell_tail(boundary_end),
            position_parens,
            Some(frozen),
        )
    }

    /// Whether [`Self::build_expression_doc_with_paren_comments`] supplies the value's
    /// paren pair ITSELF, so the calling position must not add a second one.
    ///
    /// The single predicate both re-parenthesizing positions ask — a declarator
    /// initializer and a ternary branch. They each own a `needs_parens` question of their
    /// own (`position_parens`), but "did the callee already wrap?" is one question with
    /// one answer, and answering it twice is how the pair gets doubled at one site and
    /// dropped at the other (a ternary CONSEQUENT bounds this scan empty, so the callee
    /// never wraps there however the position answers `needs_parens`).
    pub(crate) fn shell_value_keeps_own_parens(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        position_parens: bool,
    ) -> bool {
        // The gap's own content forces the pair open, whatever the position does — the
        // stronger half, spelled once ([`Self::value_shell_forced_open`]) and read from here
        // so a shell this predicate reports as retained is exactly one that seam can act on.
        self.value_shell_forced_open(expr, boundary_end)
            // Or the calling position parenthesizes this value anyway, so the pair is in the
            // output whatever the builder does and nothing in the gap may cross it — a
            // same-line block included. That pair never OPENS, which is why the seams that
            // choose the operator's layout read the disjunct above instead of this.
            || (position_parens && self.value_shell_pair_in_question(expr, boundary_end))
    }

    /// Whether the author's grouping pair around this value is one the shell builder decides
    /// about at all: there is a comment in its trailing gap to decide for, and the value is
    /// not one that supplies its own pair regardless.
    ///
    /// A **sequence self-parenthesizes on every path**, so its shell is never the retained
    /// one — the builder claims it at its own arm ([`Self::build_shell_value_doc`]) and a
    /// caller that wraps reads `false` here rather than doubling the pair. The exclusion is
    /// spelled once, for both retention predicates: giving it to only one had a sequence
    /// value answer "the shell is forced open" where nothing had retained a shell, which
    /// changed the operator's layout under a comment that still deferred past the `;`.
    fn value_shell_pair_in_question(&self, expr: &ast::Expression, boundary_end: u32) -> bool {
        !matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_))
            && self.has_trailing_paren_comments(expr.span().end, boundary_end)
    }

    /// Add a value position's clarity parens around a shell-built value — unless the shell
    /// builder already supplied the pair ([`Self::shell_value_keeps_own_parens`]).
    ///
    /// The two declarator positions (statement-level and `for`-header) resolve
    /// `position_parens` themselves, then hand it here with the doc the shell builder
    /// returned for it. `position_parens` must be the value the **builder received**: the
    /// two sides answer one question, and asking it twice is how the pair gets doubled at
    /// one site and dropped at the other. A ternary branch answers a different pair
    /// question than the flag it passes the builder, so it applies the predicate at its own
    /// seam (`parenthesize_ternary_branch`) rather than through here.
    pub(crate) fn wrap_value_position_parens(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        position_parens: bool,
        inner: DocId,
    ) -> DocId {
        if position_parens
            && !self.shell_value_keeps_own_parens(expr, boundary_end, position_parens)
        {
            self.d().parens(inner)
        } else {
            inner
        }
    }

    /// Whether the gap's own content forces the shell to be RETAINED — the layout half of
    /// [`Self::shell_value_keeps_own_parens`], asked by the builder that acts on it and by
    /// the caller that must not double the pair.
    ///
    /// ⚠️ **One question, one predicate, one AXIS.** Spelling this on the two sides
    /// separately AND on different axes — the caller counting comments **on page**, the
    /// builder only those it would **emit** — has an owned comment in the gap make
    /// the caller skip a wrap the builder never makes, stripping the value's clarity parens.
    /// This is a layout gate ("does anything occupy the page here?"), so the on-page axis is
    /// the correct one for both (`docs/comments.md` §the three axes).
    fn shell_gap_retains_parens(
        &self,
        expr_end: u32,
        boundary_end: u32,
        position_parens: bool,
    ) -> bool {
        // The calling position parenthesizes this value anyway, so the pair is in the
        // output whatever this builder does — nothing may cross it.
        position_parens || self.shell_gap_holds_unplaceable_comment(expr_end, boundary_end)
    }

    /// Whether the shell's trailing gap holds a comment with **no inline placement**: a
    /// line comment, which would swallow whatever the output puts behind it on that line,
    /// or a comment the author gave a line of its own.
    ///
    /// One cause, and the two things that follow from it are why both sides ask it. Read
    /// with the position's own answer ([`Self::shell_gap_retains_parens`]) it says the pair
    /// must SURVIVE the strip — a stripped shell has nowhere to put such a comment. Read
    /// alone, where the pair is not in question but its SHAPE is, it says a
    /// self-parenthesizing value may not print its own `Aligned` pair: only the expanded
    /// shell has a line to spare above its `)`.
    fn shell_gap_holds_unplaceable_comment(&self, expr_end: u32, boundary_end: u32) -> bool {
        self.comments_on_page_between(expr_end, boundary_end)
            .any(|c| !c.is_block || self.has_newline_between(expr_end, c.span.start))
    }

    /// Whether the value's own grouping shell is RETAINED **and forced open** by what sits
    /// in its trailing gap — a `//`, or a comment the author gave a line of its own
    /// ([`Self::shell_gap_holds_unplaceable_comment`]).
    ///
    /// **The assignment family's layout rule, stated once.** That break is the COMMENT's,
    /// not a break point inside the value, so the operator must not take one as well: the
    /// assignment HUGS the shell (`x = (⏎\ta?.b! // c⏎);`) rather than hanging it below the
    /// operator (`x =⏎\t(⏎\t\ta?.b! // c⏎\t);`), which spends two indents on one comment and
    /// puts the `(` on a line of its own. It is the answer the shapes that never reach a
    /// hang already give — an object-literal value, a fluid call, a ternary — and the one
    /// `return` / `throw` / `export default` / an arrow body / a bare expression statement
    /// give at the same authoring.
    ///
    /// ⚠️ **"Retained VALUE shell", never "the doc starts with `(`".** The question is about
    /// the pair the AUTHOR wrote around this value and the comment that keeps it; a doc that
    /// merely opens with a parenthesis — an arrow's parameter list, a call's arguments — is
    /// not this, and hugging on that reading moves layouts that have nothing to do with the
    /// shell.
    ///
    /// Read by the two seams that hang a value under an operator, so they cannot answer it
    /// differently: [`crate::printer::Printer::build_assignment_layout`] (assignment
    /// expressions, class fields, object values) and the declarator's hand-rolled twin
    /// (`statements/variable.rs`, through its `is_layout_eligible` gate). Deliberately NOT
    /// keyed on the value's kind — the shell's break belongs to the comment whatever the
    /// value is.
    ///
    /// This is the STRONGER half of [`Self::shell_value_keeps_own_parens`], which reads it as
    /// its first disjunct so the implication holds by construction: a forced-open shell is a
    /// retained one. What it drops is that predicate's `position_parens` arm — a pair the
    /// POSITION prints anyway survives a same-line block too (`const k = (a = b /* c */);`),
    /// and that shell never opens, so it is no reason to change the operator's layout. The
    /// value-kind exclusion is shared ([`Self::value_shell_pair_in_question`]): a sequence
    /// retains no shell here, so it forces none open either.
    pub(in crate::printer) fn value_shell_forced_open(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
    ) -> bool {
        self.value_shell_pair_in_question(expr, boundary_end)
            && self.shell_gap_holds_unplaceable_comment(expr.span().end, boundary_end)
    }

    /// The `for`-header init counterpart of
    /// [`Self::build_expression_doc_with_paren_comments`].
    ///
    /// A header init declarator's shell is followed by the header's **clause separator**,
    /// not by a statement `;`, so the deferral arm below must not fire: a comment sent
    /// past that separator leaves the declarator it was written in, and there is nothing
    /// out there to hold it — prettier, which does relocate it, cannot keep it either
    /// (its next pass carries a run's later comment clean out of the header, past the
    /// `)`, into the body's leading position). Everything else is shared with the
    /// statement-level path, which is the point: the block comment strips inline and the
    /// line comment retains the shell for exactly the same reasons there.
    ///
    /// `position_parens` carries the declarator's own clarity-paren answer
    /// (`ParenContext::VariableInit` — an assignment as a value takes a pair), exactly as
    /// the statement-level path carries it: a header declarator is a declarator, and the
    /// `for` exemption prettier applies is to the init **clause's own expression**
    /// (`for (a = b = c; ;)`), not to a value one binding deeper.
    ///
    /// ⚠️ **This is the declarator's own value, not "lexically under a for header".** The
    /// ambient `in_for_init` flag spans nested function and class bodies, where a real
    /// statement terminator does exist and the deferral is correct
    /// (`for (let i = (() => { const k = (a /* c */); })(); ;)` keeps `k`'s comment past
    /// its `;`) — so the distinction is threaded from the one builder that knows it
    /// rather than read from that flag. A value the header reaches through some OTHER
    /// position — a clause that is an assignment, whose RHS shell is the assignment's own —
    /// draws the same line from its shell's boundary
    /// ([`Self::shell_closes_for_clause`]), never from the flag either.
    ///
    /// `frozen` is the value-head freeze this position resolved, exactly as
    /// [`Self::build_frozen_value_shell_doc`] carries it for the statement-level twin: the
    /// slice replaces the expression doc and nothing else moves, because which shell is
    /// retained and where its comment renders are questions about the GAP, not about what
    /// renders between the parens.
    pub(crate) fn build_for_init_value_doc(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        position_parens: bool,
        frozen: Option<Span>,
    ) -> DocId {
        self.build_shell_value_doc(
            expr,
            boundary_end,
            ShellTail::ForClauseSeparator,
            position_parens,
            frozen,
        )
    }

    /// [`Self::build_for_init_value_doc`] at a `for` header sequence clause's **last
    /// operand**, whose erased grouping shell closes at the clause's own end.
    ///
    /// Every earlier operand's shell gap is claimed by the comma that follows it; the last
    /// operand's has no claimant at all, so without this the comments in it are DROPPED
    /// (`docs/comments.md` hazard 4). It is the clause's gap in every respect the shell
    /// builder decides — the block strips inline, a `//` or an own-line comment retains the
    /// shell, nothing defers past a separator that terminates no statement, and a
    /// self-parenthesizing operand takes the gap inside the pair it prints for itself —
    /// which is why it routes to the clause's own builder rather than growing an emitter or
    /// a shell of its own.
    ///
    /// `position_parens` is always false: a header clause adds no style pair to an operand.
    /// Its two pairs, the `[~In]` rule's and the region's, are one where both apply
    /// ([`ShellTail::ForClauseOperand`]), and stand inside the shell's own block run. A run
    /// in a stripped shell at either edge of the operand prints outside the region's pair
    /// ([`Self::build_pair_between_edge_runs`]), ahead of the shell's own run. Where a comment
    /// of that run retains the shell, the shell is the region's pair, and its gap opens at the
    /// operand's printed end and prints both.
    pub(crate) fn build_for_clause_operand_doc(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        frozen: Option<Span>,
    ) -> DocId {
        // Around an operand a directive leads the clause prints no pair, as outside a region.
        let kept = self.relational_sibling_pair_is_kept(expr) && !self.directive_leads(expr, None);
        let tail = if kept {
            ShellTail::ForClauseOperand
        } else {
            ShellTail::ForClauseSeparator
        };
        let build =
            |boundary_end| self.build_shell_value_doc(expr, boundary_end, tail, false, frozen);
        if frozen.is_some() || !kept {
            return build(boundary_end);
        }
        let end = expr.span().end;
        if self.shell_gap_holds_unplaceable_comment(end, boundary_end) {
            return self.build_behind_leading_run_if(expr, true, || build(boundary_end));
        }
        let pair = self.build_pair_between_edge_runs(expr, || build(end));
        let run = self.build_comments_between(end, boundary_end, CommentSpacing::Leading);
        self.d().concat(&[pair, run])
    }

    /// The value's own doc inside a shell arm that does NOT print the pair itself: the
    /// verbatim frozen slice where the position resolved a freeze, else the ordinary
    /// expression doc. Both spellings supply a self-parenthesizing value's own required
    /// pair ([`Self::build_frozen_expression_doc`] is `build_expression_doc`'s twin in
    /// exactly that), so the arms that return it need no sequence case of their own.
    fn build_shell_inner_doc(&self, expr: &ast::Expression, frozen: Option<Span>) -> DocId {
        match frozen {
            Some(frozen) => self.build_frozen_expression_doc(expr, frozen),
            None => self.build_expression_doc(expr),
        }
    }

    /// Where a grouping shell's TRAILING gap opens: the position past everything the
    /// value's own doc will print, so the shell's claim and the value's PARTITION the
    /// source between them (`docs/comments.md` §The element-comma seam — unclaimed is a
    /// DROP, doubly-claimed a DOUBLE-PRINT).
    ///
    /// Three answers, each keyed on who prints the region behind the value:
    ///
    /// - a FROZEN value prints its source verbatim, shell interior and all, so the gap
    ///   opens at the end of the SLICE ([`Self::element_claim_anchor`]). Anchored inside
    ///   it, the shell re-emits bytes the slice already printed — and, since the emitted
    ///   form still carries the directive and re-freezes, one more copy on every later
    ///   pass;
    /// - a `SequenceExpression` whose gap holds the shell's `)` hands its operands' own
    ///   trailing region to the single pair it prints, measured from where the operands'
    ///   PRINTED content ends ([`Printer::sequence_printed_end`]: down nested sequences'
    ///   last operands and the right spine): that pair stands in for the shell the strip
    ///   removed, so the comment stays where the shell held it
    ///   (`const x = (fff, (aaa /* c */));` → `(fff, aaa /* c */)`,
    ///   `x = (a, b < (c /* c */));` → `(a, b < c /* c */)`, prettier #19263).
    ///   Anchored at `span.end` instead, the gap reads as empty, this builder hands back the
    ///   plain doc, and the sequence's own float-out envelope carries the comment OUT of the
    ///   pair, where the statement's terminator moves it again on the next pass;
    /// - everything else stops at the span end, the sequence with no `)` in its gap
    ///   included. That gap is the caller's whole window, and a caller that bounds it at the
    ///   value's own span — a ternary CONSEQUENT, whose scan stops where the `:` gap's
    ///   emitter starts — leaves no room for a shell `)`, which is the tell that the region
    ///   is the sequence's own tail rather than a shell's. Reaching into it there hands the
    ///   comment to the pair on pass 1 and to the consequent→`:` emitter on pass 2
    ///   (`c ? (x, (y /* t */)) : z` → `(x, y /* t */)` → `(x, y) /* t */`).
    ///
    /// `printer_owns_grouping` is what the source `)` scan is a proxy for: the second answer
    /// asks whether a pair will enclose this region in the OUTPUT, and a caller whose pair
    /// is the printer's own — the restricted productions' hanging parens, emitted whatever
    /// the author wrote ([`Self::build_restricted_production_paren_doc`]) — already knows it
    /// will, so it says so instead of looking for a shell that may not be there.
    pub(in crate::printer) fn shell_trailing_gap_start(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        frozen: Option<Span>,
        printer_owns_grouping: bool,
    ) -> u32 {
        let span_end = expr.span().end;
        let unfrozen = if let ast::ExpressionKind::SequenceExpression(seq) = &expr.kind
            && (printer_owns_grouping
                || self
                    .collapsed_grouping_close(span_end, boundary_end)
                    .is_some())
        {
            self.sequence_printed_end(*seq)
        } else {
            span_end
        };
        Self::element_claim_anchor(frozen, unfrozen)
    }

    fn build_shell_value_doc(
        &self,
        expr: &ast::Expression,
        boundary_end: u32,
        tail: ShellTail,
        position_parens: bool,
        frozen: Option<Span>,
    ) -> DocId {
        // The for-header's `[~In]` parens are applied HERE rather than by the caller,
        // because only the paths below know where they belong relative to the shell's
        // comment. They are tsv's parens, not the author's, so a comment written AFTER
        // the shell has to land outside them (`(a in b) /* c */`, not `(a in b /* c */)`)
        // — the same rule that keeps a synthesized paren from landing inside an owned
        // comment (`docs/comments.md`). The two paths that return early supply their own
        // pair: a sequence self-parenthesizes, and the keep-paren path RETAINS the shell,
        // which already parenthesizes the `in` — wrapping either would double it. A FROZEN
        // value takes the wrap in the same place, but asks the SLICE's question rather than
        // the node's ([`Printer::wrap_frozen_for_init_in`]) — a verbatim slice has no inner
        // positions to parenthesize a deeper `in` at — and skips it where the calling
        // POSITION already supplies a pair (`position_parens`, which is how
        // `for (let k = (a = b in c); ;)` keeps exactly one). The author's pair a sequence
        // clause's region keeps around its last operand stands in the same place.
        let wrap_in = |doc: DocId| match tail {
            ShellTail::StatementTerminator => doc,
            ShellTail::ForClauseOperand => self.d().parens(doc),
            ShellTail::ForClauseSeparator => match frozen {
                Some(frozen) => self.wrap_frozen_for_init_in(expr, frozen, position_parens, doc),
                None => self.wrap_for_init_in(expr, doc),
            },
        };
        // No comment of any kind from the value's start to the shell's close: the
        // statement-tail hand-over finds no region (`statement_tail_region_walk` asks this
        // range's to-emit subset) and the trailing gap holds no paren comment, so the value
        // is the shell's inner doc — answered before the gap start is located.
        if frozen.is_none() && self.gap_known_comment_free(expr.span().start, boundary_end) {
            return wrap_in(self.build_shell_inner_doc(expr, None));
        }
        let expr_end = self.shell_trailing_gap_start(expr, boundary_end, frozen, false);

        // A shell that closes the enclosing statement's value hands its trailing region —
        // its own gap and a commented region inside the value that ends with it — to the
        // statement's terminator gap ([`Printer::with_statement_tail`]), which prints it past
        // the `;` in source order. Never a frozen value (its slice prints the region) nor a
        // sequence (its own pair stands in for the shell); a pair the shell keeps holds it.
        if tail == ShellTail::StatementTerminator
            && frozen.is_none()
            && self.statement_tail_may_take(boundary_end)
            && let Some(doc) =
                self.build_handed_shell_value_doc(expr, expr_end, boundary_end, position_parens)
        {
            return doc;
        }

        if !self.has_trailing_paren_comments(expr_end, boundary_end) {
            return wrap_in(self.build_shell_inner_doc(expr, frozen));
        }

        // Every position this serves — variable init, assignment RHS, ternary branch, a
        // `for` clause and its last operand — is prettier's default layout arm; the two
        // that hang (a `return`/`throw` argument, an arrow body) claim their sequence
        // before reaching here.
        if let ast::ExpressionKind::SequenceExpression(seq) = &expr.kind {
            // A FROZEN sequence prints verbatim, so the operand-per-line layout the
            // sequence builder chooses is not available to it — its required pair takes
            // the retained-shell rendering below instead, which is where this gap's
            // comment goes on either path.
            return match frozen {
                Some(frozen) => self.build_frozen_kept_paren_doc(frozen, boundary_end),
                // A comment that forces the pair OPEN cannot ride the sequence's own
                // `Aligned` pair at a CLAUSE separator: that layout has no line left before
                // its `)`, so a `//` takes the `line_suffix` out past the clause's `;` and
                // leaves the construct it was written in — and the next pass, reading it
                // from the header's clause gap, prints it somewhere else again. The pair is
                // the EXPANDED shell instead, with the sequence riding it BARE, since that
                // shell IS the required pair (the same one-shell-for-both-gaps layering the
                // ASI-sensitive operands take, [`Self::build_asi_operand_shell_doc`]). A
                // statement position keeps the `Aligned` pair: there the `;` is a terminator
                // and the comment deferring past it is prettier's answer and tsv's own. A
                // host that takes no comment at the value's end
                // (`EmbedContext::value_end_takes_no_comment`) has no terminator for it to
                // defer past, so its value takes the expanded shell too.
                //
                // The comments on the sequence's leading edge lead the pair, floated out ahead
                // of it as the sequence's own envelope floats them.
                None if (tail != ShellTail::StatementTerminator
                    || self.embed.value_end_takes_no_comment)
                    && self.shell_gap_holds_unplaceable_comment(expr_end, boundary_end) =>
                {
                    let edge =
                        self.sequence_leading_edge(*seq, expr.span, SeqEdgeHost::AheadOfPair);
                    let inner = self.build_sequence_doc_bare(*seq, expr.span, expr_end, edge);
                    let pair = self
                        .build_kept_paren_shell_doc(inner, expr_end, boundary_end)
                        .unwrap_or_else(|| self.d().parens(inner));
                    if expr.span.start >= edge.end {
                        return pair;
                    }
                    let mut parts = DocBuf::new();
                    self.append_floated_leading_comments(&mut parts, expr.span.start, edge.end);
                    parts.push(pair);
                    self.d().concat(&parts)
                }
                None => self.build_shell_sequence_doc(
                    *seq,
                    expr.span,
                    expr_end,
                    boundary_end,
                    SeqLayout::Aligned,
                ),
            };
        }

        // A FROZEN value inside a pair the trailing gap RETAINS (the two reasons are the
        // tail builder's, [`Self::build_stripped_shell_tail_doc_with`]) prints as its slice
        // inside that pair; the unfrozen twin of the same question is the tail builder's own
        // first arm.
        if let Some(frozen) = frozen
            && self.shell_gap_retains_parens(expr_end, boundary_end, position_parens)
        {
            return self.build_frozen_kept_paren_doc(frozen, boundary_end);
        }
        self.build_stripped_shell_tail_doc_with(
            expr,
            expr_end,
            boundary_end,
            tail,
            position_parens,
            || wrap_in(self.build_shell_inner_doc(expr, frozen)),
        )
    }

    /// A value shell's value built under the statement-tail claim its region hands over
    /// ([`Self::build_shell_value_doc`]) — out of line, since almost no shell takes it.
    ///
    /// `None` when the shell keeps its region after all: a sequence (its own pair stands in
    /// for the shell), a retained shell, or a region with no comment to emit.
    #[cold]
    #[inline(never)]
    fn build_handed_shell_value_doc(
        &self,
        expr: &ast::Expression,
        expr_end: u32,
        boundary_end: u32,
        position_parens: bool,
    ) -> Option<DocId> {
        if matches!(expr.kind, ast::ExpressionKind::SequenceExpression(_)) {
            return None;
        }
        let retains = self.shell_gap_retains_parens(expr_end, boundary_end, position_parens);
        let region = self.shell_statement_tail_region(expr, boundary_end, retains)?;
        Some(self.with_statement_tail_claim(region, || self.build_expression_doc(expr)))
    }

    /// The trailing half of [`Self::build_shell_value_doc`] for a value whose doc the
    /// CALLER builds: a chained conditional in a ternary ALTERNATE (`: (aaa ? bbb : ccc /* t */)`),
    /// whose branch arm builds the nested conditional in its chained geometry and so cannot
    /// hand the whole value to the shell builder. `expr_end` is where the value's own
    /// printed content ends, `boundary_end` where the stripped shell closes; the caller's
    /// position supplies no pair of its own. The tail policy is the position's
    /// ([`Self::shell_tail`]), read here so the caller cannot name it wrong.
    pub(in crate::printer) fn build_stripped_shell_tail_doc(
        &self,
        expr: &ast::Expression,
        expr_end: u32,
        boundary_end: u32,
        inner: impl FnOnce() -> DocId,
    ) -> DocId {
        let tail = self.shell_tail(boundary_end);
        // The statement-tail hand-over [`Self::build_shell_value_doc`] makes, for this
        // caller-built value.
        if tail == ShellTail::StatementTerminator
            && self.statement_tail_may_take(boundary_end)
            && let Some(region) = self.shell_statement_tail_region(
                expr,
                boundary_end,
                self.shell_gap_retains_parens(expr_end, boundary_end, false),
            )
        {
            return self.with_statement_tail_claim(region, inner);
        }
        self.build_stripped_shell_tail_doc_with(expr, expr_end, boundary_end, tail, false, inner)
    }

    /// A stripped value shell's TRAILING gap — `expr_end` (the value's printed end) to
    /// `boundary_end` (the shell's close) — laid out around the value's doc, which `inner`
    /// builds on demand. One spelling for [`Self::build_shell_value_doc`] and the
    /// caller-built values ([`Self::build_stripped_shell_tail_doc`]): the drop the
    /// ternary's nested-alternate arm carried was exactly a value this builder never saw.
    ///
    /// Two reasons the shell is RETAINED rather than stripped, and either sends the
    /// comment inside the pair:
    ///
    /// - a line / own-line comment needs the parens on its own account (a bare line
    ///   comment would swallow the following `;`);
    /// - the calling POSITION parenthesizes this value anyway (`const x = (a = b)`),
    ///   so the pair is in the output whatever this builder does.
    ///
    /// The second is what stops the deferral below from marching a comment across a
    /// `)` the output still prints. That arm's licence is "this output erases the
    /// `)`" — true for a plain value (`const a = (x /* t */);` → `const a = x; /* t */`),
    /// false here, and a licence stops where its argument stops: the block comment of
    /// a parenthesized assignment was relocating out of a surviving pair
    /// (`const k = (x = y /* c */);` → `const k = (x = y); /* c */`) while the same
    /// construct one comma over — a non-last declarator, with no terminator to defer
    /// past — already kept it inside, and prettier keeps it inside in both. A retained pair
    /// prints the value afresh through the keep-paren builder — inside the author's pair a
    /// chained conditional is a root one, so `inner`'s chained geometry is not wanted there.
    fn build_stripped_shell_tail_doc_with(
        &self,
        expr: &ast::Expression,
        expr_end: u32,
        boundary_end: u32,
        tail: ShellTail,
        position_parens: bool,
        inner: impl FnOnce() -> DocId,
    ) -> DocId {
        if !self.has_trailing_paren_comments(expr_end, boundary_end) {
            return inner();
        }
        if self.shell_gap_retains_parens(expr_end, boundary_end, position_parens) {
            return self.build_expression_doc_keep_paren_comments(
                expr,
                boundary_end,
                SeqLayout::Aligned,
            );
        }

        let d = self.d();
        let inner = inner();

        // Every comment left here is a same-line block. Where the shell is the last
        // thing before a statement `;`, that block defers past the terminator — the same
        // answer the statement's own value-to-`;` gap gives once the shell is gone
        // ([`Printer::push_semicolon_with_gap_comments`] and its terminator sibling), which is
        // what makes one pass enough. Keying the choice on the stripped `)` instead cannot
        // reach a fixed point: this output erases that `)`, so the next pass reads the
        // comment as statement-trailing and moves it (`(x /* t */);` → `x /* t */;` →
        // `x; /* t */`). A shell that is NOT terminator-adjacent — a ternary CONSEQUENT
        // (whose gap ends at the `:`), an object value, a non-last declarator, a nested
        // assignment — keeps the block inline, where it is already its own fixed point.
        // A ternary ALTERNATE is terminator-adjacent and does reach this arm, which is
        // prettier's answer there too; the pair its branch may print is applied outside,
        // by `parenthesize_ternary_branch`, so nothing here crosses a surviving `)`.
        // A shell that closes a statement's value — an expression statement, a declaration's
        // last declarator, an `export default` value, a class field — hands its region to
        // that statement's terminator gap instead ([`Self::shell_statement_tail_region`]) —
        // for its ASI spelling too, and in order with a comment written after it. This arm
        // answers the rest: a shell no armed statement tail closes at (a `return` / `throw`
        // argument outside its binary arm). Neither hands over where a pair the position
        // adds closes at the shell's end ([`Printer::with_position_pair`]): the shell's `)` is
        // erased, but the position's survives (`const k = (y = a = c /* c */);`).
        if tail == ShellTail::StatementTerminator
            && !self.position_pair_closes_at(boundary_end)
            && self.shell_meets_statement_terminator(boundary_end)
        {
            let mut parts: DocBuf = smallvec![inner];
            for comment in self.comments_to_emit_between(expr_end, boundary_end) {
                let suffix = d.concat(&[d.text(" "), self.build_comment_doc(comment)]);
                parts.push(d.line_suffix(suffix));
            }
            return d.concat(&parts);
        }

        let comments = self.build_comments_between(expr_end, boundary_end, CommentSpacing::Leading);
        d.concat(&[inner, comments])
    }

    /// True when the next significant byte at or after `boundary_end` — the end of a
    /// stripped grouping shell — is the statement's `;`.
    ///
    /// The question a deferred trailing block must ask: is this gap the statement's
    /// terminator gap? Asking it of the SOURCE (not of the stripped `)`, which the
    /// output deletes) is what makes the answer survive the strip, so pass 2 — which
    /// sees the same `;` and no shell — agrees.
    fn shell_meets_statement_terminator(&self, boundary_end: u32) -> bool {
        let bytes = self.source.as_bytes();
        self.next_significant_byte(boundary_end, bytes.len() as u32)
            .is_some_and(|pos| bytes[pos] == b';')
    }
}
