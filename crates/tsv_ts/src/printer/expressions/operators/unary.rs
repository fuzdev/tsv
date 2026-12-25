// Update and unary expression docs, and the owned-comment test their operands share.

use crate::ast::{self, Expression, ExpressionKind};
use crate::printer::comments::AsiOperandShell;
use crate::printer::{ParenContext, Printer, RunLeadingBlank};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};

impl<'a> Printer<'a> {
    /// Build a Doc for an update expression
    pub(in crate::printer) fn build_update_doc(
        &self,
        update: ast::UpdateExpression,
        update_span: Span,
    ) -> DocId {
        let argument = self.view.expr(update.argument);
        let d = self.d();
        let operator_doc = d.text(update.operator.as_str());
        let operator_len = update.operator.as_str().len() as u32;

        // Postfix `x++` / `x--`: the operand→operator gap is ASI-sensitive — `a // c⏎++`
        // parses as `a;` then `++;`, so the operator may not start a line.
        //
        // That does not make the gap block-only, though. A grouping paren shell holds the
        // line terminator off the gap, so `(a // c⏎)++` really is a postfix update
        // carrying a `//` — and inlining it swallowed the `++;` into the comment. Such a
        // comment keeps the shell (`asi_gap_needs_parens`), which also supplies the
        // `(a as T)++` parens, so nothing below adds a second pair.
        //
        // Asked BEFORE the operand's doc is built: the shell builds its own operand doc,
        // so building one here first would be discarded — and `build_expression_doc` is
        // not side-effect-free (it consumes the expression-statement paren target), which
        // makes a discarded build more than wasted work.
        let shell_run = if update.prefix {
            None
        } else {
            match self.build_asi_operand_shell_doc(
                update_span.start,
                argument,
                update_span.end - operator_len,
                ParenContext::UpdateArgument { postfix: true },
            ) {
                AsiOperandShell::Shell(shell) => return d.concat(&[shell, operator_doc]),
                AsiOperandShell::Bare(run) => run,
            }
        };

        // One `needs_parens` call for both spellings — the rule is
        // `ParenContext::UpdateArgument`'s: every operand looser than a member access
        // keeps its pair, and `postfix` decides the instantiation case alone (the ASI
        // shell above takes the ctx on its postfix-only branch).
        let argument_needs_parens = self.needs_parens(
            argument,
            ParenContext::UpdateArgument {
                postfix: !update.prefix,
            },
        );
        // A postfix operator follows its operand, pair or not
        // ([`Printer::with_tight_follower_operand`]).
        let inner_doc = if update.prefix {
            self.build_expression_doc(argument)
        } else {
            self.with_tight_follower_operand(argument.span(), || {
                self.build_expression_doc(argument)
            })
        };
        // The stripped shell's glued block leads the operand inside whatever pair the
        // operand keeps — where the reparse, which owns it, prints it too.
        let inner_doc = match shell_run {
            Some(run) => d.concat(&[run, inner_doc]),
            None => inner_doc,
        };
        let argument_doc = if argument_needs_parens {
            d.parens(inner_doc)
        } else {
            inner_doc
        };

        if update.prefix {
            // Prefix: ++x, --x. The operator→operand gap has no other emitter, so a
            // comment authored there is dropped unless this builder claims it. Emit-axis,
            // so a comment the operand OWNS (a glued block, an annotation, a JSDoc cast)
            // returns `None` and keeps printing from the operand's own doc — claiming it
            // here too would double-print it.
            //
            // `Adjacent`, not the `AdjacentGlued` of the assignment/call pull-up: an
            // update operand is not a value gap, so prettier does not reflow the author's
            // break after a glued block — `++/* c */⏎x` keeps the break. Gluing pulled the
            // operand up to `++/* c */ x` instead.
            let operator_end = update_span.start + operator_len;
            let mut parts: DocBuf = smallvec![operator_doc];
            if let Some(comments) = self.build_rhs_comments_opt(operator_end, argument.span().start)
            {
                parts.push(comments);
            }
            // The operand→`)` gap is the PREFIX form's alone, and it RETAINS its shell —
            // the `await`/`yield` answer, reached for the same reason: a prefix update
            // **spans its own `)`**, so the enclosing terminator gap starts past it and
            // cannot see inside. Unclaimed the comment was simply DROPPED
            // (`++(a as T /* c */);` → `++(a as T);`, `++(a⏎// c⏎);` → `++a;`), and
            // relocating it outside instead has no fixed point: on reparse it lands in
            // the terminator gap and moves again, past the `;`. The POSTFIX twin has no
            // such gap — its span ends past the operator, so the region before it is
            // inside the node and its own emitter covers it.
            parts.push(
                self.build_paren_operand_comment_doc(
                    argument.span().end,
                    update_span.end,
                    inner_doc,
                    ")",
                )
                .unwrap_or(argument_doc),
            );
            d.concat(&parts)
        } else {
            // Postfix, no shell needed (see above): the same unclaimed gap on the other
            // side, emitted **inline** rather than hanging the operator — a break would
            // rewrite the program. Only a single-line block reaches here (`x /* c */++`);
            // anything spanning lines took the shell.
            let operator_start = update_span.end - operator_len;
            match self.build_inline_comments_between_doc_opt(argument.span().end, operator_start) {
                Some(comments) => d.concat(&[argument_doc, comments, operator_doc]),
                None => d.concat(&[argument_doc, operator_doc]),
            }
        }
    }

