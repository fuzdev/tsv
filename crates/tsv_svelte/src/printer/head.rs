// Braced-head content and layout: `HeadExpr`, `HeadLayout`, the value-trailing seam, and the
// fused head-value arm.

use super::{Printer, fuses_source_spans, plain_call_span, plain_path_span};
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::{DocId, GroupId};
use tsv_lang::{EmbedContext, LayoutMode, Span};
use tsv_ts::ast::{Expression, ExpressionKind};

/// A head's content doc plus whether that content **opens on its own line** — the pair every
/// head builder hands back, and the one argument [`Printer::build_prefixed_head_doc`]
/// assembles from.
///
/// **The rationale every head builder shares, stated once here.** The verdict comes back
/// OUT of the builder rather than going in, because it selects the head's whole layout
/// (space-less prefix, no tail hug, already broken) and those parts must never disagree —
/// a hugged one would pull the run flush against the `{`. Threading them as separate values
/// let a caller pass one and forget the other; as one value there is nothing to forget, and
/// a caller that can't supply the flag can't supply a wrong one.
///
/// **Two things open a head's content on its own line, and the layout is the same for both**
/// ([`Printer::head_layout`]):
///
/// - a **freeze** — flush against the `{` a directive sits in a placement the floor calls
///   inert, so the freeze it earned would be gone on the next pass;
/// - an **own-line leading `//`** — the comment leads the head's VALUE, so where the author
///   put it is authoring signal (conformance_prettier.md §Comment Position Philosophy) and
///   pulling it up onto the prefix's line would relocate it.
///
/// The first is why the field existed; the second is the ordinary form the freeze turned
/// out to be a special case of.
///
/// `doc` is the head's content in its **final shape** — an own-line one is already broken onto
/// its own indented lines ([`Printer::indent_own_line_head`]), because the block heads consume
/// it directly rather than through the prefixed-head assembler.
///
/// `ends_with_line_comment` records that the content's last emitted comment was a **line**
/// comment, whose doc ends in a `hardline` that already drops the closing token to the next
/// line. Every consumer that would otherwise supply its own break must skip it, or the two
/// breaks stack into a blank line — the three closer assemblers
/// ([`Printer::build_prefixed_head_doc`], `wrap_in_block_structure`,
/// `build_block_head`) all read it for exactly that. It is set by
/// [`Printer::trailing_comment_docs`] off the run it emits rather than re-derived from
/// source by each consumer, because the builder that *emitted* the run is the one that knows.
///
/// `owes_continuation_indent` is the one field that qualifies `doc`'s final-shape claim, and
/// only for the head whose *caller* chooses the layout ([`Printer::build_expression_content_with_comments`],
/// the unprefixed `{…}`). It says a leading line comment hangs this content one level in
/// ([`HeadLayout::HangsAfterOpen`]) and the builder could not apply the indent
/// itself, because its caller may already supply one: an assembler that block-wraps the
/// content (`wrap_in_block_structure`) has paid the debt, and one that hugs its braces has
/// not. Every builder that owns its own assembly applies the indent in place and returns
/// `false` — the debt is always settled exactly once. `false` for an own-line head, whose
/// [`Printer::indent_own_line_head`] is the same indent one level up.
#[derive(Clone, Copy)]
pub(in crate::printer) struct HeadExpr {
    pub(in crate::printer) doc: DocId,
    pub(in crate::printer) layout: HeadLayout,
    pub(in crate::printer) ends_with_line_comment: bool,
    pub(in crate::printer) owes_continuation_indent: bool,
}

/// An island value's trailing run ([`Printer::value_trailing_docs`]).
pub(in crate::printer) struct ValueTrailing {
    /// The run's docs, led by the embed end when there is one.
    pub(in crate::printer) docs: DocBuf,
    /// The `[from, to)` gap holds a comment: the run prints one after the value.
    pub(in crate::printer) gap_run: bool,
    /// The run's last comment is a `//` ([`HeadExpr::ends_with_line_comment`]).
    pub(in crate::printer) ends_with_line_comment: bool,
    /// The embed end ahead of the run, when the value may defer a run to its end — an
    /// `if_break_with_id` on it breaks exactly when a run flushed there.
    pub(in crate::printer) embed_end: Option<GroupId>,
}

