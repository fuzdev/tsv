// Member shell runs: hoisted and transparent-head shells, pair layout, and the boundary questions

use super::super::helpers::{
    TypeParenRule, find_separator_position, outermost_paren, paren_shell_gaps, unwrap_parenthesized,
};
use super::super::{CommentFilter, CommentSpacing, Printer, TrailingBlock};
use super::{MemberPairLayout, MemberSeam, MemberShellRun, is_paren_union_member};
use crate::ast::{TSIntersectionType, TSParenthesizedType, TSType, TSUnionType};
use crate::printer::CommentVec;
use crate::printer::LeadingGlue;
use crate::printer::comments::TrailingBlank;
use crate::printer::{ShellLeadingRun, ShellPair};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// The DEFERRED half of an intersection first member's lifted run, and the inline half
    /// that stays behind — the run split at its first `//`.
    ///
    /// A union hoists its run whole: nothing is emitted between the member and the run, so
    /// an inline block travels along and still renders trailing the member, which is where
    /// prettier puts it too (`| a /* c1 */⏎// c2⏎| c`). An INTERSECTION cannot — the loop
    /// has already emitted `" &"` by the time it places the run, and a block renders where
    /// it is QUEUED, so a whole-run hoist lands it on the wrong side of the operator
    /// (`a & /* c1 */` for the author's `a /* c1 */ &`, which is also prettier's). So the
    /// prefix is handed back to the member and only the deferred tail travels.
    ///
    /// Returns `(inline_prefix, deferred_run)`. ⚠️ The two PARTITION the shell's trailing
    /// gap at one position — everything before the first `//` renders inline, everything
    /// from it on is deferred by [`Printer::push_trailing_comments_in_range`] anyway — so
    /// neither a drop nor a double-print is expressible ([`comments.md`](../../../../docs/comments.md)
    /// hazard 3). BOTH must be placed: the prefix into the member's own parts, ahead of
    /// the `" &"`, and the run wherever the boundary answers — which is why the sole
    /// caller is [`Self::push_hoisted_member_doc`], where the four parts of the shell are
    /// one body.
    fn intersection_hoisted_run_split(
        &self,
        original: &TSType,
        inner: &TSType,
    ) -> (Option<DocId>, DocId) {
        let gap_start = inner.span().end;
        let gap_end = original.span().end;
        // The split is the end of the LAST leading block, not the start of the first `//` —
        // the difference is the own-line signal. `push_trailing_comments_in_range` decides
        // each comment's line by asking `comment_has_newline_between(prev_end, …)`, and
        // `prev_end` opens at the window's start; opening it AT the `//` makes the emitter
        // read zero bytes before it and print it inline after the `&`, where prettier (and
        // tsv's own line-comment-led spelling) give it its own line. Opened at the `*/`, the
        // author's newline is still in the window and the run reads as written.
        //
        // With no leading block the split is `gap_start` and this is the whole gap, which is
        // the union's spelling exactly — the partition costs a line-led run nothing.
        let mut split = gap_start;
        for c in self.comments_to_emit_between(gap_start, gap_end) {
            if !c.is_block {
                break;
            }
            split = c.span.end;
        }
        let prefix = self.build_comments_between_filtered_opt(
            gap_start,
            split,
            CommentSpacing::Leading,
            // Block-only by construction — `split` is the FIRST line comment's start — so
            // the filter refuses nothing; it states the window's shape at the call site.
            CommentFilter::BlockOnly,
        );
        let run = self.with_stripped_paren_trailing_range(
            self.d().empty(),
            split,
            gap_end,
            TrailingBlock::Inline,
            // The intersection's answer: the member below re-reads this run as its LEADING
            // one, and `printLeadingComment` asks `isNextLineEmpty`, so a blank above has
            // nowhere to land ([`TrailingBlank`]).
            TrailingBlank::Drop,
        );
        (prefix, run)
    }

    /// The paren shell a union / intersection member's lifted trailing run comes OUT of —
    /// the pair whose printed form leaves that run at the MEMBER SEAM rather than owning it.
    ///
    /// **Not the redundancy question**, which is what
    /// [`redundant_member_shell`](super::redundant_member_shell) answers for the leading side. A trailing run lifts out of
    /// a REQUIRED pair just as readily: [`Self::paren_shell_retains_for_trailing_run`]
    /// grants the strip licence on the member SEPARATOR that follows the shell
    /// ([`Self::type_member_separator_follows`]), never on whether the parens survive — so
    /// `((a: 1) => void // c⏎)` prints its required `(`…`)` and defers the run past the `)`
    /// all the same. What decides where the run belongs is therefore the printed pair's
    /// SHAPE.
    ///
    /// Exactly two member pairs EXPAND, and both own the shell's trailing gap themselves,
    /// printing the run at their own interior indent — which is also where the reparse
    /// reads it back:
    ///
    /// - `build_parenthesized_union_doc`, whose `(` and `)` take their own lines around the
    ///   inner union's members (`union_intersection_retained_paren_line_comment`,
    ///   `array_paren_union_member_line_comment`);
    /// - `build_parenthesized_intersection_trailing_object_doc`, whose aligned `})` closer
    ///   holds the run at the `)` column — the sanctioned
    ///   `retained_paren_shell_trailing_comment_run` divergence, reachable from a union
    ///   member only ([`MemberSeam`]).
    ///
    /// Every other pair is the bare `("(", inner, ")")` wrapper, which rides the inner
    /// type's own first and last lines: the run lands past the `)` on the member's line and
    /// is the seam's to place. Both gates read `member_parens` first because
    /// `Printer::build_type_doc_maybe_parens_impl` does — a one-member composite passes
    /// `|_| false` ([`union_member_parens`](super::union_member_parens)), and with no required pair to print, even a
    /// paren-union member strips like any other. ⚠️ That guard is **builder symmetry, not a
    /// pinned behaviour**: every shape reachable through it is already declined by the
    /// RETAIN gate below (a sole member has no separator after it, so its shell keeps its
    /// parens), and no probe separates the two spellings. It stays because a predicate that
    /// must agree with a builder should read what the builder reads; dropping it can only
    /// ever over-decline, and silently.
    ///
    /// A redundant shell is admitted by this same rule rather than as a separate case:
    /// both expanding shapes have a union / intersection inner, whose parens are always
    /// REQUIRED, so no redundant shell can reach either arm.
    fn member_seam_trailing_shell<'t>(
        &self,
        t: &'t TSType,
        member_parens: TypeParenRule,
        seam: MemberSeam,
    ) -> Option<&'t TSParenthesizedType> {
        if self.member_pair_layout(t, member_parens, seam).expands() {
            return None;
        }
        outermost_paren(t)
    }

    /// Which pair a union / intersection member prints — see [`MemberPairLayout`] for why
    /// this is one function and not a branch in each of its two readers.
    pub(super) fn member_pair_layout(
        &self,
        t: &TSType,
        member_parens: TypeParenRule,
        seam: MemberSeam,
    ) -> MemberPairLayout {
        // `member_parens` first because `Printer::build_type_doc_maybe_parens_impl` gates
        // its whole paren arm on it: with no required pair to print, even a paren-union
        // member strips like any other. A one-member composite passes `|_| false`
        // ([`union_member_parens`]).
        if !member_parens(self, t) {
            return MemberPairLayout::None;
        }
        if is_paren_union_member(self.view, t) {
            return MemberPairLayout::ParenUnion;
        }
        if seam == MemberSeam::Union && self.aligned_trailing_object_shell(t).is_some() {
            return MemberPairLayout::AlignedObject;
        }
        MemberPairLayout::Flat
    }

    /// A union / intersection member whose paren shell lifts a trailing comment run out of
    /// itself ([`Self::member_seam_trailing_shell`]) — the shape whose lifted run must be
    /// built at the MEMBER SEAM rather than inside the member's own offset. Returns the
    /// fully-unwrapped
    /// inner for the caller to build there, the run appended via
    /// [`Printer::with_stripped_paren_trailing`]. Building the inner re-prints whatever
    /// pair the member needs, so a REQUIRED one is not lost by the unwrap — only its flat
    /// shape is relied on.
    ///
    /// One predicate, two containers, because it is one question — the lifted run is a
    /// deferred `line_suffix` whose own break renders at the indent it was QUEUED at, and
    /// each container queued it somewhere the reparse does not put it. The union built it
    /// inside the per-member `align(2)`, two columns past the `|`; the intersection built
    /// it outside the continuation `indent`, one level short of it. Pass 2 — which finds
    /// the same comment in the member GAP, the parens gone — agreed with prettier at both,
    /// so both were F1 violations against the same fixed point. What each caller then does
    /// with the run differs, because the containers' own layouts do (see
    /// [`Self::build_union_member_doc`] and the intersection's `held_trailing_run`).
    ///
    /// Prettier reaches the same two places by two different routes, and neither is a
    /// renderer rule: in a union its `handleUnionTypeComments` binds every in-union comment
    /// to the PRECEDING member, and `union-type.js` then prints a comment-carrying member
    /// as `printComments(align(2, typeDoc))` — comments OUTSIDE the offset, the source
    /// comment there saying so in as many words ("We want to align the children but without
    /// its comment") — unless the member has LEADING comments, when the whole
    /// comment-wrapped doc goes inside instead. In an intersection that handler does not
    /// fire, so an own-line comment attaches as the NEXT member's leading comment and
    /// prints inside that member's `indent`.
    ///
    /// ⚠️ **`has_leading_comments` is therefore the UNION's question, and only the
    /// union's.** Both arms of its split are observable, which is what makes the condition
    /// load-bearing there in both directions rather than mere caution
    /// ([`Self::union_member_has_leading_comments`] draws the window, and reads the
    /// member's leading printed EDGE as well as its own shell). The intersection passes
    /// `false`: with no handler to fire, prettier's oracle says nothing about the shape at
    /// that seam, and its own answer — the run at the boundary's indent — is the same
    /// whether or not something leads the member
    /// ([`Self::intersection_member_hoisted_shell`]).
    ///
    /// ⚠️ **The decline was carrying a second, unstated duty: it kept
    /// `build_parenthesized_type_unwrap_doc` in play as the shell's leading-run emitter.**
    /// Building the inner drops the shell and every comment it holds, so a caller that
    /// hoists past a non-empty leading region must emit that region itself
    /// ([`Self::push_hoisted_member_doc`]) or the run is a DROP
    /// ([`comments.md`](../../../../docs/comments.md) hazard 1), not a relocation.
    pub(super) fn member_hoisted_trailing_shell<'t>(
        &self,
        t: &'t TSType,
        member_parens: TypeParenRule,
        seam: MemberSeam,
        has_leading_comments: bool,
    ) -> Option<&'t TSType>
    where
        'a: 't,
    {
        // A pair whose printed form leaves the run at the SEAM — redundant, or required
        // and flat ([`Self::member_seam_trailing_shell`]).
        let shell = self.member_seam_trailing_shell(t, member_parens, seam)?;
        // A RETAINED shell prints its own parens and keeps the run between them, where the
        // author wrote it — that run is the shell's interior, not the member seam.
        if self.paren_shell_retains_for_trailing_run(shell) {
            return None;
        }
        // Prettier's `hasComment(node, Leading)` arm — the caller's to answer, since which
        // comments actually LEAD a member is the container's layout question.
        if has_leading_comments {
            return None;
        }
        let (_, trailing) = paren_shell_gaps(self.view, shell);
        // A run a retained arrow-return shell claims is that shell's to print.
        if self.type_trailing_gap_claimed(trailing.start, shell.span.end) {
            return None;
        }
        let mut run = self
            .comments_to_emit_between(trailing.start, trailing.end)
            .peekable();
        run.peek()?;
        // The run must have a DEFERRED BREAK to place, and a `//` is the only thing that
        // puts one there ([`Printer::push_trailing_comments_in_range`] defers everything
        // from the first line comment on). A run of blocks alone renders INLINE, so it has
        // no break whose indent could be wrong — the whole question this hoist answers —
        // and moving it would relocate a comment for nothing
        // (`retained_paren_intersection_member_comment`'s `(a & b /* c */) | c`, where the
        // block would escape the parens the author wrote it inside).
        if !run.any(|c| !c.is_block) {
            return None;
        }
        Some(unwrap_parenthesized(self.view, t))
    }

    /// Whether a union member carries LEADING comments — prettier's
    /// `hasComment(node, CommentCheckFlags.Leading)`, the predicate `union-type.js` splits
    /// on, asked so that it agrees with what THIS printer emits rather than only with
    /// where the source put the bytes.
    ///
    /// Two regions answer it, and they answer differently. The member's own paren **shell**
    /// prints its leading run glued whatever the authoring (`| (/* c */ a` strips to
    /// `| /* c */ a`), so any comment there counts. In a LATER member's **union gap** only
    /// the INLINE half does: the layout relocates an own-line gap comment ABOVE the `| `
    /// ([`Self::union_gap_inline_run_start`] draws exactly that split), where the reparse
    /// reads it as the PREVIOUS member's trailing run — so counting it would make this
    /// predicate contradict its own output one pass later. That is not hypothetical: it is
    /// the shape a blank injected after the `|` produces (`| z⏎|⟨blank⟩ /* c */ a // t`,
    /// found by `blanks:audit`), where the comment is past the `|` in source and above it
    /// in the output.
    /// [`Self::union_member_has_leading_comments`] with the FIRST member's run start as the
    /// layout that emits it knows it (`run_start`, [`Self::build_union_type_doc_inner`]):
    /// a run handed in from the enclosing seam sits ahead of `union.span.start`, outside
    /// the window that predicate reads, yet it prints after the first member's `| `
    /// exactly as an in-span run does — and the reparse reads it back as the member's
    /// (`| /* a */ T`), so every layout question keyed on "the first member carries a
    /// leading run" must count it, or the answer flips between passes.
    pub(super) fn union_member_has_leading_run(
        &self,
        union: &TSUnionType,
        i: usize,
        run_start: u32,
    ) -> bool {
        (i == 0 && run_start < union.span.start) || self.union_member_has_leading_comments(union, i)
    }

    /// Where the UNION-bound part of a handed run ends — the SPLIT prettier makes in a
    /// run the enclosing seam handed in, stated as a position both halves take.
    ///
    /// Prettier binds each comment from its own two sides (`printLeadingComment`), so a
    /// run ahead of the union's head is not one claim: the comments that END THEIR LINE
    /// are the union's and print ahead of the pipe its broken layout synthesizes, while
    /// the tail the author GLUED to that head leads the first member and prints after it
    /// (`= /* c1 */⏎/* c2 */ A | B | C` → `=⏎/* c1 */⏎| /* c2 */ A⏎| B`). Taking the whole
    /// run into the member instead put the author's own break inside the member's align
    /// (`| /* c1 */⏎  /* c2 */ A`), and leaving the whole run to the seam stranded the
    /// glued tail ahead of the pipe (`/* c2 */ | A`) — a form prettier never emits.
    ///
    /// So the member-bound tail is the maximal suffix of SINGLE-LINE blocks each glued to
    /// what follows it; everything before is union-bound. A MULTI-LINE block is the
    /// union's even glued to the head (prettier's binding for a block outside the span —
    /// see [`Self::union_prints_hugged_with`]), so it ends the tail rather than joining
    /// it. With nothing glued the whole run is union-bound; with the whole run glued
    /// nothing is, and the result is `run_start`.
    ///
    /// Only the OUT-OF-SPAN region splits: a run the author wrote after an authored `|`
    /// is inside the union, where prettier keeps the member's whole run after the pipe
    /// (`| /* c1 */⏎  /* c2 */ A`) — the shape this split exists to keep out of the
    /// out-of-span case.
    pub(super) fn union_bound_handed_run_end(&self, union: &TSUnionType, run_start: u32) -> u32 {
        if run_start >= union.span.start {
            return run_start;
        }
        // The LAST comment that ends the member-bound tail — the last one that is not a
        // single-line block glued to what follows it. Its own end is the split; with none,
        // every comment is glued and nothing is union-bound.
        self.comments_to_emit_between(run_start, union.span.start)
            .filter(|c| c.multiline || !self.comment_hugs_next(c))
            .last()
            .map_or(run_start, |c| c.span.end)
    }

    fn union_member_has_leading_comments(&self, union: &TSUnionType, i: usize) -> bool {
        let member = self.view.ty(self.view.ty_list(union.types)[i]);
        let member_start = member.span().start;
        if self.has_comments_to_emit_between(
            member_start,
            unwrap_parenthesized(self.view, member).span().start,
        ) {
            return true;
        }
        // The same run one link DOWN, at the member's leading printed EDGE
        // (`| ((⏎// c⏎B)[] // t⏎)`): the shells strip, so it prints ahead of the member's
        // first code token just as the member's own shell's would, and the reparse reads
        // it from the member's leading gap ([`Printer::leading_edge_printed_run`]). The
        // window above cannot see it — it closes at the UNWRAPPED member, which for an
        // edge shell is the suffixed type, whose own start is already past the run.
        //
        // Split like the union gap below and for the same reason: a LATER member's
        // own-line comment is relocated ABOVE the `| `, where pass 2 reads it as the
        // previous member's trailing run, so counting it would make this predicate
        // contradict its own output one pass later.
        if let Some(edge) = self.leading_edge_printed_run(member) {
            let run: CommentVec<'_> = self
                .comments_to_emit_between(edge.start, edge.end)
                .collect();
            if i == 0 || self.union_gap_inline_run_start(&run) < run.len() {
                return true;
            }
        }
        let gap_start = self.union_member_leading_start(union, i);
        if i == 0 {
            // The FIRST member's whole gap run is emitted after its `| `, own-line comments
            // included: there is no earlier member for one to be relocated onto, so the
            // split below has nothing to split.
            return self.has_comments_to_emit_between(gap_start, member_start);
        }
        let run: CommentVec<'_> = self
            .comments_to_emit_between(gap_start, member_start)
            .collect();
        self.union_gap_inline_run_start(&run) < run.len()
    }

    /// The comment region a LATER intersection member's transparent one-member composite
    /// owes this seam — its authored `|` / `&` (through the shell around it) to the member
    /// it prints as — where that region holds a **line** comment (`B & (| // c⏎A)`).
    ///
    /// The composite prints as its member, the operator dropped, so the `//` the author
    /// wrote after it is in the member's LEADING gap once the shell strips, exactly where
    /// the operator-less shell authoring `B & (// c⏎A)` puts its own: the comment leads the
    /// member on its own line under the `&`
    /// ([`Self::intersection_member_shell_leading_run_ends_line`] opens the boundary, and
    /// the member body emits the run ahead of the member with the region CLAIMED, so the
    /// composite's own head-gap emitter stands down —
    /// [`Printer::composite_head_region_claimed`]). Left to the composite, the union laid
    /// the run out by its own leading-pipe rule (`| // c⏎  A`, which after `&` does not even
    /// reparse) and the intersection kept an indent shell the reparse read one level
    /// shallower — two fixed points, or none, for one program
    /// (`intersection_member_single_member_head_line_comment`).
    ///
    /// Only the transparent-composite shape, and only a `//`: a shell's OWN leading run
    /// has its emitters (the hoist, the strip arm), an edge shell one link inside a
    /// suffixed member has its required pair, and a block in the head gap already lands
    /// where the seam would put it. The window is the leading-edge claim's
    /// ([`Printer::leading_edge_shell_line_comment_claim`]), so the emission and the
    /// composite's decline name one region.
    pub(super) fn later_member_transparent_head_line_comment_claim(
        &self,
        t: &TSType,
    ) -> Option<Span> {
        self.transparent_sole_member(unwrap_parenthesized(self.view, t))?;
        self.leading_edge_shell_line_comment_claim(t)
    }

    /// [`Self::member_hoisted_trailing_shell`] at the INTERSECTION seam, for a member at
    /// any position — the `false` is the seam's answer, not a caller's convenience.
    ///
    /// The leading-comment decline is prettier's UNION rule (`handleUnionTypeComments` +
    /// `union-type.js`'s leading split, spelled here by
    /// [`Self::union_member_has_leading_comments`]); no such handler fires for an
    /// intersection, so on the oracle side it does not apply at that seam at all. What the
    /// decline was ALSO doing — keeping `build_parenthesized_type_unwrap_doc` in play as
    /// the shell's leading-run emitter — is now
    /// [`Self::push_hoisted_member_doc`]'s, and the two are a PAIR: dropping the
    /// decline without it loses every block-leading shell's run outright
    /// ([`comments.md`](../../../../docs/comments.md) hazard 1).
    pub(super) fn intersection_member_hoisted_shell<'t>(
        &self,
        t: &'t TSType,
        member_parens: TypeParenRule,
    ) -> Option<&'t TSType>
    where
        'a: 't,
    {
        self.member_hoisted_trailing_shell(t, member_parens, MemberSeam::Intersection, false)
    }

    /// Build a LATER member whose transparent composite's head gap holds a `//`
    /// ([`Self::later_member_transparent_head_line_comment_claim`]) into `parts`: the run
    /// first, own-line ahead of the member, then the member with the region claimed so the
    /// composite's own head-gap emitter — and the shell's, one layer out — stand down
    /// ([`comments.md`](../../../../docs/comments.md) hazard 3). Both loops build the member
    /// through this, so the two cannot answer one authoring two ways.
    pub(super) fn push_transparent_head_member_doc(
        &self,
        parts: &mut DocBuf,
        member: &TSType,
        claim: Span,
        member_parens: TypeParenRule,
    ) {
        // The MEMBER GAP's own emitter, for the reason
        // [`Self::intersection_member_shell_run`] gives: the shell is gone, so this run is
        // the gap's, and the shell's own [`ShellPair::Stripped`] collapse answers neither
        // of the two questions the gap has. It spaces every block, so a block the author
        // gave its own line after the dropped operator came back GLUED to the member
        // (`N & (⏎// x⏎|⏎/* d */⏎O)` → `/* d */ O`); and its blank test is a newline COUNT,
        // which reads the dropped operator's own line as an author blank and FABRICATES
        // one (`comments.md` hazard 5 — its own fixed point, so only a prettier `compare`
        // finds it). Both are `push_leading_comment_run`'s already
        // (`union_member_shell_dropped_operator_blank`).
        self.push_leading_comment_run(
            parts,
            self.comments_to_emit_between(claim.start, claim.end),
            claim.end,
            LeadingGlue::Adjacent,
        );
        parts.push(self.with_claimed_shell_leading_run(Some(claim), || {
            self.build_type_doc_maybe_bare_parens(member, member_parens)
        }));
    }

    /// Build a HOISTED intersection member into `parts` and hand back the trailing run held
    /// for the boundary that follows it — the WHOLE partition of the shell, in one place
    /// because it is one partition.
    ///
    /// A hoisted shell splits four ways, and every part is a comment that must print
    /// exactly once:
    ///
    /// - the shell's **leading run**, ahead of the member. The hoist builds the member from
    ///   [`unwrap_parenthesized`], which drops the shell and every comment in its leading
    ///   gap, so a site that skipped this DROPPED it
    ///   ([`comments.md`](../../../../docs/comments.md) hazard 1) — measured at 12 of a
    ///   320-case leading-comment sweep, every one a `/* c */` the author wrote inside the
    ///   parens. The window is [`paren_shell_gaps`]' deep leading half (redundant layers
    ///   strip as a unit) and the emission is
    ///   [`Printer::push_paren_shell_leading_run`] — the same one the stripped shell would
    ///   have used itself, so separators and author blanks read identically whichever side
    ///   of the hoist prints it. It stands down where an ENCLOSING gap already claimed the
    ///   run ([`Printer::shell_leading_run_claimed`]). ⚠️ **That stand-down is now the
    ///   common case, not the exception**: the member gap claims every run that keeps a
    ///   line of its own ([`Self::intersection_member_shell_run`]), so what reaches this
    ///   emission is exactly the runs the [`ShellPair::Stripped`] collapse is right for —
    ///   a block the author glued. The doc here used to read "a `//`-leading shell is
    ///   claimed upstream and a block run never is", which was true only while no member
    ///   seam claimed a block;
    /// - the **member**, `member_doc`, built by the caller because the compact and
    ///   forced-multiline layouts build it differently;
    /// - the trailing run's **inline prefix**, which stays on the member's own side of the
    ///   `&` the caller emits next ([`Self::intersection_hoisted_run_split`]);
    /// - the **deferred tail**, returned rather than pushed, because only the boundary
    ///   FOLLOWING the member can queue it at the indent it will flush at.
    ///
    /// ⚠️ **Three sites take this hoist** — the compact path's first member, the
    /// forced-multiline path's first member, and every later member's body — and a site
    /// that forgets a part is a DROP while one that repeats a part is a DOUBLE-PRINT
    /// (hazards 1 and 3). Spelled once, neither is expressible.
    pub(super) fn push_hoisted_member_doc(
        &self,
        parts: &mut DocBuf,
        member: &TSType,
        inner: &TSType,
        member_doc: DocId,
    ) -> DocId {
        if let Some(shell) = outermost_paren(member) {
            let (leading, _) = paren_shell_gaps(self.view, shell);
            if !self.shell_leading_run_claimed(shell.span.start, leading.end) {
                self.push_paren_shell_leading_run(
                    parts,
                    leading.start,
                    leading.end,
                    ShellLeadingRun::Here,
                    ShellPair::Stripped,
                );
            }
        }
        parts.push(member_doc);
        let (prefix, run) = self.intersection_hoisted_run_split(member, inner);
        parts.extend(prefix);
        run
    }

    /// [`Self::intersection_member_hoisted_shell`] for an intersection's FIRST member,
    /// skipped outright on a comment-free intersection — the caller's own window search
    /// (`has_comments`) has already proved no gap holds anything, and this would otherwise
    /// be two comment searches on every intersection printed. The forced-multiline path
    /// passes `true`: it is reached only because a comment is in play.
    pub(super) fn intersection_first_hoisted_shell<'t>(
        &self,
        intersection: &'t TSIntersectionType,
        member_parens: TypeParenRule,
        has_comments: bool,
    ) -> Option<&'t TSType>
    where
        'a: 't,
    {
        if !has_comments {
            return None;
        }
        self.intersection_member_hoisted_shell(
            self.view.ty(self.view.ty_list(intersection.types)[0]),
            member_parens,
        )
    }

    /// Prettier's `hasLeadingOwnLineComment(originalText, node)` disjunct
    /// (`printIntersectionType`'s "no object is involved" arm), asked for the INLINE loop
    /// over the one region its router cannot see: the PREVIOUS member's paren shell.
    ///
    /// ⚠️ **The blind spot is a fact about tsv's AST, not about the rule.** The router's
    /// window runs between the member SPANS
    /// ([`Self::intersection_has_isolated_member_comment`]), and tsv KEEPS the
    /// `TSParenthesizedType` node — so a run the author wrote inside the shell falls before
    /// the paren's span end, the between-members window is empty, and the whole
    /// forced-multiline path (which spells this same rule as its own `leading_run_ends_line`)
    /// is never routed to. Prettier's parser drops the paren before printing, so the same
    /// comments simply lead the next member and its existing disjunct sees them. Widening
    /// the router's window to the member's PRINTED end would answer it there instead; asked
    /// here, the rule stays where prettier asks it and no other gap scan's window moves.
    ///
    /// **This is the question prettier asks of the SOURCE, not of what tsv did with the
    /// run.** A member whose pair EXPANDS keeps the run between its own `(`…`)`
    /// (`a & (⏎| b⏎| c // c1⏎// c2⏎) & { x: X }`) and the boundary still opens, because
    /// prettier — which has no pair there at all — opens it too. Only a **retained** shell
    /// declines: it ends no line at the boundary because nothing follows it that the run
    /// could lead ([`Self::paren_shell_retains_for_trailing_run`], the same predicate the
    /// strip itself is decided by). The window is the DEEP gap ([`paren_shell_gaps`]),
    /// redundant layers stripping as a unit.
    ///
    /// ⚠️ **`hasLeadingOwnLineComment` is asked of a LEADING run, so a comment on the
    /// member's OWN line is not in it.** That comment is the member's trailing one — it
    /// binds above, not below — and prettier's arm chain never sees it here, so an
    /// object-adjacent boundary hugs and the run rides out to the statement's tail, which
    /// is prettier's answer at every position (`({ x: X } // c⏎) & C` → `{ x: X } & C; // c`).
    /// Only a comment that also STARTS a line can lead the member below
    /// ([`Printer::comment_follows_content_on_its_line`]) — which is exactly the filter the
    /// forced-multiline path's own `leading_run_ends_line` already gets for free, its
    /// `own_line_leading` collection having dropped the `&`-line prefix before the
    /// predicate runs. Asked without it, the two paths spelled one rule two ways and the
    /// single-comment run opened a boundary prettier hugs.
    fn intersection_boundary_leading_run_ends_line(&self, prev: &TSType) -> bool {
        let Some(shell) = self.boundary_relocating_shell(prev) else {
            return false;
        };
        let (_, trailing) = paren_shell_gaps(self.view, shell);
        self.comments_to_emit_between(trailing.start, trailing.end)
            .any(|c| !self.comment_follows_content_on_its_line(c) && !self.comment_hugs_next(c))
    }

    /// The paren shell a boundary may have to open for: one the trailing-run rule
    /// STRIPS, so whatever it holds is RELOCATED by the printer rather than kept between
    /// the author's own parens.
    ///
    /// The shared decline of the two predicates around it, because it is one sentence for
    /// both regions — a bare member has no shell to relocate out of, and a RETAINED shell
    /// prints its own `(`…`)` with the run still inside, so nothing moves and no boundary
    /// has to make room. Spelled twice it would be two chances to disagree about which
    /// shells relocate, which is exactly the question both predicates exist to answer.
    fn boundary_relocating_shell<'t>(&self, member: &'t TSType) -> Option<&'t TSParenthesizedType> {
        outermost_paren(member).filter(|shell| !self.paren_shell_retains_for_trailing_run(shell))
    }

    /// The **other** region prettier's `hasLeadingOwnLineComment(originalText, node)`
    /// covers and tsv's router cannot see: the member's OWN paren shell's leading gap.
    ///
    /// Prettier's parser drops the paren, so a run the author wrote just inside it simply
    /// leads the member and its existing disjunct sees it. tsv keeps the
    /// `TSParenthesizedType`, so that run falls INSIDE the member's span and the
    /// between-members window ([`Self::intersection_has_isolated_member_comment`]) is
    /// empty — the sibling blind spot to
    /// [`Self::intersection_boundary_leading_run_ends_line`]'s, one member over. The
    /// printer relocates the run ahead of the member all the same, so a boundary that
    /// hugs past it drops the member onto a line one level shallower than every other
    /// continuation, and the reparse — which now reads the run out of the operator gap,
    /// where its own isolation forces the break — puts it back. Two passes, two forms
    /// (`Z & (// L⏎↹{ x: X } // c1⏎↹// c2⏎) & C`).
    ///
    /// ⚠️ **No `comment_follows_content_on_its_line` filter here, unlike the sibling.**
    /// That filter is what keeps a `//` on the PREVIOUS member's own line read as that
    /// member's trailing comment; everything in this gap leads the member by
    /// construction, which is what makes it prettier's question directly.
    ///
    /// ⚠️ **And no run-indent constraint.** The sibling carries one because a lifted
    /// TRAILING run is a deferred `line_suffix` that renders at the indent it was QUEUED
    /// at. A leading run is real hardlines inside the member's own parts, so it moves with
    /// whatever indent the boundary chooses and cannot be opened at the wrong one.
    ///
    /// A shell the trailing-run rule RETAINS declines for the sibling's reason, which is
    /// why the two share it ([`Self::boundary_relocating_shell`]): its run prints between
    /// the author's own parens, so nothing is relocated.
    fn intersection_member_shell_leading_run_ends_line(&self, cur: &TSType) -> bool {
        // A `//` in a transparent composite's head gap always ends its line, and the
        // body emits it ahead of the member ([`Self::later_member_transparent_head_line_comment_claim`]).
        if self
            .later_member_transparent_head_line_comment_claim(cur)
            .is_some()
        {
            return true;
        }
        let Some(shell) = self.boundary_relocating_shell(cur) else {
            return false;
        };
        let (leading, _) = paren_shell_gaps(self.view, shell);
        self.comments_to_emit_between(leading.start, leading.end)
            .any(|c| !self.comment_hugs_next(c))
    }

    /// Prettier's `hasLeadingOwnLineComment(originalText, node)` disjunct on
    /// `printIntersectionType`'s "no object is involved" arm — **re-applied to whatever the
    /// arm chain hugged**, and asked over both paren-shell regions tsv's AST hides from the
    /// router, as the one question it is: *must this boundary open for a relocated shell
    /// run?*
    ///
    /// Prettier's chain answers a both-objects boundary BEFORE this predicate is ever asked,
    /// so the same question has to be put again to whatever hugged; and both regions fall
    /// INSIDE a member's span (tsv keeps the `TSParenthesizedType`), so
    /// [`Self::intersection_has_isolated_member_comment`]'s between-members window sees
    /// neither. A run that ends a line has no line to end on a boundary that hugs, so it
    /// rides out to the statement's own tail — past a `;` the reparse cannot re-break.
    ///
    /// The two regions carry different qualifiers, which is the whole reason they are one
    /// function rather than two call sites:
    ///
    /// - the PREVIOUS member's TRAILING gap ([`Self::intersection_boundary_leading_run_ends_line`])
    ///   is a lifted run — a deferred `line_suffix` rendering its break at the indent it was
    ///   QUEUED at — so it opens the boundary only where that indent already matches
    ///   (`run_indent_follows_boundary`), or one non-idempotency is traded for another;
    /// - this member's own LEADING gap ([`Self::intersection_member_shell_leading_run_ends_line`])
    ///   is real hardlines inside the member's own parts, so it moves with whatever indent
    ///   the boundary chooses and carries no such qualifier.
    ///
    /// ⚠️ **Both loops ask this, and that is what the one function is for.** The compact and
    /// forced-multiline paths are twins, and a boundary rule held at one of them lets a
    /// single authoring reach two fixed points depending on whether some unrelated gap
    /// happens to carry an isolated comment — the standing hazard this module keeps hitting,
    /// and exactly how the second region went ungraded on the multiline route.
    pub(super) fn intersection_boundary_opens_for_shell_run(
        &self,
        prev: &TSType,
        cur: &TSType,
        shell_run: Option<&MemberShellRun>,
        run_indent_follows_boundary: bool,
    ) -> bool {
        // ⚠️ **The member gap's OWN run answers first, from the resolved value rather than
        // from a predicate of its own** — it is emitted with real hardlines at the member
        // gap ([`Self::push_member_shell_run_body`]), so a boundary that hugs past it puts
        // those breaks OUTSIDE the continuation `indent` and the member lands at column
        // zero (`{ a: 1 } & /* c */⏎D`, against the shell-free authoring's indented form,
        // which is also prettier's).
        //
        // The predicate below cannot stand in for it: its window is the shell's own
        // leading gap, where the CLAIM's reaches past a transparent composite's dropped
        // operator ([`Self::member_shell_own_line_run_region`]). A run that sits entirely
        // in that widened part (`{ a: 1 } & (⏎|⏎/* c */⏎D)`) is invisible here, and every
        // object-free boundary only hid it by breaking anyway on the neither-is-object
        // arm. One trigger, one window
        // ([`Self::stripped_shell_hoist_composite_head`]'s ⚠️ states the same rule for the
        // union's).
        shell_run.is_some()
            || (run_indent_follows_boundary
                && self.intersection_boundary_leading_run_ends_line(prev))
            || self.intersection_member_shell_leading_run_ends_line(cur)
    }

    /// Where a union member's own leading region opens: the union's span start for the
    /// FIRST member, just past the `|` separator for every later one.
    ///
    /// The separator is the boundary because prettier's `handleUnionTypeComments` binds
    /// every comment in a union to its PRECEDING member as a trailing comment, so what
    /// sits before the `|` belongs to the member above and must not decide anything about
    /// this one (`z /* p */ | (a // c⏎// c2) | c` hoists, and prettier agrees). With no
    /// separator between them — the leading-`|`-less first member, or a malformed gap —
    /// the previous member's end is the conservative fallback.
    fn union_member_leading_start(&self, union: &TSUnionType, i: usize) -> u32 {
        if i == 0 {
            return union.span.start;
        }
        let prev_end = self
            .view
            .ty(self.view.ty_list(union.types)[i - 1])
            .span()
            .end;
        find_separator_position(
            self.source,
            prev_end,
            self.view.ty(self.view.ty_list(union.types)[i]).span().start,
            b'|',
        )
        .map_or(prev_end, |sep| sep + 1)
    }
}
