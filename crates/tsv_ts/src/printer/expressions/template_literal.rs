// Template literal printing for TypeScript
//
// Builds docs for template literals (quasi/interpolation layout, alignment,
// interpolation comments) and tagged template expressions.

use crate::ast::AstView;
use crate::ast::{Expression, ExpressionKind};
use crate::printer::chain::tag_paren_leading_start;
use crate::printer::comments::{CommentSpacing, LeftSpineStep, left_spine_shell_is_comment_free};
use crate::printer::ignore::FrozenOperandPair;
use crate::printer::needs_parens::strip_non_null_wrappers;
use crate::printer::{CommentVec, ParenContext, Printer, SecondTypeArgs};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::TAB_WIDTH;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::printing::visual_width;

impl<'a> Printer<'a> {
    /// Build a Doc for a template literal.
    ///
    /// Each `${…}` interpolation is kept on one line (atomized — see the
    /// `interpolation_has_newline` gate below) unless its source spans multiple
    /// lines or the expression forces a break. When it does break, two
    /// strategies apply based on expression type:
    /// - **Qualifying types** (Identifier, MemberExpression, Conditional, etc.):
    ///   softline wrapping in a regular group — `${/}` breaks when line exceeds width.
    /// - **Non-qualifying types** (CallExpression, chains, arrows, etc.):
    ///   no softlines at `${/}` — expression breaks internally, boundaries hug.
    ///   Matches Prettier's approach where these types keep their doc structure.
    pub(super) fn build_template_literal_doc(
        &self,
        template: &crate::ast::TemplateLiteral,
        span: Span,
    ) -> DocId {
        let d = self.d();
        let mut parts = d.pooled_docbuf();
        parts.push(d.line_suffix_boundary());
        parts.push(d.text("`"));

        // Zero-comment fast gate: one binary search over the whole template window
        // short-circuits the two per-`${}` interpolation comment collects below.
        // Sound because every interpolation's leading/trailing comment sub-range
        // lies within the template span, so no comment anywhere in the window means
        // every per-interpolation collect is empty. Templates are comment-sparse.
        //
        // ⚠️ **ON-PAGE**, not to-emit, because it guards a LAYOUT question as well as the
        // collects (`interpolation_has_comment_on_page` below). An emit-keyed gate blinds
        // every layout gate under it (`docs/comments.md` §The three axes): a glued block
        // comment is OWNED — printed by the value's own doc — so the emit axis skips it
        // while it still occupies the interpolation. On-page ⊇ to-emit, so widening the gate
        // can only run the collects where they would have been empty, never skip a comment.
        let template_has_comments = self.has_comments_on_page_between(span.start, span.end);

        let mut previous_quasi_indent_size: usize = 0;

        for (i, quasi) in self.view.quasis(template.quasis).iter().enumerate() {
            // Template content — split at newlines and join with literalline
            // (matches Prettier's replaceEndOfLine(node.value.raw) for TemplateElement).
            // Using literalline makes will_break() propagate correctly through
            // containing groups, so chains/calls break when they contain multiline templates.
            parts.push(self.replace_end_of_line(quasi.raw_span, quasi.has_newline));

            // Interpolation
            if i < template.expressions.len() {
                let expr = self.view.expr(self.view.expr_list(template.expressions)[i]);
                let next_quasi = &self.view.quasis(template.quasis)[i + 1];

                // Calculate indent size from quasi text (Prettier's getIndentSize)
                let text = quasi.raw(self.source);
                let indent_size = if quasi.has_newline {
                    self.get_template_indent_size(text)
                } else {
                    previous_quasi_indent_size
                };
                previous_quasi_indent_size = indent_size;

                // The `${`→expression value head ([`Printer::value_head_frozen_span`]): an
                // own-line directive in the gap freezes the whole expression. The `${` and
                // `}` are the literal's own and stay outside the slice, and so does any pair
                // the expression REQUIRES — the printer's, not the author's, exactly as at
                // every other value head.
                let frozen = self.value_head_frozen_span(quasi.span.end, expr.span());

                // Build expression doc. The clarity parens are asked ONCE, outside the
                // freeze — they are the position's, so the frozen and unfrozen forms cannot
                // disagree about the shell (the rule `Printer::build_frozen_value_doc`
                // states for the heads that reach it through that helper).
                // `build_flat_chain_expression_doc`: a template-literal interpolation is
                // a `shouldNotIndent` position (`parent.type === "TemplateLiteral"`,
                // `shouldNotIndent` in `print/binaryish.js`), so a binary here keeps its continuation lines at the
                // interpolation's own column.
                let in_pair = self.needs_parens(expr, ParenContext::TemplateLiteralExpression);
                let parens = |doc| if in_pair { d.parens(doc) } else { doc };
                let expr_doc = match frozen {
                    Some(frozen) => parens(self.build_frozen_expression_doc(expr, frozen)),
                    None => self.build_around_relational_sibling_pair(expr, || {
                        parens(self.build_value_with_outermost_owned_comment(expr, || {
                            self.build_flat_chain_expression_doc(expr)
                        }))
                    }),
                };

                // Collect comments in the interpolation region (gated: when the
                // template carries no comments at all, both ranges are provably
                // empty, so skip the two collects).
                let (leading_comments, trailing_comments): (CommentVec<'_>, CommentVec<'_>) =
                    if template_has_comments {
                        (
                            self.comments_to_emit_between(quasi.span.end, expr.span().start)
                                .collect(),
                            self.comments_to_emit_between(expr.span().end, next_quasi.span.start)
                                .collect(),
                        )
                    } else {
                        (CommentVec::new(), CommentVec::new())
                    };

                // The LAYOUT question, asked on the **on-page** axis rather than read off the
                // collects above — those are the emit axis, and they print. A glued block
                // comment is OWNED, so the emit axis skips it while it still occupies the
                // interpolation; keying the layout to the collects let
                // `is_template_softline_expression` fall through to prettier's
                // qualifying-type list — which decides this layout only for an interpolation
                // holding NO comment — and collapse a `${…}` the comment had already broken,
                // at every kind outside that list (`${/* c⏎d */ a!}`, `${/* c⏎d */ f()}`).
                //
                // Both halves read the value's PRINTED edges, not its span: a run the value's
                // printer hoists out of a stripped shell on its left spine sits inside the span
                // yet prints right behind the `${`, where the shell-free spelling writes it and
                // the reparse reads it (`${(/* c */ a)`⏎`}` prints `${/* c */ a`⏎`}`, which
                // wraps), and one in a shell on its right spine prints at its end. Bounding the
                // scan at the span hugged on the first pass what the second wraps
                // ([`Self::interpolation_leading_comment_on_page`]).
                let interpolation_has_comment_on_page = template_has_comments
                    && (self.interpolation_leading_comment_on_page(quasi.span.end, expr)
                        || self.has_comments_on_page_between(
                            self.right_spine_printed_end(expr),
                            next_quasi.span.start,
                        ));
                let has_trailing_line_comment = trailing_comments.iter().any(|c| !c.is_block);
                // Whether a broken interpolation wraps its value in `${`/`}` breaks — the
                // closing one is a line end a deferred run can take (below).
                let use_softline_wrap = has_trailing_line_comment
                    || Self::is_template_softline_expression(
                        self.view,
                        expr,
                        interpolation_has_comment_on_page,
                    );

                // Combine expression with comments — one path, whose leading run goes
                // through the shared leading-comment emitter.
                let (full_expr_doc, leading_forces_break) = self
                    .build_template_comments_and_expr_doc(
                        &leading_comments,
                        expr_doc,
                        &trailing_comments,
                        expr.span().start,
                        use_softline_wrap,
                    );

                // Prettier's `interpolationHasNewline` gate (template-literal.js
                // `printTemplateExpression`): an interpolation stays on one line
                // unless its *source* already spans multiple lines, or the
                // expression would render with a newline anyway (e.g. a nested
                // function/block body). `quasi.span.end` sits just past `${` and
                // `next_quasi.span.start` at the closing `}`, so the range is the
                // interpolation interior — the equivalent of prettier's
                // `hasNewlineInRange(locEnd(quasi[i]), locStart(quasi[i + 1]))`.
                // `will_break` stands in for prettier's re-render at
                // `printWidth: Infinity`: a doc breaks at infinite width iff it
                // carries a hardline / forced break, i.e. renders with a newline.
                let interpolation_has_newline = self
                    .has_newline_between(quasi.span.end, next_quasi.span.start)
                    || d.will_break(full_expr_doc);
                // A resolved freeze reaches the broken arm and no other: the directive is
                // alone on its line, so the gap it sits in provably holds a newline and the
                // atomizing arm below — which would collapse the frozen slice's own line
                // structure onto one line — is unreachable.
                debug_assert!(
                    frozen.is_none() || interpolation_has_newline,
                    "a `${{`→expression freeze must reach the broken interpolation arm"
                );

                let inner = if interpolation_has_newline {
                    // Qualifying types and trailing line comments use softline
                    // wrapping at ${/} boundaries so the group can break there.
                    // Non-qualifying types keep the expression doc as-is (no ${/}
                    // softlines) so ${ hugs while the expression breaks internally.
                    if use_softline_wrap {
                        // The interpolation's CLOSING edge, through the shared obligation
                        // seam ([`Printer::obligated_break`], which carries the rule): a
                        // `//` deferred inside needs this separator to end its line, or a
                        // flattening welds `}` onto it (`` `${a // c}` ``, unparseable).
                        // The opening edge asks nothing — a leading run reaches this group
                        // as a real hardline of its own.
                        let close = self.obligated_break(has_trailing_line_comment, d.softline());
                        d.concat(&[d.indent(d.concat(&[d.softline(), full_expr_doc])), close])
                    } else {
                        full_expr_doc
                    }
                } else {
                    // No newline in the interpolation and nothing forces a break:
                    // atomize so the `${…}` stays on one line even past print width
                    // (prettier replaces the expression doc with its `printWidth: Infinity`
                    // rendering here).
                    //
                    // `atomize`, not `remove_lines`: this genuinely wants ONE
                    // line, hard lines included, which prettier's `removeLines` deliberately
                    // won't do. Sound only because the branch above already claimed every
                    // interpolation whose doc will break or whose source spans lines (an
                    // interior `//` or multi-line comment among them) — so nothing that must
                    // break reaches here. A single-line block comment can, and carries no
                    // newline.
                    d.atomize(full_expr_doc)
                };

                // Apply alignment based on quasi indent (Prettier's addAlignmentToDoc).
                // Three paths matching Prettier's `printTemplateExpression` (`print/template-literal.js`):
                // 1. indent_size==0 && quasi ends with \n: expression starts at column 0
                //    on a new line — reset indent to absolute 0 (align(-∞)).
                // 2. indent_size>0: expression follows indented template content —
                //    apply full alignment (indent levels + reset).
                // 3. indent_size==0 && quasi doesn't end with \n: inline quasi (e.g. ", ")
                //    — preserve code context indent, no wrapping.
                let aligned = if indent_size == 0 && text.ends_with('\n') {
                    d.align_root(0, inner)
                } else if indent_size > 0 {
                    self.add_alignment_to_doc(inner, indent_size)
                } else {
                    inner
                };
                let group_doc =
                    d.concat(&[d.text("${"), aligned, d.line_suffix_boundary(), d.text("}")]);
                // Force break when trailing line comments are present — a line
                // comment on a flat line would swallow the closing `}`. A freeze forces it
                // for the placement reason instead: the leading run's own line is where the
                // floor reads the directive, and tsv has no `propagateBreaks`, so a hardline
                // buried in that run is invisible to this group.
                parts.push(if has_trailing_line_comment || leading_forces_break {
                    d.group_break(group_doc)
                } else {
                    d.group(group_doc)
                });
            }
        }

        parts.push(d.text("`"));
        d.concat(&parts)
    }