/// How a braced head's content sits between its delimiters — the three states
/// [`Printer::head_layout`] resolves, as one value rather than two bools, because the fourth
/// combination (the opening literal sheds its space but the closer hugs) is not a shape.
///
/// The two hanging arms differ in **one** thing, and deliberately only that: where the run's
/// first comment sits. Everything downstream of it — the content's indent, the dangling
/// closer, the [`Printer::trailing_comment_docs`] `closer_owns_break` answer — is shared, so
/// the two authorings of one head produce the same geometry around a comment in two places.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum HeadLayout {
    /// Nothing in the gap forces a break: the content stays on the head's line and the closer
    /// hugs it (`{@html expr}`).
    Inline,
    /// A `//` the author wrote **after the opening literal**: it keeps that line, the value
    /// hangs one level in, and the closer drops to the head's own column
    /// (`{@html // c⏎\texpr⏎}`).
    HangsAfterOpen,
    /// The content opens on its **own** line — a freeze, or a `//` the author put on its own
    /// line. As `HangsAfterOpen`, plus: the opening literal sheds its trailing space (the
    /// content supplies its own hardline) and the whole run hangs with the value
    /// (`{@html⏎\t// c⏎\texpr⏎}`).
    OpensOwnLine,
}

impl HeadLayout {
    /// Whether the content begins on a line of its own — the opening literal sheds its
    /// trailing space, and an unprefixed `{` needs no separator before the run.
    pub(in crate::printer) const fn opens_own_line(self) -> bool {
        matches!(self, Self::OpensOwnLine)
    }

    /// Whether anything **indents** this content — which is the same question as whether the
    /// closer drops to its own line, and as [`Printer::trailing_comment_docs`]'s
    /// `closer_owns_break`. One accessor so a caller cannot answer the three differently.
    pub(in crate::printer) const fn indents_content(self) -> bool {
        !matches!(self, Self::Inline)
    }
}

impl<'a> Printer<'a> {
    /// A braced head's **value stage**: the frozen slice when the head's gap resolved a
    /// freeze, else the comment-aware TS expression doc built under `embed`.
    ///
    /// Every braced value in this printer asks exactly this question — the tags
    /// (`{@html …}`, `{@render …}`, `{@const … = …}`), the block heads (`{#if …}`,
    /// `{#each …}`, an `{#each}` key), the attribute `={…}` values, the `{expr}` tag, and
    /// the braced attribute heads (`{...rest}`, `{@attach …}`) — after each has resolved
    /// its own freeze verdict ([`Self::honored_directive_in_gap`]) and its own
    /// [`EmbedContext`]. One spelling, because the frozen arm owes the owned-comment claim
    /// ([`Self::build_frozen_node_doc`], docs/comments.md hazard 1) and a site that
    /// re-spells the branch is a site that can forget it.
    ///
    /// What stays with the caller is what genuinely differs per head, and each difference
    /// is load-bearing, so the bodies around this call are deliberately NOT shared:
    ///
    /// - the **`EmbedContext`** — three distinct recipes. The braced heads (block heads
    ///   and prefixed tags alike) share one, [`Self::head_embed`]; `{@const}`'s init
    ///   inherits the host's Standalone mode so a root binary stays flat under the
    ///   assignment layout; an attribute value starts from [`EmbedContext::default`],
    ///   not the host's.
    /// - the **post-processing** — `remove_lines` for an inline block head,
    ///   [`Self::indent_own_line_head`] for a prefixed head, nothing for the rest. The
    ///   leading-line-comment continuation indent is NOT in this list: it is a property
    ///   of the *comment*, not of the head, so it is [`Self::head_layout`] and every
    ///   braced head asks it.
    ///
    /// A value whose leading comment is a **JSDoc cast** rides one more per-head verdict:
    /// `EmbedContext::jsdoc_cast_cannot_hang`, the "answers the break by rule and CANNOT
    /// hang" value-gap category. A hugging braced head has no operator line to end — the
    /// value starts right after `{#if ` — so the hardline an own-line cast comment earns
    /// everywhere else would strand the `(` at the head's own column (no fixed point where
    /// the head's group flattens, a column-0 value where it can't); the flag makes the cast
    /// reflow to the glued one-line form instead (`{#if /** @type {A} */ (aa)}`). Every
    /// hugging head sets it in its embed recipe ([`Self::head_embed`], the block-head inline
    /// arm, the braced attribute heads, the expression tag); the two heads that CAN give the
    /// comment a real line keep it unset — `{@const}` hangs off its `=`, a directive value
    /// block-wraps. Prettier is no oracle here (it drops the cast comment outright at every
    /// one of these heads); see
    /// docs/conformance_prettier_svelte.md §Svelte: Own-line JSDoc cast at a braced head.
    ///
    /// ⚠️ **Hanging it instead is measured WRONG, not merely incomplete** — answering
    /// [`Self::head_layout`] a hanging arm for the shape indents the value but
    /// leaves the comment glued to `{#if ` (it is *owned*, riding inside the value's doc), so
    /// the output still reads as mid-line and still collapses — and it drags the heads whose
    /// group can't flatten into the same non-convergence. Measured on branch, reverted.
    pub(in crate::printer) fn build_head_value_doc(
        &self,
        expr: &Expression,
        frozen: bool,
        embed: EmbedContext,
    ) -> DocId {
        let pair_target = self.tag_pair_target.take();
        if frozen {
            self.build_frozen_node_doc(expr.span())
        } else if let Some(target) = pair_target {
            // a leading `let` or decorated class keeps its pair, which the printer places — so no
            // source span
            tsv_ts::__private::build_expression_doc_with_paren_target(
                self.d(),
                expr,
                &self.ts_inputs(),
                embed,
                target,
            )
        } else if let Some(path) = self.fused_plain_path(expr) {
            // A plain path that owns no comment prints as its own bytes under every embed —
            // a name has one printed form, and so does a lone lookup off one. Every value
            // built through this function takes the arm, a binding pattern's leaves and
            // keys included ([`Self::build_ts_expression_doc`]).
            self.plain_source_span_doc(path)
        } else {
            tsv_ts::__private::build_expression_doc(self.d(), expr, &self.ts_inputs(), embed)
        }
    }

