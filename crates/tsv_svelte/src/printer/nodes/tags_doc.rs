// Doc builders for Svelte template tags
//
// {@html}, {@const}, {@debug}, {@render} and the {const}/{let} declaration tags — tag
// layout, the {@const} initializer break rules, and the declaration tag's own terminator.

use crate::ast;
use crate::printer::{CommentRun, HeadExpr, HeadLayout, Printer};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::fluid_after_operator;
use tsv_lang::doc::arena::{DocArena, DocId};
use tsv_lang::source_scan::TriviaProfile;
use tsv_ts::__private::AssignmentLayout;
use tsv_ts::ast::Expression;

// Opening-tag literals whose `.len()` locates the embedded expression past the
// tag; sharing the literal keeps the emitted text and the scan offset in sync.
const HTML_TAG_OPEN: &str = "{@html ";
const RENDER_TAG_OPEN: &str = "{@render ";
// No trailing space — the space (when content follows) is emitted separately,
// and the `.len()` derives the offset past the keyword for comment scanning.
const DEBUG_TAG_OPEN: &str = "{@debug";
/// [`DEBUG_TAG_OPEN`] as the head assembler wants it — carrying the separating space every
/// other tag's opening literal carries. The space-less spelling above stays, because it also
/// **measures** the keyword (`{@debug}` with no identifiers is a valid tag), and
/// [`Printer::head_open_doc`] trims this one back for a head whose content opens on its own
/// line.
const DEBUG_TAG_OPEN_SPACED: &str = "{@debug ";
const AT_CONST_TAG_OPEN: &str = "{@const ";

/// A `{@const}` init's doc in its two halves: the value with its leading run, and the
/// trailing run up to the tag's `}` (led by the value's embed end, when it has one).
///
/// Split because the fluid layout places them on different sides of its conditional indent
/// (`Printer::build_assignment_tag_doc`); every other layout prints them back to back.
struct ConstInitDocs {
    value: DocId,
    trailing: DocBuf,
}

impl ConstInitDocs {
    /// The two halves back to back, for a layout that indents them together or not at all.
    fn joined(&self, d: &DocArena) -> DocId {
        if self.trailing.is_empty() {
            self.value
        } else {
            let mut parts = DocBuf::with_capacity(1 + self.trailing.len());
            parts.push(self.value);
            parts.extend(self.trailing.iter().copied());
            d.concat(&parts)
        }
    }
}

impl<'a> Printer<'a> {
    /// Build a doc for {@html expr}
    ///
    /// An assignment's clarity parens (`{@html (a = b)}`) are applied inside
    /// [`Printer::build_expression_with_comments_doc`], so they land inside a frozen head's
    /// break rather than around it.
    pub(super) fn build_html_tag_doc(&self, tag: &ast::HtmlTag) -> DocId {
        // Build expression doc with surrounding comments
        // Span range: after "{@html " to before "}"
        let head = self.build_expression_with_comments_doc(
            self.view.expr(tag.expression),
            tag.span.start + HTML_TAG_OPEN.len() as u32,
            tag.span.end - 1,
        );

        self.build_prefixed_head_doc(HTML_TAG_OPEN, head, self.d().text("}"))
    }

    /// Build a doc for {@const declaration}
    pub(super) fn build_const_tag_doc(&self, tag: &ast::ConstTag) -> DocId {
        self.build_assignment_tag_doc(
            AT_CONST_TAG_OPEN,
            self.view.expr(tag.id),
            self.view.expr(tag.init),
            tag.span,
        )
    }