    /// Build a Doc for a unary expression.
    ///
    /// A hoist site like the value heads: a comment in a shell below a pair the operand's
    /// left spine prints is claimed ([`Printer::left_spine_run_claim`]) and printed in the
    /// operator→operand gap, which runs to the region's end — inside the comment-holder
    /// pair the comment earns, ahead of the operand's own pairs, where the reparse reads
    /// it (`!((/* d */⏎ a.b) + 1).c` prints `!(/* d */ (a.b + 1).c)`).
    pub(in crate::printer) fn build_unary_doc(&self, unary: &ast::UnaryExpression) -> DocId {
        let operator_end = unary.span.start + unary.operator.as_str().len() as u32;
        let argument_start = self.view.expr(unary.argument).span().start;
        let claim = self.left_spine_run_claim(
            unary.span,
            operator_end,
            self.view.expr(unary.argument),
            || true,
        );
        let gap_end = claim.map_or(argument_start, |claim| claim.region.end.max(argument_start));
        self.with_left_spine_claim(claim, || self.build_unary_doc_gap(unary, gap_end))
    }

    /// [`Self::build_unary_doc`] under its claim, the operator→operand gap ending at
    /// `argument_start`.
    fn build_unary_doc_gap(&self, unary: &ast::UnaryExpression, argument_start: u32) -> DocId {
        let argument = self.view.expr(unary.argument);
        let d = self.d();

        // Check for comments between operator and argument.
        // When grouping parens containing a JSDoc comment are stripped by the parser,
        // the comment ends up in the gap between operator and argument span.
        // Re-add parens to preserve the comment: `!(/** @type {T} */ expr.prop)`
        let operator_end = unary.span.start + unary.operator.as_str().len() as u32;
        let argument_end = argument.span().end;
        // Unary argument — an `ancestorNameMap` value position. A BARE ternary operand
        // records nothing (prettier's `child === node` guard), which is why `!(c ? a : b)`
        // keeps the hanging form while `!((c ? a : b) as T)` expands.
        self.mark_ternary_extra_indent(argument);
        // The shared leading-comment emitter, in its plain `Adjacent` mode — prettier's
        // `printLeadingComment` exactly. Its third separator is what makes the shell below
        // a width decision rather than a comment one: a single-line block glued to the
        // operator (`!/* c */⏎x`) takes the soft `line`, so the operand pulls up to
        // `!(/* c */ x)` while it fits and drops below the comment once it doesn't. The
        // gluing variant (`build_rhs_comments_glued_opt`) spends that `line` on an
        // unconditional space and can only ever reach the first of those two forms.
        // The opening-delimiter rule at the comment-holder `(`: a `//` the author glued to
        // it keeps that line ([`Printer::split_open_delimiter_glued_run`]), as at `return (`
        // / `throw (`, a retained type paren shell, every bracket and every statement
        // header. This shell was the value family's last holdout — prettier un-glues here
        // and tsv followed, which is the one-position-agreeing shape that froze the rule
        // everywhere else it was found (`docs/comments.md` §The delimiter-line question).
        //
        // The gap opens at the OPERATOR's end because the parser strips the source `(` — so
        // the region spans it, and "no newline before the comment" is exactly "the author
        // wrote it on the line this shell's re-added `(` will sit on".
        let (paren_glued, leading_run_start) =
            self.split_open_delimiter_glued_run(operator_end, argument_start);
        let leading_comments_opt = self.build_rhs_comments_opt(leading_run_start, argument_start);
        // Whether a leading comment is *present* — the gate for re-adding the parens — as
        // opposed to whether this emitter has to print it. A **forward-binding** comment (a
        // bundler annotation, a JSDoc cast) is `owned_by_node`, so the operand's own doc
        // prints it and `leading_comments_opt` is `None` — but the parens are still wanted,
        // for the same reason an ordinary gap comment wants them: bare,
        // `!/* @__PURE__ */ f()` reads as annotating the *operator* rather than the operand.
        // Counting the owned comment here is what keeps the wrap, and it is the ONLY thing
        // that does — `needs_parens` deliberately doesn't (it would double-wrap).
        //
        // This is the **on page** / **to emit** axis split: an emit-decision skips owned
        // comments, a layout/semantic gate counts them.
        //
        // An operand that already prints its own value-position pair is the exception:
        // that pair encloses the owned comment on the plain needs-parens path below
        // (`!(/** @type {A} */ (x), y)`, `!(/* c */ x = y)`, `!(/* c */ cond ? b : c)`),
        // so counting the owned comment here would drive the comment-holder wrap and
        // double the parens (`!((/* c */ x = y))`). Skipping it routes the operand to that
        // plain path, where its own single pair encloses the owned comment (prepended by
        // `build_expression_doc`). That's any `needs_parens` operand — assignment, a
        // conditional, an arrow, await/yield, a type assertion — plus a sequence, whose
        // own printer supplies the pair (`needs_parens` reports false for it). Binary is
        // deliberately NOT here: its plain path renders through
        // `build_binary_chain_doc_ungrouped`, which does not prepend the owned comment, so
        // binary must take the comment-holder path (where `needs_paren_wrap` excludes it —
        // one pair either way). A *trailing* comment on such an operand still keeps both
        // pairs (the comment-holder path via `has_trailing_comments`) — that is the
        // deliberate `!((x = y) /* c */)` form, pinned by `operand_paren_comment`.
        // A dividend tail is not one of them: its pair is this shell's when a comment leads
        // it (`needs_paren_wrap` below), so its owned comment is counted here like any other
        // operand's.
        // Asked three times below (the exception here, the comment-holder inner wrap,
        // and the plain path), always with the same operand + context — compute once.
        let ctx = ParenContext::UnaryArgument {
            parent_op: unary.operator,
        };
        let arg_needs_parens = self.needs_parens_at_operand_end(argument, ctx);
        // A pair only a comma-list region keeps is this shell where a comment leads the
        // operand: the reparse reads the shell as the author's pair.
        let region_pair_alone = arg_needs_parens && self.operand_pair_is_the_regions(argument, ctx);
        let operand_encloses_owned_comment =
            matches!(argument.kind, ExpressionKind::SequenceExpression(_))
                || (arg_needs_parens
                    && !region_pair_alone
                    && !self.is_dividend_tail(argument)
                    && !matches!(argument.kind, ExpressionKind::BinaryExpression(_)));
        // Anchored at `leading_run_start`, not `operator_end`: the glued `//` above already
        // left the run, and counting it here would make the name a lie (it is never owned —
        // `owned ⇒ is_block`). Inert for the wrap, which ORs the two, but this flag is the
        // reason the wrap survives a run the emitter prints nothing for, so it has to mean
        // what it says.
        //
        // An OWNED comment is counted up to the operand's printed leaf, not its span start: a
        // block glued inside the stripped shell at the head of the operand's chain
        // (`typeof ((/* c */x)[y])`) sits inside the span, yet its leaf prints it first, so it
        // leads the operand's doc exactly as a comment in this gap does — and the reparse
        // finds it here. The walk stops at the first pair the printer re-emits
        // ([`Printer::stripped_left_spine_leaf`]), which holds an owned comment inside it
        // (`typeof (/* c */ a + b).m()` keeps one pair). A layout question only: the
        // operand's own doc prints the comment, inside this shell, so no emitter widens.
        let owned_leading_comment = leading_comments_opt.is_none()
            && !operand_encloses_owned_comment
            && (self.has_comments_on_page_between(leading_run_start, argument_start)
                || self.owned_comment_leads_operand(argument, argument_start));
        // A run the left-spine claim declines ([`Printer::left_spine_declined_run_leads`]: an
        // honored directive stays with the construct that freezes) still opens the operand's
        // doc on a line of its own. Bare, it lands glued to the operator, where the reparse
        // reads it as this gap's; the comment-holder shell gives it the line the claimed run
        // would take, the operand printing it.
        let has_leading_comments = paren_glued.is_some()
            || leading_comments_opt.is_some()
            || owned_leading_comment
            || self.left_spine_declined_run_leads(argument);

        // Check for trailing comments after the argument but inside the original parens.
        // When the parser strips grouping parens from `!(x /* c */)`, the comment
        // between argument end and unary span end is lost if we don't re-add parens.
        let has_trailing_comments = self.has_comments_to_emit_between(argument_end, unary.span.end);

        // The operator→operand value head ([`Printer::value_head_frozen_span`]): an own-line
        // directive in the gap freezes the whole operand. The comment-holder shell below is
        // the PRINTER's pair, so it stays outside the slice exactly as at every other value
        // head — and its own trailing-run emitter still answers the slice→`)` gap, so nothing
        // here open-codes a second pair.
        //
        // Unlike `await` / `new` this gap needs no placement rule of its own: the shell's
        // leading run already gives an own-line comment its own line, which is where the
        // floor reads the directive, so the frozen and unfrozen layouts agree.
        let frozen = self.value_head_frozen_span(operator_end, argument.span());
        // A sequence operand whose last operand's stripped shell ends in a block trails its own
        // pair with it, which the shell holds as it holds one the author wrote past that pair.
        let sequence_run = if frozen.is_none() {
            self.sequence_operand_shell_run(argument)
        } else {
            None
        };
        // A resolved freeze reaches the comment-holder arm and no other: the directive is a
        // LINE comment alone on its line, so it can neither be owned nor be claimed by the
        // glued split, and `leading_comments_opt` therefore holds it. Every other arm emits
        // no run at all, which would drop the directive along with the freeze.
        debug_assert!(
            frozen.is_none() || has_leading_comments,
            "a unary→operand freeze must reach the comment-holder shell"
        );

        let holds_comments = has_leading_comments || has_trailing_comments;
        let argument_doc = if holds_comments || sequence_run.is_some() {
            // Comments inside grouping parens — must wrap in parens to preserve them.
            // `build_flat_chain_expression_doc`: a unary argument is `shouldNotIndent`
            // (`key === "argument" && parent.type === "UnaryExpression"`, `shouldNotIndent`
            // — the term that covers the COMMENTED operand, the uncommented one taking the
            // early return the sibling arm below spells). The shell's own `indent` supplies
            // the one level, so the chain inside it stays flush.
            // A MULTI-LINE block the operand OWNS prints just inside this shell's `(`,
            // outside the operand's own group
            // ([`Printer::build_value_with_outermost_owned_comment`]). The shell itself
            // still breaks — the comment's body forces it, as prettier's does — but the
            // operand inside it stays flat. The claim wraps the BUILD, not the finished
            // doc: prepending without suppressing double-prints.
            // The trailing run opens where the operand's PRINTED content ends when the gap past
            // the operand holds a comment ([`Printer::pair_trailing_gap_start`]), so a comment
            // written last in a stripped shell down the operand's right edge
            // (`-(a + (b // c⏎) /* x */ // d⏎)`) prints inside this pair ahead of the run written
            // after that shell, claimed from the operand's own trailing emitters, which deferred
            // it behind the run. A FROZEN operand's slice prints its shells verbatim.
            let trailing_start = match sequence_run {
                Some(start) => start,
                None if has_trailing_comments && frozen.is_none() => {
                    self.pair_trailing_gap_start(argument)
                }
                None => argument_end,
            };
            let inner = self.with_claimed_right_spine_run(trailing_start, argument_end, || {
                self.build_value_with_outermost_owned_comment(argument, || match frozen {
                    Some(frozen) => self.build_frozen_expression_doc(argument, frozen),
                    None => self.build_flat_chain_expression_doc(argument),
                })
            });
            // The outer comment-holder parens already group the operand, so the inner
            // needs_parens layer is redundant for a binary/logical operand — prettier
            // strips it (`!(x + y /* c */)`). Assignment/ternary operands keep their
            // parens for clarity in both formatters, so leave those untouched.
            // Nor does a dividend tail's pair nest inside it: that pair exists to put a `)`
            // between the body's `}` and the `/`, which the shell's own does. Nor does the
            // pair a region alone keeps.
            let needs_paren_wrap = arg_needs_parens
                && !matches!(argument.kind, ExpressionKind::BinaryExpression(_))
                && !self.is_dividend_tail(argument)
                && !region_pair_alone;
            let inner = if needs_paren_wrap {
                d.parens(inner)
            } else {
                inner
            };
            // Prettier's `UnaryExpression` shell (inline in `print/estree.js`) verbatim
            // (`print/estree.js`: `group(["(", indent([softline, argumentDoc]), softline,
            // ")"])`), so the two questions stay separate: the GROUP decides flat vs
            // broken on width, and the comment runs inside it decide their own
            // separators. Nothing here asks whether a comment "owns its line" — a gate
            // that did (`comment_cannot_glue_to_operator` over the leading gap) answered
            // a width question with a comment answer, and read the FIRST comment of a run
            // the author glued onto one line as owning it, which it does not
            // (`docs/comments.md` §Own-line-ness is a SOURCE question).
            //
            // Everything that genuinely must break still does, through the run's own
            // hardline and `DocArena::will_break`: an own-line comment, a `//`, a
            // multiline block. Those reach the group as a forced break instead of as a
            // pre-empted layout, which is the whole difference.
            // The shell's OPENING edge, through the shared obligation seam
            // ([`Printer::obligated_break`], which carries the rule): a `//` anywhere in
            // the operator→operand gap makes this break required rather than chosen, and
            // one range covers both its placements — the glued comment `paren_glued` took
            // is still physically in the gap it left.
            let leading_line_comment = self.has_line_comments_between(operator_end, argument_start);
            let mut parts: DocBuf =
                smallvec![self.obligated_break(leading_line_comment, d.softline())];
            if let Some(leading) = leading_comments_opt {
                parts.push(leading);
            }
            parts.push(inner);
            // The trailing run, one separator BEFORE each comment — the shared
            // anchored-run emitter, so this gap answers the glue question the way every
            // other trailing run does. A fixed `argument_end` anchor re-asked per comment
            // read the *second* half of a pair the author glued (`x⏎/* c1 */ /* c2 */`)
            // as own-line and split it, and asking the comment's KIND instead welded an
            // own-line `//` onto whatever preceded it (`docs/comments.md` §Trailing and
            // dangling runs).
            self.push_anchored_trailing_run(
                &mut parts,
                trailing_start,
                unary.span.end,
                RunLeadingBlank::Keep,
            );
            // The one break the group cannot see for itself. A trailing **line** comment
            // is deferred through a `line_suffix` (`build_trailing_line_comment_doc`), so
            // `will_break` reports nothing and a flat shell would carry the `//` out past
            // its own `)` and `;` — the deferred run escaping the construct it was written
            // in, which is content loss rather than a layout choice
            // (`docs/comments.md` §Trailing and dangling runs). Every other break-forcing
            // comment reaches the group as a real hardline: an own-line trailing comment
            // through `push_trailing_run_separator`, a `//` or own-line block in the
            // LEADING run through `push_leading_comment_run`'s third separator.
            let trailing_line_comment =
                self.has_line_comments_between(trailing_start, unary.span.end);
            let mut shell_parts: DocBuf = smallvec![d.text("(")];
            // The glued `//` rides on the `(`'s own line, ahead of the `indent` — no break
            // precedes it, so the indent would have nothing to act on anyway.
            shell_parts.extend(paren_glued);
            shell_parts.push(d.indent(d.concat(&parts)));
            // The shell's CLOSING edge, the same seam: a deferred `//` needs this
            // separator to end its line, or a flattening lets the run escape past the `)`.
            shell_parts.push(self.obligated_break(trailing_line_comment, d.softline()));
            shell_parts.push(d.text(")"));
            let shell = d.concat(&shell_parts);
            // The second break the group cannot see for itself. A `//` in the leading run
            // reaches it as a real `hardline` through `push_leading_comment_run` — but the
            // glued one has LEFT that run, so nothing inside the group forces it open any
            // more, and a flat shell would put `x)` on the `//`'s own line and swallow it.
            // Claiming the delimiter's line is therefore a break obligation, not just a
            // placement: the shell rendered the same way before, the comment merely sat one
            // line lower.
            if paren_glued.is_some() || trailing_line_comment {
                d.group_break(shell)
            } else {
                d.group(shell)
            }
        } else if arg_needs_parens || self.region_keeps_shell(argument) {
            // The author's shell a comma-list region keeps takes the pair the position's own
            // answer would: a non-binary operand's ([`Printer::mark_region_source_pairs`]).
            // The comment-holder arm above needs no such test, its shell being the pair.
            //
            // Binary expressions need parens - grouping lets the parens expand when the arg is long
            if let ExpressionKind::BinaryExpression(binary) = &argument.kind {
                // Wrap any binaryish arg (logical or not) in a single paren group.
                // Matches Prettier's `parent.type === "UnaryExpression"` path
                // (`printBinaryishExpression`, `print/binaryish.js`): `group([indent([softline, ...parts]), softline])`,
                // the same early return the call and `new` callees take — one seam for all
                // three ([`Printer::build_expanding_parens_doc`]).
                // The chain's shouldGroup is computed normally: 2-operand chains
                // get a sub-group (can stay flat at inner indent when paren group
                // breaks), 3+ chained operands break together with the paren group.
                self.build_expanding_parens_doc(
                    self.build_binary_chain_doc_ungrouped(binary, argument.span),
                )
            } else {
                // Non-binary that needs parens (e.g., ternary or assignment in unary/assertion)
                self.build_operand_pair_doc(argument, self.build_expression_doc(argument))
            }
        } else {
            // No binary reaches here: `needs_parens_unary_arg_common` matches every
            // `BinaryExpression`, so a binaryish operand always takes one of the two arms
            // above — which is why neither of prettier's binaryish answers is spelled here.
            // A bare operand ends where the unary does, so a follower of the unary's is the
            // operand's too ([`Printer::with_tight_follower_operand`]).
            if self.is_tight_follower_operand(unary.span) {
                self.with_tight_follower_operand(argument.span(), || {
                    self.build_hanging_sequence_operand_doc(argument)
                })
            } else {
                self.build_hanging_sequence_operand_doc(argument)
            }
        };

        // Keyword operators need a space before the operand
        if unary.operator.is_keyword_operator() {
            d.concat(&[d.text(unary.operator.as_str()), d.text(" "), argument_doc])
        } else {
            d.concat(&[d.text(unary.operator.as_str()), argument_doc])
        }
    }