    /// [`Self::build_head_value_doc`] for a head Svelte reads up to an `as` assertion that
    /// ENDS it — an `{#each}` with no `as` binding — when `keeps_trailing_as_pair`: the value
    /// keeps a pair so it does not end on one
    /// (`tsv_ts::__private::build_expression_doc_keeping_trailing_as_pair`). A frozen value
    /// prints the author's bytes, so it never asks.
    pub(in crate::printer) fn build_head_value_doc_keeping_pair(
        &self,
        expr: &Expression,
        frozen: bool,
        embed: EmbedContext,
        keeps_trailing_as_pair: bool,
    ) -> DocId {
        if keeps_trailing_as_pair && !frozen {
            tsv_ts::__private::build_expression_doc_keeping_trailing_as_pair(
                self.d(),
                expr,
                &self.ts_inputs(),
                embed,
            )
        } else {
            self.build_head_value_doc(expr, frozen, embed)
        }
    }

    /// The span of `expr` when it is a plain path ([`plain_path_span`]) that owns no comment
    /// and may print as its own bytes ([`fuses_source_spans`]) — the fast arm of
    /// [`Self::build_head_value_doc`].
    pub(in crate::printer) fn fused_plain_path(&self, expr: &Expression) -> Option<Span> {
        plain_path_span(self.view, expr)
            .filter(|path| !self.owns_leading_comment_at(path.start) && fuses_source_spans())
    }

    /// The span of `expr` when it is a plain call ([`plain_call_span`]) that owns no comment
    /// and may print as its own bytes ([`fuses_source_spans`]).
    pub(in crate::printer) fn fused_plain_call(&self, expr: &Expression) -> Option<Span> {
        plain_call_span(self.view, self.source, expr)
            .filter(|call| !self.owns_leading_comment_at(call.start) && fuses_source_spans())
    }

    /// One text over `span`, for a construct a gate proved prints as its own source bytes
    /// ([`fuses_source_spans`]) **and** proved plain: no tab, no newline, no non-ASCII byte,
    /// so the text's width is its byte length and equals what its parts would measure to
    /// one by one. Asserts the claim in a debug build, as
    /// [`DocArena::source_span_plain`](tsv_lang::doc::arena::DocArena::source_span_plain) asks of every caller.
    pub(in crate::printer) fn plain_source_span_doc(&self, span: Span) -> DocId {
        debug_assert!(
            !span
                .text(self.source)
                .bytes()
                .any(tsv_lang::printing::is_width_relevant),
            "a fused span holds a byte its width depends on"
        );
        self.d().source_span_plain(span)
    }

