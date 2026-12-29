// Paren-interior comment runs: the paren-leading value, list elements, deferred runs, and the
// trailing and own-line runs inside a pair.

use super::super::{CommentVec, LeadingGlue, Printer, ShareSite};
use super::ParenLeadingValue;
use crate::ast;
use crate::printer::statements::TerminatorGap;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::range_too_narrow_for_a_comment;
use tsv_lang::source_scan::find_char_skipping_comments;

impl<'a> Printer<'a> {
    /// Split the comments between an opening `(` and the value that follows into the run
    /// the `(` LINE keeps and the run that LEADS the value, and report whether the caller
    /// must open its parens ([`Printer::push_leading_comment_run`]'s own report — tsv
    /// has no `propagateBreaks`, so a hardline in here is invisible to the group).
    ///
    /// ⚠️ **The `(`-line share is the call family's, and `import(…)` is a call shape.**
    /// A `//` the author parked after the `(` stays there in every other spelling —
    /// `fn( // c`, `new Foo( // c`, `obj.fn( // c`, `require( // c`, a cataloged
    /// divergence from prettier, which relocates it to the argument's leading line — and
    /// both `import(…)` spellings take the same answer (a dissent there would be an
    /// unconsidered difference, not a decision). Routing the share through
    /// [`Printer::delimiter_line_comment_prefix`] is what makes it one rule: the same
    /// pull, the same "only when the shell breaks anyway" gate, and the same
    /// pulled-comment exclusion. Pinned by
    /// `expressions/calls/import_open_paren_comment_prettier_divergence`, which carries
    /// both spellings because they share this seam.
    ///
    /// The gap is a call-argument leading run — `import(…)`'s first argument, for both
    /// the dynamic-import EXPRESSION and the TS import TYPE — so it takes the argument
    /// list's mode and the shared emitter decides its separators per comment.
    ///
    /// ⚠️ **The three-way rule cannot be approximated by a whole-range scan**: asking "is
    /// there a newline anywhere between the `(` and this comment" reads the second comment
    /// of a run the author GLUED (`import(⏎/* a */ /* b */⏎'./a')`) as own-line, splits the
    /// pair, and forces the parens open — where prettier keeps the pair and, for a run with
    /// no line comment, collapses the whole call. Own-line-ness is per comment and anchored
    /// on its own neighbours ([`Printer::is_own_line_comment`]), and an author blank in the
    /// run is likewise the emitter's to preserve.
    pub(crate) fn build_paren_leading_value_doc(
        &self,
        open_paren_end: u32,
        value_start: u32,
        value_doc: DocId,
    ) -> ParenLeadingValue {
        // The `(`-LINE share, on the shared delimiter-line rule: pull a comment the author
        // left on the `(` line onto that line only when the shell is breaking anyway, so a
        // call that would have fit still fits (`docs/comments.md` §The delimiter-line
        // question). `pull_pos` is the exclusion every consumer of that prefix owes.
        let (paren_line, pull_pos) = match self.paren_line_share_anchor(open_paren_end, value_start)
        {
            Some(paren) => {
                let (prefix, pull_pos) = self.delimiter_line_comment_prefix(paren, value_start);
                // The field stays a buffer (its two consumers read a slice and gate on
                // `is_empty`); the `Option` collects into it only at this cold site.
                (prefix.into_iter().collect(), pull_pos)
            }
            None => (DocBuf::new(), None),
        };
        let run = self.build_leading_comment_run_with_break(
            open_paren_end,
            value_start,
            LeadingGlue::AdjacentStrippedParen,
            pull_pos,
        );
        let (value, run_breaks) = match run {
            Some((run, force_break)) => (self.d().concat(&[run, value_doc]), force_break),
            None => (value_doc, false),
        };
        ParenLeadingValue {
            // A pull is only ever made on the break path, so it reports the break itself —
            // the pulled run is no longer in `value` for the run's own report to see.
            forces_break: run_breaks || pull_pos.is_some(),
            paren_line,
            value,
        }
    }

    /// The `(` a `(`-line share would be claimed against, or `None` when this gap has no
    /// share to claim.
    ///
    /// ⚠️ **The share is what the author wrote AFTER the `(`, so the anchor is the paren
    /// and not the gap's start.** The gap deliberately spans the `(` — one slot, one
    /// emitter, which is what keeps `import /* c */ ('m')` from being dropped — but a
    /// comment written *before* the paren belongs to the head, and the claim has to stay a
    /// **PREFIX** of the gap's comments (`docs/comments.md` §The element-comma seam):
    /// claiming only the after-`(` tail would render it AHEAD of the head comment it was
    /// written under. So a run that begins before the `(` is not split — it stays whole in
    /// the leading position, which is where both formatters already put it
    /// (`import /* pre */ ( // post`, the null control in
    /// `expressions/calls/import_open_paren_comment_prettier_divergence`).
    fn paren_line_share_anchor(&self, gap_start: u32, value_start: u32) -> Option<u32> {
        let paren = find_char_skipping_comments(
            self.source.as_bytes(),
            gap_start as usize,
            value_start as usize,
            b'(',
        )? as u32;
        self.comments_to_emit_between(gap_start, value_start)
            .next()
            .is_some_and(|first| first.span.start > paren)
            .then_some(paren)
    }

