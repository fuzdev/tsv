// Union member docs: leading and separator comment runs, member shells, and per-member Doc building

use super::super::helpers::{
    TypeParenRule, find_separator_position, paren_shell_gaps, unwrap_parenthesized,
};
use super::super::{CommentFilter, CommentSpacing, Printer, TrailingBlock};
use super::{
    IntersectionMemberFacts, MemberPairLayout, MemberSeam, MemberShellRun, ShellRunOwnLine,
    redundant_member_shell,
};
use crate::ast::{Comment, TSIntersectionType, TSType};
use crate::printer::CommentVec;
use crate::printer::LeadingGlue;
use crate::printer::comments::TrailingBlank;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    //
    // Union Types
    //

    /// The FULL leading comment run (block + line) inside a **redundant** parenthesized
    /// union member — one whose parens the comment-free rule strips (`(b)` → `b`,
    /// `!type_needs_parens_in_union_or_intersection`), so the comment cannot stay "inside"
    /// parens that don't survive — whose leading gap holds a **line** comment. Covers the
    /// pure-line (`(// c⏎ b)`), mixed (`(/* b */ // c⏎ b)`), and trailing (`(// c⏎ b /* t */)`)
    /// shells uniformly: the whole run hoists losslessly — the leading block + line each on
    /// their own line before the `| ` (this run, via [`Self::push_union_member_leading_run`]),
    /// the trailing comment appended to the member via [`Self::with_stripped_paren_trailing`].
    /// Declines a **retained**-paren member (union / intersection / function / conditional —
    /// its comment stays inside, the arms further down) and a non-paren member. Requires a
    /// comment that KEEPS ITS OWN LINE ([`Self::member_shell_run_keeps_its_line`]): a gap
    /// whose every block is glued (`(/* b */ b)`), or a comment-free one, keeps its block
    /// inline and is already idempotent, so it returns empty (the general member arm).
    /// Peels every redundant nesting layer (`((// c⏎ b))` → `b`) to match the detection
    /// window. The narrow shared [`Self::stripped_paren_leading_line_comments`]
    /// (line-only, no block/trailing) still serves the conditional-`extends` and
    /// intersection-first-member callers.
    ///
    /// ⚠️ **The RETAIN verdict is the shell's, and this hoist strips, so it must ask it
    /// too** ([`Self::paren_retains_for_trailing_run`], the decline
    /// [`Self::intersection_first_member_hoist_comments`] already states for the
    /// intersection's own hoist). A shell the retain rule keeps holds a trailing `//` that
    /// nothing separates from the statement's tail — a LAST or sole member — so stripping
    /// it for the LEADING run defers the trailing one past the `;` exactly as stripping it
    /// for the trailing run would, which is the relocation that rule exists to prevent
    /// (`docs/comments.md`: a deferred run must not leave the construct it was written in).
    /// Asked only here, the union answered one question two ways: `| (// c⏎ a // t⏎)` and
    /// `| (a // t⏎)` are the same shell and reached different fixed points, and the second
    /// pass over the retained form fell into the first case — so the retain rule's own
    /// output was not stable under it. `type_suffix_trailing_comment_union_member`.
    pub(super) fn stripped_redundant_paren_member_leading_run(&self, t: &TSType) -> CommentVec<'_> {
        let Some(shell) = redundant_member_shell(self, t) else {
            return smallvec![];
        };
        if self.paren_shell_retains_for_trailing_run(shell) {
            return smallvec![];
        }
        let Some(region) =
            self.member_shell_own_line_run_region(t, ShellRunOwnLine::PrecedingMember)
        else {
            return smallvec![];
        };
        self.comments_to_emit_between(region.start, region.end)
            .collect()
    }

    /// The member's own stripped shell's leading REGION, where its run holds a comment
    /// that keeps a line of its own — **one span for the two things that must agree**: the
    /// window the run is collected from, and the claim the shell then stands down under
    /// ([`Printer::shell_leading_run_claimed`]).
    ///
    /// It opens at the shell's own `(` rather than one byte past it, because the claim is
    /// matched by containment from that byte; no comment can begin there, so the collected
    /// run is the same either way. It ends past a transparent composite's dropped operator
    /// where [`Self::stripped_shell_hoist_composite_head`] says so — and that widening is
    /// the whole reason this is one function: read as two, the window and the trigger drift
    /// and one source-contiguous run splits across two emitters (the ⚠️ on that method).
    ///
    /// Both of the union's two answers for such a run are built from this one region: a
    /// LATER member hoists the comments above its `| `
    /// ([`Self::stripped_redundant_paren_member_leading_run`]), a FIRST member has no `| `
    /// above it and claims the region instead, so the loop's own `first_leading` emitter
    /// prints the run after the pipe at the member offset — which is where the shell-free
    /// authoring of the same comment lands, and what prettier emits. The INTERSECTION's
    /// single answer is built from it too ([`Self::intersection_member_shell_run`]), which
    /// is what makes `own_line` a parameter rather than a constant: the three positions
    /// differ only in which of prettier's handlers grades the run ([`ShellRunOwnLine`]).
    pub(super) fn member_shell_own_line_run_region(
        &self,
        t: &TSType,
        own_line: ShellRunOwnLine,
    ) -> Option<Span> {
        let shell = redundant_member_shell(self, t)?;
        if self.paren_shell_retains_for_trailing_run(shell) {
            return None;
        }
        let (leading_gap, _) = paren_shell_gaps(self.view, shell);
        let end = self
            .stripped_shell_hoist_composite_head(t, own_line)
            .unwrap_or(leading_gap.end);
        let run: CommentVec<'_> = self
            .comments_to_emit_between(shell.span.start, end)
            .collect();
        self.member_shell_run_keeps_its_line(&run, end, own_line)
            .then(|| Span::new(shell.span.start, end))
    }

    /// Whether a run inside a member's STRIPPED shell holds a comment that must keep a
    /// line of its own — a `//`, or a block the author gave a line of its own, which is
    /// **two different tests, one per seam**, because prettier's own answer is.
    ///
    /// Both are the enclosing member gap's to place, for the same reason: the shell is
    /// gone, so the line the author gave the comment is the member gap's line, and it is
    /// exactly the line the shell-free authoring of that comment gets
    /// (`B |⏎/* c */⏎C` — prettier agrees). Left to the shell's own
    /// [`ShellPair::Stripped`](crate::printer::ShellPair::Stripped) collapse, which spaces every block unconditionally, an
    /// isolated block came back GLUED after the `| `; the reparse then reads it as an
    /// inline block, nothing forces the member break any more, and the whole union
    /// printed flat on pass 2. Own-line-ness is authoring signal
    /// ([`conformance_prettier.md`](../../../../../docs/conformance_prettier.md)
    /// §Comment Position Philosophy) and the one break-forcing property a layout can
    /// destroy, so the emitter that can keep it has to.
    ///
    /// ⚠️ **The UNION's test is one-sided and the INTERSECTION's two-sided**, and that is
    /// prettier's asymmetry rather than a choice: `handleUnionTypeComments` fires for a
    /// union alone, binding every in-union comment to the preceding member and printing an
    /// own-line one above the `| ` — and its own-line test reads BACKWARDS only
    /// (`hasNewline(text, locStart(comment), { backwards: true })`,
    /// [`Printer::is_own_line_comment`]). No handler fires for an intersection, so its
    /// members fall to `printLeadingComment`, whose hardline needs a newline on BOTH sides
    /// ([`Printer::block_comment_isolated_own_line`]). Measured at both seams:
    /// `B | (⏎/* c */ C)` hoists and `B & (⏎/* c */ C)` collapses, each agreeing with its
    /// own shell-free authoring.
    ///
    /// Asked per comment against its OWN next neighbour, the discipline
    /// [`Printer::block_comment_isolated_own_line`] states: at the intersection seam
    /// `/* c1 */ /* c2 */` written together on one own line is a pair the author glued,
    /// and neither half is isolated. The verdict is the RUN's, though — one such comment
    /// takes the whole run out of the shell, because the run is one contiguous region and
    /// splitting it would leave two emitters at two indents
    /// ([`comments.md`](../../../../../docs/comments.md): a gap's claim is a partition).
    fn member_shell_run_keeps_its_line(
        &self,
        run: &[&Comment],
        run_end: u32,
        own_line: ShellRunOwnLine,
    ) -> bool {
        run.iter().enumerate().any(|(i, comment)| match own_line {
            ShellRunOwnLine::PrecedingMember => self.is_own_line_comment(comment),
            ShellRunOwnLine::LeadingComment => {
                let next = run.get(i + 1).map_or(run_end, |c| c.span.start);
                !comment.is_block || self.block_comment_isolated_own_line(comment, next)
            }
        })
    }

    /// An intersection member's own stripped-shell leading run, where it KEEPS A LINE OF
    /// ITS OWN ([`Self::member_shell_own_line_run_region`]) — the union hoist's twin, one
    /// member over, and the same statement: *a leading run inside a stripped shell must
    /// lay out exactly as the identical run with the shell removed.*
    ///
    /// With the pair gone the run is the MEMBER GAP's, so it takes that gap's emitter —
    /// [`Printer::push_leading_comment_run`], prettier's `printLeadingComment` read
    /// straight. Left to the shell's own [`ShellPair::Stripped`](crate::printer::ShellPair::Stripped) collapse, which spaces
    /// every block unconditionally, an own-line block came back GLUED after the `&`
    /// (`B & (⏎/* c */⏎C)` → `B & /* c */ C`, where the shell-free authoring — and
    /// prettier — keep the author's line). Own-line-ness is the one break-forcing property
    /// a layout can destroy, so the emitter that can keep it has to.
    ///
    /// ⚠️ **The gap's emitter, not a hardline of the shell's.** Reading
    /// [`Printer::block_comment_isolated_own_line`] at the shell instead — the emitter's
    /// own `Kept` rule, applied to a stripped pair — is not idempotent: it asks about BOTH
    /// sides of the comment, and the layout it produces does not reproduce its own trigger
    /// (a run's first comment lands own-line with the second still glued to it, so pass 2
    /// reads neither as isolated and collapses the whole run). The forward-gap rule this
    /// emitter uses reads only the gap AFTER each comment, which every output does
    /// reproduce.
    ///
    /// `separator` is the `&` this member follows, and it answers the run's FIRST comment
    /// alone: a `//` the author wrote on that operator's line trails it in the output too,
    /// because the `(` between them does not print. Asked of the `&` rather than of the
    /// `(` — [`Printer::split_open_delimiter_glued_run`]'s question, which is the right
    /// one only while the delimiter survives: a shell whose `(` opens a line of its own
    /// (`B &⏎( // c⏎C)`) has that comment on the MEMBER's line, and pulling it onto the
    /// `&` is a relocation the paren-free authoring never produces. Declined outright when
    /// the pre-member gap holds a comment of its own — that run prints after the
    /// separator, so pulling only the shell's half past it would REORDER the two.
    ///
    /// Declines a FROZEN member (its shell rides inside the verbatim slice) and one whose
    /// transparent composite head already claimed the region
    /// ([`Self::later_member_transparent_head_line_comment_claim`]), so the two answers
    /// cannot both fire on one run.
    ///
    /// ⚠️ **That second decline is load-bearing, and the two seams are NOT redundant even
    /// though they now share an emitter.** They draw different WINDOWS over the same
    /// member: the transparent-head claim is the leading-EDGE descent's
    /// ([`Printer::leading_edge_shell_line_comment_claim`], which reaches a shell one link
    /// INSIDE the member), this one is the member's OWN shell widened past a dropped
    /// operator. Dropping the decline so this seam answered both was measured: three
    /// fixtures move, two of them existing divergences
    /// (`composite_head_line_comment_under_shell_run`,
    /// `intersection_member_single_member_head_line_comment`). One region, one claim —
    /// the wider descent answers first, exactly as
    /// [`Self::union_member_leading_claim`] resolves the same order for the union.
    fn intersection_member_shell_run(
        &self,
        t: &TSType,
        separator: Option<u32>,
        frozen: bool,
    ) -> Option<MemberShellRun> {
        if frozen
            || self
                .later_member_transparent_head_line_comment_claim(t)
                .is_some()
        {
            return None;
        }
        let claim = self.member_shell_own_line_run_region(t, ShellRunOwnLine::LeadingComment)?;
        let d = self.d();
        let mut boundary_line = None;
        let mut resume = claim.start;
        if let Some(sep) = separator
            && !self.has_comments_to_emit_between(sep + 1, claim.start)
            && let Some(first) = self.comments_to_emit_between(claim.start, claim.end).next()
            && !first.is_block
            && self.is_same_line(sep, first.span.start)
        {
            let mut parts = DocBuf::new();
            // A `line_suffix`, never an inline emission: the PREVIOUS member's own lifted
            // trailing run is already pending in the buffer, and an inline `//` here
            // renders ahead of it — so the flush lands the earlier comment BEHIND this one
            // on the same output line, welding the two into one (`B // inj⏎& ( // c1⏎C)` →
            // `B & // c1 // inj`, the author's first comment swallowed as text inside the
            // second). Queued, the two drain in source order and the run separator breaks
            // between them ([`Printer::build_trailing_comment_doc`], the same shape the
            // forced-multiline loop's after-`&` emission takes, for the same reason).
            parts.push(self.build_trailing_comment_doc(first));
            self.push_delimiter_glued_blank(&mut parts, first.span.end, claim.end);
            boundary_line = Some(d.concat(&parts));
            resume = first.span.end;
        }
        let mut rest = DocBuf::new();
        self.push_leading_comment_run(
            &mut rest,
            self.comments_to_emit_between(resume, claim.end),
            claim.end,
            LeadingGlue::Adjacent,
        );
        Some(MemberShellRun {
            boundary_line,
            rest,
            claim,
        })
    }

    /// Place a member's stripped-shell run's BOUNDARY half and answer the separator — the
    /// two halves of ONE act, which is why no caller gets to take them apart.
    ///
    /// A `//` the author left on the operator's line is pushed BEFORE the separator, so it
    /// keeps that line; the separator then has to be a `hardline`, because the member
    /// cannot follow a `//` on it. Every break the run carries of its own sits PAST this
    /// separator, so an ordinary `line` here would be left to a group that may still fit
    /// flat — and the comment would SWALLOW the member. A loop that pulled without
    /// hardlining is not a layout difference, it is lost code (`gaps:audit` found exactly
    /// that shape).
    ///
    /// `ordinary` is the loop's own separator, evaluated only when nothing was pulled —
    /// the compact loop's arms the group that decides them, so building it eagerly would
    /// mark a group needed on a boundary that no longer has a breakable line.
    pub(super) fn push_member_shell_run_boundary(
        &self,
        parts: &mut DocBuf,
        shell_run: Option<&MemberShellRun>,
        ordinary: impl FnOnce() -> DocId,
    ) -> DocId {
        match shell_run.and_then(|run| run.boundary_line) {
            Some(pulled) => {
                parts.push(pulled);
                self.d().hardline()
            }
            None => ordinary(),
        }
    }

    /// Place a member's stripped-shell run's MEMBER-GAP half and answer the claim — the
    /// pair every caller takes, for the reason [`Printer::leading_edge_claim_and_start`]
    /// gives for its own: emitting the run without the claim prints it TWICE (the shell's
    /// emitters are still live), and claiming without emitting it DROPS it
    /// ([`comments.md`](../../../../docs/comments.md) hazards 1 and 3). Taken separately
    /// they are two chances to disagree; taken here, neither is expressible.
    ///
    /// Pushed AFTER the gap's own leading run, which is where source order puts it: the
    /// gap's comments sit between the `&` and the shell's `(`, this run just inside it.
    pub(super) fn push_member_shell_run_body(
        &self,
        parts: &mut DocBuf,
        shell_run: Option<&MemberShellRun>,
    ) -> Option<Span> {
        let run = shell_run?;
        parts.extend(run.rest.iter().copied());
        Some(run.claim)
    }

    /// Resolve the three per-member facts both intersection loops need before choosing a
    /// separator ([`IntersectionMemberFacts`]) — one resolver, so the twins cannot answer
    /// one member two ways.
    ///
    /// `has_comments` is the intersection-wide zero-comment gate, and it guards BOTH
    /// searches: with nothing anywhere in the span, no gap this member owns can hold
    /// anything, so neither the `&` byte scan nor the shell-run search can find one. That
    /// matters because this runs for every member of every intersection, nearly all of
    /// them comment-free. The forced-multiline caller passes `true` rather than its own
    /// answer: that layout is reached only through
    /// [`Self::intersection_needs_line_comment_layout`], both of whose disjuncts require a
    /// comment inside the span, so the gate is satisfied by construction there.
    ///
    /// ⚠️ `freeze_first` is the CALLER's, and the two loops genuinely differ: the
    /// forced-multiline one passes its own, while the compact one passes `false` because it
    /// answers the first member's freeze separately (`first_frozen`, built into
    /// `first_parts` before the loop). Threaded rather than re-derived so that difference
    /// stays visible at the call sites instead of hiding inside this seam.
    pub(super) fn intersection_member_facts(
        &self,
        intersection: &TSIntersectionType,
        i: usize,
        has_comments: bool,
        freeze_first: bool,
    ) -> IntersectionMemberFacts {
        let frozen = self.list_member_frozen(
            intersection.span.start,
            self.view.ty_list(intersection.types),
            i,
            freeze_first,
        );
        let Some(prev) = self.view.opt_ty(
            i.checked_sub(1)
                .map(|p| self.view.ty_list(intersection.types)[p]),
        ) else {
            return IntersectionMemberFacts {
                frozen,
                separator: None,
                shell_run: None,
            };
        };
        let member = self.view.ty(self.view.ty_list(intersection.types)[i]);
        let separator = has_comments
            .then(|| {
                find_separator_position(self.source, prev.span().end, member.span().start, b'&')
            })
            .flatten();
        let shell_run = has_comments
            .then(|| self.intersection_member_shell_run(member, separator, frozen))
            .flatten();
        IntersectionMemberFacts {
            frozen,
            separator,
            shell_run,
        }
    }

    /// Who owns a union member's leading comment REGION, as the pair every gap takes: the
    /// claim to silence the member's shell under, and the window end the gap's own run
    /// emitter scans to ([`Printer::leading_edge_claim_and_start`]).
    ///
    /// The leading-EDGE descent answers first — where it claims, its region is the wider
    /// one (it reaches past a transparent composite's dropped operator) and it is the
    /// region the member's own emitters already stand down on. Only where it declines,
    /// which for a shell that IS the member it always does (every list gap has its own
    /// answer for that shape, [`Printer::leading_edge_shell_claim`]), does the FIRST
    /// member's own shell get to claim
    /// ([`Self::member_shell_own_line_run_region`]). A LATER member never needs it: its
    /// run is hoisted above the `| ` instead, which is what `run_owned_above` says.
    pub(super) fn union_member_leading_claim(
        &self,
        run_owned_above: bool,
        is_first: bool,
        t: &TSType,
    ) -> (Option<Span>, u32) {
        match self.leading_edge_claim_and_start(run_owned_above, t) {
            (None, end) if is_first && !run_owned_above => self
                .member_shell_own_line_run_region(t, ShellRunOwnLine::LeadingComment)
                .map_or((None, end), |claim| (Some(claim), claim.end)),
            resolved => resolved,
        }
    }

    /// Where [`Self::stripped_redundant_paren_member_leading_run`]'s window must END past
    /// the shell's own leading gap: at a **transparent** composite's sole member, when the
    /// composite's head gap holds a `//`. `None` — the ordinary case — leaves both the
    /// window and the member build's claim exactly the shell's own gap.
    ///
    /// The composite prints as its member, the operator dropped, so a comment after that
    /// operator is physically in the same enclosing gap this run hoists out of. Left there,
    /// the composite's own `//` routes laid it out themselves — and the union's is the
    /// leading-pipe layout (`| // c⏎  a`), which after a `|` or a `&` **does not reparse**.
    /// Hoisted together, both halves print as one run at one indent, which is where the
    /// operator-less authoring lands them
    /// (`composite_head_line_comment_under_shell_run`).
    ///
    /// Two conditions narrow it, and both are load-bearing. A head gap whose every comment
    /// is GLUED needs no widening: the collapse prints such a comment where this gap would,
    /// so the two answers already coincide and widening would only move it. And the region
    /// itself stops where [`Printer::shell_printed_head_start`] stops — in particular at a
    /// sole member carrying a run of its OWN, which the composite composes with its head
    /// gap and hoists as one run; taking half of that stranded the rest after the `| `.
    ///
    /// ⚠️ **The narrowing asks the same question the hoist does**
    /// ([`Self::member_shell_run_keeps_its_line`]), and it has to: the shell's run and the
    /// head gap's are ONE run in source, so a window narrower than the hoist's trigger
    /// splits that run across two emitters. Read as "a `//` in the head gap" while the
    /// hoist itself only fired on a `//`, the two agreed by construction; once an ISOLATED
    /// own-line block hoists too, the block spelling of the same authoring
    /// (`B | (⏎/* c1 */⏎|⏎/* d1 */⏎C)`) hoisted `/* c1 */` alone and left `/* d1 */` to the
    /// composite — two emitters, two indents, and a fixed point neither pass agreed on.
    pub(super) fn stripped_shell_hoist_composite_head(
        &self,
        t: &TSType,
        own_line: ShellRunOwnLine,
    ) -> Option<u32> {
        let inner = unwrap_parenthesized(self.view, t);
        self.shell_head_past_operator(t).filter(|&end| {
            let head: CommentVec<'_> = self
                .comments_to_emit_between(inner.span().start, end)
                .collect();
            self.member_shell_run_keeps_its_line(&head, end, own_line)
        })
    }

    /// Whether a union member's paren shell holds a `//` the multiline layout must own —
    /// the ROUTER's question, asked through the same two predicates the member loop below
    /// emits from, so the routing and the emission cannot disagree.
    ///
    /// Two shapes, one question. The shell may BE the member (retained, or redundant and
    /// hoisted), or it may sit at the member's leading printed **edge** one link down
    /// (`A | (⏎// c⏎B)[]`, `A | (⏎// c⏎B) & C` — [`Self::leading_edge_shell_claim`]). Both
    /// put a `//` in the member's own gap, and a `//` there forces the leading-pipe layout
    /// whichever shape produced it. A router that asked only the shallow shape sent the
    /// leading-edge shell to the width path, where the shell's own emitter printed the run
    /// after the `| ` — while the reparse, finding the comment in the member gap, put it
    /// above, so the two passes disagreed.
    pub(super) fn union_member_paren_leading_line_comment(&self, t: &TSType) -> bool {
        // Both shapes, in order — never one OR the other. A member can be a paren shell
        // whose own gap is empty and still carry a leading-edge shell inside it
        // (`A | ((⏎// c⏎B)[])`, the author's extra layer), so returning the shallow answer
        // early routed that to the width path and left the shell printing its own run.
        self.stripped_paren_hang_has_breaking_leading_run(t)
            || self.leading_edge_shell_line_comment(t)
    }

    /// Push a comment run that leads a union member from ABOVE its `| ` separator —
    /// the layout both runs at that seam take: the member gap's own-line side
    /// ([`Self::union_gap_inline_run_start`]) and a stripped-redundant-paren member's
    /// hoisted leading run ([`Self::stripped_redundant_paren_member_leading_run`]).
    ///
    /// The run's INTERNAL shape is prettier's leading-comment rule, asked per comment of
    /// its own neighbour: a comment the author glued to the next one keeps it on the same
    /// line, an author blank between two of them survives, and everything else takes a
    /// line of its own. The LAST comment always breaks — the `| ` opens the member's line,
    /// so this side of the seam cannot end inline — and no blank is emitted toward the
    /// member, which is the one place this run departs from
    /// [`Self::push_leading_comment_run`] and why it cannot simply delegate.
    ///
    /// ⚠️ **Both runs take this rule because glue is the AUTHOR's, not the seam's.** The
    /// stripped-paren run hardlining unconditionally would put `(/* b */ // c⏎ b)`'s block
    /// and line on separate lines — a pair the author wrote on one. The
    /// enclosing divergence sanctions only the run's POSITION (tsv leads the member, prettier
    /// trails the previous one); it says nothing about the run's interior, where prettier
    /// glues exactly as tsv does everywhere else.
    ///
    /// ⚠️ **The blank between two comments is the STRICT question**
    /// ([`Printer::push_blank_preserving_hardline`], the emitter every other leading run
    /// already goes through). A bare newline COUNT reads a TRANSPARENT composite's dropped
    /// operator as a blank line — this run's window reaches past one
    /// ([`Self::stripped_shell_hoist_composite_head`]), so `(⏎/* c */⏎|⏎/* d */⏎C)` has two
    /// newlines between the comments with a `|` on the line between, and the `|` does not
    /// print. A FABRICATED blank (`comments.md` hazard 5), and its own fixed point: the
    /// emitted blank reads back as the author's, so no gate reaches it — only a prettier
    /// `compare` does (`union_member_shell_dropped_operator_blank`).
    pub(super) fn push_union_member_leading_run(&self, parts: &mut DocBuf, run: &[&Comment]) {
        let d = self.d();
        for (j, comment) in run.iter().enumerate() {
            parts.push(self.build_comment_doc(comment));
            let Some(next) = run.get(j + 1) else {
                parts.push(d.hardline());
                continue;
            };
            if self.comment_hugs_next(comment) {
                parts.push(d.text(" "));
                continue;
            }
            self.push_blank_preserving_hardline(parts, comment.span.end, next.span.start);
        }
    }

    /// Where a union member gap's comment run splits between the part printed
    /// **before** the `| ` separator (own-line) and the part printed **after** it
    /// (glued to the member) — the index of the first inline comment, `run.len()`
    /// when the whole run goes own-line.
    ///
    /// ⚠️ **The split is a PREFIX/SUFFIX partition, never a per-comment filter.** The
    /// two sides land on opposite sides of the `|`, so a filter that lets an inline
    /// comment follow an own-line one REORDERS the run:
    /// `| /* c1 */ /* c2 */⏎b` came out `/* c2 */⏎| /* c1 */ b`, printing the author's
    /// second comment first. Reordering is content-relation loss, and it is invisible
    /// to every self-oracle gate (the result is stable, reparses, and loses no bytes).
    ///
    /// The inline side is therefore the maximal suffix whose comments are each glued
    /// forward with nothing else on their line — a run that reaches the member glued
    /// (`| /* c1 */ /* c2 */ b`). Two consequences, both prettier's answer:
    ///
    /// - a run whose LAST comment breaks to the member goes own-line whole, however
    ///   many of its heads are glued (`/* c1 */ /* c2 */⏎| b`);
    /// - the split never falls inside an author-glued chain. When the comment before
    ///   the suffix is glued to it the pair would straddle the `|`, so the whole run
    ///   takes the own-line side instead (`| /* c1 */⏎/* c2 */ /* c3 */ b` →
    ///   `/* c1 */⏎/* c2 */ /* c3 */⏎| b`) — an own-line comment cannot move to the
    ///   inline side, so keeping the pair together is the only order-preserving answer.
    ///
    /// `hugs_glued` is the per-comment predicate: forward glue AND its own placement,
    /// since an own-line-authored block glued forward to the member stays own-line
    /// (see the call site's oscillation note).
    pub(super) fn union_gap_inline_run_start(&self, run: &CommentVec<'_>) -> usize {
        let hugs_glued = |c: &Comment| self.comment_hugs_next(c) && !self.is_own_line_comment(c);
        let mut start = run.len();
        while start > 0 && hugs_glued(run[start - 1]) {
            start -= 1;
        }
        if start > 0 && self.comment_hugs_next(run[start - 1]) {
            return run.len();
        }
        start
    }

    /// Emit the leading block comments in `[start, end)` before the FIRST union
    /// member, choosing the separator after each comment per Prettier's
    /// `printLeadingComment`: a `line` when the source has a newline after the
    /// comment's `*/`, a `hardline` when there is a newline both before its `/*`
    /// and after its `*/`, otherwise a space. The `line` lets the member stay
    /// glued inline when the union fits and break onto its own line when the
    /// union expands (the leading-pipe form), matching Prettier; a hardcoded
    /// space would glue a member onto a multi-line comment's `*/` line.
    /// Returns an empty doc when the range has no block comment.
    ///
    /// Asked by the UNION only for its first member: a block between two union members
    /// never reaches a hardcoded separator anyway — the union's one-sided gate
    /// (`union_has_own_line_member_comment`) routes every comment that starts a line to
    /// the multiline builder, leaving that path only comments glued after the `|`, whose
    /// separator is a space either way. The INTERSECTION asks it at every boundary
    /// (`build_intersection_member_body_doc`), because its two-sided gate deliberately
    /// leaves a comment sharing the `&`'s line on the width-decided path, where the
    /// author's break after the comment is exactly what the `line` carries.
    ///
    /// Returns the doc and whether a **breakable** separator went into it — the group
    /// question the `line` implies, since only an enclosing group can decide one. Both
    /// come from the same walk on purpose: a caller that re-derived the flag from the
    /// source would be a second reading of one fact, free to drift from the emission.
    ///
    /// An author **blank** after a comment survives every non-glue arm, as prettier's
    /// `printLeadingComment` appends its extra `hardline` after both of its break
    /// separators. `run_end` is where the RUN ends, which is what the LAST comment's blank
    /// question measures to — equal to `emit_end` at every site but the union-bound half of a
    /// split handed run ([`Self::union_bound_handed_run_end`]), whose emission stops
    /// mid-run and whose last blank is the one before the pipe. The scan itself stops at
    /// the next comment in SOURCE (`blank_scan_end_after`), owned comments included, so a
    /// comment's own newlines are never read as an author's blank (docs/comments.md
    /// hazard 5).
    pub(super) fn build_member_leading_block_comments(
        &self,
        start: u32,
        emit_end: u32,
        run_end: u32,
    ) -> (DocId, bool) {
        let d = self.d();
        let mut parts = DocBuf::new();
        let mut breaks = false;
        for comment in self.comments_to_emit_between(start, emit_end) {
            if !comment.is_block {
                continue;
            }
            parts.push(self.build_comment_doc(comment));
            // The three arms are the two source facts the gates read, in the same
            // vocabulary: glued to what follows → space; the author broke after it →
            // a `line` the group decides; isolated on its line (broke after AND nothing
            // before it) → the author's own break. The last arm is what
            // `intersection_has_isolated_member_comment` routes away from this path
            // entirely, so for an intersection it is the union's first-member case only.
            if self.comment_hugs_next(comment) {
                parts.push(d.text(" "));
            } else {
                breaks = true;
                let sep = if self.comment_isolated_on_its_line(comment) {
                    d.hardline()
                } else {
                    d.line()
                };
                self.push_blank_preserving_separator(
                    &mut parts,
                    comment.span.end,
                    self.blank_scan_end_after(comment, run_end),
                    sep,
                );
            }
        }
        (d.concat(&parts), breaks)
    }

    /// A union member's **leading** comment run, wearing the per-member `align(2)` offset
    /// the member itself takes ([`Self::build_union_member_offset_doc`]).
    ///
    /// One statement of one rule for the three places a leading run is emitted — the block
    /// layout's first member and its post-separator members
    /// ([`Self::push_post_separator_block_comments`]), and the line-comment layout's inline
    /// branch. Prettier prints a member's leading comments *inside* the offset
    /// (`union-type.js` puts the whole comment-wrapped doc in the `align` when the member
    /// has leading comments), so an indentable block's reindented lines belong two columns
    /// past the `|` rather than flush under it. The mirror is
    /// [`Self::push_pre_separator_block_comments`], which deliberately takes NO offset: a
    /// comment on that side binds to the PRECEDING member and prints outside the align
    /// (`printComments(align(2, typeDoc))`).
    ///
    /// Applied unconditionally, never keyed on whether the run breaks: `align` binds only
    /// the lines opened *inside* it, so a single-line block is unaffected and a
    /// non-indentable one — whose newlines live in its verbatim span rather than in the doc
    /// — is untouched by construction. Both are pinned as null controls in
    /// `types/union_member_leading_block_comment_offset`, beside the intersection, which has
    /// no per-member offset for a run to take.
    ///
    /// ⚠️ Not to be confused with the two **gap** runs at the same seam
    /// ([`Self::push_union_member_leading_run`]'s callers), which take the PREVIOUS member's
    /// offset conditionally — a different question with a different anchor.
    pub(super) fn union_member_leading_run_offset_doc(&self, run: DocId) -> DocId {
        self.d().align(2, run)
    }

    /// Append the block comments sitting *after* the `|` separator and before the union
    /// member that follows it (`A | /* c */ B`), each spaced, appending nothing when
    /// there are none.
    ///
    /// The separator's source position is needed only to bound that range — the printed
    /// `|` is static text — so the caller gates on its whole-union window first and this
    /// runs only when a comment is actually in play.
    ///
    /// Union-only: the union's one-sided gate sends every comment that starts a line to
    /// the multiline builder, so what reaches here is glued after the `|` — but glued
    /// after the `|` is not glued to the MEMBER. The separator after each block is the
    /// source-keyed one the first member and the intersection already take
    /// ([`Self::build_member_leading_block_comments`]): a space where the author glued
    /// the block to what follows, a soft `line` where they broke after it — which this
    /// layout, already broken, renders as the member dropping to its offset below the
    /// block, prettier's `printLeadingComment` read straight. A kind-keyed space glued a
    /// multi-line block's `*/` line to the member the author had put beneath it.
    ///
    /// The run leads its member, so it wears the member's offset
    /// ([`Self::union_member_leading_run_offset_doc`] carries that rule).
    pub(super) fn push_post_separator_block_comments(
        &self,
        parts: &mut DocBuf,
        prev_member_end: u32,
        member_start: u32,
    ) {
        if let Some(sep_pos) =
            find_separator_position(self.source, prev_member_end, member_start, b'|')
            && self
                .comments_to_emit_between(sep_pos + 1, member_start)
                .any(|c| c.is_block)
        {
            let (comments, _breaks) =
                self.build_member_leading_block_comments(sep_pos + 1, member_start, member_start);
            parts.push(self.union_member_leading_run_offset_doc(comments));
        }
    }

    /// Append the block comments sitting *before* the `|`/`&` separator that follows a
    /// member (`A /* c */ | B`), appending nothing when there are none. The separator
    /// counterpart of `push_post_separator_block_comments`; same gating contract.
    pub(super) fn push_pre_separator_block_comments(
        &self,
        parts: &mut DocBuf,
        member_end: u32,
        next_member_start: u32,
        separator: u8,
    ) {
        if let Some(sep_pos) =
            find_separator_position(self.source, member_end, next_member_start, separator)
            && let Some(comments) = self.build_comments_between_filtered_opt(
                member_end,
                sep_pos,
                CommentSpacing::Leading,
                CommentFilter::BlockOnly,
            )
        {
            parts.push(comments);
        }
    }

    /// Build a union member's type doc with Prettier's per-member `align(2, …)`
    /// offset (`union-type.js`), rendered as a sub-tab alignment — literal spaces
    /// at a trailing closing delimiter, rounding up to a whole tab wherever a
    /// member's own internal indent stacks on it
    /// (`docs/conformance_prettier_ts_comments.md`).
    ///
    /// The offset applies to bare members (plain types, generics whose args wrap)
    /// and to pure paren-unions (`| (A | B)`), whose `build_parenthesized_union_doc`
    /// layout otherwise sits one level too shallow. Members that supply their own
    /// alignment opt out of the wrapper to avoid double-indenting:
    /// - object literals (`| { … }`) via `build_union_member_object_literal_doc`,
    /// - object-trailing intersections (`| (A & { … })`) and function /
    ///   constructor / conditional parens (see `is_paren_union_member`).
    pub(super) fn build_union_member_offset_doc(
        &self,
        t: &TSType,
        member_parens: TypeParenRule,
    ) -> DocId {
        let d = self.d();
        if let TSType::TypeLiteral(obj) = t {
            return self.build_union_member_object_literal_doc(obj);
        }
        match self.member_pair_layout(t, member_parens, MemberSeam::Union) {
            // `(A & { … })` supplies its own `align(2)` inside
            // `build_aligned_object_literal_doc` (its closing `})`), so it opts out of the
            // wrapper here — wrapping again double-shifts it.
            MemberPairLayout::AlignedObject => self.build_type_doc_maybe_parens(t, member_parens),
            // Function / constructor / conditional / constrained-infer paren member.
            // Prettier's needs-parens wrapping is a bare `["(", doc, ")"]` (no inner
            // indent); the member's whole `(…)` takes the `align(2)` offset, so the content
            // rounds up to a tab and the closing `) => …)` line trails at 2 spaces. Use the
            // intersection-member variant (`indent_default_paren = false`) for the bare
            // paren, then apply the offset — the old inner `d.indent` faked the offset as a
            // whole tab and stranded the closing.
            MemberPairLayout::Flat => {
                d.align(2, self.build_type_doc_maybe_bare_parens(t, member_parens))
            }
            // A pure paren-union carries its own expanding layout, and a member with no
            // pair is just the bare type; both take the offset over whatever they print.
            MemberPairLayout::ParenUnion | MemberPairLayout::None => {
                d.align(2, self.build_type_doc_maybe_parens(t, member_parens))
            }
        }
    }

    /// [`Self::build_union_member_offset_doc`] with a stripped paren shell's lifted
    /// trailing run placed OUTSIDE the per-member offset — prettier's own split, and the
    /// one the reparse agrees with. `leading_start` opens the member's leading region; see
    /// [`Self::member_hoisted_trailing_shell`] for which members hoist and why.
    pub(super) fn build_union_member_doc(
        &self,
        t: &TSType,
        member_parens: TypeParenRule,
        has_leading_comments: bool,
    ) -> DocId {
        match self.member_hoisted_trailing_shell(
            t,
            member_parens,
            MemberSeam::Union,
            has_leading_comments,
        ) {
            Some(inner) => self.with_stripped_paren_trailing_blank(
                self.build_union_member_offset_doc(inner, member_parens),
                t,
                inner,
                TrailingBlock::Inline,
                // The run stays a TRAILING run of this member — prettier binds every
                // in-union comment to the member above it — so the author's blank survives
                // at both formatters. The intersection's twin below answers `Drop`; see
                // [`TrailingBlank`] for why one question has two answers here.
                TrailingBlank::Keep,
            ),
            None => self.build_union_member_offset_doc(t, member_parens),
        }
    }
}