    /// Whether the node beginning at `start` **owns** a block comment glued ahead of it —
    /// the comment its doc would print ([`Self::claim_owned_leading_comment`], `tsv_ts`'s
    /// `prepend_owned_leading_comment`). Opens on the document-level flag, like both claims.
    fn owns_leading_comment_at(&self, start: u32) -> bool {
        self.has_owned_comments
            && tsv_lang::owned_leading_comment_at(self.source, self.comments, start).is_some()
    }

    /// [`Self::build_head_value_doc`] for the one head whose value is an **assignment
    /// value** — `{@const}`'s initializer, which prettier prints as a VariableDeclarator's.
    ///
    /// The tag's own layout (`build_assignment_tag_doc`) is prettier's assignment layout, so
    /// the value owes the position-keyed rules an assignment value owes: an inlining logical
    /// chain with earlier operators indents them rather than sitting flat at the tag's column
    /// (`tsv_ts::__private::build_assignment_value_expression_doc`, whose doc states the contract).
    /// `{const}`/`{let}` reach the same rules through
    /// `tsv_ts::__private::build_variable_declaration_doc`, which marks the position itself — the
    /// two tags print one shape and must agree on it.
    ///
    /// An honored directive emits the author's bytes, where no layout rule applies. A frozen
    /// sequence keeps the pair it prints for itself, which its span leaves out: bare after the
    /// `=`, it does not parse.
    pub(in crate::printer) fn build_assignment_value_doc(
        &self,
        expr: &Expression,
        frozen: bool,
        embed: EmbedContext,
        value_gap_start: Option<u32>,
    ) -> DocId {
        if frozen {
            let value = self.build_frozen_node_doc(expr.span());
            if matches!(expr.kind, ExpressionKind::SequenceExpression(_)) {
                self.d().parens(value)
            } else {
                value
            }
        } else {
            tsv_ts::__private::build_assignment_value_expression_doc(
                self.d(),
                expr,
                &self.ts_inputs(),
                embed,
                value_gap_start,
            )
        }
    }

    /// The [`EmbedContext`] every **braced head** builds its value under — a block head
    /// (`{#if …}`, `{#each …}`, an `{#each}` key) and a prefixed tag (`{@html …}`,
    /// `{@render …}`) alike. One recipe rather than a copy each, so the two hosts cannot
    /// read as deliberately different.
    ///
    /// `mode` is the load-bearing field: the expression-ROOT entry
    /// (`build_root_expression_doc`) reads `is_embedded()` to force ContinuationIndent on a
    /// root binary, overriding whatever its own position would otherwise answer.
    ///
    /// `jsdoc_cast_cannot_hang` is the recipe's second load-bearing field: a braced head's
    /// value hugs its prefix, so a leading cast's own-line hardline has no matching hang and
    /// must reflow (see [`Self::build_head_value_doc`]).
    ///
    /// ⚠️ `EmbedContext::root_chain` is deliberately **not** part of the recipe: the heads have
    /// different oracles for a root chain's wrap. Prettier
    /// width-wraps `{@html (a,⏎b)}` flush, so a prefixed tag must keep that shape; it never
    /// width-wraps a binary chain or a sequence in a block head, so the block head owns its
    /// geometry and sets the field itself ([`Self::build_expression_doc_for_block`]), and an
    /// `{#each}` key's opened parens do too (`build_opening_each_key_doc`). Everything the
    /// heads do share stays here.
    pub(in crate::printer) fn head_embed(&self) -> EmbedContext {
        EmbedContext {
            mode: LayoutMode::Embedded,
            jsdoc_cast_cannot_hang: true,
            ..self.embed
        }
    }