    /// Build a doc for `{const …}` / `{let …}` — the body is a TS variable
    /// declaration, so the layout (declarator breaking, long-init break-after-`=`,
    /// interior comments) is delegated to `tsv_ts`. The `}` terminates the tag, so the
    /// trailing `;` is dropped — except for a bare single declarator (`{let a}` →
    /// `{let a;}`), which prettier keeps.
    ///
    /// **The tag owns the terminator gap**, the way every other tag owns its closer gap:
    /// Svelte admits only whitespace and an optional `;` between the declaration and the
    /// `}` (`parse_declaration_tag`), so a comment the author wrote after the last
    /// declarator is INSIDE the declaration and the `;` is the only thing that can stand
    /// between it and the `}`. `tsv_ts`'s own terminator emitter answers the STATEMENT
    /// question — a same-line block trails *after* the `;`, a `//` rides a `line_suffix`
    /// — and both of those are fatal here: the first prints a comment where Svelte's
    /// parser (and prettier's own next pass) rejects it, the second floats the comment
    /// past the `}` into rendered page text. So the gap is emitted here instead, through
    /// the same [`Printer::trailing_comment_docs`] every sibling tag uses, and the `;`
    /// goes after it. Cataloged as
    /// [declaration_terminator_comment](../../../../../tests/fixtures/svelte/tags/declaration/declaration_terminator_comment_prettier_divergence/).
    pub(super) fn build_declaration_tag_doc(&self, tag: &ast::DeclarationTag) -> DocId {
        let d = self.d();
        let decl = &tag.declaration;
        // The gap is named by `tsv_ts`, not spelled here: it is the same range the statement
        // path claims, and the two claimants must agree on it exactly.
        let gap = tsv_ts::__private::declaration_terminator_gap(self.view, decl);
        // `closer_owns_break` is false: this run is emitted at the tag's own level, outside
        // whatever `indent(…)` the declarator list built, so a `//`'s own `hardline` is
        // already the break the `;}` needs.
        let inner = tsv_ts::__private::build_variable_declaration_doc(
            d,
            decl,
            &self.ts_inputs(),
            self.embed,
        );
        // The declaration is the island's value: a run it defers to its own end flushes
        // ahead of the gap's run, as the gap's own comment would print there.
        let trailing = self.value_trailing_docs(inner, decl.span, gap.start, gap.end, false);
        // A lone declarator with no initializer keeps its `;` (prettier's rule). A comment
        // the declaration ENDS on forces one back on at every other shape — it is the
        // comment's own terminator, and without it the comment abuts the `}`, which Svelte
        // rejects. Three things end it on one: a comment in the gap; one the value prints
        // inline at its own end (a same-line block from a stripped pair,
        // `{let r = a || b /* c */;}`); and a run the value defers to the embed end, which
        // only the render settles — a hugged arrow's run reaches it only while its call
        // stays flat — so that `;` is keyed on whether the embed end flushed.
        let bare_declarator = decl.declarations.len() == 1
            && self.view.declarators(decl.declarations)[0].init.is_none();
        let semicolon = if bare_declarator
            || trailing.gap_run
            || !self.gap_known_comment_free(decl.span.start, decl.span.end)
                && d.may_end_on_comment_text(inner, self.source)
        {
            Some(d.text(";"))
        } else {
            trailing
                .embed_end
                .map(|end| d.if_break_with_id(d.text(";"), d.empty(), end))
        };
        let mut parts = DocBuf::new();
        parts.push(d.text("{"));
        parts.push(inner);
        parts.extend(trailing.docs);
        parts.extend(semicolon);
        parts.push(d.text("}"));
        d.concat(&parts)
    }