    /// Whether a comment occupies the interpolation AHEAD of its value, as printed: in the
    /// `${`→value gap, or hoisted to the value's front from a stripped shell on its left
    /// spine.
    ///
    /// Walks [`Self::left_spine_steps`], and the two comment classes travel differently
    /// (`docs/comments.md` §The left-spine shell run). A run the shell gap EMITS is hoisted
    /// out in front of a pair the printer re-emits, but not out of a shell the chain prints
    /// mid-chain. A comment the leaf OWNS prints from the leaf's own doc, which the chain
    /// prints first however far below a mid-chain shell it sits
    /// (`${(/* c */ a.b.c())?.d⏎}`), but which a re-emitted pair holds
    /// (`${(/* c */ a + b).m⏎}` keeps the block behind the member object's `(`, where it
    /// occupies nothing at the interpolation's edge).
    fn interpolation_leading_comment_on_page(&self, gap_start: u32, expr: &Expression) -> bool {
        let start = expr.span().start;
        if self.has_comments_on_page_between(gap_start, start) {
            return true;
        }
        if self.source.as_bytes().get(start as usize) != Some(&b'(')
            || left_spine_shell_is_comment_free(self.source, start)
        {
            return false;
        }
        let mut owned_held = false;
        self.left_spine_steps(expr).any(
            |LeftSpineStep {
                 node,
                 child,
                 mid_chain,
             }| {
                owned_held |= self.left_shell_paren_is_emitted(node, child);
                node.span().start < child.span().start
                    && self
                        .comments_in_source_between(node.span().start, child.span().start)
                        .any(|c| {
                            if c.owned_by_node {
                                !owned_held
                            } else {
                                !mid_chain
                            }
                        })
            },
        )
    }