    /// The far end of a braced head's leading-comment gap: the value's **printed** start
    /// (`tsv_ts::__private::expression_printed_start`), which is its span start advanced past every
    /// grouping paren the TS printer strips off its left spine.
    ///
    /// The one spelling of that end, because three seams read this gap and a shell run reaches
    /// each of them: [`Self::head_layout`]'s two callers and the `{@const}` init's
    /// `gap_comment_hangs_value`. A comment inside a stripped shell (`{#if ( // c⏎a).b}`) is
    /// *inside* the value's span, but the TS printer hoists it ahead of the node and prints it
    /// exactly where a comment in this gap lands — so bounding the scan at `span().start`
    /// makes the shell authoring and the paren-free one disagree about one layout
    /// (`docs/comments.md` §The left-spine shell run; the catalog entry is
    /// conformance_prettier.md §Uniform Forced-Continuation Indent, **Svelte braced heads**).
    ///
    /// ⚠️ **Layout gates only** — the run is printed by the value's own doc, so
    /// [`Self::leading_comment_docs`] must keep scanning to `span().start` or it prints the
    /// comment a second time. The two axes are the point: this asks what occupies the page,
    /// the emitter asks what it must print.
    pub(in crate::printer) fn head_gap_end(&self, value: &Expression) -> u32 {
        tsv_ts::__private::expression_printed_start(self.d(), value, &self.ts_inputs())
    }

    /// Resolve a braced head's [`HeadLayout`] from its `head`→value gap — the ONE spelling of
    /// that question, so the family cannot answer it three ways again.
    ///
    /// A **`//` in the gap** is what takes the head off `Inline`: it runs to end of line, so
    /// the value cannot stay on the head's line. Which hanging arm it takes is then the
    /// author's, read off the run's FIRST comment: written after the opening literal it keeps
    /// that line (`HangsAfterOpen`), written on its own line it keeps *that*
    /// (`OpensOwnLine`). The comment leads the head's VALUE, and own-line-ness is authoring
    /// signal for a leading position (conformance_prettier.md §Comment Position Philosophy),
    /// so collapsing the two would relocate one of them. Prettier collapses both onto the
    /// head's line, at every braced head.
    ///
    /// A **freeze** short-circuits to `OpensOwnLine`: an honored directive flush against the
    /// prefix is inert under the placement floor, so the break is what makes the freeze
    /// survive a second pass, not a nicety. It is the same shape the own-line authoring
    /// reaches on its own — the freeze is a special case of it, not a rule beside it.
    ///
    /// A leading **block** comment is deliberately excluded, multi-line or not. It ends with a
    /// space, never a hardline: a single-line one doesn't break the head at all, and a
    /// multi-line one's newlines live *inside* its verbatim source span, which renders with no
    /// context indent by design (the interior stays as authored), so its continuation is the
    /// comment's own line and there is nothing to indent. A gap holding only blocks is
    /// `Inline`; a builder that knows such a run breaks asks [`Self::breaking_run_head_layout`].
    pub(in crate::printer) fn head_layout(
        &self,
        gap_start: u32,
        value_start: u32,
        frozen: bool,
    ) -> HeadLayout {
        if frozen {
            return HeadLayout::OpensOwnLine;
        }
        let mut run = self
            .comments_to_emit_between(gap_start, value_start)
            .peekable();
        let Some(first) = run.peek() else {
            return HeadLayout::Inline;
        };
        let first_own_line =
            tsv_lang::source_scan::has_newline_before_position(self.source, first.span.start);
        if !run.any(|c| !c.is_block) {
            return HeadLayout::Inline;
        }
        Self::hanging_head_layout(first_own_line)
    }

    /// [`Self::head_layout`]'s answer for a leading run the caller already knows breaks a
    /// line with no `//` in it — a block the author wrote with the value on the line below.
    /// The run's first comment keeps its line exactly as a `//` in that position does, so the
    /// two comment kinds hang one way. Only a builder whose own layout can tell the run breaks
    /// asks it; [`Self::head_layout`] alone reads a block-only run as [`HeadLayout::Inline`].
    pub(in crate::printer) fn breaking_run_head_layout(
        &self,
        gap_start: u32,
        value_start: u32,
    ) -> HeadLayout {
        let first_own_line = self
            .comments_to_emit_between(gap_start, value_start)
            .next()
            .is_some_and(|first| {
                tsv_lang::source_scan::has_newline_before_position(self.source, first.span.start)
            });
        Self::hanging_head_layout(first_own_line)
    }