    /// Whether a comment the operand's printed leaf OWNS sits inside the operand's span,
    /// ahead of that leaf — in a stripped grouping shell at the head of its left spine — so
    /// the operand's doc opens with it ([`Self::build_unary_doc_gap`]'s holder pair).
    fn owned_comment_leads_operand(&self, argument: &Expression, argument_start: u32) -> bool {
        // No shell opens the operand, so nothing sits ahead of its leaf: the common case, one
        // byte ([`left_spine_has_no_shell`]'s test).
        if self.source.as_bytes().get(argument_start as usize) != Some(&b'(')
            || !self.has_comments_on_page_between(argument_start, argument.span().end)
        {
            return false;
        }
        // The printed leaf: past every erased shell the printer does not re-emit — a pair a
        // comma-list region keeps for the author is re-emitted too
        // ([`Printer::region_keeps_shell`]), and holds the comment inside it — and at a
        // sequence, whose own pair prints first (its envelope is the caller's to notice).
        let mut leaf = argument;
        while let Some(child) = self.stripped_left_side_child(leaf)
            && !self.region_keeps_shell(child)
            && !matches!(child.kind, ExpressionKind::SequenceExpression(_))
        {
            leaf = child;
        }
        let leaf_start = leaf.span().start;
        leaf_start > argument_start
            && self
                .comments_on_page_between(argument_start, leaf_start)
                .any(|c| c.owned_by_node)
    }
}