    /// Get the visual indent size of the last line in template quasi text.
    /// Equivalent to Prettier's `getIndentSize`.
    fn get_template_indent_size(&self, text: &str) -> usize {
        if let Some(last_nl) = text.rfind('\n') {
            let after_nl = &text[last_nl + 1..];
            let ws_end = after_nl
                .chars()
                .take_while(|c| *c == '\t' || *c == ' ')
                .count();
            visual_width(&after_nl[..ws_end], TAB_WIDTH)
        } else {
            0
        }
    }

    /// Apply alignment to a doc based on indent size.
    /// Equivalent to Prettier's `addAlignmentToDoc(doc, size, tabWidth)`.
    ///
    /// When size > 0: wraps with `align(0)` to reset indent to absolute 0,
    /// then applies indent levels from zero. This is critical because
    /// after `literalline` in template content, the output column resets
    /// to 0 but the indent level on the command stack still carries the
    /// code context. Without the reset, softlines would break at the
    /// inherited code indent instead of the template's visual position.
    ///
    /// When size == 0: returns doc unchanged (matching Prettier's behavior).
    fn add_alignment_to_doc(&self, doc: DocId, size: usize) -> DocId {
        if size == 0 {
            return doc;
        }
        let d = self.d();
        // In prettier's useTabs renderer, align(n%tw) creates a WIDTH command
        // that adds lastTabs=1 + lastSpaces=n%tw. When followed by INDENT,
        // flushTabs() emits the pending tab and resetLast() drops the fractional
        // spaces. So align(r) + indent effectively rounds up to a full tab.
        // Match this by using ceiling division for the indent count.
        let n = size.div_ceil(TAB_WIDTH);
        let mut result = doc;
        for _ in 0..n {
            result = d.indent(result);
        }
        // Reset to absolute indent 0. Uses align(0) not dedent because
        // dedent only decrements by 1 (saturating_sub), while we need
        // to reset to 0 regardless of the current indent depth.
        d.align_root(0, result)
    }