    /// The hanging arm a breaking leading run takes: [`HeadLayout::OpensOwnLine`] when its
    /// first comment sits on a line of its own, else [`HeadLayout::HangsAfterOpen`].
    const fn hanging_head_layout(first_own_line: bool) -> HeadLayout {
        if first_own_line {
            HeadLayout::OpensOwnLine
        } else {
            HeadLayout::HangsAfterOpen
        }
    }

    /// The **clarity parens** an assignment used as a value needs (`{@html (a = b)}`,
    /// `prop={(a = b)}`, `{...(a = b)}`) — `value_doc` wrapped for an assignment, returned
    /// unchanged for every other expression, which prints whatever parens it needs itself.
    ///
    /// They are the *printer's* parens, not the author's, which is why they are applied here
    /// rather than inside [`Self::build_head_value_doc`]: a frozen slice keeps its interior
    /// exactly as authored and the parens are **re-synthesized around it**, the same way the
    /// prefix keyword and the closing `}` stay outside the freeze
    /// (docs/conformance_prettier_ignore.md §Format-ignore directive). Skipping them on the
    /// frozen arm doesn't preserve more of the
    /// author's text — it *deletes* the parens they wrote. They must also land inside the
    /// head's own break: applied after the head is assembled instead, a frozen `{@html`
    /// emitted `{@html(`.
    ///
    /// Every braced value position owes them **except `{@const}`'s initializer**, where the
    /// paren is fully redundant and prettier drops it (`{@const a = (b = c)}` →
    /// `{@const a = b = c}`, though the same tool keeps it for a `<script>`'s
    /// `const a = (b = c)`) — that site calls `build_head_value_doc` alone.
    pub(in crate::printer) fn wrap_value_clarity_parens(
        &self,
        expr: &Expression,
        value_doc: DocId,
    ) -> DocId {
        if Self::value_takes_clarity_parens(expr) {
            self.d().parens(value_doc)
        } else {
            value_doc
        }
    }

    /// Whether [`Self::wrap_value_clarity_parens`] gives the value its pair — so the
    /// value's printed form opens on a `(` of the host's own.
    pub(in crate::printer) fn value_takes_clarity_parens(expr: &Expression) -> bool {
        matches!(expr.kind, ExpressionKind::AssignmentExpression(_))
    }

    /// An own-line head's content, broken onto its own indented lines: a hardline, then the
    /// gap's comment run and the value one level in.
    ///
    /// The shape [`HeadLayout::OpensOwnLine`] selects, for both of its causes. A
    /// **frozen** head needs it because a directive flush against the prefix is inert under
    /// tsv's floor and the freeze would be gone on the second pass; an **own-line leading
    /// run** needs it because pulling the comment up onto the prefix's line relocates it. The
    /// unprefixed `{…}` values reach the same shape through `wrap_in_block_structure`, and the
    /// hardline here is also what breaks the enclosing head group — a
    /// [`Self::verbatim_source_doc`] slice is opaque to `will_break`, so a frozen value cannot
    /// break anything by itself.
    ///
    /// The caller supplies the prefix via [`Self::head_open_doc`] and its own closing token
    /// after the break.
    pub(in crate::printer) fn indent_own_line_head(&self, content: DocId) -> DocId {
        let d = self.d();
        d.indent_hardline(content)
    }

    /// A braced head's assembled content wearing whatever **indents** it — the one ladder
    /// every head builder's final shape comes out of.
    ///
    /// [`HeadLayout::OpensOwnLine`] takes [`Self::indent_own_line_head`], which also supplies
    /// the hardline that opens the line; [`HeadLayout::HangsAfterOpen`] takes the plain
    /// indent, the run's first comment having already ended the opening literal's line;
    /// [`HeadLayout::Inline`] stays where it is. The layout is resolved inside the builder
    /// that knows it rather than at the assembler, so every caller assembles the same shape
    /// ([`Self::build_prefixed_head_doc`]).
    ///
    /// ⚠️ [`HeadLayout::indents_content`] is also exactly what the builder owes
    /// [`Self::trailing_comment_docs`] as `closer_owns_break` — the indent applied here is
    /// literally the thing that question asks about. One ladder for both so the applied
    /// indent and the closer's break cannot disagree.
    pub(in crate::printer) fn indent_head_content(
        &self,
        content: DocId,
        layout: HeadLayout,
    ) -> DocId {
        match layout {
            HeadLayout::OpensOwnLine => self.indent_own_line_head(content),
            HeadLayout::HangsAfterOpen => self.d().indent(content),
            HeadLayout::Inline => content,
        }
    }

