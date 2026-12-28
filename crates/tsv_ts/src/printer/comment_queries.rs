// Comment presence and placement queries over a range, along the "to emit / on page / in source"
// axis.

use super::{AssumedBreak, Printer};
use crate::ast;
use tsv_lang::source_scan::has_newline_before_position;
use tsv_lang::{
    Span, has_comments_on_page_from, has_comments_to_emit_from, has_line_comments_from,
    has_line_spanning_comments_to_emit_from, has_multiline_block_comments_on_page_from,
    range_too_narrow_for_a_comment,
};

impl<'a> Printer<'a> {
    /// **to emit**: whether *this* caller has a comment to print in `[start, end)`.
    ///
    /// Skips a comment a node owns and prints itself
    /// ([`tsv_lang::Comment::owned_by_node`]). See `tsv_lang::comment` for the three
    /// axes — a *layout* gate wants [`Self::has_comments_on_page_between`] and a source
    /// cursor wants [`Self::comments_in_source_between`].
    ///
    /// Two tiers, like every existence wrapper below: the narrow-gap test is inline at
    /// the site (a gap too short to hold a comment is answered by two compares), and
    /// only a gap that could hold one pays the call into the outlined search. The
    /// printers ask these wrappers by the hundred thousand a document and most of the
    /// gaps are a single token wide, so the split is what keeps the common ask off the
    /// call boundary while the search stays one copy.
    #[inline]
    pub(crate) fn has_comments_to_emit_between(&self, start: u32, end: u32) -> bool {
        !range_too_narrow_for_a_comment(start, end)
            && self.has_comments_to_emit_between_wide(start, end)
    }