    /// Convert a string with newlines into a doc with literalline between parts.
    /// Equivalent to Prettier's `replaceEndOfLine(text)` for TemplateElement nodes.
    /// `has_newline` is the caller's precomputed `text.contains('\n')` (the quasi's
    /// `has_newline` flag), so the common no-newline fast path skips re-scanning.
    fn replace_end_of_line(&self, raw_span: Span, has_newline: bool) -> DocId {
        let d = self.d();
        if !has_newline {
            // Verbatim template chunk — emit the source slice, no allocation.
            return d.source_span(raw_span, self.source);
        }
        // Split on '\n' into literalline-separated parts. Each part is a subslice
        // of the verbatim source slice, so track a running byte offset from
        // `raw_span.start` and emit each as its own (allocation-free) span.
        let text = raw_span.text(self.source);
        let mut doc_parts = d.pooled_docbuf();
        let mut offset = raw_span.start;
        for (i, part) in text.split('\n').enumerate() {
            if i > 0 {
                doc_parts.push(d.literalline());
            }
            let part_len = part.len() as u32;
            if !part.is_empty() {
                doc_parts.push(d.source_span(Span::new(offset, offset + part_len), self.source));
            }
            offset += part_len + 1; // +1 for the consumed '\n'
        }
        d.concat(&doc_parts)
    }