    /// Append the trailing comments in an operand's closing gap to a parts vec.
    ///
    /// The gap holds comments that belong to no node, so some caller has to place them.
    /// It arises both ways round: the parser *strips* grouping parens (`await (x /* c */)`
    /// → the arg is `x`, orphaning `/* c */` before the expression's span end), and the
    /// restricted-production hanging layout *retains* them (the comment prints inside the
    /// parens, bounded by the `)` rather than the span end). Layout per comment:
    /// - Glued to the operand's line, block: inline with leading space (`x /* c */`)
    /// - Own line: deferred via `line_suffix` with a hardline, keeping an author blank
    ///   above it (`x;\n\n/* c */`) — prettier's `printTrailingComment`, its
    ///   `hasNewline(…, { backwards: true })` + `isPreviousLineEmpty` arm
    /// - Anything else: deferred via `line_suffix` on the previous comment's line
    ///   (`x; // c`, `x;\n/* c1 */ /* c2 */`)
    ///
    /// ⚠️ **The question is the SOURCE, asked per comment, and only then the kind.** The
    /// anchor advances over every comment emitted here, so the second half of a run the
    /// author glued (`x⏎/* c1 */ /* c2 */`) is not own-line and keeps that line; a fixed
    /// `argument_end` anchor read it across `c1` and split the pair. Asking the KIND
    /// first is the mirror-image formulation `docs/comments.md` §Trailing and dangling
    /// runs names: it gave an own-line `//` the inline suffix, WELDING it onto the
    /// previous comment's output line (`x; // c1 // c2` — the second delimiter becomes
    /// text inside the first, and the comment stops existing).
    ///
    /// ⚠️ **A comment glued BEHIND a deferred one is deferred too.** Deferral is what
    /// carries this run past the terminator, so an inline block emitted after the run has
    /// started renders *ahead* of it and the authored pair comes out REORDERED. Unlike
    /// [`Printer::push_trailing_comments_in_range`], where only a `//` can open the run
    /// (and nothing can follow one on its line), an own-line **block** opens it here —
    /// this gap floats own-line comments out rather than keeping them inline — so the
    /// glued-behind case is reachable and needs its own arm.
    ///
    /// Keeps a same-line block comment with its operand (before any terminator) — the
    /// expression-level operand callers (await, yield, binary, sequence) where the
    /// comment is inside the stripped operand parens, plus `export =` (which, like
    /// `import =`, keeps a same-line trailing block before the `;`).
    ///
    /// Statement terminators that move the block *after* the `;` — `export default`, and
    /// the return/throw paths that print no pair around the run — use
    /// `split_terminator_gap_comments` instead. The pairs a return/throw argument prints —
    /// the hanging layout's retained parens, and a binary argument's conditional pair when
    /// a run holds it open — use **both**: this method for the region inside the pair,
    /// then that one for anything past the `)`.
    ///
    /// ⚠️ **A run that DEFERS is counted** ([`Printer::deferred_paren_runs`]). The pair this
    /// gap sat in is gone from the output (or, for a sequence, closes before the run), so
    /// nothing here ends the line: the suffix rides to wherever the ENCLOSING line ends. A
    /// statement's line ends past its `;` (`const r = x + y * z; // c`, prettier's fixed
    /// point too), and so does a chain or a `return` hang inside it — every layout there
    /// is the one the comment-free operand takes. A comma list's line would end past the
    /// list's `)` and whatever follows it, outside the construct the run was written in
    /// (`docs/comments.md` §Trailing and dangling runs), so the list reads the count
    /// around each element ([`Self::build_list_element_doc`]) and breaks, flushing the run
    /// at the element's comma: `f(⏎\tx + y * z, // c⏎\t1⏎)`.
    ///
    /// Returns whether the run deferred — the report a caller reads when its own layout
    /// has to hold the run (the `return` / `throw` binary operand, whose conditional pair
    /// is printed open around one).
    pub(crate) fn append_trailing_paren_comments(
        &self,
        parts: &mut DocBuf,
        argument_end: u32,
        span_end: u32,
    ) -> bool {
        // Whether anything has been deferred yet — a `//`, or an own-line comment.
        let mut deferred_run = false;
        // What physically precedes the next comment: an **in-source** cursor, so it
        // advances over every comment in the gap (docs/comments.md §the three axes).
        let mut prev_end = argument_end;
        for comment in self.comments_to_emit_between(argument_end, span_end) {
            // The *comment* line-break table, never the layout one: this decides whether
            // a `//` is followed by a break, so it must stay real under the canonical
            // reprint, where an erased read would weld the run.
            let own_line = self.comment_has_newline_between(prev_end, comment.span.start);
            parts.push(if own_line {
                self.build_trailing_comment_doc_own_line_blank(
                    comment,
                    self.previous_line_is_empty(
                        self.blank_scan_start(prev_end, comment.span.start),
                        comment.span.start,
                    ),
                )
            } else if deferred_run || !comment.is_block {
                self.build_trailing_line_comment_doc(comment)
            } else {
                self.build_trailing_comment_doc(comment)
            });
            deferred_run |= own_line || !comment.is_block;
            prev_end = comment.span.end;
        }
        if deferred_run {
            self.deferred_paren_runs
                .set(self.deferred_paren_runs.get() + 1);
        }
        deferred_run
    }