    /// The `{@const}` tag's assignment layout. (`{const}` / `{let}` print through `tsv_ts`'s
    /// own declarator instead — [`Self::build_declaration_tag_doc`].)
    ///
    /// Prettier formats these as an AssignmentExpression, using its assignment
    /// layout to decide whether to break at `=`. Layouts:
    /// - a curried chain stacked under a gap comment: `tsv_ts` builds the whole ` = …`
    ///   side (`tsv_ts::__private::build_stacked_curried_chain_rhs_doc`)
    /// - break-after-operator: `{… id =\n\tinit}` (group with line at `=`)
    /// - a chain whose heads force the break: `{… id =\n\tinit}` (mandatory)
    /// - break-lhs: a complex destructuring target breaks, `= init` stays on its last line
    /// - never-break-after-operator: `{… id = init}` (keep together)
    /// - fluid: `{… id = init}` or `{… id =\n\tinit}` (marker group)
    fn build_assignment_tag_doc(
        &self,
        prefix: &'static str,
        id: &Expression,
        init: &Expression,
        span: Span,
    ) -> DocId {
        let d = self.d();
        // Comment-aware: a destructure id can carry comments inside
        // (`{@const { b = /* c */ 1 } = expr}`); the comment-less builder
        // silently dropped them.
        let id_doc = self.build_ts_expression_doc(id);

        // Both questions below scan the `=` gap forward from the binding, so they anchor past
        // its `: T` — which `id_doc` has already printed, and which the bare span excludes.
        let binding_end = tsv_ts::__private::pattern_binding_end(self.view, id);

        // The layout verdict is taken BEFORE the init is built, because it is also the
        // [`Printer::trailing_comment_docs`] `closer_owns_break` answer: only the
        // break-after-operator arm below puts the init inside an `indent(…)` with `}`
        // outside it, so only there must a run-final `//`'s break be emitted one level out.
        // Every other arm leaves the trailing run on the tag's own column — the fluid arm by
        // placing it outside its conditional indent — where the comment's own `hardline` is
        // already the break the `}` needs.
        // To the init's PRINTED start ([`Printer::head_gap_end`]): a comment in a stripped
        // left-spine shell (`{@const y = ( // c⏎a).b}`) is hoisted ahead of the init and hangs
        // the value exactly as one written before it does.
        let gap_end = self.head_gap_end(init);
        // The layout is the assignment printer's own choice (prettier's `chooseLayout`,
        // asked of this target and value), so the tag cannot drift from it. A curried chain
        // is the exception, answered by the chain arms below as a `<script>` declarator
        // answers it: the layout question reads a chain whose heads force the break as
        // break-after-operator, which would take that break ahead of the arm that stacks the
        // heads under it.
        let layout = (!tsv_ts::__private::is_curried_arrow_chain(self.view, init)).then(|| {
            tsv_ts::__private::host_assignment_layout(
                d,
                id,
                init,
                id_doc,
                &self.ts_inputs(),
                self.embed,
            )
        });
        let break_after_op = layout == Some(AssignmentLayout::BreakAfterOperator)
            || self.gap_comment_hangs_value(binding_end, gap_end);
        // An own-line directive anywhere in the binding→value gap freezes the whole value.
        // The window is the whole gap rather than the part past the `=`, because this tag has
        // no separate before-`=` emitter — `leading_comment_docs` prints every comment in it
        // directly above the value, and the directive that freezes a value is the one printed
        // above it.
        let frozen = self.honored_directive_in_gap(binding_end, init.span().start);
        let close = d.text("}");

        // A curried chain takes the `<script>` declarator's layout, and so does the comment
        // run in its `=`→value gap: a comment is not a layout instruction. Where the gap
        // stacks the chain under the break it forces — a `//` on the `=` line, an indentable
        // block leading the value — `tsv_ts` builds the whole ` = …` side through the
        // declarator's own arms, the run included, and this tag prints none of it. Its
        // trailing run goes inside the value's indent with the `}` one level out, so a
        // run-final `//` breaks for the `}` at the tag's column (`closer_owns_break`).
        let operator_pos = self.assignment_operator_pos(binding_end);
        if !frozen
            && let Some(rhs) = tsv_ts::__private::build_stacked_curried_chain_rhs_doc(
                d,
                init,
                &self.ts_inputs(),
                self.embed,
                operator_pos,
                |value| {
                    let trailing = self.value_trailing_docs(
                        value,
                        init.span(),
                        init.span().end,
                        span.end - 1,
                        true,
                    );
                    d.concat(&trailing.docs)
                },
            )
        {
            return d.concat(&[d.text(prefix), id_doc, rhs, close]);
        }

        // A block run the author broke AFTER (`{@const v = /* c */⏎value}`) takes the
        // `<script>` declarator's broke-after arm: it collapses onto the `=` line when the
        // value fits behind it and keeps its own line when it does not. Read as a hang by
        // `gap_comment_hangs_value` alone, it broke after the `=` at every width. The arm
        // prints the run, so the value is built with none of it — only what it owns — and
        // the value sits inside the arm's indent with the `}` one level out.
        if !frozen
            && let Some(rhs) = tsv_ts::__private::build_broke_after_operator_rhs_doc(
                d,
                init,
                &self.ts_inputs(),
                self.embed,
                operator_pos,
                || {
                    let init_start = init.span().start;
                    self.build_const_init_doc(init, init_start, span.end - 1, false, true, None)
                        .joined(d)
                },
            )
        {
            return d.concat(&[d.text(prefix), id_doc, rhs, close]);
        }

        // Every other curried chain owns its break-after-`=` itself
        // (`tsv_ts::__private::build_assignment_value_expression_doc`), and heads that force the
        // break take it after the `=`, mandatorily, and stack under it. The chain is handed the gap
        // wherever the value owns that break: a comment-free gap, or a run of single-line blocks,
        // which the chain prints behind the break, leading the first head — whether the chain owns
        // that break or its heads force it, as in a `<script>`. The run the author gave a line of
        // its own, and a preserved multi-line block, are placed by this tag instead (above the
        // value, or glued ahead of it on the `=` line), and the chain stands where that placement
        // puts it, in its default shape — prettier's form for both.
        let mut gap_comments = self
            .comments_on_page_between(binding_end, gap_end)
            .peekable();
        let chain_takes_gap = gap_comments.peek().is_none()
            || tsv_ts::__private::is_curried_arrow_chain(self.view, init)
                && !gap_comments.any(|c| c.is_block && c.multiline);
        let value_gap_start =
            (!break_after_op && !frozen && chain_takes_gap).then_some(binding_end);
        let chain_breaks_after_op = value_gap_start.is_some()
            && tsv_ts::__private::curried_chain_breaks_after_operator(self.view, init);

        // Build init with LayoutMode::Standalone so a ROOT binary init is NOT forced onto
        // ContinuationIndent by the embedded-root question. The init is an assignment
        // value, so `build_assignment_value_expression_doc`'s mark answers it flat and the
        // assignment layout handles the indentation; ContinuationIndent would stack on top.
        let init_docs = self.build_const_init_doc(
            init,
            binding_end, // scan from after the binding so a comment between `=` and init survives
            span.end - 1, // before "}"
            frozen,
            // Both arms put the init inside an `indent(…)` with the `}` outside it.
            break_after_op || chain_breaks_after_op,
            value_gap_start,
        );

        // Choose layout matching prettier's assignment layout selection.
        if break_after_op {
            // Binary expressions, conditional with binary test, etc.
            // Break-after-operator: group with line at "=" so the doc printer
            // can break when the flat form exceeds print width. A break-after-operator
            // RHS breaks after `=` even when it has a forced internal break (e.g. a
            // conditional whose binary test carries a trailing line comment), matching
            // prettier and our own TS assignment printer.
            // Prettier ref: `shouldBreakAfterOperator` (assignment.js)
            let rhs = d.concat(&[d.line(), init_docs.joined(d)]);
            let rhs_indented = d.indent(rhs);
            let assignment = d.group(d.concat(&[d.text(" ="), rhs_indented, close]));

            d.concat(&[d.text(prefix), id_doc, assignment])
        } else if chain_breaks_after_op {
            d.concat(&[
                d.text(prefix),
                id_doc,
                d.text(" ="),
                d.indent_hardline(init_docs.joined(d)),
                close,
            ])
        } else if layout == Some(AssignmentLayout::BreakLhs) {
            // A complex destructuring target breaks and the value stays on the `=` line —
            // the assignment printer's own shape, the target's group stripped so it breaks
            // with this one rather than answering its own fit.
            // Prettier ref: `chooseLayout`'s "break-lhs" (assignment.js)
            d.concat(&[
                d.text(prefix),
                d.group(d.concat(&[
                    d.unwrap_group(id_doc),
                    d.text(" = "),
                    d.group(init_docs.joined(d)),
                ])),
                close,
            ])
        } else if layout == Some(AssignmentLayout::NeverBreakAfterOperator) {
            // A value the layout never breaks after the `=` for (a template literal): keep
            // "= init" together, the init's own breaks handle formatting.
            d.concat(&[
                d.text(prefix),
                id_doc,
                d.text(" = "),
                init_docs.joined(d),
                close,
            ])
        } else {
            // Fluid layout: break at `=` only when the line up to the value's first break point
            // exceeds print width. Uses indentIfBreak so the RHS is evaluated independently —
            // e.g., a ternary with identifier test stays on the same line as `=` while its
            // branches break below.
            // Prettier ref: `chooseLayout`'s "fluid" layout (assignment.js).
            //
            // A value with forced breaks of its own (an object the author expanded) takes this
            // layout too, as it does in `<script>`: the marker measures the `=` line up to the
            // value's first break, so a head that overflows there breaks after the `=` however
            // the value is spelled. Kept together instead, the expanded spelling would print
            // its overflowing head on the `=` line where the collapsed one breaks after the
            // `=`, and since breaking the collapsed object expands it, the two would never
            // settle on one form.
            //
            // The trailing run sits OUTSIDE the conditional indent: a run-final `//` ends the
            // init with the `hardline` the tag's `}` reuses, and inside `indent_if_break` that
            // break would follow the marker and indent the `}` whenever the `=` broke. Outside
            // it the comment still rides the value's last line (it opens with a space, not a
            // break) and the `}` lands on the tag's own column in both modes — so the run is
            // built with `closer_owns_break` false, the dedent a conditional indent could not
            // undo in its flat mode.
            d.concat(&[
                d.text(prefix),
                id_doc,
                d.text(" ="),
                fluid_after_operator(d, init_docs.value),
                d.concat(&init_docs.trailing),
                close,
            ])
        }
    }