    /// The trailing run of an island value — [`Self::trailing_comment_docs`] over
    /// `[from, to)` — led by an **embed end** ([`DocArena::embed_end`](tsv_lang::doc::arena::DocArena::embed_end)) when the value's own
    /// doc may carry a deferred run to its end.
    ///
    /// ⚠️ **A deferred run must not leave the island it was written in.** `tsv_ts` defers a
    /// comment it cannot print in place — a stripped redundant pair's interior run
    /// (`a || (b // c⏎)`), the sole hugged arrow's body — to wherever the enclosing line
    /// ends, and in a `<script>` that is the statement's own end. An island owns no such
    /// line: past its value the line is markup, so the run would flush as page text
    /// (`<p>{a || b}</p> // c`). The embed end is the last line end the value's document
    /// owns: a run still pending there flushes and, when it ends in a `//`, the closer drops
    /// below it — exactly the form the same code prints when the author writes the comment
    /// after the value (`{a || b // c⏎}`), which is what the next pass reads it as.
    ///
    /// Its break is the closer's when the run is empty — dedented under `closer_owns_break`,
    /// the same answer the run's last `//` takes — and the run's otherwise: a trailing
    /// comment behind it opens its line at the content's level, as the run's interior breaks
    /// do.
    ///
    /// The host's layout is answered statically, from [`DocArena::pending_run_at_end`](tsv_lang::doc::arena::DocArena::pending_run_at_end): a
    /// `//` that reaches the value's end in EVERY layout breaks the enclosing groups as a
    /// written trailing `//` does, while a run only SOME layouts carry there (a hugged last
    /// argument whose list may still break) leaves the host's ordinary layout in place, and
    /// the embed end sheds the host separator the render made redundant.
    pub(in crate::printer) fn value_trailing_docs(
        &self,
        value_doc: DocId,
        value_span: Span,
        from: u32,
        to: u32,
        closer_owns_break: bool,
    ) -> ValueTrailing {
        let (mut docs, ends_with_line_comment) =
            self.trailing_comment_docs(from, to, closer_owns_break);
        let d = self.d();
        let run_empty = docs.is_empty();
        if self.gap_known_comment_free(value_span.start, value_span.end)
            || !d.holds_line_suffix(value_doc)
        {
            return ValueTrailing {
                docs,
                gap_run: !run_empty,
                ends_with_line_comment,
                embed_end: None,
            };
        }
        let pending = d.pending_run_at_end(value_doc, self.source);
        let end = d.embed_end(pending, run_empty && closer_owns_break);
        if let Some(run) = pending
            && run.certain
            && run.has_line_comment
        {
            // The value ends on its deferred `//`: the enclosing groups break as a `//`
            // the author wrote after the value breaks them.
            docs.insert(0, d.break_parent());
        }
        docs.insert(0, end.doc());
        ValueTrailing {
            docs,
            gap_run: !run_empty,
            ends_with_line_comment,
            embed_end: Some(end),
        }
    }

