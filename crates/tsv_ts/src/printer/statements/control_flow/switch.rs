// switch statement printing
//
// Switch head, case labels, and case-body layout with comment handling.

use super::{HeadChainGrouping, OpenParenLineBlockComment};
use crate::ast::AstView;
use crate::ast::{self, StatementKind, StmtId};
use crate::printer::comments::TrailingLineRef;
use crate::printer::expressions::blocks::{OrphanSemiCursor, StatementBlankScan};
use crate::printer::ignore::StatementFreeze;
use crate::printer::statements::StatementContext;
use crate::printer::{CommentFilter, CommentSpacing, CommentVec, LeadingGlue, Printer};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::{TriviaProfile, find_char};

impl<'a> Printer<'a> {
    /// Build a doc for a switch statement with proper line-width wrapping
    ///
    /// Matches Prettier's architecture: the discriminant wraps to multiple lines
    /// when the `switch (discriminant) {` line exceeds print width.
    pub(in crate::printer::statements) fn build_switch_statement_doc(
        &self,
        stmt: &ast::SwitchStatement,
        span: Span,
    ) -> DocId {
        let d = self.d();
        // Find paren positions for comment handling
        let open_paren = self.find_open_paren_after(span.start);
        let close_paren = open_paren.and_then(|o| self.matching_close_paren(o));

        // Preserve comments between `switch` keyword and `(` in place:
        //   switch/* c */(a){} → switch /* c */ (a) {}
        let switch_keyword_end = span.start + "switch".len() as u32;
        let keyword_comments = self.build_keyword_paren_comments(switch_keyword_end, open_paren);

        // Preserve comments between ) and { in place:
        //   switch(x)/* c */{} → switch (x) /* c */ {}
        // Scan for the body `{` outside comments — a naive find('{') matches a `{`
        // inside the gap comment (`switch (x) /* { */ {`), mis-anchoring the body
        // brace and dropping the comment.
        let body_open_brace = close_paren
            .and_then(|close| self.find_char_outside_comments(close + 1, span.end, b'{'));
        // Build condition group (handles breaking within discriminant and comments).
        // Deliberately the inner builder, not `build_statement_condition_doc`: prettier
        // excludes `switch` from `shouldInlineCondition`, so a negated parenthesized
        // discriminant does not hug its `(`.
        let condition_group = self.build_condition_group_for_parens(
            self.view.expr(stmt.discriminant),
            open_paren,
            close_paren,
            OpenParenLineBlockComment::JoinsRun,
            HeadChainGrouping::ParenGroupDrives,
        );

        // Build cases - they handle their own internal indentation
        // Join cases with hardlines, handling comments between cases
        let mut case_parts = d.pooled_docbuf();
        // Start after the open brace to find comments between { and first case
        let brace_start = body_open_brace.unwrap_or_else(|| {
            close_paren.map_or_else(|| self.view.expr(stmt.discriminant).span().end, |p| p + 1)
        });
        let mut prev_end = brace_start + 1;
        // The BLANK cursor, which `prev_end` cannot serve — the same split the statement
        // walks carry ([`StatementBlankScan`]). A case whose last statement handed its
        // terminator gap over ends its *emission* above that statement's `;`, and a blank the
        // author left inside that gap (`case 1:⏎a()⏎⏎;⏎case 2:`) belongs to the statement's
        // own tail, not between the cases — measured from the comment cursor it reads as a
        // blank the author never wrote between them.
        let mut prev_blank_end = brace_start + 1;
        // Whole-body comment presence gate (the `blocks.rs` `body_has_comments` idiom):
        // a switch body with no on-page comment (~all of them) skips the per-case /
        // per-consequent comment scans below. Fail-open — on-page counts owned, so a
        // present comment always takes the full path. Blank-line preservation between
        // consequents is independent of comments and is NOT gated.
        let switch_body_end = span.end - 1; // before '}'
        let body_has_comments = self.has_comments_on_page_between(brace_start + 1, switch_body_end);
        // A comment trailing the body's `{` on its own line stays on the `{` line, as at
        // every block body (the open-delimiter family's pull) — a directive there keeps the
        // line its placement makes it inert on, rather than being moved onto one where the
        // next pass would honor it. The first case's leading run then skips the pulled
        // comments. See conformance_prettier_ts_comments.md §Comment relocation (Switch
        // body `{`).
        let (brace_line_prefix, brace_pull_pos) =
            match (body_open_brace, self.view.cases(stmt.cases).first()) {
                (Some(brace), Some(first)) if body_has_comments => {
                    self.delimiter_line_comment_prefix(brace, first.span.start)
                }
                _ => (None, None),
            };
        for (i, case) in self.view.cases(stmt.cases).iter().enumerate() {
            // Own-line comments between the previous case and this one. Same-line
            // trailing comments on the previous case's last statement — and a
            // fallthrough case's own label comment (`case 3: // fallthrough`) — were
            // emitted by the case builder and are not seen here: `prev_end` was
            // advanced past them via `find_end_with_trailing_comments` (the case-cursor
            // update below), so this range holds only genuine own-line comments.
            let comments: CommentVec<'_> = if body_has_comments {
                self.comments_to_emit_between(prev_end, case.span.start)
                    .filter(|c| {
                        i > 0
                            || !brace_pull_pos
                                .is_some_and(|pos| self.comment_on_delimiter_line(pos, c))
                    })
                    .collect()
            } else {
                CommentVec::new()
            };
            // The break *into* this run — from the previous case, toward whichever comes
            // first, a comment or the case. Skipped for the very first item in the body
            // (`body_doc` owns that break). Everything after it is an ordinary leading
            // run: a block the author glued to the case leads it (`/* c */ case 2:`), an
            // own-line comment keeps its line, and author blank lines are preserved.
            if i > 0 {
                let run_start = comments.first().map_or(case.span.start, |c| c.span.start);
                // The author blank is placed ONCE, and a run whose last comment GLUES to the
                // label (`fn1()⏎/* c */;⏎⏎case 2:`) leaves no line below itself to carry one:
                // the glue erases the gap the author wrote it in, so it rides ABOVE the run
                // instead. The same rule [`StatementBlankScan::blank_before_leading_run`]
                // states for a statement list's leading run, at the seam whose "next item" is
                // a `case` label.
                //
                // ⚠️ Without it that blank was silently EATEN — the one authored blank in
                // `fn1()⏎/* c */;⏎⏎case 2:` reached the output nowhere. A dropped blank is its
                // own fixed point, so F1, the ledger and the census are all blind to it;
                // `blanks:audit`'s absorb pin is the only gate that sees one, and only once a
                // fixture spells the authoring.
                //
                // The scan opens at the run's LAST comment end, so it cannot cross comment
                // bytes and fabricate a blank out of a comment's own newlines
                // (`docs/comments.md` hazard 5) — everything from there to the label is
                // whitespace and the terminator.
                let glued_tail_blank = self
                    .glued_run_blank_anchor(&comments)
                    .is_some_and(|end| self.has_blank_line_between(end, case.span.start));
                if glued_tail_blank {
                    case_parts.push(d.literalline());
                    case_parts.push(d.hardline());
                } else {
                    // The case's span runs through the last `;` of its body, past a comment an
                    // earlier `;` left to this run (`; // a⏎⏎// b⏎;`): the scan to that
                    // comment opens where the case's own emission ended, or past the last
                    // `;` ahead of the comment where one stands further on. A blank above a
                    // dropped `;` is that `;`'s, and goes with it (`a();⏎⏎;⏎// b⏎;`).
                    let blank_from = if run_start < prev_blank_end {
                        self.view
                            .stmt_list(self.view.cases(stmt.cases)[i - 1].consequent)
                            .iter()
                            .rev()
                            .map(|s| self.view.stmt(*s).span().end)
                            .find(|end| *end <= run_start)
                            .map_or(prev_end, |end| end.max(prev_end))
                    } else {
                        prev_blank_end
                    };
                    self.push_blank_preserving_hardline(&mut case_parts, blank_from, run_start);
                }
            }
            self.push_leading_comment_run(
                &mut case_parts,
                comments.iter().copied(),
                case.span.start,
                LeadingGlue::Adjacent,
            );

            // Determine the end boundary for inline comments on this case
            // For empty cases (fallthrough), we need to look ahead to the next case
            let next_case_start = self.view.cases(stmt.cases).get(i + 1).map(|c| c.span.start);
            let inline_comment_boundary = next_case_start.unwrap_or(span.end - 1);

            // The case-gap claim split: a comment hugging the next case's label leads it
            // (`b1(); /* c */ case 2:`), emitted by the between-case leading run on the
            // next iteration — so the case's own tail claim and the cursor both stop
            // there. The case builder recomputes the identical bound for its last
            // statement (its slot floor past any trailing dropped `;`s is exactly
            // `case.span.end`), so the two claims cannot disagree.
            // Rule A over the case list: an own-line directive in the `{`→first-case or
            // between-case gap freezes the case that follows it, over the case's own node
            // span — the label rides inside the slice, the sibling cases still normalize.
            // The gap anchor is the same `prev_end` the leading run above just used.
            //
            // Either arm reports where the case's emission ENDED, which is what the
            // between-cases / after-last-case runs must open at. ⚠️ It is not
            // `case.span.end` advanced over trailing comments: a last statement that hands
            // its terminator gap to the consequent list ends its own emission ABOVE its `;`
            // ([`Printer::statement_emitted_end`]), and a cursor derived from the case span
            // sits past the comment written there — which no run then reaches, a DROP the
            // gap-injection audit found at `case 1: break /* c */;`. The consequent walk
            // already tracks the value; re-deriving it here is what let the two disagree.
            //
            // A directive trailing the case freezes it as well: the case is the outermost
            // construct of its list that ends there, as a statement is of a statement list
            // ([`Printer::statement_freeze`], which answers for every statement but the last).
            let case_claim_end = || match next_case_start {
                Some(ncs) if body_has_comments => self.trailing_claim_end(case.span.end, ncs),
                _ => u32::MAX,
            };
            let case_frozen = self.gap_frozen_span(prev_end, case.span).or_else(|| {
                let directive = if self.has_format_ignore {
                    self.trailing_directive(
                        case.span.end,
                        inline_comment_boundary.min(case_claim_end()),
                        u32::MAX,
                    )
                } else {
                    None
                };
                directive.map(|_| case.span)
            });
            prev_end = match case_frozen {
                Some(frozen) => {
                    // The frozen slice is the case's own span, so a comment TRAILING its
                    // last statement sits outside it — and this arm claims the same run the
                    // case builder would, or the comment has no emitter at all
                    // (`gaps:audit` `DROPPED );⟨⟩␣`). A freeze copies the terminator gap
                    // verbatim, so the case span IS the emission end here.
                    let case_claim_end = case_claim_end();
                    case_parts.push(self.build_frozen_span_doc(frozen));
                    // A freeze copies the terminator gap verbatim, so the case span IS the
                    // emission end and its last printed line is the author's own.
                    case_parts.extend(self.build_trailing_same_line_comment_docs(
                        case.span.end,
                        inline_comment_boundary.min(case_claim_end),
                        u32::MAX,
                    ));
                    self.find_end_with_trailing_comments(case.span.end, u32::MAX, case_claim_end)
                        .min(case_claim_end)
                }
                None => {
                    let (doc, emitted_end) = self.build_switch_case_doc_inner(
                        case,
                        inline_comment_boundary,
                        next_case_start,
                        body_has_comments,
                    );
                    case_parts.push(doc);
                    emitted_end
                }
            };
            prev_blank_end = prev_end.max(case.span.end);
        }