    /// The search half of [`Self::has_comments_to_emit_between`] — one outlined copy,
    /// behind the comment-free window ([`Self::comment_free_gap`]).
    #[inline(never)]
    fn has_comments_to_emit_between_wide(&self, start: u32, end: u32) -> bool {
        if self.comment_free_gap.contains(start, end) {
            return false;
        }
        has_comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(start),
            end,
        )
    }

    /// **on page**: whether any comment occupies the page in `[start, end)` — an owned
    /// comment **counted**.
    ///
    /// The existence check for a *layout* gate (break / expand / hug / paren /
    /// fast-path). An owned comment is printed by its own node rather than by this gap,
    /// but it is still in the output and still occupies width, so a layout decision must
    /// see it. Using [`Self::has_comments_to_emit_between`] here makes the comment
    /// silently vanish from a decision it is visibly part of.
    #[inline]
    pub(crate) fn has_comments_on_page_between(&self, start: u32, end: u32) -> bool {
        !self.gap_known_comment_free(start, end)
            && self.has_comments_on_page_between_wide(start, end)
    }

    /// The search half of [`Self::has_comments_on_page_between`] — one outlined copy; the
    /// comment-free window ([`Self::comment_free_gap`]) is read at the site, ahead of the
    /// call, and refreshed here.
    #[inline(never)]
    fn has_comments_on_page_between_wide(&self, start: u32, end: u32) -> bool {
        has_comments_on_page_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(start),
            end,
        )
    }

    /// **to emit**: the comments in `[start, end)` that *this* caller must print — an
    /// owned comment **skipped** (the node its token begins prints it).
    ///
    /// The printer's form of `tsv_lang::comments_to_emit_in_range`, and the one every gap
    /// emitter in this printer asks: it reads the comment-free window
    /// ([`Self::comment_free_gap`]) ahead of the search, where the free function cannot.
    #[inline]
    pub(crate) fn comments_to_emit_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a ast::Comment> {
        tsv_lang::comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **to emit**: the last comment of [`Self::comments_to_emit_between`], found from `end`
    /// without a walk over the ones ahead of it.
    pub(crate) fn last_comment_to_emit_between(
        &self,
        start: u32,
        end: u32,
    ) -> Option<&'a ast::Comment> {
        self.comment_free_gap.comments()[..self.search_comments_from(end)]
            .iter()
            .rev()
            .take_while(|c| c.span.start >= start)
            .find(|c| !c.owned_by_node)
    }

    /// **on page**: every comment occupying the page in `[start, end)` — an owned comment
    /// **counted**.
    ///
    /// The iterator form of [`Self::has_comments_on_page_between`], for a layout gate whose
    /// rule is per-comment (`.any(|c| …)`). Same membership as
    /// [`Self::comments_in_source_between`] — on-page and in-source both count an owned
    /// comment, only *to emit* skips it — but the name says which question is being asked.
    /// Reads the comment-free window ahead of the search, as every walk here does.
    #[inline]
    pub(crate) fn comments_on_page_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a ast::Comment> {
        tsv_lang::comments_on_page_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **in source**: every comment physically inside `[start, end)` — an owned comment
    /// **counted**.
    ///
    /// For a cursor stepping over comment *bytes*: a blank-line scan, an offset, a
    /// `prev_end`. The bytes are in the file regardless of who prints them, so a scan
    /// that skipped an owned comment would read its own newlines as an author's blank
    /// line — and emit a blank line that was never written. Reads the comment-free window
    /// ahead of the search, as every walk here does.
    #[inline]
    pub(crate) fn comments_in_source_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a ast::Comment> {
        tsv_lang::comments_in_source_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **in source**: the comment whose span ends inside `[lo, hi]`, where `lo..hi` holds
    /// only bytes a backward trim stepped over (whitespace, or a walk's own transparent
    /// punctuation) — the comment such a walk reaches next.
    ///
    /// Asking for a comment ending exactly at the trimmed `lo` misses one: a line comment's
    /// span runs to its line terminator, so whitespace the author left after its text is the
    /// comment's own, and the trim walks into it (`b // c ⏎;` trims to `c`). A block comment
    /// closes on `/`, which no such trim steps over, so it can only end at `lo` itself; only a
    /// line comment's tail can straddle it. Comments never overlap, so at most one qualifies:
    /// the last one ending at or before `hi`.
    pub(crate) fn comment_ending_within(&self, lo: u32, hi: u32) -> Option<&'a ast::Comment> {
        let idx = self.comments.partition_point(|c| c.span.end <= hi);
        let comment = self.comments.get(idx.checked_sub(1)?)?;
        (comment.span.end >= lo).then_some(comment)
    }

    /// **in source**: every comment physically at or after `pos`, to the document's end —
    /// `tsv_lang::comments_in_source_from` with no end bound. An unbounded walk has
    /// no range for the window to answer, but its search still refreshes the window
    /// ([`Self::search_comments_from`]) for the asks that follow; a caller whose question
    /// is only *where the next comment starts* asks the window itself first
    /// (`CommentFreeWindow::next_comment_start`, as `find_end_with_trailing_comments`
    /// does) and reaches this only when it has to walk.
    #[inline]
    pub(crate) fn comments_in_source_after(
        &self,
        pos: u32,
    ) -> impl Iterator<Item = &'a ast::Comment> {
        tsv_lang::comments_in_source_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(pos),
            u32::MAX,
        )
    }

    /// Find the first occurrence of a byte in source between `start` and `end`
    /// that is NOT inside a comment. Returns absolute position.
    pub(crate) fn find_char_outside_comments(&self, start: u32, end: u32, ch: u8) -> Option<u32> {
        tsv_lang::source_scan::find_char_skipping_comments(
            self.source.as_bytes(),
            start as usize,
            end as usize,
            ch,
        )
        .map(|pos| pos as u32)
    }

    /// Position of the comma separating two consecutive list items in
    /// `[prev_end, next_start)`, ignoring commas inside comments. The shared anchor
    /// for splitting a gap's comments into before-comma (trailing the previous item)
    /// and after-comma (leading the next / stranded). Falls back to `next_start` when
    /// none is found, which keeps the split lossless: the whole gap then reads as
    /// before-comma (trailing the previous item), so no comment is dropped. A parsed
    /// program always has the comma; the fallback is reached by a program the Svelte
    /// compiler synthesizes (`tsv_svelte_compile`, printed through `format_canonical_in`),
    /// whose borrowed spans need not run in source order — `prev_end` can lie past
    /// `next_start`, and there the gap is empty.
    pub(crate) fn comma_between(&self, prev_end: u32, next_start: u32) -> u32 {
        self.find_char_outside_comments(prev_end, next_start, b',')
            .unwrap_or(next_start)
    }

    /// Whether any **line** comment lies in `[start, end)`.
    ///
    /// The one lookup in the family that names no axis, because it provably has none:
    /// `owned ⇒ is_block`, so skipping and counting agree here by construction — the
    /// rationale is on [`tsv_lang::has_line_comments_from`], and it is what a
    /// caller may rely on when the run it is asking about is one it emits.
    ///
    /// A gap too narrow to hold a comment, or one inside the comment-free window, answers
    /// in two compares with no search; any other range searches to its start
    /// ([`tsv_lang::find_first_comment_from`]: a hinted bracket, else a binary search) and
    /// walks the comments in range.
    #[inline]
    pub(crate) fn has_line_comments_between(&self, start: u32, end: u32) -> bool {
        !range_too_narrow_for_a_comment(start, end)
            && self.has_line_comments_between_wide(start, end)
    }

    /// The search half of [`Self::has_line_comments_between`] — one outlined copy, behind
    /// the comment-free window ([`Self::comment_free_gap`]).
    #[inline(never)]
    fn has_line_comments_between_wide(&self, start: u32, end: u32) -> bool {
        if self.comment_free_gap.contains(start, end) {
            return false;
        }
        has_line_comments_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(start),
            end,
        )
    }

    /// **to emit**: whether a comment in `[start, end)` occupies more than one output
    /// line — a `//` or a multi-line block
    /// ([`tsv_lang::has_line_spanning_comments_to_emit_in_range`]). The question every
    /// `[no LineTerminator here]` gap asks of the grouping shell that holds it: such a
    /// comment cannot be inlined ahead of the restricted token, so the shell is kept
    /// and opened (`docs/comments.md`; the cataloged ASI-gap divergences).
    pub(crate) fn has_line_spanning_comments_to_emit_between(&self, start: u32, end: u32) -> bool {
        !range_too_narrow_for_a_comment(start, end)
            && self.has_line_spanning_comments_to_emit_between_wide(start, end)
    }

    /// The search half of [`Self::has_line_spanning_comments_to_emit_between`] — one
    /// outlined copy, behind the comment-free window ([`Self::comment_free_gap`]).
    #[inline(never)]
    fn has_line_spanning_comments_to_emit_between_wide(&self, start: u32, end: u32) -> bool {
        if self.comment_free_gap.contains(start, end) {
            return false;
        }
        has_line_spanning_comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(start),
            end,
        )
    }

    /// Check if there are multiline block comments between two positions
    ///
    /// Multiline block comments (containing newlines) force break-after-operator
    /// layout in assignments and property values.
    /// Prettier ref: `hasLeadingOwnLineComment` in assignment.js `chooseLayout`
    #[inline]
    pub(crate) fn has_multiline_block_comments_on_page_between(
        &self,
        start: u32,
        end: u32,
    ) -> bool {
        !range_too_narrow_for_a_comment(start, end)
            && self.has_multiline_block_comments_on_page_between_wide(start, end)
    }

    /// The search half of [`Self::has_multiline_block_comments_on_page_between`] — one
    /// outlined copy, behind the comment-free window ([`Self::comment_free_gap`]).
    #[inline(never)]
    fn has_multiline_block_comments_on_page_between_wide(&self, start: u32, end: u32) -> bool {
        if self.comment_free_gap.contains(start, end) {
            return false;
        }
        has_multiline_block_comments_on_page_from(
            self.comment_free_gap.comments(),
            self.search_comments_from(start),
            end,
        )
    }

    /// Whether comments in the range force the following value onto its own line.
    /// Two comment shapes hang the value: a **line** comment (runs to
    /// end-of-line — inlining would swallow the value), and a **multiline** block
    /// comment the author wrote on its own line (`kw⏎/* … */⏎v`, i.e. a newline
    /// after it). Everything else collapses to the inline form (`kw /* c */ v`):
    /// a single-line block in *any* position (glued, trailing the keyword, or
    /// own-line), and a **glued** multiline block — one whose operand shares the
    /// comment's closing line (`kw /* …⏎… */ v`), the way prettier keeps it.
    ///
    /// This is the gate for the keyword→value gaps (as/satisfies,
    /// heritage/conditional `extends`, keyof/typeof/readonly, infer,
    /// type-param constraint/default, predicate `is`, indexed access,
    /// `export default`) and the type-alias `=` layout. Keying the multiline case on the newline *after*
    /// the comment (not before) keeps it idempotent: a block glued to the value
    /// stays inline even at line start in already-broken output, and only an
    /// authored break hangs it. Contrast
    /// [`Self::comment_hangs_binary_operand`], which *also* hangs a
    /// single-line own-line block (it has no `c.multiline` guard) but demands the
    /// comment genuinely own its line, which this one never asks; use that variant
    /// only at the one carve-out site where prettier *keeps* that break
    /// (binary/logical operands).
    ///
    /// Two tiers like the existence wrappers above: the narrow-gap test inline, the walk
    /// one outlined copy.
    #[inline]
    pub(crate) fn comments_force_own_line_between(&self, start: u32, end: u32) -> bool {
        !range_too_narrow_for_a_comment(start, end)
            && self.comments_force_own_line_between_wide(start, end)
    }

    /// The walk half of [`Self::comments_force_own_line_between`] — one outlined copy.
    #[inline(never)]
    fn comments_force_own_line_between_wide(&self, start: u32, end: u32) -> bool {
        self.any_comment_on_page_with_next(start, end, |c, next| self.comment_hangs_next(c, next))
    }

    /// Whether this one comment hangs what follows it onto its own line, where `next` is
    /// the start of the following comment, or the gap's end for the last.
    ///
    /// The single statement of the rule: a **line** comment (runs to end-of-line, so
    /// inlining would swallow what follows) or a **multiline** block the author wrote on
    /// its own line (a newline after it — inlining would reflow the author's break).
    /// Everything else collapses inline. The hang counterpart of
    /// [`Self::comment_hugs_next`], and keyed like it on what follows the comment.
    ///
    /// One question, one predicate: both the gate
    /// ([`Self::comments_force_own_line_between`]) and the emitter that gate selects
    /// ([`Self::build_trailing_comments_hang_next`]) ask it, so they cannot answer
    /// differently. ⚠️ Do not re-derive it at a call site. Keying an emitter on
    /// `is_block` alone reads as plausible code but silently collapses the own-line
    /// multiline case the gate had just flagged as hanging — and then a layout keyed on
    /// the authored newline is decided by a newline that very collapse destroys, so the
    /// format stops being idempotent on its own output.
    ///
    /// Contrast [`Self::comment_cannot_glue_to_operator`], the operator-glue rule, which keys on
    /// the newline *before* a comment and hangs an own-line **single-line** block too.
    ///
    /// ⚠️ A third shape hangs: an **honored format-ignore directive**
    /// ([`Self::is_honored_directive`]), whatever its spelling. A directive that shares its
    /// line with what follows is inert under the placement floor, so collapsing one inline
    /// would silently cost the freeze it earns on the very next pass — the wrong output being
    /// its own fixed point, invisible to every gate. It belongs in this predicate rather than
    /// at the emitters because the gate and the emitter must keep answering as one, and
    /// because the rule is about the DIRECTIVE, not about whether this particular gap freezes:
    /// a gap that doesn't freeze today can only start honoring one if the placement survives
    /// to be read. The leading-separator half is
    /// [`Self::leading_comment_is_honored_directive`], and the same rule at the declaration
    /// headers is `Printer::build_header_comment_run`.
    ///
    /// ⚠️ **"A newline after it" is asked of the comment's own neighbour**
    /// ([`Printer::comment_hugs_next`]), never of the distance to `next`. The distance reading
    /// counted a break INSIDE a paren the author wrote around the value as a break after the
    /// comment (`export default /* c⏎d */ (⏎v)`), hanging the value where the bare spelling and
    /// prettier keep it on the comment's line — so the paren spelling's first pass and its
    /// reparse took two different layouts.
    pub(crate) fn comment_hangs_next(&self, c: &ast::Comment, next: u32) -> bool {
        !c.is_block
            || (c.multiline && next > c.span.end && !self.comment_hugs_next(c))
            || self.is_honored_directive(c)
    }

    /// Whether a comment in `(start, end)` forces the *following* value onto its own
    /// line: a line comment (runs to EOL), or a block comment the author gave a line of
    /// its **own** — a newline after it (toward the next comment, or `end` for the last)
    /// **and** nothing before it on its line. Keying the newline half on what comes
    /// *after* the comment (not before) keeps the layout idempotent: a block glued to the
    /// value (`/* c */ v`, even at line start in already-broken output) stays inline, and
    /// only an authored break (`/* c */⏎v`) forces the value down.
    ///
    /// ⚠️ **Both halves, per comment — this is prettier's `printLeadingComment` hardline
    /// arm, not its `hasLeadingOwnLineComment`.** The newline-after half alone reads the
    /// LAST comment of a run the author glued onto one line as owning it (`x +⏎/* c1 */
    /// /* c2 */⏎y`: `c2` has a newline after it, `c1` one before, and neither owns a
    /// line), which forced the chain — and its enclosing `=` — open on an expression
    /// prettier keeps flat (`docs/comments.md` §Own-line-ness is a SOURCE question).
    /// `hasLeadingOwnLineComment` really is the newline-after half alone, but prettier
    /// asks it at the **assignment** seam, of the node the comments lead; at an
    /// operator→operand gap prettier asks nothing and prints the run. Pinned by
    /// `expressions/binary/operator_glued_comment_run` and, for the position tsv holds
    /// against prettier's relocation, `operator_trailing_block_comment_prettier_divergence`.
    ///
    /// ⚠️ **Site-specific — the name says which.** This serves binary/logical
    /// operands only (`operators/binary_chain.rs`), where prettier *keeps* an own-line operand break
    /// so hanging is the smaller divergence than collapsing. It is NOT a
    /// general keyword→value gate: `export default` reached for it (under its old,
    /// general-sounding name) and became the lone value gap preserving an unforced
    /// break, disagreeing with its own twin `export =`. A keyword→value gap wants
    /// [`Self::comments_force_own_line_between`]; an operator→value gap wants
    /// [`Self::comment_cannot_glue_to_operator`]. Contrast
    /// [`Self::comments_force_own_line_between`], which collapses an authored
    /// own-line single-line block inline; that is the gate for every other
    /// keyword→value gap.
    ///
    /// ⚠️ **A gap whose shell is a real GROUP wants no gate at all** — the third case,
    /// and the one the routing rule above will mislead you into missing. The unary
    /// comment-holder parens took `comment_cannot_glue_to_operator` and pre-empted their
    /// own width decision with it (`docs/comments.md` §Own-line-ness is a SOURCE
    /// question); they now emit prettier's `group(["(", indent([softline, …]), softline,
    /// ")"])` and let the leading run's own soft `line` decide. Reach for a gate only
    /// where the layout genuinely cannot express both forms.
    pub(crate) fn comment_hangs_binary_operand(&self, start: u32, end: u32) -> bool {
        // The glue half asks the comment's own neighbours ([`Self::comment_hugs_next`]),
        // never the distance to `next` — for the last comment that is the operand's span
        // start, which sits inside any grouping paren the author wrote, so a break they
        // put after the `(` read as a break after the comment
        // ([`Self::comment_hangs_value_after_operator`] carries the family-wide note). It
        // subsumes the `!c.is_block` arm too: a line comment never hugs what follows.
        self.any_comment_on_page(start, end, |c| {
            !self.comment_hugs_next(c) && self.is_own_line_comment(c)
        })
    }

    /// Whether the gap's comment run is **glued through to the value**: no comment in
    /// `(start, end)` has a newline after it (toward the next comment, or `end` for
    /// the last). Line breaks *inside* a preserved multiline block don't count — the
    /// run still delivers the value on its closing line, so a `will_break` on the
    /// run's doc is the comment's interior, not an own-line separator. Feeds
    /// `RhsCommentInfo::glued_through`: prettier does not hang such a run
    /// (`= /* c */ /* x⏎y */ v`, `hasLeadingOwnLineComment` false — it keys on this
    /// same trailing newline), where a bare `will_break` reading hangs the value; the
    /// width-decided layout then places it by the run's first line, as the fits walk
    /// charges it.
    ///
    /// **on page**: an owned member of the run (`/* x⏎y */` glued to the value) is
    /// part of the glue geometry even though the gap emits nothing for it.
    pub(crate) fn comment_run_glued_through(&self, start: u32, end: u32) -> bool {
        // Per comment, against its OWN neighbours ([`Self::comment_hugs_next`]) rather
        // than against a boundary: measuring the last comment's glue by the distance to
        // `end` reads whatever the printer erases or the value's shell contributes. A
        // grouping paren between the run and the value (`= /* c */ (⏎v)`) put the
        // author's break INSIDE the shell and reported the run as not-glued, which hung a
        // value prettier keeps on the operator's line — and, once the sibling gate
        // stopped agreeing with it, made the pair non-idempotent.
        !self.any_comment_on_page(start, end, |c| !self.comment_hugs_next(c))
    }

    /// Whether a comment in the **operator→value** gap hangs the value under the
    /// operator — the one rule, for the one family that asks it.
    ///
    /// Two conjuncts, and neither is sufficient alone:
    ///
    /// - the comment does not glue to what follows it ([`Self::comment_hugs_next`],
    ///   prettier's `hasNewline(text, locEnd(comment))`), **and**
    /// - it is a kind that cannot glue to the operator behind it either
    ///   ([`Self::comment_cannot_glue_to_operator`] — a line comment, a multiline block,
    ///   or an own-line block).
    ///
    /// Dropping the first hangs the head of a run whose glue chain reaches the value
    /// (`= /* c */ /* x⏎y */ v` and `=⏎/* c */ /* x⏎y */ v` both collapse inline in both
    /// formatters). Dropping the second hangs a single-line block the author merely broke
    /// after (`= /* c */⏎v`), which prettier keeps on the operator's line.
    ///
    /// ⚠️ **The glue half asks each comment's own NEIGHBOURS, never a boundary.** Every
    /// site that spelled it as a distance to the value's span start was blind to a
    /// grouping paren standing between them: the author's break sits INSIDE the shell
    /// (`= /* c */ (⏎v)`), the printer does not reproduce it, and the gate read it as a
    /// break after the comment and hung a value prettier hugs. Six sites shared that one
    /// defect, which is why the question is stated here once rather than at each of them;
    /// the enumeration and the fixtures live in `docs/comments.md` §Own-line-ness is a
    /// SOURCE question, so this doc does not keep a second copy of the list to drift.
    ///
    /// The **operator→value** rule. Contrast [`Self::comments_force_own_line_between`],
    /// the keyword→value rule, which collapses an authored own-line single-line block
    /// where this one preserves it — each is right for its family, and prettier agrees
    /// with both.
    ///
    /// The **on-page** axis: an owned comment glued to the value is printed by the
    /// value's own doc, but it still occupies the page and still decides this layout.
    pub(crate) fn comment_hangs_value_after_operator(&self, start: u32, end: u32) -> bool {
        self.any_comment_on_page(start, end, |c| {
            !self.comment_hugs_next(c) && self.comment_cannot_glue_to_operator(c)
        })
    }

    /// **on page**: whether an **indentable** block comment leads the value in the
    /// operator→value gap — prettier's `chooseLayout` fourth disjunct
    /// (`hasComment(rightNode, Leading, isIndentableBlockComment)` →
    /// `break-after-operator`), which sits ahead of every layout the value or the binding
    /// would otherwise take.
    ///
    /// ⚠️ **The axis is LEADING-ness, not ownership**, and confusing the two is what this
    /// exists to stop. A reading keyed on the comment the value OWNS resolves it from the
    /// value's own first token, so anything standing between the two hides it — a grouping
    /// paren the printer discards (`= /**⏎ */ (x)`), a second comment
    /// (`= /**⏎ */ /* c */ x`), a JSDoc cast's retained `(`. Prettier asks the question of
    /// every comment attached LEADING the value, and every comment in this gap is one, so
    /// the gap is the range and the physical (on-page) axis is the reading: an owned member
    /// is printed by the value's own doc but still occupies the page and still decides the
    /// layout. That is why this subsumes the owned reading rather than sitting beside it —
    /// an owned leading comment is whitespace-adjacent to the value's first token, hence
    /// inside this range by construction.
    ///
    /// ⚠️ **The run this fires on is HOISTED out of the value's doc**
    /// ([`Printer::hoist_owned_value_gap_run`]) — but by a WIDER licence than this
    /// predicate, and the two must not be re-fused. A comment the value OWNS travels
    /// *inside* its node's doc — tsv's ownership is innermost-wins — and its reprinted body
    /// is a `MultilineText`, whose layout cell is `LAYOUT_BREAKS_FORCED`, so the
    /// value's own group broke and a value prettier keeps flat exploded
    /// (`= /**⏎ * c⏎ */ b + c + d` broke the binary chain, `… */ f ? g : h` the ternary, and
    /// the type alias's union gained a fabricated leading `|`). That is a property of the
    /// comment being MULTI-LINE, which indentability merely implies, so the hoist asks for
    /// a multi-line block and fires at every value gap — the binding default and the enum
    /// member included, both of which decline the hang and so never reach this question.
    /// Prettier attaches such a comment to the OUTERMOST node starting there and prints it
    /// outside that group, which is the shape those seams already build; the hoist is what
    /// routes the comment into it. Pinned by
    /// `expressions/assignment/operator_value_indentable_block_comment_flat` and its
    /// preserved-kind, binding-default and enum-member siblings.
    ///
    /// ⚠️ **Distinct from [`Self::comment_hangs_value_after_operator`]**, the gap's other
    /// hang rule, and NOT foldable into it: that one is prettier's
    /// `hasLeadingOwnLineComment`, which every operator→value family asks (an arrow body,
    /// a binding default, an enum member). This one belongs to `printAssignment` alone —
    /// prettier hangs an indentable block at a declarator, an assignment expression, a
    /// class field, an object property and a type alias, and keeps it inline at a binding
    /// default (`AssignmentPattern` prints as a plain `[left, " = ", right]`) and an enum
    /// member. Asking it at a gap outside that family hangs values prettier leaves alone.
    ///
    /// The *preserved* (non-indentable) multi-line block is the null control **for the
    /// hang** — it still takes the hoist, which is the wider question above — and needs no
    /// rule of its own here: its interior prints verbatim through `literalline`s, and the fits
    /// walk charges its first line to the operator's line and ends the measure at its
    /// newline (`CachedWidth::HasNewline`), so the width-decided layouts place it exactly as
    /// prettier's opaque-string measure does — `const a = /* line1⏎line2 */ x;` stays when
    /// that first line fits and hangs when it does not
    /// (`preserved_multiline_block_comment_long`). ⚠️ [`DocArena::will_break`](tsv_lang::doc::arena::DocArena::will_break) cannot stand
    /// in for the test: tsv emits a preserved interior through `literalline`s so `fits` sees
    /// the newlines, and it therefore answers `true` for BOTH shapes. Keying the layout on
    /// `multiline` (or on `will_break`) hangs values prettier leaves inline.
    ///
    /// Pinned by `operator_value_indentable_block_comment_hang` (every seam, and the gap
    /// reading's own shapes), `chain_value_glued_multiline_block_comment`,
    /// `binding_layout_glued_multiline_block_comment` and `pure_annotation_value_hang`.
    pub(crate) fn indentable_block_leads_value(&self, start: u32, end: u32) -> bool {
        self.any_comment_on_page(start, end, |c| self.block_comment_is_indentable(c))
    }

    /// Whether the comment leading `value` **hangs** it under the operator — the whole
    /// operator→value hang question for the `printAssignment` family, in one place because
    /// its two twins (`build_declarator_init_doc`'s cascade and
    /// [`Self::build_assignment_layout`]) must never answer it differently. That drift is
    /// the standing hazard on the declarator builder, and this rule is its likeliest
    /// casualty: a fact added to one twin alone is invisible until a fixture happens to
    /// spell the other's position.
    ///
    /// Two halves, and they key on different things:
    ///
    /// - `indentable_leads_value` — [`Self::indentable_block_leads_value`] over the gap,
    ///   keyed on the COMMENT's print shape. Precomputed by the caller, which is the one
    ///   that holds the gap's spans (`RhsCommentInfo::indentable_leads_value`,
    ///   `DeclaratorEqGap::indentable_leads_value`);
    /// - [`Self::is_own_line_jsdoc_cast`] — keyed on the CAST's shape instead, so it hangs a
    ///   single-line cast comment too, and it is the one hang every value gap owes (a
    ///   binding default and an enum member ask it alone). Indentability never enters
    ///   there, which is why the two cannot be folded into one test.
    ///
    /// The first half is asked once more one shell deeper, of a block the value's printer
    /// hoists out of a stripped shell on its left spine
    /// ([`Self::left_spine_indentable_leads_value`]): the gap's range ends at the value's
    /// span, which opens at that shell's `(`.
    ///
    /// ⚠️ **No layout arm may sit ahead of this.** Prettier hangs under every layout the
    /// value or the binding would otherwise take — a never-break `1`, a short key, a
    /// complex destructuring pattern, a curried arrow chain — so a shape-keyed arm placed
    /// first shadows the rule for exactly that shape. Both twins ask it early (the
    /// declarator's cascade, and [`Self::build_assignment_layout`] overriding `BreakLhs` /
    /// `Fluid`, each after the chain-line-comment override), and a value-shape arm prettier
    /// answers `fluid` by default belongs ahead of it in neither.
    #[inline]
    pub(crate) fn value_hangs_under_operator(
        &self,
        indentable_leads_value: bool,
        value: &ast::Expression,
    ) -> bool {
        indentable_leads_value
            || self.is_own_line_jsdoc_cast(value)
            || self.left_spine_indentable_leads_value(value)
    }

    /// Whether a comment in `(start, end)` is separated from what follows it (the
    /// next comment, or `end`) by a blank line. Used where a blank line after a
    /// comment is itself a break trigger — e.g. a ternary branch (`a ? /* c */⏎⏎b`),
    /// where prettier breaks on the blank even though the own-line comment alone
    /// does not.
    ///
    /// A **break gate must ask its emitter's question in the emitter's spelling**, so this
    /// is [`Self::has_blank_line_between`]: the ternary branch gap's own blank emitter takes
    /// it, and `end` there is a branch span that starts inside a stripped paren shell. A count
    /// of newlines reads the erased `(`'s two line breaks as an author blank and opens a
    /// ternary that fits — the gate and the emitter fabricating in lockstep, which is why the
    /// output stayed a fixed point and only a prettier `compare` found it.
    pub(crate) fn comment_followed_by_blank(&self, start: u32, end: u32) -> bool {
        self.any_comment_on_page_with_next(start, end, |c, next| {
            self.has_blank_line_between(c.span.end, next)
        })
    }

    /// Scan the comments in `(start, end)`, returning true if `pred(comment)` holds for
    /// any — the anchor-free sibling of [`Self::any_comment_on_page_with_next`], for a
    /// gate whose per-comment rule asks only the comment's own neighbours.
    ///
    /// ⚠️ **Prefer this whenever the rule does not need the anchor.** The anchor is the
    /// distance to the NEXT comment or to `end`, and for the last comment `end` is the
    /// value's span start — which sits inside any grouping paren the author wrote. Every
    /// glue question spelled against it was blind to that shell
    /// ([`Self::comment_hangs_value_after_operator`] carries the account), so a gate that
    /// binds `next` only to ignore it is inviting the next author to re-derive glue from
    /// the wrong thing.
    ///
    /// **on page**, like its sibling: an owned comment is printed by its node's doc but
    /// still occupies the page, so a layout gate must count it.
    fn any_comment_on_page(
        &self,
        start: u32,
        end: u32,
        pred: impl Fn(&ast::Comment) -> bool,
    ) -> bool {
        self.comments_in_source_between(start, end).any(pred)
    }

    /// Scan the comments in `(start, end)` with one-ahead lookahead, returning true
    /// if `pred(comment, next_start)` holds for any — where `next_start` is the
    /// following comment's start, or `end` for the last. The shared primitive behind
    /// the gap predicates above (each keys a per-comment rule on the gap to whatever
    /// follows it). `peekable`, so no allocation.
    ///
    /// **on page**: every caller is a layout gate (prettier's `hasLeadingOwnLineComment`
    /// and friends — does the comment hang the value / force the break?). An owned
    /// annotation is on the page and hangs the value exactly as any other own-line comment
    /// does, so the scan is physical.
    pub(super) fn any_comment_on_page_with_next(
        &self,
        start: u32,
        end: u32,
        pred: impl Fn(&ast::Comment, u32) -> bool,
    ) -> bool {
        let mut comments = self.comments_in_source_between(start, end).peekable();
        while let Some(c) = comments.next() {
            let next = comments.peek().map_or(end, |n| n.span.start);
            if pred(c, next) {
                return true;
            }
        }
        false
    }

    /// Whether anything at all precedes this comment on its physical line — the
    /// **source** reading of "does this comment trail what came before it", asked of
    /// BOTH comment kinds and taking no anchor: `has_newline_before_position` walks
    /// back over spaces/tabs, so a comment following another on the same line
    /// (`/* a */ /* b */`) follows content, and one the author put on a fresh line does
    /// not. Unlike the neighbor-anchored `is_same_line(prev, …)` /
    /// `has_newline_between(prev, …)` checks it is blind to nothing: the text it sees
    /// includes what no item span covers — a **stripped paren shell**'s `)` and a
    /// list's own **comma** — which is exactly why the element-comma seam asks it
    /// ([`Self::collect_trailing_comments`], `docs/comments.md` §The element-comma seam).
    ///
    /// A comment a comma-list region binds to the element before it answers `true` wherever it
    /// was written ([`Self::region_binds_comment_behind`]).
    pub(crate) fn comment_follows_content_on_its_line(&self, comment: &ast::Comment) -> bool {
        !has_newline_before_position(self.source, comment.span.start)
            || self.region_binds_comment_behind(comment.span)
    }

    /// Whether a comment may reach the output line end that a construct ending at `pos`
    /// defers a same-line `//` to. Two reads, both on the **in-source** axis (an owned
    /// comment counts: it occupies the line all the same), against the real source, so
    /// they stay true under [`Self::set_canonical`]. The on-page axis counts the same
    /// comments here; in-source is asked because the answer must be a fact of the source
    /// alone, never of what some printer has claimed, which is what keeps it the same on
    /// both passes:
    ///
    /// 1. **any** comment between `pos` and the end of the innermost enclosing statement
    ///    ([`Printer::enclosing_statement`]), behind whatever tokens: a lookup's brackets
    ///    and the call they are the callee of (`obj[fn() // c⏎.bar](); /* c1 */`), an
    ///    arrow body and a lookup on the arrow (`(() => fn() // c⏎.bar)[i] /* c1 */`), an
    ///    operator's right side, a following sibling in a list;
    /// 2. a **trailer** — a comment following content on its own line — that is the next
    ///    thing past the statement's end (or past `pos`, with no statement in reach) once
    ///    closing punctuation is stepped over: only whitespace and closers (`)` `]` `}`
    ///    `;` `,`) before it. A statement's own trailer (`fn().bar; // c1`), and one past an
    ///    enclosing block's `}`.
    ///
    /// The question a same-line-`//` deferral must ask before taking the line end for
    /// itself: whatever prints flat after `pos` carries such a comment onto the same
    /// output line, where it welds onto the deferred one (`// c // c1`, the second `//`
    /// becoming text of the first) or is reordered behind it (`/* c1 */ // c`), so the
    /// deferral is lossless only when this is false.
    ///
    /// ⚠️ The first read counts a comment of ANY kind, not only a trailer, because that is
    /// what makes the answer stable across passes. A comment behind further tokens moves
    /// with the layout: the expanded reprint can give it a line of its own (a block leading
    /// the next argument once the list breaks), so a trailer-only read expands on pass 1
    /// and collapses back on pass 2. The count of comments inside the statement does not
    /// move with the layout, and one the reprint carries past the statement's `;` is the
    /// second read's. The second read stays
    /// trailer-only and closer-bounded, as reading through closers is what makes it
    /// stable: the expanded reprint puts `);` on a line below the member. Both are
    /// conservative by design — a break the enclosing layout takes between the two (a
    /// broken list's own line, a block's `}`) only makes the caller's expansion unneeded,
    /// never wrong, and the expansion is the shape prettier prints anyway.
    pub(crate) fn comment_reaches_line_end_after(&self, pos: u32) -> bool {
        let from = match self.enclosing_statement.get() {
            Some(stmt) if stmt.start <= pos && pos <= stmt.end => {
                if self
                    .comments_in_source_between(pos, stmt.end)
                    .next()
                    .is_some()
                {
                    return true;
                }
                stmt.end
            }
            _ => pos,
        };
        self.comments_in_source_after(from).next().is_some_and(|c| {
            self.comment_follows_content_on_its_line(c)
                && self.source.as_bytes()[from as usize..c.span.start as usize]
                    .iter()
                    .all(|b| {
                        b.is_ascii_whitespace() || matches!(b, b')' | b']' | b'}' | b';' | b',')
                    })
        })
    }

    /// Whether a single comment occupies its own physical line — a line comment
    /// (always runs to end-of-line, so it owns whatever line it is on), or a block
    /// comment that starts a fresh line ([`Self::comment_follows_content_on_its_line`]).
    ///
    /// ⚠️ The `!is_block` short-circuit is a **layout** answer, and the reason this is
    /// not the predicate a comment-position seam wants: asked of a line comment it says
    /// "own line" whatever the author wrote before it on that line. A seam deciding
    /// which element a `//` trails must ask the physical question directly.
    ///
    /// A convergence state's build reads one block comment as own-line whatever the
    /// source holds ([`AssumedBreak::OwnLineComment`]).
    pub(crate) fn is_own_line_comment(&self, comment: &ast::Comment) -> bool {
        !comment.is_block
            || !self.comment_follows_content_on_its_line(comment)
            || self.assumed_break.get() == Some(AssumedBreak::OwnLineComment(comment.span.start))
    }

    /// Whether a multi-line block comment **prints as indented lines**
    /// ([`tsv_lang::is_indentable_block`]) — the form `build_comment_doc` reprints as a
    /// [`tsv_lang::doc::arena::DocNode::MultilineText`] whose newlines are hard lines.
    ///
    /// The layout question a *glued* multi-line comment poses, and **not** `multiline`:
    /// only this form carries a break out to the enclosing group.
    ///
    /// ⚠️ **Not** `DocArena::will_break` on the comment's doc, which answers `true` for
    /// both shapes: tsv emits a preserved block's interior through `literalline`s (a
    /// genuine newline in the output, so `fits` must see it), where prettier emits one
    /// opaque string. That difference is deliberate and lives in the renderer; the
    /// *layout* question is this one.
    pub(crate) fn block_comment_is_indentable(&self, comment: &ast::Comment) -> bool {
        tsv_lang::is_indentable_block(self.source, comment)
    }

    /// Whether a block comment in `(start, end)` sits **alone on its own physical
    /// line** — a newline both before it ([`Self::is_own_line_comment`]) *and* after
    /// it (toward the next comment, or `end` for the last). This is the idempotent key
    /// for "keep the comment on its own line and break the value below it" across a
    /// keyword/operator that itself breaks (the type-alias `=`): prettier preserves an
    /// isolated own-line block (`type X =⏎/* c */⏎Y`) but **collapses** a block merely
    /// glued to the value across the `=`-break (`type X =⏎/* c */ Y` → inline, then
    /// width decides). Keying on the newline *before* alone ([`Self::is_own_line_comment`])
    /// would spuriously force the break on already-broken output and lose idempotency —
    /// the same hazard [`Self::comment_hangs_next`] documents.
    pub(crate) fn block_comment_isolated_own_line_between(&self, start: u32, end: u32) -> bool {
        self.any_comment_on_page_with_next(start, end, |c, next| {
            self.block_comment_isolated_own_line(c, next)
        })
    }

    /// [`Self::block_comment_isolated_own_line_between`] for ONE comment, `next` being the
    /// following comment's start or the gap's end — the form an emitter walking a run asks
    /// of each comment in turn, so the gate and the emitter cannot answer differently
    /// ([`Self::comment_hangs_next`] states the same discipline for its own pair).
    ///
    /// Per comment, deliberately: prettier's `printLeadingComment` decides each separator
    /// from that comment's own two sides, so `/* c1 */ /* c2 */` written together on an own
    /// line keeps ONE line between them all (neither is isolated) while `/* c1 */⏎/* c2 */ v`
    /// splits after `c1` alone.
    pub(crate) fn block_comment_isolated_own_line(
        &self,
        comment: &ast::Comment,
        next: u32,
    ) -> bool {
        comment.is_block
            && self.is_own_line_comment(comment)
            && self.has_newline_between(comment.span.end, next)
    }

    /// Whether a comment must occupy its own line rather than gluing inline to the
    /// operator that precedes it: a line comment, a multiline block, or an own-line
    /// block (a newline precedes it). This is exactly the negation of the single-line
    /// glued block that
    /// [`build_rhs_comments_glued_opt`](Self::build_rhs_comments_glued_opt) hugs across
    /// a source newline, so the two stay in lockstep.
    ///
    /// The **operator→value** rule (assignment `=` and friends), as distinct from the
    /// **keyword→value** rule ([`Self::comments_force_own_line_between`]): the two
    /// differ on an own-line *single-line* block, which this hangs and that collapses.
    /// Both are right for their family — assignment preserves it
    /// (`assignment/rhs_block_comment_newline`), `as`/`keyof`/`export default` reflow
    /// it, and prettier agrees with each.
    ///
    /// ⚠️ A **line** comment satisfies this via `is_own_line_comment`'s `!is_block`
    /// disjunct, not via any newline scan — so this never collapses one, and reading
    /// the name as "own line means a newline precedes it" is a mistake that has been
    /// made. Open the definition before reasoning about a line comment here.
    pub(crate) fn comment_cannot_glue_to_operator(&self, comment: &ast::Comment) -> bool {
        comment.multiline || self.is_own_line_comment(comment)
    }

    /// Whether any comment in `[start, end)` forces a break **by a property the surrounding
    /// layout cannot manufacture** — a line comment, or a block whose own text spans lines.
    ///
    /// ⚠️ The **on-page** axis, deliberately: an owned comment is printed by its node's own
    /// doc rather than by the surrounding gap, but it still occupies the page, so a glued
    /// *multiline* block leading a parameter (`(/* a⏎b */ x) => …` — owned by `x`) breaks the
    /// signature exactly like an unowned one. Asking the emit axis here reports a region clear
    /// while its output spans three lines, which is hazard 2 in `docs/comments.md` and the
    /// standing rule that a layout gate is an on-page question.
    ///
    /// ⚠️ **Own-line-ness is deliberately NOT a disjunct here, and that is a STABILITY
    /// requirement rather than a scope choice.** It is the one break-forcing property a layout
    /// can *create*: break a parameter list and every comment glued to a `(` or a comma lands
    /// at a line start, becoming own-line in the output that a hug decision had already been
    /// taken on. A refusal that asks it over a region the break relocates is therefore
    /// self-fulfilling — `fn((/* c */ a,⏎⏎b) => call(a))` hugged on pass 1, the hug's own break
    /// moved `/* c */` to a line start, and pass 2 read it as forcing and expanded. That is an
    /// **F1 violation**, not a divergence, and `blanks:audit` is what catches it.
    ///
    /// A caller that genuinely needs the own-line kind must ask it only where breaking cannot
    /// introduce it — see [`Printer::arrow_trailing_param_comment_forces_break`], whose region
    /// sits *after* the last parameter, so a comment glued there stays glued to that parameter
    /// however the list breaks.
    pub(crate) fn range_has_layout_stable_break_forcing_comment(
        &self,
        start: u32,
        end: u32,
    ) -> bool {
        self.comments_on_page_between(start, end)
            .any(|comment| comment.multiline || !comment.is_block)
    }

    /// Check if a delimited list (tuple, type params, etc.) has line comments
    /// between any elements OR after the last element.
    ///
    /// Used to determine if a list should be forced to multiline formatting.
    pub(crate) fn has_line_comments_in_delimited_list<T, F>(
        &self,
        items: &[T],
        get_span: F,
        end_boundary: u32,
    ) -> bool
    where
        F: Fn(&T) -> Span,
    {
        let between = items.windows(2).any(|pair| {
            self.has_line_comments_between(get_span(&pair[0]).end, get_span(&pair[1]).start)
        });
        let trailing = items
            .last()
            .is_some_and(|last| self.has_line_comments_between(get_span(last).end, end_boundary));
        between || trailing
    }

    /// Check if a delimited list contains own-line single-line block comments.
    ///
    /// The per-comment classification is [`Printer::block_comment_owns_its_line`] — both
    /// halves read the SOURCE, never a neighbouring item's boundary — and that function
    /// carries the argument. What is this gate's own is the SCOPE it applies it over:
    /// which comments are in range, which are the list's rather than an element's, and
    /// whether an element follows at all.
    ///
    /// ⚠️ **This gate and the element→`,` seam must ask the same question.** The array
    /// literal proved the coupling: on the item-boundary reading the gate's blindness
    /// *cancelled* the seam's, so tightening either one alone lost a comment outright. The
    /// seam keys on the same source reading and partitions its gap by a split point
    /// ([`Printer::element_gap_split`]); a future family that strips a delimiter needs both
    /// halves, not just this one.
    ///
    /// `span` is the whole construct's span and only its ENDS are read (`span.start` as the
    /// opening delimiter, `span.end - 1` as the closing one), so the delimiter pair is the
    /// caller's business, not this function's: tuples and array patterns pass `[…]`,
    /// type-parameter/argument lists `<…>`, and the object pattern and specifier list
    /// `{…}`. Every such list is one delimiter byte at each end, which is the only shape
    /// assumption here — a caller whose node span runs PAST the closer (an object pattern's
    /// `: T` annotation) trims it back to the closer before calling.
    ///
    /// ⚠️ `get_printed_span` yields the item's **PRINTED** span, not necessarily its node
    /// span: the "inside an element" test below asks whether the ELEMENT'S OWN DOC prints
    /// the comment, and where a node's span was extended over an erased closer
    /// (`docs/comments.md` §The element-comma seam) it does not. The two coincide for most
    /// callers — a grouping paren is no node, so an argument's or a type item's span never
    /// swallows one — and differ exactly where the destructuring patterns' element ends
    /// past a stripped shell, which is why they narrow it
    /// ([`crate::ast::Expression::printed_end`]). Handing back the node span
    /// there counts a shell-interior comment as the element's, and it reaches no gate at
    /// all while the seam emits it.
    pub(crate) fn has_own_line_block_comments_in_bracket_list<T, F>(
        &self,
        span: Span,
        items: &[T],
        get_printed_span: F,
    ) -> bool
    where
        F: Fn(&T) -> Span,
    {
        let open_bracket = span.start;

        for comment in self.comments_in_source_between(open_bracket + 1, span.end - 1) {
            if !comment.is_block || comment.multiline {
                continue;
            }

            // Skip comments that are inside an element (they belong to that element, not this list).
            // Items are in source order and disjoint, so only the last one starting at or
            // before the comment can hold it — a search, not a scan, since both the comments
            // and the items can be many (a generated table with a comment per row).
            let after = items.partition_point(|e| get_printed_span(e).start <= comment.span.start);
            let inside_element =
                after > 0 && get_printed_span(&items[after - 1]).contains(comment.span);
            if inside_element {
                continue;
            }

            // Whether an element follows at all — the only thing the position of the next
            // element is still asked for, the glue half reading the source instead.
            //
            // ⚠️ `>=`, not `>`: an element GLUED to the comment starts exactly where the
            // comment ends (`[a,⏎/* c */b]`), and a strict `>` skipped it — so a comment
            // that plainly leads the next element fell through to the dangling arm and
            // expanded the list. That was **non-idempotent**, not merely a divergence: the
            // expanded print re-emits the run spaced (`/* c */ b`), which un-glues it, so
            // the second pass collapsed. All seven families carried it, and the space is
            // the only thing that ever distinguished them — authorship no reader could
            // see.
            let element_follows = items
                .last()
                .is_some_and(|e| get_printed_span(e).start >= comment.span.end);

            if self.block_comment_owns_its_line(comment, element_follows) {
                return true;
            }
        }
        false
    }

    /// Whether a bracketed comma list holds a comment that forces it OPEN.
    ///
    /// The three clauses every such list asks, stated once: a line comment in the
    /// opener→first-item gap, a line comment anywhere between or after the items, or an
    /// own-line single-line block comment ([`Self::has_own_line_block_comments_in_bracket_list`]).
    /// Held by the type-argument list, the type-parameter declaration and the
    /// import/export specifier list; a caller with a further question of its own `||`s it on.
    ///
    /// ⚠️ **The opener→first-item clause is the one that has been forgotten, and forgetting
    /// it loses content.** `has_line_comments_in_delimited_list` covers only *between* and
    /// *after* the items, so a `//` trailing the opener (`<// c⏎T>`) reaches no clause; the
    /// inline path then runs, emits block comments only, and the line comment is DROPPED.
    /// That is why the question lives here rather than at each site.
    ///
    /// The zero-comment window gate is an **on-page** question: it guards a LAYOUT
    /// decision, and an emit-keyed gate would skip an owned comment and answer for a page
    /// that is not empty. Every clause below is bounded within `span`, so with nothing on
    /// the page all three are provably false — this skips them on the common bare list.
    pub(crate) fn has_expanding_comments_in_bracket_list<T, F>(
        &self,
        span: Span,
        items: &[T],
        get_span: F,
    ) -> bool
    where
        F: Fn(&T) -> Span,
    {
        // An empty list short-circuits BEFORE the own-line-block clause, which reads
        // `element_follows: false` with no items and would call a lone own-line block in
        // an empty `<>` an expansion trigger.
        if items.is_empty() {
            return false;
        }
        if !self.has_comments_on_page_between(span.start, span.end) {
            return false;
        }
        self.has_expanding_line_comments_in_bracket_list(span, items, &get_span)
            || self.has_own_line_block_comments_in_bracket_list(span, items, &get_span)
    }

    /// The two LINE-comment clauses of [`Self::has_expanding_comments_in_bracket_list`] —
    /// a `//` in the opener→first-item gap, and one anywhere between or after the items.
    ///
    /// Split out for the caller whose own-line-BLOCK clause differs: the `with { … }`
    /// import-attribute clause, which must ask
    /// [`Printer::has_own_line_attribute_comments`] instead (a glued attribute makes the
    /// bracketed-list spelling non-idempotent — see that function). It is the only
    /// legitimate reason to bypass the three-clause predicate above; a caller with an
    /// *extra* question `||`s it onto that one rather than restating any clause here.
    ///
    /// ⚠️ **Both clauses take their bounds from `span`, and that is the point.** Restating
    /// them per site means restating the closing-delimiter offset, and the attribute clause
    /// got it wrong — it reached to the statement's `;` instead of the `}`, handing the
    /// `}`→`;` gap a second emitter on top of the caller's post-`;` run and DOUBLE-PRINTING
    /// every comment there (`docs/comments.md` §The element-comma seam). Deriving
    /// `span.end - 1` in one place makes that slip unspellable.
    pub(crate) fn has_expanding_line_comments_in_bracket_list<T, F>(
        &self,
        span: Span,
        items: &[T],
        get_span: F,
    ) -> bool
    where
        F: Fn(&T) -> Span,
    {
        let Some(first) = items.first() else {
            return false;
        };
        self.has_line_comments_between(span.start + 1, get_span(first).start)
            || self.has_line_comments_in_delimited_list(items, &get_span, span.end - 1)
    }
}