    /// Whether a comment in the binding→value gap hangs the value — prettier's
    /// `hasLeadingOwnLineComment` (`hasNewline` at the comment's END, the same shape
    /// `tsv_ts`'s object-property gap asks), which forces break-after-operator so the
    /// comment and the value indent together under the `=`.
    ///
    /// A comment the author did not glue to the value cannot ride on the operator's line:
    /// a `//` would swallow what follows, and an own-line block pulled flush against the
    /// `=` loses the line the author gave it — which for an honored directive makes the
    /// placement inert, so the freeze would die on the second pass. `tsv_ts`'s assignment
    /// printer states the same rule for `<script>` code; this is the `{@const}` tag's copy
    /// of it, and without it an object or array value took the fluid layout and glued the
    /// run to `=`, diverging from prettier for a plain comment too.
    ///
    /// **on page**, not to-emit: hanging the value is a LAYOUT decision, and a block glued
    /// to the value is *owned* by it — emitted from inside the value's own doc, so an
    /// emit-keyed scan never sees it and the gate went blind to exactly the comments that
    /// sit closest to the value. That blindness is what let `{@const b = /**⏎ * c⏎ */ x}`
    /// stay inline where `<script>`'s `const b = …` hung it, on the same input.
    ///
    /// An **indentable** block hangs even when glued (its reprint is hard lines); a
    /// preserved multi-line block glued to the value does not (see
    /// [`tsv_lang::is_indentable_block`]) — the shared rule, so the two hosts cannot
    /// answer it differently.
    fn gap_comment_hangs_value(&self, gap_start: u32, value_start: u32) -> bool {
        self.comments_on_page_between(gap_start, value_start)
            .any(|c| {
                !c.is_block
                    || tsv_lang::is_indentable_block(self.source, c)
                    || tsv_lang::source_scan::has_newline_after_position(self.source, c.span.end)
            })
    }