    /// Build one element of a comma LIST, and end it with a flush-scoped break when its
    /// build deferred a run out of a stripped grouping pair
    /// ([`Self::append_trailing_paren_comments`], counted in
    /// [`Printer::deferred_paren_runs`]).
    ///
    /// The deferred `//` rides a `line_suffix` to wherever its line ends, and a list that
    /// stays flat ends it past the list's `)` / `]` — outside the construct it was written
    /// in (`docs/comments.md` §Trailing and dangling runs). The break placed AFTER the
    /// element arms in the `fits` walk and fails the list's own next line opportunity —
    /// the separator behind the element, or the closer's softline — so the list breaks and
    /// the run flushes at the element's comma, where the reparse finds it as the element's
    /// trailing comment. That is prettier's shape too: its trailing line comment carries a
    /// `breakParent` to the list. Content inside the element stays flat when it fits, since
    /// the break arms only past it.
    ///
    /// `element_start` records the element as one that forces its list
    /// ([`Self::span_holds_forced_list_break`]), for a layout that has to know it before
    /// measuring. The count is restored once read, so an enclosing list does not break for
    /// a run this one already flushes.
    pub(crate) fn build_list_element_doc(
        &self,
        element_start: u32,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let before = self.deferred_paren_runs.get();
        let doc = build();
        if self.deferred_paren_runs.get() == before {
            return doc;
        }
        self.deferred_paren_runs.set(before);
        self.forced_list_elements.borrow_mut().push(element_start);
        let d = self.d();
        d.concat(&[doc, d.flush_break()])
    }

    /// Push an **embed end** behind `value` when its doc may defer a run to its own end — a
    /// stripped pair's interior comment, a hugged arrow's body — for a caller about to print
    /// the comments the author wrote AFTER the value inline, ahead of its closer's break
    /// (a computed bracket's key→`]` run, a template interpolation's `${…}` run). Left
    /// pending, the deferred run rides past them to that break and lands behind them on one
    /// line, where two `//` weld into one comment (`a || b // d // c`). At the embed end it
    /// flushes first, in authored order, and the written run follows on the next line
    /// (`tsv_lang::doc::arena::DocArena::embed_end`).
    pub(crate) fn push_deferred_run_end(&self, parts: &mut DocBuf, value: DocId) {
        let d = self.d();
        if d.holds_line_suffix(value) {
            let pending = d.pending_run_at_end(value, self.source);
            parts.push(d.embed_end(pending, false).doc());
        }
    }

    /// Whether `span` holds a list element that breaks its list
    /// ([`Self::build_list_element_doc`]) — the element itself, or one nested at any depth
    /// inside it (`o.aaaa().bbbb(g(x + (y // c⏎)), 1)`, whose `g(…)` argument carries the
    /// forced break of its own inner list). Asked after the doc covering `span` is built.
    ///
    /// The break is a `flush_break`, which `DocArena::will_break` does not see and which
    /// fails a flat measure only past the element: a layout that picks a state by
    /// measuring the WHOLE list flat reads the list as unable to fit anywhere, where the
    /// reparse — the comment then sitting in the element's comma gap, a real break —
    /// reads it as broken. The member chain is that layout: its one-line state is the
    /// reparse's answer (`o.aaaa().bbbb(⏎\tx + y, // c⏎\t1⏎)`), and it asks this to see
    /// the break the reparse sees.
    pub(crate) fn span_holds_forced_list_break(&self, span: Span) -> bool {
        self.forced_list_elements
            .borrow()
            .iter()
            .any(|&start| span.start <= start && start < span.end)
    }

    /// Run `build` and discard any run count it added: the construct it builds ends its
    /// own line, so a run deferred inside it flushes there and no enclosing list owes it a
    /// break ([`Self::build_list_element_doc`]). A statement is that construct.
    pub(crate) fn with_line_ending_construct<T>(&self, build: impl FnOnce() -> T) -> T {
        let before = self.deferred_paren_runs.get();
        let built = build();
        self.deferred_paren_runs.set(before);
        built
    }