        // Comments after the last case, before the body's `}` — or, in a body with no
        // cases at all, the body's whole content. Two different questions, so two
        // emitters, each the shared statement of its rule (docs/comments.md): with a case
        // above it the run BREAKS AWAY from that case, so every comment takes its
        // separator before it; with nothing above it the run is DANGLING and the
        // separator sits strictly *between* comments, `body_doc` supplying the break on
        // either side. Neither is spelled "separator after each comment" — that has to ask
        // a comment's kind, and its answer welds a block onto the next one
        // (`/* c1 *//* c2 */`), losslessly enough that only a prettier `compare` sees it.
        if body_has_comments {
            if stmt.cases.is_empty() {
                self.push_dangling_comment_run(
                    &mut case_parts,
                    self.comments_to_emit_between(prev_end, switch_body_end),
                );
            } else {
                self.push_trailing_body_comments(
                    &mut case_parts,
                    prev_end,
                    switch_body_end,
                    false,
                    false,
                );
            }
        }

        // Structure: switch (...) { indent([hardline, cases...]) hardline }
        // The indent wraps the hardline so cases start at +1 indent level
        // For empty switch, just output {\n}
        let body_doc = if case_parts.is_empty() {
            d.hardline()
        } else {
            d.concat(&[d.indent_hardline(d.concat(&case_parts)), d.hardline()])
        };