    /// Build init expression doc for @const with assignment-appropriate config.
    ///
    /// Like `build_expression_with_comments_doc` but **without** its
    /// `mode: LayoutMode::Embedded` — inheriting the host's Standalone mode is what keeps
    /// the expression-root entry (`build_root_expression_doc`, which reads
    /// `EmbedContext::is_embedded()`) from forcing ContinuationIndent on a ROOT binary
    /// init. Left Standalone, the init's own assignment-value mark answers it flat; the
    /// @const assignment layout handles indentation, and ContinuationIndent would stack on
    /// top of it.
    ///
    /// `frozen` is the caller's value-head freeze verdict (`build_assignment_tag_doc` states
    /// the window).
    ///
    /// `value_gap_start` is the caller's other layout verdict, which only a curried chain
    /// reads (`tsv_ts::__private::build_assignment_value_expression_doc`): `Some` hands the chain
    /// the binding→value gap, so the gap's comments are the value's to print and this builder
    /// prints none of them.
    ///
    /// `closer_owns_break` is the caller's layout verdict, forwarded to
    /// [`Printer::trailing_comment_docs`] — the init is inside an `indent(…)` with the tag's
    /// `}` outside it in exactly one of `build_assignment_tag_doc`'s layouts, and this
    /// builder runs before that choice is applied, so it cannot answer the question itself.
    ///
    /// Returns the value and its trailing run apart ([`ConstInitDocs`]): the fluid layout
    /// places the run outside its conditional indent.
    fn build_const_init_doc(
        &self,
        expr: &Expression,
        span_start: u32,
        span_end: u32,
        frozen: bool,
        closer_owns_break: bool,
        value_gap_start: Option<u32>,
    ) -> ConstInitDocs {
        let expr_start = expr.span().start;
        let expr_end = expr.span().end;

        let leading_docs = if value_gap_start.is_some() {
            DocBuf::new()
        } else {
            self.leading_comment_docs(span_start, expr_start)
        };

        // No clarity parens (`wrap_value_clarity_parens`, which this site deliberately does
        // not call): here the paren is fully redundant and prettier drops it (`{@const a = (b = c)}` →
        // `{@const a = b = c}`), so the frozen arm drops it too — consistent with this
        // site's own unfrozen normalization, which is what the freeze must not contradict.
        // Built under the host's own embed: its `mode` stays Standalone, so the
        // embedded-root question does not fire and a root binary takes whatever its own
        // position says rather than ContinuationIndent.
        let expr_doc = self.build_assignment_value_doc(expr, frozen, self.embed, value_gap_start);

        // The run's last comment supplies the break the tag's `}` reuses —
        // `build_assignment_tag_doc` places that `}` in all three of its layouts, and
        // `closer_owns_break` says which of them indented the init out from under it.
        let trailing =
            self.value_trailing_docs(expr_doc, expr.span(), expr_end, span_end, closer_owns_break);

        ConstInitDocs {
            value: self.concat_with_surrounding_comments(leading_docs, expr_doc, DocBuf::new()),
            trailing: trailing.docs,
        }
    }