    /// Split the trailing comments in a statement terminator's content→`;` gap
    /// the way prettier 3.9 does, returning the docs to emit **after** the `;`.
    ///
    /// A same-line **block** comment trails *after* the `;` (`return x; /* c */`) —
    /// *unless* it is still enclosed by a grouping paren around the operand that this
    /// caller PRINTS (`return (a = b /* c */);`), in which case it stays inline before
    /// the `;` (it is attached to the operand, not the statement). `operand_parens_printed`
    /// is that caller fact, and it must be a fact about the OUTPUT, never about the source:
    /// a shell the caller strips leaves a `)` in the source and none in the output, so a
    /// source-keyed carve-out has no fixed point — the next pass sees no shell, reads the
    /// same comment as statement-trailing, and moves it. Line comments (`line_suffix`) and
    /// own-line block comments also trail after the `;`. The inline (operand-attached)
    /// comments are pushed into `parts`; the rest are returned.
    ///
    /// Caller idiom: `let after = self.split_terminator_gap_comments(parts, arg_end,
    /// span_end, operand_parens_printed, gap); parts.push(";"); parts.extend(after);`.
    /// Used by return/throw, `export default`, and `export =` — the terminator callers
    /// whose argument may be parenthesized (unlike the expression-statement/var/
    /// class-property terminators, whose operand parens are consumed by inner printers —
    /// they use `push_semicolon_with_gap_comments`).
    ///
    /// A **line** comment is never held back: one written inside a grouping paren the
    /// caller prints is that caller's to keep inside the pair, ahead of this split — the
    /// hanging form and the binary operand's conditional pair both open around it and
    /// start this split at their `)` (`return (⏎\ta && b // c⏎);`).
    ///
    /// `clause_tail` is the statement CONTAINER's deferral fact
    /// (`StatementContext::clause_tail`): `Some(dedent)` when the statement is a
    /// non-block clause body, whose tail line stays open to the enclosing construct —
    /// there each own-line member's interior break is wrapped in `dedent` levels
    /// ([`Printer::build_clause_tail_comment_doc`]), so the freed comment renders at
    /// the flushing construct's level in one pass instead of settling on the reparse.
    /// The same-line arms are indent-free (no interior break), so only the own-line
    /// arm reads it.
    pub(in crate::printer) fn split_terminator_gap_comments(
        &self,
        parts: &mut DocBuf,
        argument_end: u32,
        span_end: u32,
        operand_parens_printed: bool,
        gap: TerminatorGap,
    ) -> DocBuf {
        let clause_tail = gap.clause_tail();
        let d = self.d();
        let mut deferred = DocBuf::new();
        // What physically precedes each comment — an **in-source** cursor that ADVANCES
        // over every comment emitted, because own-line-ness is a question about a
        // comment's own neighbours (docs/comments.md §Trailing and dangling runs). Held
        // at `argument_end` it read the second half of an author-glued run across the
        // first, called it own-line, and split the pair onto two lines.
        let mut prev_end = argument_end;
        // Whether anything is already buffered in a `line_suffix`. Once it is, a
        // same-line block must buffer too: an inline emission renders at its doc
        // position — right after the `;` — while the buffer flushes at the line's end,
        // so the pair comes out REORDERED.
        let mut run_deferred = false;
        // ⚠️ The statement's own claim stops where the trailing TRIVIA run begins: past that
        // point the comments are the enclosing statement LIST's, and every caller here is one
        // of the kinds prettier ejects (`return` / `throw` / `export default` — see
        // [`Printer::statement_hands_off_terminator_gap`]). Emitting them as well is a
        // DOUBLE-PRINT; the list places them by the ordinary own-line / same-line split.
        // A non-block CLAUSE body has no such list, so it claims the whole gap as before.
        let claim_end = self.node_terminator_claim_end(argument_end, span_end, gap);
        for comment in self.comments_to_emit_between(argument_end, claim_end) {
            let same_line = !self.has_newline_between(prev_end, comment.span.start);
            let operand_enclosed =
                same_line && self.gap_has_close_paren(comment.span.end, span_end);
            if comment.is_block && operand_enclosed && operand_parens_printed {
                // Operand-attached (inside stripped parens): `return (x /* c */);`.
                parts.push(d.text(" "));
                parts.push(self.build_comment_doc(comment));
            } else if same_line {
                // Statement-trailing, on the line it was written on: a block trails
                // inline after the `;` (prettier 3.9), a line comment via `line_suffix`
                // (`return x; // c`).
                deferred.push(if run_deferred {
                    self.build_trailing_line_comment_doc(comment)
                } else {
                    self.build_trailing_comment_doc(comment)
                });
                run_deferred |= !comment.is_block;
            } else {
                // Own-line — of EITHER kind. The break rides *inside* the `line_suffix`
                // so it replays in run order after the `;`; a bare `hardline` here would
                // render ahead of an already-buffered line comment and reorder the pair,
                // and it dropped an author blank the terminator's own line survives.
                let blank = self.has_blank_line_between(prev_end, comment.span.start);
                deferred.push(match clause_tail {
                    Some(dedent) => self.build_clause_tail_comment_doc(comment, blank, dedent),
                    None => self.build_trailing_comment_doc_own_line_blank(comment, blank),
                });
                run_deferred = true;
            }
            prev_end = comment.span.end;
        }
        deferred
    }

    /// Whether a (comment-skipping) `)` appears in `[start, end)` — i.e. a stripped
    /// grouping paren follows a trailing comment before the terminator, marking the
    /// comment as operand-enclosed rather than statement-trailing.
    fn gap_has_close_paren(&self, start: u32, end: u32) -> bool {
        find_char_skipping_comments(self.source.as_bytes(), start as usize, end as usize, b')')
            .is_some()
    }

    /// Append the NODE's share of a stripped-paren interior — a spread's
    /// ([`ast::SpreadElement::paren_interior`]) or a destructuring-assignment rest's
    /// ([`ast::RestElement::paren_interior`]) — excluding own-line comments, which
    /// are the parent list's share (array/call/object literal, array/object pattern).
    ///
    /// The node's doc prints only what shares the argument's line: same-line blocks
    /// inline, and the same-line `//` deferred via `line_suffix` so text the parent
    /// appends inline (a comma, an after-comma block) still lands ahead of it. Every
    /// own-line comment — block or line — needs a line of its own that only the parent
    /// can give (a `line_suffix` raised here would escape past the enclosing `]`/`)`),
    /// so the parent picks them up via [`Self::paren_interior_own_line_comments`], in
    /// source order.
    ///
    /// At most ONE comment can defer: a `//` ends its line, so everything after it in
    /// the interior is own-line by construction — which is also what makes the deferred
    /// run structurally weld-free here.
    pub(crate) fn append_paren_interior_trailing_comments(
        &self,
        parts: &mut DocBuf,
        interior: Span,
    ) {
        let d = self.d();
        let argument_end = interior.start;
        for comment in self.comments_to_emit_between(argument_end, interior.end) {
            if self.has_newline_between(argument_end, comment.span.start) {
                // Own-line comments (line or block): skip — the parent's share.
                continue;
            }
            if comment.is_block {
                // Same-line block comment: `...x /* c */`
                parts.push(d.text(" "));
                parts.push(self.build_comment_doc(comment));
            } else {
                // Same-line line comment: defer past the argument's own text.
                parts
                    .push(d.line_suffix(d.concat(&[d.text(" "), self.build_comment_doc(comment)])));
            }
        }
    }