        let mut switch_parts: DocBuf = DocBuf::new();
        self.push_keyword_open_paren(&mut switch_parts, "switch", keyword_comments);
        switch_parts.push(condition_group);
        // `)` + its gap, then the body brace — the same `)`→block emitter `if` / `while` /
        // for-in/of use. Emitting the gap run inline and then appending a bare `" {"` (the
        // previous shape) let a `//` **swallow the opening brace** (`switch (a) // c {`),
        // which does not reparse: content corruption, not a layout quirk.
        match (close_paren, body_open_brace) {
            (Some(close), Some(brace)) => {
                self.append_close_paren_with_comments(&mut switch_parts, close + 1, brace);
            }
            _ => switch_parts.push(d.text(") ")),
        }
        switch_parts.push(d.text("{"));
        if let Some(prefix) = brace_line_prefix {
            switch_parts.push(prefix);
        }
        switch_parts.push(body_doc);
        switch_parts.push(d.text("}"));
        d.group(d.concat(&switch_parts))
    }

    /// Where the case's head ends — past the test expression, or past the `default`
    /// keyword — which is where the head→`:` gap opens. The one anchor both the label
    /// scan and the label emitter measure that gap from.
    fn case_head_end(view: AstView<'_>, case: &ast::SwitchCase) -> u32 {
        case.test.as_ref().map_or_else(
            || case.span.start + "default".len() as u32,
            |test| view.expr(*test).span().end,
        )
    }

    /// Get the end position of a case label (position after the colon)
    fn get_case_label_end(&self, case: &ast::SwitchCase) -> u32 {
        // Find the label ':' after the head, skipping any ':' inside a comment in the gap
        // (`case 1 /* : */:`, `default /* : */:`). With no comment the colon follows the
        // head immediately, which is also the fallback if the scan finds nothing.
        let head_end = Self::case_head_end(self.view, case);
        find_char(
            self.source.as_bytes(),
            head_end as usize,
            self.source.len(),
            b':',
            TriviaProfile::JS,
        )
        .map_or(head_end + 1, |c| c as u32 + 1)
    }

    /// Emit the run trailing the label of a case whose consequent is dropped `;`s and nothing
    /// else (`case 1: ; // c`), into `parts`, and return where the run ends: `label_end` when
    /// nothing trails.
    ///
    /// No `;` prints, so a comment on a dropped one's line is on the label's line in the
    /// output, where the reparse reads it as the label's trailing comment. The run's line
    /// reference therefore jumps to the nearest dropped `;` ahead of EACH comment
    /// ([`TrailingLineRef::jump_to`]). A jump to the last of them alone would end the run at a
    /// comment on an earlier one's line (`case 1:⏎; // a⏎; // b`), and a comment no `;` stands
    /// ahead of (`case 1:⏎// a⏎; // b`) keeps the line it is on.
    ///
    /// One walk for the emission and the cursor, since the comments here can have no owner: no
    /// token follows them for a glued block to bind.
    fn push_dropped_consequent_label_run(
        &self,
        parts: &mut DocBuf,
        label_end: u32,
        consequent: &[StmtId],
        upper_bound: u32,
    ) -> u32 {
        let mut line = TrailingLineRef::new(label_end, u32::MAX);
        let mut semi_ends = consequent
            .iter()
            .map(|semi| self.view.stmt(*semi).span().end)
            .peekable();
        let mut run_end = label_end;
        for comment in self.comments_to_emit_between(label_end, upper_bound) {
            while let Some(semi_end) = semi_ends.next_if(|end| *end <= comment.span.start) {
                line.jump_to(semi_end);
            }
            if !line.take(self, comment) {
                break;
            }
            parts.push(self.build_trailing_comment_doc(comment));
            run_end = comment.span.end;
        }
        run_end
    }

    /// Build a doc for a switch case — the label, its trailing comments, and the
    /// consequent statement list (without the outer indent, which the switch owns).
    ///
    /// `inline_comment_boundary` bounds every scan that runs off the end of this case's
    /// own span: the next case's start, or the switch body's `}` for the last one. A
    /// fallthrough case has no consequent to bound them, and a trailing comment on the
    /// last statement falls outside the `SwitchCase` span either way.
    ///
    /// `next_case_start` is the next case's label start, `None` for the last case — the
    /// last statement's trailing claim runs toward it ([`Self::trailing_claim_end`]), so
    /// a comment hugging that label leads it (`b1(); /* c */ case 2:`) via the switch's
    /// between-case run instead of trailing here. It is NOT `inline_comment_boundary`
    /// re-derived: for the last case that boundary is the body's `}`, toward which
    /// nothing leads and the claim stays whole.
    fn build_switch_case_doc_inner(
        &self,
        case: &ast::SwitchCase,
        inline_comment_boundary: u32,
        next_case_start: Option<u32>,
        body_has_comments: bool,
    ) -> (DocId, u32) {
        let d = self.d();
        let mut parts = DocBuf::new();
        let consequent = self.view.stmt_list(case.consequent);

        // case X: or default:
        let case_label_end = self.get_case_label_end(case);
        // The colon sits exactly one byte before the label end, which `get_case_label_end`
        // already located as colon+1, so no second scan is needed.
        let colon_pos = case_label_end - 1;
        // Where the head→`:` gap opens: the head's end, or — when the gap already holds a
        // comment — the test's right-spine PRINTED end, so a comment written last in a
        // stripped shell down the test's right edge (`case a + (b // c⏎) // d⏎:`) prints in
        // the gap ahead of the one written after the shell, in source order, as the bare
        // spelling `case a + b // c⏎// d⏎:` prints it
        // ([`Printer::pair_trailing_gap_start_guarded`]). A lone such comment keeps deferring
        // past the `:` to trail the label. A frozen test's slice prints its shells itself.
        let mut head_end = Self::case_head_end(self.view, case);

        if let Some(test) = self.view.opt_expr(case.test) {
            // An assignment takes clarity parens here exactly as it does in a statement
            // test — prettier parenthesizes an `AssignmentExpression` in every position
            // outside its own allowlist (a for init/update, an expression statement, an
            // object-pattern property value, …), and a case test is not on it. The
            // parens are recomputed, not preserved, so `case a = 1:` gains them too.
            let test_gap_start = case.span.start + "case".len() as u32;
            let test_start = test.span().start;
            // The `case`→test value head ([`Printer::value_head_frozen_span`]): an own-line
            // directive in the gap freezes the whole test, the assignment family's rule with
            // `case` as the delimiter. The `:` stays parent-owned, exactly as the `for`
            // header's `;` does — and the clarity parens above are the POSITION's, so they
            // wrap the frozen slice instead of riding inside it.
            //
            // Resolved before the layout rather than at the emission, because the layout has
            // to KEEP the directive's own line for the freeze to survive tsv's own second
            // pass: trailing the keyword a directive is inert under the placement floor. The
            // hanging arm below preserves an own-line comment for free, so the freeze rides
            // it — but only the `//` spelling reaches that arm on its own, and a directive
            // spelled as an own-line BLOCK (`/* prettier-ignore */`) puts no line comment in
            // the gap at all. That is what the freeze disjunct in the gate buys: without it
            // the inline arm reflows the block onto the `case` line and the freeze is lost.
            let frozen = self.value_head_frozen_span(test_gap_start, test.span());
            if frozen.is_none() {
                head_end = self.pair_trailing_gap_start_guarded(test, colon_pos);
            }
            let test_doc = self.with_claimed_right_spine_run(head_end, test.span().end, || {
                self.wrap_statement_test_parens(
                    test,
                    frozen.map_or_else(
                        // The ordinary dispatch: a binary `case` test takes the
                        // continuation-indent default (`SwitchCase` is in neither of
                        // prettier's exempt lists — only a switch's DISCRIMINANT is
                        // `isInsideParenthesis`). The frozen arm below emits the author's
                        // bytes, where no layout rule applies.
                        || self.build_expression_doc_claiming_outermost(test),
                        |frozen| self.build_frozen_expression_doc(test, frozen),
                    ),
                )
            });
            // The `case`→test gap needs its own emitter (`docs/comments.md` hazard 4): the
            // only comment here that survives on the test's own doc is the innermost block
            // GLUED to it, which ownership carries inside. Anything else has no owner at
            // all — a block sitting before a paren shell the printer strips
            // (`case /* c */ (a, b):`), or an earlier block in a run
            // (`case /* p */ /* q */ b:`) — so without this it is dropped. Emitted ahead of
            // any paren this position synthesizes, which is prettier's placement too.
            // A run the author broke after whose break is FORCED hangs too — by a multi-line
            // comment glued to the test, or by the test's own hard break — as at every
            // keyword→value gap ([`Printer::keyword_value_hang_doc`]): the inline arm below
            // would weld the run onto the `case` line.
            if frozen.is_some()
                || self
                    .keyword_value_hang_doc(test_gap_start, test_start, || test_doc)
                    .is_some()
            {
                // A `//` here runs to end-of-line, so emitting the gap inline would swallow
                // the test AND its `:` into the comment (`case // c x:`, which does not
                // reparse) — the head→`:` gap's argument one construct earlier. Where the
                // test goes is then the keyword→value family's answer, not this gap's: a
                // comment here **leads** the test, and own-line-ness is authoring signal for
                // a leading position (conformance_prettier.md §Comment Position Philosophy),
                // so the shared seam trails a same-line comment after `case`, keeps each
                // own-line comment on the line the author gave it, and hangs the test one
                // level in below the run — the same layout `keyof`/`typeof`, `infer`, a type
                // parameter's `extends`/`=` and a class-property `=` take. The keyword is
                // pushed bare: the seam owns every separator after it. Every comment in the
                // gap goes through it, so a block sharing the gap with a `//` keeps its place
                // in the run instead of being skipped along with it — a block prints inline
                // where a line comment defers, so emitting them apart would reorder the two.
                // Prettier pulls the first comment up onto the `case` line and keeps the test
                // flush at the case's own indent instead — see
                // conformance_prettier_ts_comments.md §Comment relocation.
                //
                // The head→`:` gap below keeps the *other* answer, and the same corollary is
                // why: a comment there trails the head, so its own line is layout rather than
                // association and it pulls up to the uniform forced-continuation form.
                parts.push(d.text("case"));
                self.append_keyword_value_line_comments(
                    &mut parts,
                    test_gap_start,
                    test_start,
                    test_doc,
                );
            } else {
                parts.push(d.text("case "));
                if let Some(comments) = self.build_comments_between_filtered_opt(
                    test_gap_start,
                    test_start,
                    CommentSpacing::Trailing,
                    CommentFilter::All,
                ) {
                    parts.push(comments);
                }
                parts.push(test_doc);
            }
        } else {
            parts.push(d.text("default"));
        }
        // The head→`:` gap is the same gap either way (`case 1 /* c */:`,
        // `default /* c */:`), so its comments are emitted once rather than per arm.
        if self.has_line_comments_between(head_end, colon_pos) {
            // A `//` here runs to end-of-line, so emitting the gap inline would swallow
            // the colon into the comment (`case x // c:`, which does not reparse). The
            // uniform forced-continuation indent: the comments trail the head and the
            // bare `:` drops one level. Gated on line comments only — a multiline block
            // stays glued to the `:` whether or not the author broke after it (the
            // broke-after continuation rule is scoped to value-separator gaps), so
            // `comments_force_own_line_between` would be the wrong gate here.
            parts.push(self.build_continuation_indent(head_end, colon_pos, d.text(":")));
        } else {
            if let Some(comments) = self.build_inline_comments_between_doc_opt(head_end, colon_pos)
            {
                parts.push(comments);
            }
            parts.push(d.text(":"));
        }

        // Comments trailing the case label (`case 1: // comment`), on the shared same-line
        // trailing rule every statement list uses — which also walks a multiline block to
        // its CLOSING line, so a comment the author glued after the `*/`
        // (`case 1: /* a⏎b */ /* c */`) is claimed here instead of being split off onto its
        // own line by the consequent's leading run below. A line comment goes through
        // `line_suffix` (zero width) so it never forces the case test (e.g. a binary
        // expression) to break; it flushes at the consequent's hardline (prettier's
        // `lineSuffix`). A block stays inline, width counted.
        // For fallthrough cases (no consequent that prints: none, or dropped `;`s alone), use the
        // boundary passed by the switch printer — bounded by the case-gap claim split toward the
        // next case's label
        // ([`Self::trailing_claim_end`]): a comment hugging that label leads it
        // (`case 1: /* c */ case 2:`), and the switch's between-case run prints it, so
        // claiming it here too is a double-print. A comment hugging the case's own first
        // CONSEQUENT statement is deliberately not on that rule — the label keeps the
        // hug (`case 7: /* block */ {`, the cataloged divergence), so the bound applies
        // only where no consequent exists and the "next" is a sibling label.
        //
        // The hug below is prettier's `printSwitchCase` rule: the case keeps its block on the
        // label line only when that block is the consequent's ONLY printed statement (the
        // dropped `;`s do not count). A block followed by anything else is one statement of a
        // list, which takes the consequent's own indented lines like every other.
        let printed_statements = consequent
            .iter()
            .map(|s| self.view.stmt(*s))
            .filter(|s| !matches!(&s.kind, StatementKind::EmptyStatement(_)))
            .count();
        // Where the consequent's first slot opens, `None` when nothing of it prints.
        let first_stmt_start = consequent
            .first()
            .filter(|_| printed_statements > 0)
            .map(|s| self.view.stmt(*s).span().start);
        // Such a block leaves the label's line, and a run of block comments the author glued
        // between the `:` and its `{` (`case 1: /* c */ {`) goes with it, leading the block on
        // its own line — where a glued comment ahead of any other first statement already
        // lands, by ownership (`case 1: /* c */ f();`). Glued is read BETWEEN the comments, so
        // a multi-line block's own line breaks do not count; a run the author broke after
        // stays trailing the label.
        let glued_run_leads_block = printed_statements > 1
            && first_stmt_start.is_some_and(|start| {
                matches!(
                    consequent.first().map(|s| &self.view.stmt(*s).kind),
                    Some(StatementKind::BlockStatement(_))
                ) && {
                    let mut gap_start = case_label_end;
                    self.comments_in_source_between(case_label_end, start)
                        .all(|c| {
                            let glued = !self.comment_has_newline_between(gap_start, c.span.start);
                            gap_start = c.span.end;
                            glued
                        })
                        && !self.comment_has_newline_between(gap_start, start)
                }
            });
        // The slot floor is the last dropped `;`, as in every statement list: a comment ahead
        // of it binds in its own slot (`case 1: /* c */ ; case 2:` trails the label).
        let fallthrough_floor = consequent
            .last()
            .map_or(case_label_end, |s| self.view.stmt(*s).span().end);
        let fallthrough_claim_end = match (first_stmt_start, next_case_start) {
            (None, Some(ncs)) if body_has_comments => {
                self.trailing_claim_end(fallthrough_floor, ncs)
            }
            _ => u32::MAX,
        };
        let inline_comment_end = if glued_run_leads_block {
            case_label_end
        } else {
            first_stmt_start
                .unwrap_or(inline_comment_boundary)
                .min(fallthrough_claim_end)
        };
        let drops_whole = first_stmt_start.is_none() && !consequent.is_empty();
        let label_trailing_end = if body_has_comments && drops_whole {
            self.push_dropped_consequent_label_run(
                &mut parts,
                case_label_end,
                consequent,
                inline_comment_end,
            )
        } else if body_has_comments {
            parts.extend(
                // The label's `:` is no terminator: one line, no jump.
                self.build_trailing_same_line_comment_docs(
                    case_label_end,
                    inline_comment_end,
                    u32::MAX,
                ),
            );
            // The in-source twin of that emitter's walk — the cursor the consequent starts
            // from, so a claimed comment is neither re-emitted by the leading run
            // (docs/comments.md hazard 3) nor read as an author blank line. The same
            // emitter/cursor pairing the block and class statement lists use.
            self.find_end_with_trailing_comments(case_label_end, u32::MAX, inline_comment_end)
                .min(inline_comment_end)
        } else {
            case_label_end
        };
        // A `//` anywhere in that run ends the label's rendered line, so a block that would
        // otherwise hug the label has to drop below it. Asked of the whole claimed run
        // rather than of the label's own line: the walk above can carry the run onto a
        // multiline block's closing line, and it is the RENDERED line the block competes for.
        let label_trailing_line_comment = body_has_comments
            && self
                .comments_to_emit_between(case_label_end, label_trailing_end)
                .any(|c| !c.is_block);

        // Consequent statements (indented from case line)
        // Handle comments between statements like block statements do
        let mut prev_end = label_trailing_end;
        // The consequent's BLANK cursor — the same type, and therefore the same rule, the
        // block list uses ([`StatementBlankScan`]).
        let mut blanks = StatementBlankScan::new(label_trailing_end);
        let mut prev_stmt_end: Option<u32> = None;
        // The already-trailed anchor, which parts from the span end once a statement hands
        // its terminator gap to this consequent list — see the block walk.
        let mut prev_claim_anchor: Option<u32> = None;
        // Set when the statement just emitted deferred a line comment past its own `;`, so
        // its doc ends on a later line than the `;` and cannot carry that line's comments.
        let mut prev_deferred_line_comment = false;

        let may_freeze = self.statement_list_may_freeze(body_has_comments);
        let label_parts_len = parts.len();
        // The previous statement's line when it ends in a frozen slice without a `;`
        // ([`Printer::ends_in_open_frozen_slice`]): where it sits in `parts`, the docs it was
        // built from, and the statement's place among them.
        let mut open_frozen: Option<(usize, DocBuf, usize)> = None;
        // A directive a dropped `;` left alone on a line above the next statement — see the
        // block walk.
        let mut directive_above = false;

        for (i, stmt) in consequent.iter().enumerate() {
            let stmt = self.view.stmt(*stmt);
            let stmt_start = stmt.span().start;

            // Standalone EmptyStatements are dropped entirely (Prettier's
            // `printStatementSequence` never prints them), but any comments
            // attached to one must survive — printed as orphaned comments with
            // nothing following them in this iteration to glue to. The next
            // iteration's own unconditional leading hardline supplies the
            // separator (mirroring `build_statement_list_docs_into`).
            if matches!(&stmt.kind, StatementKind::EmptyStatement(_)) {
                let stmt_end = stmt.span().end;
                // A TRAILING dropped `;` — one with no printed statement after it in this
                // consequent — claims nothing; [`Printer::orphan_semi_slot`] states why. The
                // bound is the printing arm's own `has_next_stmt`, asked of the next PRINTED
                // statement, so a `;` in the middle of a run of them answers for the whole
                // run rather than for its immediate neighbour.
                let trailing_semi_run =
                    self.statement_gap(stmt, consequent, i).next_start.is_none();
                let slot = self.orphan_semi_slot(
                    stmt,
                    consequent,
                    i,
                    inline_comment_boundary,
                    next_case_start,
                    OrphanSemiCursor {
                        prev_end,
                        prev_stmt_end,
                        prev_claim_anchor,
                        prev_deferred_line_comment,
                        prev_run_tail_blank: blanks.run_tail_blank(),
                        has_comments: body_has_comments,
                    },
                    !trailing_semi_run,
                );

                if !slot.comments.is_empty() {
                    let mut stmt_parts: DocBuf = smallvec![d.hardline()];
                    if slot.blank_above {
                        stmt_parts.push(d.hardline());
                    }
                    directive_above |=
                        self.push_orphaned_comment_run(&mut stmt_parts, &slot.comments);
                    parts.push(d.indent(d.concat(&stmt_parts)));
                    prev_stmt_end = Some(stmt_end);
                }

                slot.advance(self, &mut prev_end, &mut blanks, stmt_start);
                continue;
            }

            // Comments between the previous position and this statement, minus the ones
            // the previous statement's trailing emitter already took — the shared
            // statement-list collector, anchored exactly as the block and class lists
            // anchor it. The FIRST statement needs no anchor of its own: the label's
            // trailing run was claimed above and `prev_end` starts past it, so nothing on
            // the label's line is in range to re-emit (docs/comments.md hazard 3).
            let leading_comments = if body_has_comments {
                self.collect_leading_comments(
                    prev_end,
                    stmt_start,
                    prev_claim_anchor,
                    prev_deferred_line_comment,
                    Some(stmt_start),
                )
            } else {
                CommentVec::new()
            };

            // Trailing same-line comments on THIS statement (mirrors the block
            // statement joiner `build_statement_list_docs_into`). Without this the
            // switch-case consequent silently DROPS interior trailing comments, and
            // the last statement's trailing comment (which falls outside the
            // SwitchCase span) gets relocated to its own line by the switch printer.
            // A line comment trails via `line_suffix`; a block comment renders inline
            // — its continuation lines indent to the statement, so the docs must sit
            // INSIDE the statement's `indent`. Bound the scan at the next *printed*
            // statement's start (skipping dropped `;`s), or `inline_comment_boundary`
            // (next case / switch end) for the last one, so a comment attaches only to
            // the statement it follows — while a same-line comment trailing a dropped
            // `;` (`f();; // c`) still attaches here (the `;` emits nothing to carry it).
            // …unless this statement's doc ends with a line comment its terminator gap
            // deferred past the `;`. Nothing may share that line, so the run is left for
            // the next statement's leading collector to claim (which the `prev_end` left
            // at the `;` below hands over); trailing it here welds a following block onto
            // the line comment, making it the comment's text.
            let stmt_end = stmt.span().end;
            // The comment CURSOR, which `stmt_end` cannot serve: a statement that hands its
            // terminator gap to this consequent list ends its own claim at the content
            // ([`Printer::statement_comment_claim_end`]), and the comment written there is
            // this list's to place — behind `stmt_end` it would be dropped outright. The
            // block walk states the same pair ([`Printer::push_statement_trailing_run`]).
            // The gap after this statement, walked once for every question below that reads
            // it: the next printed statement's start and the slot floor.
            let gap = self.statement_gap(stmt, consequent, i);
            let next_bound = gap.next_start_or(inline_comment_boundary);
            // Rule A over the consequent list, plus the trailing directive
            // ([`Printer::statement_freeze`]). Resolved BEFORE the gap start it gates: a frozen
            // slice already holds its terminator-gap comment, so handing it over prints it
            // TWICE ([`Printer::statement_emitted_end`]).
            let freeze = if may_freeze {
                self.statement_freeze(prev_end, std::mem::take(&mut directive_above), stmt, || {
                    let emitted_end = self.statement_emitted_end(stmt, false);
                    let claim_end =
                        self.statement_claim_end_with(stmt, gap, next_case_start, || emitted_end);
                    (
                        next_bound.min(claim_end),
                        self.printed_tail(emitted_end, gap.floor),
                    )
                })
            } else {
                None
            };
            let holds_gap = freeze.is_some_and(StatementFreeze::holds_terminator_gap);
            let stmt_gap_start = self.statement_emitted_end(stmt, holds_gap);
            // Deferring hands the `;` line's comments to the NEXT statement's leading run,
            // so it needs one to exist. For the last statement of a consequent there is no
            // such run; its `;`-line comments land own-line at CASE-LABEL indent instead —
            // where the reparse's after-last-case run settles them — via the clause-tail
            // dedent below (the docs are queued one `indent` deeper, inside the
            // consequent's wrap). Inline suffixes flushed at the enclosing break instead:
            // right at every sibling-case break (label indent), one level out at the LAST
            // case, whose next break is the switch's `}` — the renderer-side holdout
            // `doc/arena_render_suffix.rs` names.
            let has_next_stmt = gap.next_start.is_some();
            // A `//` closing the terminator gap still closes the statement's LAST LINE
            // whoever emits it, so the landing below does not depend on the hand-off — only
            // the emitter does (a handed-off gap's run is this list's, and it trails on the
            // content's line exactly as the statement's own doc puts it).
            let hands_off = !holds_gap && self.statement_hands_off_terminator_gap(stmt);
            let terminator_defers = body_has_comments
                && freeze != Some(StatementFreeze::Trailing)
                && self.terminator_defers_line_comment(stmt_start, stmt_end);
            // THIS statement's verdict — distinct from `prev_deferred_line_comment`, which
            // is the PREVIOUS statement's and is still being read below (the leading run
            // and the blank scan). The trailing gate needs its own answer here, before the
            // loop tail hands it forward, so the two must not share one variable.
            // …but a statement that hands its gap over defers NOTHING of its own: the trailing
            // run below emits that `//` and the cursor advances past it. Suppressing the run
            // here would leave it to a leading run whose cursor never reaches back this far.
            let this_defers_line_comment = terminator_defers && has_next_stmt && !hands_off;
            // The own-line landing is the LAST statement's alone — with a next statement the
            // `;`-line run leads it instead, at consequent indent. Before the hand-off this
            // fell out of `this_defers_line_comment` swallowing the `has_next_stmt` case; now
            // that a handed-over statement no longer takes that arm, the bound is explicit.
            let deferred_tail_landing = terminator_defers && !has_next_stmt;
            // The claim stops at the split: a comment hugging the next printed
            // statement — or, past the last one, the next case's label — leads it
            // instead (`b1(); /* c */ let d1 = 1;`, `b1(); /* c */ case 2:`), emitted
            // by that statement's leading run / the switch's between-case run.
            let claim_end = if body_has_comments {
                self.statement_claim_end_with(stmt, gap, next_case_start, || stmt_gap_start)
            } else {
                u32::MAX
            };
            // The statement's PRINTED tail, for the trailing run's line reference
            // ([`Printer::printed_tail`]) — neither a `;` the author detached nor a dropped
            // one begins a new output line, so a comment past either trails the statement
            // here exactly as it does in a block body.
            let printed_tail = self.printed_tail(stmt_gap_start, gap.floor);
            // Where the content-line run ends, and whether it leaves the terminator gap EMPTY
            // behind it — two comment queries the `deferred_tail_landing` arms below are the
            // only readers of, so they are asked only there.
            //
            // The end is read with NO tail: that arm's own run stops at the `;`, and a jump
            // past it would report a cursor covering comments the run never emitted.
            // ⚠️ The `;`-line landing is reachable only when the gap is clear. An OWN-LINE
            // comment left in the terminator gap is the CASE seam's — a consequent's last
            // statement has no next statement to lead, so the between-case (or
            // after-last-case) run places it at the case's level, which is where a reformat
            // reads it back from. Reaching past it to the `;` line steps the cursor over a
            // comment nothing emitted: `case 1: fn1()⏎// c⏎;` DROPPED it outright.
            let (gap_run_end, gap_tail_clear) = if deferred_tail_landing {
                let end = self.find_end_with_trailing_comments(stmt_gap_start, u32::MAX, u32::MAX);
                (end, !self.has_comments_to_emit_between(end, stmt_end))
            } else {
                (stmt_gap_start, true)
            };
            // Built once the statement's doc is: whether that doc closed its last line with a
            // run its value handed over is known only then ([`Printer::handed_tail_closes_line`]).
            let build_trailing = || {
                if this_defers_line_comment {
                    DocBuf::new()
                } else if deferred_tail_landing {
                    // Last statement behind a deferred pre-`;` `//`: nothing may share the
                    // flush line (the `//` runs to its end), so each `;`-line comment takes
                    // its own line at case-label level — the after-last-case run's settled
                    // position (see the `has_next_stmt` note above). Dedent 1 mirrors the
                    // consequent's `d.indent(...)` wrap below.
                    let bound = next_bound.min(claim_end);
                    // Two runs, split at the `;`: the terminator gap's own comments trail on the
                    // content's line (empty unless this statement handed its gap over — otherwise
                    // `stmt_gap_start` IS `stmt_end`), and the `;`-line run behind them takes the
                    // own-line landing.
                    let mut docs = self.build_trailing_same_line_comment_docs(
                        stmt_gap_start,
                        bound.min(stmt_end),
                        u32::MAX,
                    );
                    if gap_tail_clear {
                        docs.extend(self.build_deferred_tail_same_line_comment_docs(
                            stmt_end.max(stmt_gap_start),
                            bound,
                            1,
                        ));
                    }
                    docs
                } else if !holds_gap && self.handed_tail_closes_line(stmt_end) {
                    // The statement's doc ends with a run its value handed the terminator that
                    // ends the output line ([`Printer::handed_tail_closes_line`]): the trailing
                    // run opens a line of its own behind it — at the case label's level behind
                    // the consequent's last statement, where the reparse reads it from.
                    let mut docs = DocBuf::new();
                    self.push_closed_trailing_run(
                        &mut docs,
                        stmt_gap_start,
                        next_bound.min(claim_end),
                        printed_tail,
                        u8::from(!has_next_stmt),
                    );
                    docs
                } else {
                    self.build_trailing_same_line_comment_docs(
                        stmt_gap_start,
                        next_bound.min(claim_end),
                        printed_tail,
                    )
                }
            };

            // A block that is the consequent's only printed statement, with nothing of the
            // consequent emitted ahead of it, hugs the case label: `case 'a': { ... }` — the
            // two layouts that keep something on the label's own line. Both need that line
            // free of leading comments: a comment written ON the label's line trails the
            // label (the emitter above claimed it), so anything reaching the leading run
            // sits below and claims a line of its own, which the general path prints on
            // the shared rule with the block following it at consequent indent. Pulling
            // such a run up to keep the hug would relocate it — merging own-line comments
            // onto one line — for exactly the authorings a `//` in the same gap already
            // keeps in place (`case 'b':⏎// c⏎{`, docs/conformance_prettier_ts_comments.md
            // §Comment relocation), so comment kind stops deciding the layout. A directive
            // above the block is one of those comments; one trailing it leaves the hug alone.
            if parts.len() == label_parts_len
                && printed_statements == 1
                && matches!(&stmt.kind, StatementKind::BlockStatement(_))
                && leading_comments.is_empty()
            {
                // A line comment on the label already ends that line, so the block drops
                // below it — at CASE indent, since nothing else was written there.
                parts.push(if label_trailing_line_comment {
                    d.hardline()
                } else {
                    d.text(" ")
                });
                // A SwitchCase consequent isn't a Program/BlockStatement, so a
                // bare string statement here is never directive-prologue
                // eligible — see `Printer::needs_avoid_directive_parens`.
                parts.push(match freeze {
                    Some(freeze) => self.build_frozen_list_statement_doc(stmt, freeze),
                    None => self.build_statement_doc(stmt, StatementContext::OTHER_LIST),
                });
                parts.extend(build_trailing());
            } else {
                // Build the indented content for this statement
                let mut stmt_parts: DocBuf = smallvec![d.hardline()];

                // Preserve blank lines between statements within case consequent.
                if prev_stmt_end.is_some()
                    && blanks.blank_before_leading_run(
                        self,
                        prev_end,
                        prev_stmt_end,
                        &leading_comments,
                        stmt_start,
                    )
                {
                    // Anchored and bounded exactly as the block list's twin — the shared
                    // statement of which anchor the question takes, so the two cannot drift
                    // (this copy had bounded its scan on the to-emit axis where the block
                    // walk uses the in-source one, and neither could see a blank the author
                    // left inside an ejected terminator gap).
                    stmt_parts.push(d.hardline());
                }

                // Print leading comments before this statement, on the shared rule
                // (prettier's `printLeadingComment`) the block / class / interface / member
                // lists all use — the separator after each comment is keyed on the source
                // around *that comment*, never on where the statement starts. Keying it on
                // the statement instead splits a run the author glued
                // (`/* c1 */ /* c2 */⏎stmt`), which is the bug family docs/comments.md
                // §"Leading comments" names; the case-LABEL run above already routes here.
                self.push_leading_comments_before(&mut stmt_parts, &leading_comments, stmt_start);

                let stmt_doc = match freeze {
                    // The freeze emitter claims the glued block comment the statement
                    // owns — the leading run above skips it (docs/comments.md hazard 1) —
                    // and restores the `;` an ASI-reliant statement kind owes
                    // ([`Printer::build_frozen_statement_doc`]).
                    Some(freeze) => self.build_frozen_list_statement_doc(stmt, freeze),
                    None => self.build_statement_doc(stmt, StatementContext::OTHER_LIST),
                };
                // A frozen statement above that ASI ended takes its `;` if this one opens on
                // a `(`, as in the block walk.
                if may_freeze
                    && let Some((line, mut docs, at)) = open_frozen.take()
                    && d.opens_on_paren(stmt_doc, self.source)
                {
                    docs[at] = d.concat(&[docs[at], d.text(";")]);
                    parts[line] = d.indent(d.concat(&docs));
                }
                let stmt_at = stmt_parts.len();
                stmt_parts.push(stmt_doc);
                stmt_parts.extend(build_trailing());
                if may_freeze && self.ends_in_open_frozen_slice(stmt) {
                    open_frozen = Some((parts.len(), stmt_parts.clone(), stmt_at));
                }

                parts.push(d.indent(d.concat(&stmt_parts)));
            }

            // Advance past the trailing comments so the next statement's leading
            // scan and blank-line detection start after them — but not when this
            // statement deferred, since nothing trailed and advancing would step the
            // leading scan PAST the comments it now has to claim, dropping them.
            // Clamped to the claim split so a handed-over comment stays ahead of it.
            prev_end = if this_defers_line_comment {
                stmt_end
            } else if deferred_tail_landing && gap_tail_clear {
                // The two runs the trailing arm emitted, in order: the terminator gap's own
                // (from the content's line) and the `;`-line landing behind it. Advancing over
                // only the first leaves the second ahead of the cursor, where the next leading
                // run — or the after-last-case run — prints it a SECOND time.
                let after_gap = gap_run_end.max(stmt_end);
                self.find_end_with_trailing_comments(after_gap, u32::MAX, claim_end)
                    .min(claim_end)
            } else if deferred_tail_landing {
                // The `;`-line run was suppressed, so the cursor stops where the
                // content-line one did — everything from the gap's own-line comment on is
                // the case seam's to place.
                gap_run_end.min(claim_end)
            } else {
                self.find_end_with_trailing_comments(stmt_gap_start, printed_tail, claim_end)
                    .min(claim_end)
            };
            blanks.printed_statement(self, prev_end, stmt, holds_gap);
            prev_stmt_end = Some(stmt_end);
            prev_claim_anchor = Some(prev_end);
            prev_deferred_line_comment = this_defers_line_comment;
        }

        // The cursor travels out with the doc: it is already past every comment this
        // consequent emitted and clamped to the claim split, so the switch's between-case
        // run opens exactly where this left off (see the caller).
        (d.concat(&parts), prev_end)
    }
}