    /// The byte offset of the `{@const}` declarator's `=`: the first byte past the binding
    /// that is not whitespace. Svelte crosses the binding→`=` gap with `allow_whitespace`
    /// alone, and the parser reads the declarator the same way (`parse_declarator`): the
    /// binding is bounded to a name or a matched bracket plus its annotation, and the `=` must
    /// be the next non-whitespace byte, so a successful parse leaves nothing else — no
    /// comment, no paren shell, no member tail — between them.
    fn assignment_operator_pos(&self, binding_end: u32) -> u32 {
        let rest = &self.source[binding_end as usize..];
        let pos =
            binding_end + (rest.len() - tsv_lang::trim_start_js_whitespace(rest).len()) as u32;
        debug_assert_eq!(self.source.as_bytes().get(pos as usize), Some(&b'='));
        pos
    }

    /// Build a doc for {@debug vars}
    ///
    /// Unlike Prettier (which strips them), tsv preserves embedded TS comments —
    /// a cataloged divergence (`tags/debug/debug_comment_prettier_divergence`).
    /// Comments are looked up from `Root.comments` by span and interleaved with
    /// the identifiers, matching the (former) buffer printer's placement.
    ///
    /// This uses the **in-source** axis (`comments_in_source_between`), not the
    /// to-emit one: the identifiers are emitted as raw source spans
    /// (`d.source_span`), not through the ownership-aware expression printer, so
    /// this builder is the sole positional emitter of *every* comment in its
    /// content — including a block comment glued to an identifier
    /// (`{@debug /* c */ a}`), which the parser marks `owned_by_node` and the
    /// to-emit axis would skip, dropping it.
    ///
    /// Between two identifiers the gap is split at the separator comma (located
    /// trivia-aware via `find_top_level_delim`): a comment before the comma trails
    /// the previous identifier, one after it leads the next. Without the split a
    /// pre-comma comment (`{@debug x /* c */, y}`) falls through both
    /// per-identifier buckets and is dropped.
    pub(super) fn build_debug_tag_doc(&self, tag: &ast::DebugTag) -> DocId {
        let identifiers: Vec<&Expression> = self
            .view
            .expr_list(tag.identifiers)
            .iter()
            .map(|&id| self.view.expr(id))
            .collect();
        let d = self.d();

        // Every gap below is read with `comments_in_source_between` — the **in-source** axis
        // named at each call site rather than filtered out of one collected run, so the
        // axis this builder stands on cannot be mistaken for the to-emit one anywhere in it.
        let tag_end = tag.span.end;
        if tag.identifiers.is_empty()
            && self
                .comments_in_source_between(tag.span.start, tag_end)
                .next()
                .is_none()
        {
            return d.text("{@debug}");
        }

        // Track position as we emit content, starting after the "{@debug" keyword.
        let mut last_end = tag.span.start + DEBUG_TAG_OPEN.len() as u32;

        // The `{@debug`→identifiers head: an own-line directive there freezes the whole
        // identifier **list** — the run from the first identifier to the last, which is
        // what the tag normalizes (`{@debug  a ,  b }` → `{@debug a, b}`). The prefix and
        // the `}` stay parent-owned, as at every other prefixed head.
        //
        // `verbatim_source_doc`, not `build_frozen_node_doc`: this builder is the sole
        // POSITIONAL emitter of every comment in its content (the in-source axis its doc
        // comment above explains), so the head-gap run — an owned glued block included — is
        // already printed below. A second claim inside the slice would double-print it.
        if let (Some(first), Some(last)) = (identifiers.first(), identifiers.last())
            && self.honored_directive_in_gap(last_end, first.span().start)
        {
            let list = Span::new(first.span().start, last.span().end);
            let mut frozen_parts: DocBuf =
                self.leading_comment_docs_in_source(last_end, list.start);
            frozen_parts.push(self.verbatim_source_doc(list));
            // This builder emits its own trailing run, so it answers `ends_with_line_comment`
            // off that one run rather than from a second scan that could disagree with it.
            //
            // `closer_owns_break: true` — `indent_own_line_head` below indents this content, and
            // the freeze is the first of the four things that do, so a run-final `//` must
            // break one level out or the `}` lands at the identifier list's column.
            let (trailing_docs, ends_with_line_comment) = self.trailing_comment_run_docs(
                self.comments_in_source_between(list.end, tag_end),
                true,
            );
            frozen_parts.extend(trailing_docs);
            let doc = self.indent_own_line_head(d.concat(&frozen_parts));
            return self.build_prefixed_head_doc(
                DEBUG_TAG_OPEN_SPACED,
                HeadExpr {
                    doc,
                    layout: HeadLayout::OpensOwnLine,
                    ends_with_line_comment,
                    owes_continuation_indent: false,
                },
                d.text("}"),
            );
        }

        // The shared braced-head layout ([`Printer::head_layout`]), over the
        // keyword→first-identifier gap. Taken before the parts are assembled because
        // `indents_content` is also the dedent the trailing run below owes —
        // `trailing_comment_docs`' `closer_owns_break`, spelled out by hand here since this
        // builder emits its own run.
        let mut layout = identifiers.first().map_or(HeadLayout::Inline, |first| {
            self.head_layout(last_end, first.span().start, false)
        });
        // A `//` in a COMMA gap breaks the list the same way one in the head gap does: the
        // identifiers below it hang one level in and the `}` drops to the tag's column —
        // the geometry every braced head a `//` breaks already has. Only the inline
        // verdict moves; a head-gap run that already hangs the content keeps its layout.
        if !layout.indents_content()
            && let (Some(first), Some(last)) = (identifiers.first(), identifiers.last())
            && self
                .comments_in_source_between(first.span().start, last.span().end)
                .any(|c| !c.is_block)
        {
            layout = HeadLayout::HangsAfterOpen;
        }

        // Content only — the prefix and the `}` are added below, so `hangs` can indent
        // exactly what sits between them (the shape `indent_own_line_head` reaches on the
        // frozen arm above, and `Printer::build_prefixed_head_doc` on every other tag).
        let mut parts = DocBuf::new();

        for (i, id) in identifiers.iter().enumerate() {
            let id_start = id.span().start;
            if i > 0 {
                // Locate the separator comma at bracket depth 0 in the gap between
                // the previous identifier and this one (an identifier is a plain
                // `Identifier` or a JSDoc cast of one, whose span starts at its `(`
                // and whose comment is gap trivia here, so the gap holds only
                // trivia and the one comma). A comment before the comma trails the
                // previous identifier; one after it leads this one. Scanning
                // trivia-aware keeps a `,` inside a comment from mis-anchoring the
                // split. Sound here where the same scan is not on a declarator head:
                // the gap between two identifiers holds only trivia and the comma, so
                // there is no type argument list whose `,` it could read as this one.
                let comma = crate::parser::find_top_level_delim(
                    self.source.as_bytes(),
                    last_end as usize,
                    id_start as usize,
                    b',',
                    TriviaProfile::JS,
                )
                .map_or(id_start, |c| c as u32);

                // The comma with both its gaps: the `bind:` sequence's rule
                // ([`Printer::push_list_separator`]) — a block before the comma trails the
                // previous identifier and a `//` there trails the comma, an all-block run
                // after it leads this identifier inline, and a run holding a `//` is
                // partitioned by the author's line treatment. The spacer is a plain space:
                // the list never width-wraps.
                let before: CommentRun<'_> =
                    self.comments_in_source_between(last_end, comma).collect();
                last_end = comma.saturating_add(1);
                let after: CommentRun<'_> = self
                    .comments_in_source_between(last_end, id_start)
                    .collect();
                self.push_list_separator(
                    &mut parts,
                    &before,
                    comma,
                    &after,
                    id_start,
                    d.text(" "),
                    None,
                );
            } else {
                // Comments after the keyword lead the first identifier.
                parts.extend(self.leading_comment_docs_in_source(last_end, id_start));
            }
            // Not a bare `d.source_span`: a JSDoc-cast entry's span (`(a)`) can
            // hold an interior comment (`(a /* c */)`) that rides out inside the
            // slice and reaches no comment emitter — the ledger is told the
            // range is covered. Still ordinary source-slice semantics (an
            // interior newline breaks the enclosing group).
            parts.push(self.source_span_covering_comments_doc(id.span()));
            last_end = id.span().end;
        }

        // Trailing comments (after the last identifier), through the shared pairing — only
        // the run's LAST comment can supply the break the `}` reuses, so only it takes the
        // dedent. [`Printer::trailing_comment_run_docs`] rather than its lookup-bearing
        // wrapper: this builder stands on the in-source axis its doc comment above explains.
        let (trailing_docs, ends_with_line_comment) = self.trailing_comment_run_docs(
            self.comments_in_source_between(last_end, tag_end),
            layout.indents_content(),
        );
        parts.extend(trailing_docs);

        let content = self.indent_head_content(d.concat(&parts), layout);
        self.build_prefixed_head_doc(
            DEBUG_TAG_OPEN_SPACED,
            HeadExpr {
                doc: content,
                layout,
                ends_with_line_comment,
                owes_continuation_indent: false,
            },
            d.text("}"),
        )
    }

    /// Build a doc for {@render snippet(args)}
    pub(super) fn build_render_tag_doc(&self, tag: &ast::RenderTag) -> DocId {
        // Build expression doc with surrounding comments
        // Span range: after "{@render " to before "}"
        let head = self.build_expression_with_comments_doc(
            self.view.expr(tag.expression),
            tag.span.start + RENDER_TAG_OPEN.len() as u32,
            tag.span.end - 1,
        );

        self.build_prefixed_head_doc(RENDER_TAG_OPEN, head, self.d().text("}"))
    }
}