    /// The **tail every braced head shares**: the leading run over the `head`→value gap, the
    /// value, the trailing run up to the closer, and the indent ladder — assembled from ONE
    /// `hangs` verdict, taken above the trailing run it governs and fed to both
    /// [`Self::trailing_comment_docs`]'s `closer_owns_break` and [`Self::indent_head_content`].
    ///
    /// The caller owns everything ABOVE this: the freeze verdict, the embed its value was
    /// measured under, the clarity parens, and any per-site post-processing (`remove_lines`
    /// for an inline block head). What it must not own is the pairing here — three builders
    /// each spelled this tail out and answered the hang three different ways, which is the
    /// whole reason the seam exists.
    ///
    /// `gap_start` is just past the head's opening literal, `content_end` just before the
    /// closer. The other braced heads stay out by construction, each for a stated reason: the
    /// unprefixed `{…}` ([`Self::build_expression_content_with_comments`]) cannot apply its own
    /// indent, since its caller picks the layout; a `{@const}` init takes `closer_owns_break`
    /// from the assignment layout rather than from a hang; and `{@debug}` interleaves its
    /// comments with an identifier list on the in-source axis.
    pub(in crate::printer) fn assemble_head_expr(
        &self,
        value_doc: DocId,
        gap_start: u32,
        value: &Expression,
        content_end: u32,
        frozen: bool,
    ) -> HeadExpr {
        let span = value.span();
        // The layout gate reads to the PRINTED start ([`Self::head_gap_end`]); the emitter
        // stops at the span start, since the value's own doc prints a hoisted shell run.
        let layout = self.head_layout(gap_start, self.head_gap_end(value), frozen);
        let leading_docs = self.leading_comment_docs(gap_start, span.start);
        let trailing = self.value_trailing_docs(
            value_doc,
            span,
            span.end,
            content_end,
            layout.indents_content(),
        );
        let body = self.concat_with_surrounding_comments(leading_docs, value_doc, trailing.docs);
        HeadExpr {
            doc: self.indent_head_content(body, layout),
            layout,
            ends_with_line_comment: trailing.ends_with_line_comment,
            owes_continuation_indent: false,
        }
    }

    /// The opening literal of a prefixed head, as a doc. A [`HeadLayout::OpensOwnLine`] head
    /// drops the literal's trailing space: its content
    /// begins with its own hardline, so the space would be trailing whitespace on the
    /// prefix's line.
    pub(in crate::printer) fn head_open_doc(
        &self,
        open: &'static str,
        opens_own_line: bool,
    ) -> DocId {
        self.d().text(if opens_own_line {
            open.trim_end()
        } else {
            open
        })
    }

    /// A whole prefixed head — the opening literal, the content, the closing token — for
    /// every head that owns its closing token directly: the tags (`{@html …}`,
    /// `{@render …}`, `{@debug …}`), the braced attribute heads (`{...}`, `{@attach}`), and
    /// an `{#each}` key's parens. **The single assembler for that shape**, so the frozen
    /// head's three coupled adjustments — space-less prefix, own-line content, dangling
    /// closer — cannot be applied at one site and forgotten at the next.
    ///
    /// The block heads are the deliberate exception: they close with their own tail (an
    /// `{#each}` ends `as item}`), so they take [`Self::head_open_doc`] and let their
    /// existing dangle supply the break. Both paths render the same content shape.
    ///
    /// `head.doc` is the content in its final shape — already through
    /// [`Self::indent_own_line_head`] when the content opens on its own line (see [`HeadExpr`]).
    /// `close` is the closing token's doc, built by the caller where its spelling is a
    /// literal; `open` stays the literal itself because the own-line layout trims it.
    pub(in crate::printer) fn build_prefixed_head_doc(
        &self,
        open: &'static str,
        head: HeadExpr,
        close: DocId,
    ) -> DocId {
        let d = self.d();
        if !head.layout.indents_content() {
            // Nothing indents this content, so a trailing line comment's own `hardline` is
            // already the break the `}` needs, on the right column.
            return d.concat(&[d.text(open), head.doc, close]);
        }
        // Whatever indented the content, the closer drops to the head's own column — the
        // question is [`HeadLayout::indents_content`], never which arm indented it, so the two
        // hanging authorings of one head differ in the comment's line and in nothing else.
        //
        // A run-final line comment already broke the line, dedented out of that indent
        // (`build_trailing_js_comment_doc`), so the closer reuses that break and lands where
        // it also lands with no trailing comment at all. A second break would render as a
        // blank line above it.
        let open_doc = self.head_open_doc(open, head.layout.opens_own_line());
        if head.ends_with_line_comment {
            return d.concat(&[open_doc, head.doc, close]);
        }
        d.concat(&[open_doc, head.doc, d.hardline(), close])
    }

    /// A head's content for an assembler that **hugs** its delimiters — the one seam that
    /// settles [`HeadExpr::owes_continuation_indent`], so a new hugging arm cannot silently
    /// leave a hung value flush. The block-wrapping arms take `head.doc` directly: their
    /// `indent(…)` already is the continuation indent, and a second would double it.
    pub(in crate::printer) fn hug_head_content(&self, head: HeadExpr) -> DocId {
        if head.owes_continuation_indent {
            self.d().indent(head.doc)
        } else {
            head.doc
        }
    }
}