    /// The PARENT's share of a stripped-paren interior.
    ///
    /// When the parser strips grouping parens from a spread's or a destructuring rest's
    /// argument (`...(x⏎/* c */)`) the comments land in `[argument end, node end)` — the
    /// node's `paren_interior` — and that region has **two** emitters which must
    /// partition it exactly once (the seam in `docs/comments.md` §The element-comma seam,
    /// applied to a node's own interior rather than to a list gap). The split is the
    /// source's own-line question — the same question every other trailing seam asks:
    ///
    /// - [`Self::append_paren_interior_trailing_comments`] — the node's own doc — prints
    ///   what shares the argument's line: the same-line blocks inline, and the same-line
    ///   `//` deferred through `line_suffix`.
    /// - the parent (array element loop, call/`new`/member-chain last-argument emitter,
    ///   object property loop, array/object pattern loop) prints the **own-line
    ///   comments** — block or line — which need a line of their own that only the parent
    ///   can give (a `line_suffix` raised from inside the node would escape past the
    ///   enclosing `]`/`)`), each on its own line in source order.
    ///
    /// This function is the ONLY spelling of that share — the emitting form,
    /// [`Self::push_paren_interior_own_line_comments`], reads it from here rather than
    /// re-deriving the predicate. Expressing it as an *anchor shift* instead — scanning
    /// the parent's trailing gap from the argument's end rather than from the node's own
    /// end — reads as equivalent and is not: it hands the parent the node's share too, so
    /// every same-line block and same-line `//` prints twice.
    ///
    /// `interior` is `None` for an element with no stripped-paren interior (anything but a
    /// spread or a rest — [`ast::Expression::paren_interior`]), whose share is empty.
    pub(crate) fn paren_interior_own_line_comments(
        &self,
        interior: Option<Span>,
    ) -> CommentVec<'_> {
        let Some(interior) = interior else {
            return CommentVec::new();
        };
        let arg_end = interior.start;
        self.comments_to_emit_between(arg_end, interior.end)
            .filter(|c| self.has_newline_between(arg_end, c.span.start))
            .collect()
    }

    /// Whether a spread's or rest's stripped-paren interior stands between the element's
    /// own text and the comments written after its `)` — the element's trailing **run**.
    ///
    /// Two things put a line between them on the page, and both come from the interior:
    ///
    /// - the parent's **share** ([`Self::paren_interior_own_line_comments`]) — own-line
    ///   comments the parent prints on lines of their own below the element;
    /// - a same-line `//` the element's own doc defers
    ///   ([`Self::paren_interior_defers_line_comment`]) — it ends the element's line.
    ///
    /// Either way the run cannot trail the element's text, which is what it does when the
    /// parens are absent, so it follows the interior instead: the source order, and the
    /// order the same authoring without the parens prints in. At an element the list
    /// continues past the element's comma therefore moves up against the element, ahead of
    /// the interior and the run ([`Self::push_element_share_and_run`]). `None` has no
    /// interior.
    pub(crate) fn paren_interior_separates_run(&self, interior: Option<Span>) -> bool {
        !self.paren_interior_own_line_comments(interior).is_empty()
            || self.paren_interior_defers_line_comment(interior)
    }

    /// Emit an element's stripped-paren share, then its trailing run — the one emitter of
    /// that order, for every list family: the argument lists, the array and object
    /// literals, and the array and object patterns, at the last element and between two.
    ///
    /// The share prints first because it was written first: the interior lies inside the
    /// parens, the run behind the `)`. Every authoring is ordered as it would be without
    /// the parens (`...b⏎/* i */ /* t */`, `...b⏎// i⏎/* t */`, `...b // i⏎/* t */`),
    /// where both the comment inside the parens and the one written after them simply
    /// trail the element in source order.
    ///
    /// `run` is the element's trailing run in source order, as its list family collects it:
    /// blocks that follow content on their source line, ending at most at one `//` (a `//`
    /// ends its line, so it is always the run's last member). A caller between two
    /// elements has already emitted the comma against the element
    /// ([`Self::paren_interior_separates_run`]), and its run holds what does not lead the
    /// next element ([`Self::run_leads_next_item`]): a run ending in a `//`, or blocks
    /// above an author blank.
    ///
    /// Where the run lands is decided here, once, for every family:
    ///
    /// - behind a line ending in a `//` — the share's last comment, or with no share the
    ///   element's own deferred one — the run opens the next line: a second deferred `//`
    ///   WELDS with the first into one comment, the second `//` becoming text inside it, and
    ///   a block placed ahead of the deferred one reverses the pair;
    /// - [`ShareSite::NextElement`], a run of blocks alone — which reaches here only above
    ///   an author blank, since without one it leads the next element
    ///   ([`Self::run_leads_next_item`]) — opens the next line too, the blank below it;
    /// - otherwise the run trails the line: each block glued on with a space, the `//`
    ///   deferred through `line_suffix` (`...b⏎/* i */ /* t */`, `...b,⏎/* i */ // t⏎c`).
    ///
    /// A run on a fresh line keeps the glue the author gave its members.
    ///
    /// Returns whether the share printed anything — an own-line comment, which a list that
    /// may still collapse must force open (the call-argument loop's `force_expansion`).
    pub(crate) fn push_element_share_and_run<'c>(
        &self,
        parts: &mut DocBuf,
        interior: Option<Span>,
        site: ShareSite,
        run: impl IntoIterator<Item = &'c ast::Comment>,
    ) -> bool {
        self.push_element_share_and_run_with_blanks(parts, interior, site, true, run)
    }

    /// [`Self::push_element_share_and_run`] with the share's author-blank policy named — see
    /// [`Self::push_paren_interior_own_line_comments`], whose array-elision case
    /// is the one caller that passes `false`.
    pub(crate) fn push_element_share_and_run_with_blanks<'c>(
        &self,
        parts: &mut DocBuf,
        interior: Option<Span>,
        site: ShareSite,
        preserve_blanks: bool,
        run: impl IntoIterator<Item = &'c ast::Comment>,
    ) -> bool {
        let share = self.paren_interior_own_line_comments(interior);
        let line_ends_in_line_comment = share.last().map_or_else(
            || self.paren_interior_defers_line_comment(interior),
            |last| !last.is_block,
        );
        let pushed =
            self.push_paren_interior_own_line_comments(parts, interior, site, preserve_blanks);
        let run: CommentVec<'_> = run.into_iter().collect();
        let Some(first) = run.first() else {
            return pushed;
        };
        let run_has_line_comment = run.last().is_some_and(|c| !c.is_block);
        let fresh_line =
            line_ends_in_line_comment || (site == ShareSite::NextElement && !run_has_line_comment);
        if fresh_line {
            // Scanned from the run's own first comment: the run shared its source line with
            // the `)` or the comma, so no author blank sits above it.
            let scan_from = first.span.start;
            self.push_trailing_comment_run(parts, run.iter().copied(), scan_from);
        } else {
            let d = self.d();
            for comment in &run {
                if comment.is_block {
                    parts.push(d.text(" "));
                    parts.push(self.build_comment_doc(comment));
                } else {
                    parts.push(self.build_trailing_line_comment_doc(comment));
                }
            }
        }
        pushed
    }

    /// Whether the glued run `comment` starts ends against the next item — the item at
    /// `next_pos`, reached across nothing but whitespace, other comments and the grouping
    /// `(`s the parser strips from it. The question every list family asks of a block the
    /// author wrote after a separating comma: a run whose last block is glued to the next
    /// item LEADS that item whole (`a, /* c */ b`, `a, /* c */ /* x⏎x */ b`), even behind an
    /// element whose stripped parens displaced its trailing run past the comma, so run
    /// membership is one answer in every family — the call family's routing
    /// (`PartitionedComments::route_after_comma_hugging_to_leading`), the stranded test's
    /// other side ([`Self::is_stranded_after_comma_block`]), the sequence's gap, the shared
    /// element-comma collector's displaced run
    /// ([`Self::collect_element_trailing_comments`]) and the array literal's
    /// `element_gap_split` all ask it here.
    ///
    /// The reach is the glue chain of [`Self::comment_leads_next_item`], never the distance
    /// from this comment to the item: a newline inside a later block of the run is not one
    /// the author put after this comment, and reading it as one splits the run at the comma.
    /// It adds the stripped `(`, whose own newline (`/* c */ (⏎b)`) the output does not print.
    pub(crate) fn comment_hugs_next_item(&self, comment: &ast::Comment, next_pos: u32) -> bool {
        self.comment_leads_next_item(comment, next_pos)
            || super::super::calls::has_stripped_paren_gap(
                self.source,
                self.glued_run_end(comment, next_pos),
                next_pos,
            )
    }

    /// Whether an author blank line sits between `from` and the next item past it — the
    /// first comment in source before `next_start`, else the item itself. A true empty
    /// line, not two line breaks: behind a stripped-paren interior the comma is emitted up
    /// against the element, so a comma the author gave a line of its own is not a line of
    /// the output, and neither is the break around it.
    pub(crate) fn blank_before_next_item(&self, from: u32, next_start: u32) -> bool {
        let next = self
            .comments_in_source_between(from, next_start)
            .next()
            .map_or(next_start, |c| c.span.start);
        tsv_lang::printing::has_blank_line_between_strict(self.source, from, next)
    }

    /// Whether a run displaced past an element's comma
    /// ([`Self::paren_interior_separates_run`]) LEADS the next item rather than following
    /// the interior on a line of its own. An own-line block of the run — read with the
    /// stripped `)` absent — keeps the line break the author wrote after it; otherwise the
    /// run leads, and the comma, which now sits behind the element, is asked nothing. Three
    /// conditions, all read from the source:
    ///
    /// - a run of blocks alone: a `//` ends its line, so a run holding one trails the
    ///   interior;
    /// - no author blank between the run and the next item: above one it keeps a line of
    ///   its own, the blank below it;
    /// - no own-line block the author broke after. After the comma the run holds only
    ///   blocks not glued to the next item (a glued one is that item's own leading run, by
    ///   [`Self::comment_hugs_next_item`]), so a run there ends a line and keeps it:
    ///   `…), /* t */⏎c`. Before the comma the comma itself is what usually follows, and a
    ///   break after the comma is not about the run: `…) /* t */, c` and `…) /* t */,⏎c`
    ///   lead, and so does `…/* i */) /* t */⏎, c`, whose run shares a line with the
    ///   interior's comment and so is not own-line — its break is dropped. What keeps its
    ///   line is a run the author gave a line of its own apart from the stripped `)` and
    ///   broke after (`…⏎) /* t */⏎, c`).
    ///
    /// A run that keeps its line takes one below the share — the share-pair rule, not the
    /// paren-free spelling's own placement, which differs by list family.
    /// `next_start` is the next item's start.
    pub(crate) fn run_leads_next_item(
        &self,
        run: &[&ast::Comment],
        comma: Option<u32>,
        next_start: u32,
    ) -> bool {
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            return false;
        };
        if !run.iter().all(|c| c.is_block) || self.blank_before_next_item(last.span.end, next_start)
        {
            return false;
        }
        if self.comment_hugs_next(last) {
            return true;
        }
        // The author broke after the run: after the comma, or with nothing but the
        // stripped `)` ahead of it on its line, that break is theirs to keep.
        let before_comma = comma.is_some_and(|comma| last.span.start < comma);
        before_comma && !self.line_holds_only_closers_before(first.span.start)
    }

    /// Whether the source line holding `pos` has nothing ahead of `pos` but whitespace and
    /// `)`s — the closers of a stripped paren shell, which the output does not print, so a
    /// comment there reads as one the author gave a line of its own.
    fn line_holds_only_closers_before(&self, pos: u32) -> bool {
        self.source.as_bytes()[..pos as usize]
            .iter()
            .rev()
            .take_while(|&&b| b != b'\n' && b != b'\r')
            .all(|&b| matches!(b, b' ' | b'\t' | b')'))
    }

    /// Emit a displaced run that leads the next item ([`Self::run_leads_next_item`]) — the
    /// one rendering every list family gives it, ahead of that item's own leading run:
    /// each block followed by a space, so the item (or its first leading comment) follows
    /// on the block's line. The one exception is an honored format-ignore directive next,
    /// which keeps its line ([`Self::directive_follows`]).
    pub(crate) fn push_run_leading_next_item(
        &self,
        parts: &mut DocBuf,
        run: &[&ast::Comment],
        next_start: u32,
    ) {
        let d = self.d();
        for (i, comment) in run.iter().enumerate() {
            parts.push(self.build_comment_doc(comment));
            let next = run.get(i + 1).copied().or_else(|| {
                self.comments_to_emit_between(comment.span.end, next_start)
                    .next()
            });
            parts.push(if self.directive_follows(next) {
                d.hardline()
            } else {
                d.text(" ")
            });
        }
    }

    /// Whether a stripped-paren interior holds a comment the enclosing list must EXPAND
    /// around. Two kinds, for two different reasons:
    ///
    /// - an **own-line comment** — block or line, the parent's share above — the parent
    ///   prints it, and it needs a line of its own that only a broken list has;
    /// - a **same-line `//`** — the node's own doc defers it through `line_suffix`, and
    ///   on a list that stays collapsed that buffer flushes past the closer — for a call,
    ///   past its `)` *and* its `;`, re-binding the comment from the argument to the
    ///   statement (`fn(a, ...(b // c⏎))` → `fn(a, ...b); // c`). A deferred run must not
    ///   leave the construct it was written in — `docs/comments.md`. The array literal
    ///   has no such hazard: its brackets already break around a spread carrying a
    ///   comment. The array and object PATTERNS ask it of a rest element for both reasons.
    ///
    /// The predicate below spells the union as "any line comment, or any own-line
    /// comment" — the same set (a line comment is either same-line, forcing via the
    /// deferral, or own-line, forcing as the parent's share). `None` has no interior.
    pub(crate) fn paren_interior_forces_expansion(&self, interior: Option<Span>) -> bool {
        interior.is_some_and(|interior| {
            let arg_end = interior.start;
            self.comments_to_emit_between(arg_end, interior.end)
                .any(|c| !c.is_block || self.has_newline_between(arg_end, c.span.start))
        })
    }

    /// [`Self::paren_interior_forces_expansion`] asked of a whole element list — the
    /// **entry-gate** form, and the only one an argument-list builder should use to decide
    /// whether it must run its comment-aware path at all.
    ///
    /// Asked of EVERY element, not just the last: an interior lies *before* its own
    /// element's end, so no gap scan in any of these builders can see it, and a non-last
    /// spread's interior is exactly as invisible as a last one's. Spelling the gate on
    /// `arguments.last()` is what dropped it at three of the call family's entry points
    /// (the same reach `any_comment_forces_expansion` already has per argument).
    pub(crate) fn any_paren_interior_forces_expansion(&self, elements: &[ast::ExprId]) -> bool {
        elements.iter().any(|e| {
            self.paren_interior_forces_expansion(self.printed_paren_interior(self.view.expr(*e)))
        })
    }

    /// Whether an element's own doc ends in a DEFERRED line comment — a spread or rest
    /// whose stripped grouping parens held a **same-line** `//` (`...(b // c⏎)`), which
    /// [`Self::append_paren_interior_trailing_comments`] emits through `line_suffix` (an
    /// own-line `//` is the parent's share and defers nothing). `None` has no interior.
    ///
    /// Nothing the gap *after* such a node holds may share that output line: a second
    /// deferred `//` welds with it into ONE comment, the second `//` becoming text inside
    /// the first (`// c1 // c2`) — the merge prettier performs here and tsv refuses — and a
    /// block placed there reverses the pair. [`Self::push_element_share_and_run`] reads it
    /// for that reason, giving the run a fresh line; see `docs/comments.md` §Trailing and
    /// dangling runs.
    pub(crate) fn paren_interior_defers_line_comment(&self, interior: Option<Span>) -> bool {
        interior.is_some_and(|interior| {
            let arg_end = interior.start;
            self.comments_to_emit_between(arg_end, interior.end)
                .any(|c| !c.is_block && !self.has_newline_between(arg_end, c.span.start))
        })
    }

    /// Emit the parent's share of a stripped-paren interior
    /// ([`Self::paren_interior_own_line_comments`], empty for `None`) into `parts`: the
    /// first comment on a line of its own below the element, and every later one either
    /// on its own line too or — at a [`ShareSite::Closer`] only — glued to the one before
    /// it where the author glued the pair ([`Printer::trailing_run_hugs_previous`]).
    /// Before a next element ([`ShareSite::NextElement`]) the pair is split: the next pass
    /// reads the share as that element's leading run, where a comment glued behind another
    /// holds nothing open, and the list collapsed around it on the second pass.
    ///
    /// Returns whether anything was emitted — which is also the caller's signal to force
    /// its list open, since an own-line comment is a sibling of the element rather than a
    /// trailer on its line.
    ///
    /// Its one caller is [`Self::push_element_share_and_run_with_blanks`], which orders the
    /// share against the element's trailing run — the share first, as it was written. The
    /// caller does NOT carry a `prev_end` out of here: the run's own gap starts at the
    /// node's end, which already lies past every interior comment, so its blank scan cannot
    /// double-count a blank this loop already consumed.
    ///
    /// Every caller is a hard-broken (or comment-force-expanded) layout: an own-line
    /// comment is exactly the thing that forces one. A `//` in the share is always
    /// last-on-its-line (nothing can share a line behind it), so the hardline before
    /// the next comment — or the caller's own break after the run — is what keeps it
    /// from swallowing what follows.
    ///
    /// `preserve_blanks` keeps an author blank line above a comment. It is `false` for a
    /// share the caller emits **past an elision comma** (the array element loop, when holes
    /// follow the spread). The blank was authored between the argument and the comment, a
    /// gap the share no longer occupies once a structural comma sits in front of it — and
    /// the array's own rule is that a hole carries **no** blank line after it
    /// (`has_blank_line_after_slot`, prettier's `node &&`), so the reprint drops it.
    /// Preserving it here would print a blank the next pass removes.
    pub(crate) fn push_paren_interior_own_line_comments(
        &self,
        parts: &mut DocBuf,
        interior: Option<Span>,
        site: ShareSite,
        preserve_blanks: bool,
    ) -> bool {
        let Some(interior) = interior else {
            return false;
        };
        let comments = self.paren_interior_own_line_comments(Some(interior));
        let mut prev_end = interior.start;
        let mut prev_comment: Option<&ast::Comment> = None;
        for comment in &comments {
            // The glue question and the author-blank question are separate, so the
            // predicate is asked directly rather than through `push_trailing_run_separator`,
            // whose non-glue arm is always blank-preserving.
            if site == ShareSite::Closer
                && self.trailing_run_hugs_previous(prev_comment, comment.span.start)
            {
                parts.push(self.d().text(" "));
            } else if preserve_blanks {
                self.push_blank_preserving_hardline(parts, prev_end, comment.span.start);
            } else {
                parts.push(self.d().hardline());
            }
            parts.push(self.build_comment_doc(comment));
            prev_end = comment.span.end;
            prev_comment = Some(comment);
        }
        !comments.is_empty()
    }

    /// Check if a grouping pair in `[expr_end, boundary_end)` holds trailing comments —
    /// comments the author wrote INSIDE the pair, between the operand and its `)`.
    ///
    /// True when the gap holds a grouping `)` at all (confirming the parser stripped a
    /// `ParenthesizedExpression`; without that check this would false-positive on normal
    /// operator comments, e.g. ternary `? c /* comment */ :`) **and** at least one
    /// comment lies before it.
    ///
    /// ⚠️ The window is `[expr_end, ')')`, not the caller's whole gap
    /// ([`Self::collapsed_grouping_close`]). Stated the other way round — "is there a `)`
    /// after the LAST comment" — one comment written *outside* the pair flipped the whole
    /// question false, and the shell that asked it then emitted **nothing** for the gap,
    /// dropping the run inside the pair along with it (`( // c⏎g // c9⏎) /* t */++` printed
    /// `( // c⏎g⏎)++`). A gap that spans the `)` holds two runs belonging to two emitters,
    /// so the predicate has to be about one of them.
    ///
    /// The existence check is **on page**, not *to emit*: every caller is a layout gate —
    /// does this gap's content force the shell open, keep the pair, break the arrow — and
    /// an owned comment still occupies the page it is not this gap's job to print
    /// (`docs/comments.md` §the three axes). No owned comment can reach one of these gaps
    /// today (ownership needs a node starting after the comment, and every shell gap ends
    /// at a delimiter), so the axis is stated for the reader and for the next boundary
    /// that widens, not for a behaviour it changes.
    ///
    /// The narrow-gap test is inline at the site — a shell gap is a `)` or nothing in
    /// nearly every ask — and only a gap that could hold a comment pays the call below.
    #[inline]
    pub(crate) fn has_trailing_paren_comments(&self, expr_end: u32, boundary_end: u32) -> bool {
        !range_too_narrow_for_a_comment(expr_end, boundary_end)
            && self.has_trailing_paren_comments_wide(expr_end, boundary_end)
    }

    /// The search half of [`Self::has_trailing_paren_comments`] — one outlined copy.
    #[inline(never)]
    fn has_trailing_paren_comments_wide(&self, expr_end: u32, boundary_end: u32) -> bool {
        // The wide window first: it is a binary search over `self.comments` (trivially
        // false in a comment-free document) and a strictly weaker precondition, so the
        // source walk below never runs for the overwhelmingly common gap.
        self.has_comments_on_page_between(expr_end, boundary_end)
            && self
                .collapsed_grouping_close(expr_end, boundary_end)
                .is_some_and(|close| self.has_comments_on_page_between(expr_end, close))
    }
}