    /// Whether this expression type qualifies for softline wrapping at
    /// `${`/`}` boundaries. Matches Prettier's qualifying type list
    /// (`printTemplateExpression`, `print/template-literal.js`).
    ///
    /// Qualifying types: simple expressions with no inherent block structure.
    /// Softline wrapping lets the `${}` group break when the line exceeds width.
    ///
    /// Non-qualifying types (CallExpression, ArrowFunctionExpression,
    /// TemplateLiteral, etc.): have internal break points or their own
    /// visual formatting. `${}` hugs while the expression breaks internally.
    ///
    /// ⚠️ `has_comment_on_page` is named for its **axis**, not for a collect: the kind list
    /// below decides this layout only for an interpolation holding NO comment, so the
    /// question is whether one OCCUPIES the page here — an owned (glued) comment included,
    /// which no emitter's collect reports. See `docs/comments.md` §The three axes.
    fn is_template_softline_expression(
        view: AstView<'_>,
        expr: &Expression,
        has_comment_on_page: bool,
    ) -> bool {
        if has_comment_on_page {
            return true;
        }
        // Matches Prettier's qualifying types (`printTemplateExpression`, `print/template-literal.js`):
        // Identifier, `isMemberExpression(stripChainElementWrappers(node))`,
        // ConditionalExpression, SequenceExpression, isBinaryCastExpression
        // (TSAsExpression, TSSatisfiesExpression), isBinaryish (BinaryExpression —
        // folds &&, ||, ?? here). Other node kinds are non-qualifying: they either
        // hug at ${/} and break internally, or (now that the softline wrap is gated
        // on `interpolation_has_newline`) stay atomized inline, exactly as prettier
        // renders them.
        //
        // Applying prettier's `stripChainElementWrappers` (here just the non-null
        // peel — see `strip_non_null_wrappers`) before the member test makes
        // `obj.a.b!` qualify like the bare `obj.a.b`, breaking at ${/} rather than
        // mid-chain. Member-only: `foo()!` / `x!` stay non-qualifying, and
        // `(obj.a as T)` already qualifies via TSAsExpression below.
        matches!(
            strip_non_null_wrappers(view, expr).kind,
            ExpressionKind::MemberExpression(_)
        ) || matches!(
            expr.kind,
            ExpressionKind::Identifier(_)
                | ExpressionKind::ConditionalExpression(_)
                | ExpressionKind::BinaryExpression(_)
                | ExpressionKind::SequenceExpression(_)
                | ExpressionKind::TSAsExpression(_)
                | ExpressionKind::TSSatisfiesExpression(_)
        )
    }

    /// Build the comments-plus-expression doc for one `${…}` interpolation, and report
    /// whether the LEADING run ends a line unconditionally.
    ///
    /// The leading run goes through the shared leading-comment emitter
    /// ([`Printer::push_leading_comment_run`]), so this gap answers the placement question
    /// the way every other leading-comment site does: a comment the author **glued** to what
    /// follows leads it inline (`` `${/* c */ x}` ``), one the author gave its **own line**
    /// keeps that line, and a `//` always breaks. Both authorings are fixed points, which is
    /// what the *type*-side spelling of this same gap already guaranteed
    /// (conformance_prettier_ts_comments.md §A template-literal interpolation is
    /// authoring-dependent) — keying the expression side's separator on the comment's
    /// KIND alone would give every block a space, collapsing an own-line block onto the value's
    /// line and reflowing a break the author wrote. That is the hand-rolled `is_block` split
    /// `docs/comments.md` §Leading comments exists to prevent, and it is also what made an
    /// own-line block DIRECTIVE inert here, since the floor reads only a directive alone on
    /// its line.
    ///
    /// The returned flag is why the emitter is asked rather than re-derived: tsv has no
    /// `propagateBreaks`, so a hardline buried in the run is invisible to the `${…}` group
    /// that has to open for it.
    ///
    /// Trailing comments keep their own loop: the first glues onto the value's line, each
    /// later one follows a space — or a break, behind a `//` — and the LAST one takes no
    /// break after it, since the closing `}`'s own break ends its line.
    ///
    /// `closer_breaks` says the interpolation wraps its value in `${`/`}` breaks when it
    /// breaks, so its closer is a line end a run the value defers to its end can take.
    fn build_template_comments_and_expr_doc(
        &self,
        leading_comments: &[&crate::ast::Comment],
        expr_doc: DocId,
        trailing_comments: &[&crate::ast::Comment],
        expr_start: u32,
        closer_breaks: bool,
    ) -> (DocId, bool) {
        let d = self.d();
        let mut parts = DocBuf::new();

        // Leading comments
        let forces_break = self.push_leading_comment_run(
            &mut parts,
            leading_comments.iter().copied(),
            expr_start,
            crate::printer::comments::LeadingGlue::Adjacent,
        );

        // Expression
        parts.push(expr_doc);

        // A run the value DEFERS to its own end (a stripped pair's interior comment, a hugged
        // arrow's body) flushes at the interpolation's own line end, as the host prints a run
        // written after the value: an own-line comment glues onto the value's line, and a
        // `//` ends it. Left to the closer's break instead, it rides past the comments
        // written after the value, which print inline here, and welds onto the last one's
        // line (`a || b // d // c`, one comment lost) — or, alone, keeps an own-line break
        // the next pass reads as a glued comment. With no written run the embed end's break
        // is the closer's, one level out — which needs the closer to BE a break: a value the
        // interpolation hugs (`closer_breaks` false) breaks inside itself to flush the run
        // instead, as with no comment after it.
        if (closer_breaks || !trailing_comments.is_empty()) && d.holds_line_suffix(expr_doc) {
            let pending = d.pending_run_at_end(expr_doc, self.source);
            parts.push(d.embed_end(pending, trailing_comments.is_empty()).doc());
        }

        // Trailing comments: the separator goes BEFORE each one — a space, or a break after
        // a `//`, which nothing can follow on its line. The last takes none after it: the
        // closing `}`'s own break ends its line.
        let mut after_line_comment = false;
        for comment in trailing_comments {
            parts.push(if after_line_comment {
                d.hardline()
            } else {
                d.text(" ")
            });
            parts.push(self.build_comment_doc(comment));
            after_line_comment = !comment.is_block;
        }

        (d.concat(&parts), forces_break)
    }

    /// Build a Doc for a tagged template expression
    pub(super) fn build_tagged_template_doc(
        &self,
        tagged: &crate::ast::TaggedTemplateExpression,
        span: Span,
    ) -> DocId {
        let tag = self.view.expr(tagged.tag);
        let d = self.d();

        // Two tag positions print a required pair that keeps BOTH its gaps inside it: a
        // function/arrow tag — the template half of prettier's IIFE-callee-or-tag rule
        // (`paren_pair_keeps_leading_run` feeding its `printCommentsForFunction`) — and a
        // sealed optional chain, where the pair is what stops the chain. ⚠️ ONE variable
        // answers it: a `trailing_gap` this doc does not emit is a DROPPED comment, which
        // is exactly what a tag-kind test paired with a position-keyed gap produced. The
        // pair must be the author's own for a trailing gap to exist at all
        // (`paren_shell_close_after`).
        let pair_open = tag_paren_leading_start(self.view, tagged, span);
        let trailing_gap = self.owned_pair_printed_trailing_gap(tag, pair_open.is_some());
        // Every window downstream — the type-argument gap, the tag→`` ` `` gap — opens
        // PAST the pair's `)`, so a comment this doc emitted inside the parens is not
        // emitted a second time outside them.
        let tag_gap_start = Printer::gap_start_after_owned_pair(tag.span().end, trailing_gap);
        // A pair the PRINTER emits around the tag opens the tag→`` ` `` gap (and the
        // type-argument gap) at the tag's printed end ([`Printer::required_pair_gap_start`]),
        // so a comment written last in a stripped shell down the tag's right edge prints
        // ahead of the comments written after that shell; the arm below claims the region from
        // the tag's own doc. Not for a FROZEN tag, whose slice prints its shells verbatim, nor
        // a sealed chain, whose pair prints its interior itself.
        let tag_gap_start =
            if pair_open.is_none() && !matches!(tag.kind, ExpressionKind::TSNonNullExpression(_)) {
                self.required_pair_gap_start(tag, || {
                    self.needs_parens(tag, ParenContext::TaggedTemplateTag)
                        && self
                            .left_spine_operand_frozen_span(span.start, tag)
                            .is_none()
                })
            } else {
                tag_gap_start
            };

        let outer_tag_end = self.template_tag_end.replace(Some(tag.span().end));
        let tag_doc = if let Some(pair_open) = pair_open {
            // The tag has one rendering, so every arm takes the same body.
            let inner = self.with_claimed_right_spine_run(
                trailing_gap.map_or_else(|| tag.span().end, |(start, _)| start),
                tag.span().end,
                || self.build_expression_doc(tag),
            );
            self.build_owned_required_pair_doc(
                (pair_open, tag.span().start),
                trailing_gap,
                inner,
                ")",
            )
        } else {
            // Wrap tag in parens if needed (e.g., ternary: `(a ? b : c)`template``, or an
            // optional chain: `` (a?.b)`x` `` — a chain can't be a tag per spec). A
            // non-null assertion that seals a parenthesized chain (`` (a?.b)!`x` ``) keeps
            // the parens via the sealed-base rendering. This must happen BEFORE adding
            // removed-paren comments so comments stay outside.
            // The TAG's own erased-paren freeze — the region this arm's
            // `prepend_removed_paren_comments` below already emits
            // ([`Printer::build_left_spine_operand_doc`]).
            // A comment in a shell below a pair the tag's left spine prints leads the
            // whole tagged template (`Printer::left_spine_run_claim`).
            let claim = self.left_spine_run_claim(span, span.start, tag, || {
                self.needs_parens(tag, ParenContext::TaggedTemplateTag)
            });
            self.with_claimed_right_spine_run(tag_gap_start, tag.span().end, || {
                self.with_left_spine_claim(claim, || {
                    let tag_doc = self.build_left_spine_operand_doc(
                        span.start,
                        tag,
                        FrozenOperandPair::position(ParenContext::TaggedTemplateTag),
                        || {
                            if let Some(sealed) = self.build_sealed_non_null_paren_doc(tag) {
                                sealed
                            } else if self.needs_parens(tag, ParenContext::TaggedTemplateTag)
                                || tagged.type_arguments.as_ref().is_some_and(|_| {
                                    self.instantiation_keeps_pair(tag, SecondTypeArgs::Expression)
                                })
                            {
                                d.parens(self.build_expression_doc(tag))
                            } else {
                                self.build_expression_doc(tag)
                            }
                        },
                    );
                    // Check for comments between removed parentheses and tag
                    // e.g., (/* comment */ tag)`template` has span.start at '(' and tag.span.start at 'tag'
                    self.prepend_removed_paren_comments(span, span.start, tag.span().start, tag_doc)
                })
            })
        };
        self.template_tag_end.set(outer_tag_end);

        let mut parts: DocBuf = smallvec![tag_doc];
        if let Some(type_args) = &tagged.type_arguments {
            // Preserve comments between tag and type args: `fn/* c */ <string>`template``
            let ta_start = type_args.span.start;
            if let Some(doc) = self.build_name_to_type_params_comments_opt(
                tag_gap_start,
                ta_start,
                CommentSpacing::Trailing,
            ) {
                parts.push(doc);
            }
            parts.push(self.build_type_parameter_instantiation_doc(type_args));
        }

        // Emit comments between tag (or type_args) and template literal
        // e.g., `foo /* c */ \`x\`` or `foo\n// c\n\`x\``
        let comment_start = tagged
            .type_arguments
            .as_ref()
            .map_or(tag_gap_start, |ta| ta.span.end);
        let comment_end = tagged.quasi_span.start;
        let gap_comments: CommentVec<'_> = self
            .comments_to_emit_between(comment_start, comment_end)
            .collect();
        if !gap_comments.is_empty() {
            let mut prev_end = comment_start;
            let mut ends_with_hardline = false;
            for comment in &gap_comments {
                if comment.is_block {
                    let on_own_line = self.has_newline_between(prev_end, comment.span.start);
                    if on_own_line || ends_with_hardline {
                        parts.push(d.hardline());
                        parts.push(self.build_comment_doc(comment));
                        // Check if there's a newline after this block comment
                        ends_with_hardline =
                            self.has_newline_between(comment.span.end, comment_end);
                    } else {
                        parts.push(d.text(" "));
                        parts.push(self.build_comment_doc(comment));
                        ends_with_hardline = false;
                    }
                } else {
                    // Line comment: hardline or space before, always hardline after
                    let on_own_line = self.has_newline_between(prev_end, comment.span.start);
                    if on_own_line || ends_with_hardline {
                        parts.push(d.hardline());
                    } else {
                        parts.push(d.text(" "));
                    }
                    parts.push(self.build_comment_doc(comment));
                    ends_with_hardline = true;
                }
                prev_end = comment.span.end;
            }
            if ends_with_hardline {
                parts.push(d.hardline());
            } else {
                parts.push(d.text(" "));
            }
        }

        parts.push(self.build_template_literal_doc(&tagged.quasi, tagged.quasi_span));
        d.concat(&parts)
    }
}
