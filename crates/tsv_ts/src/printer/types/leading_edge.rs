// The leading edge of a type: the comments inside a stripped paren shell at its head, which region they span, and which gap claims them.

use super::Printer;
use super::helpers::{
    TypeParenRule, type_needs_parens_for_array_element, type_needs_parens_for_conditional_check,
    type_needs_parens_for_indexed_access_object, type_needs_parens_for_operator_operand,
    type_needs_parens_in_union_or_intersection, unwrap_parenthesized,
};
use super::union_intersection::union_member_parens;
use crate::ast::{TSIntersectionType, TSParenthesizedType, TSType};
use crate::printer::ShellPair;
use tsv_lang::Span;

/// Which comments make a stripped paren shell a leading **edge** — the axis the two
/// questions asked of [`Printer::head_stripped_paren_shell`]'s descent part on. The LINK
/// SET is one shape and stays one function; only what counts as a run at the bottom of it
/// differs, and naming the axis is what keeps the two from being read as one answer.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum EdgeRun {
    /// A run that FORCES A BREAK — a `//`, a block the author isolated on its own line, or
    /// a run they broke after holding a multi-line block
    /// ([`Printer::block_run_forces_break`])
    /// — the **ownership** question ([`Printer::leading_edge_shell_claim`]). A gap can
    /// host a relocated run only by opening over hardlines, so what it must take over is
    /// exactly the run that forces one; a block the author glued renders inline where the
    /// shell prints it, and no gap needs it.
    ///
    /// ⚠️ The broke-after run holding a multi-line block joined the isolated block here for
    /// the isolated block's own reason (below): the run's break is forced — the block
    /// is a hard break, so the soft `line` the shell's emitter gives every separator the
    /// author broke always opens, whichever comment of the run carries the block — and
    /// a break the shell opens at its own indent is one the enclosing gap re-lays on the
    /// next pass (a conditional's branch, a type parameter's bound, a sole type argument,
    /// the mapped value: every one a two-pass convergence, measured). The gap owns the run.
    ///
    /// ⚠️ The isolated block was once outside this axis, on the reading that "a block run
    /// renders inline exactly where the shell would have printed it". That is false of the
    /// isolated one at both ends: the shell's own emitter gives it a `hardline` too, and a
    /// bare one at the shell's own indent — never the enclosing gap's continuation indent,
    /// which is the enclosing construct's fact and not the shell's — so the reparse, which
    /// finds the comment in that gap, laid it out the other way. Same F1 break as the `//`,
    /// same fix: the gap owns the run.
    Breaking,
    /// Any comment — the **printed-region** question
    /// ([`Printer::leading_edge_printed_run`]). What a union member's layout splits on is
    /// whether anything at all prints ahead of the member's first code token, and a block
    /// there counts exactly as a `//` does: once the shells strip, the reparse reads both
    /// out of the member's own leading gap.
    LineOrBlock,
}

/// The comment REGION at a value's leading printed **edge** that the enclosing gap owns
/// — a redundant paren shell's leading run, a transparent composite's head gap, or both —
/// see [`Printer::head_stripped_paren_shell`].
///
/// The claim is exactly this span: it runs from `region_start` to `region_end`.
/// `region_start` is the shell's own `(` at every link whose head IS the shell's node,
/// and opens EARLIER at a one-member union / intersection, whose leading `|` / `&` is
/// dropped outright — that operator's own gap is the enclosing gap's too, exactly as it
/// would be for the operator-less authoring.
/// `region_end` is where the interior actually starts PRINTING
/// ([`Printer::shell_printed_head_start`]): the fully-unwrapped inner's start, or the sole
/// member's where a transparent composite's dropped operator stands between them. A member
/// shell the descent declined — retained for its trailing run, holding a run of its own, or
/// bringing a run the composite composes with its own head gap — prints its interior
/// itself, and a claim reaching into it printed that interior twice.
#[derive(Clone, Copy)]
pub(super) struct HeadRegion {
    region_start: u32,
    region_end: u32,
}

/// One level of the leading-edge descent ([`Printer::head_stripped_paren_shell_step`]):
/// the answer, or the head whose own answer is this level's.
pub(super) enum HeadStep<'t> {
    Answer(Option<HeadRegion>),
    Descend(&'t TSType),
}

impl HeadRegion {
    /// The region's two ends, for comparing answers under test.
    #[cfg(test)]
    pub(super) fn bounds(self) -> (u32, u32) {
        (self.region_start, self.region_end)
    }

    /// Open the region at `start` — a transparent composite's own span start, which
    /// always precedes whatever the descent below it found.
    fn opened_at(self, start: u32) -> Self {
        Self {
            region_start: start.min(self.region_start),
            ..self
        }
    }
}

impl<'a> Printer<'a> {
    /// The comment region of the leading-edge shell inside `ty` that the ENCLOSING gap
    /// must own — from the shell's `(` to the fully-unwrapped inner's start. `None` where
    /// there is no such shell.
    ///
    /// One span answers both halves, and that is the point: `end` is the gap emitter's
    /// widened window end *and* the suppression key
    /// ([`Self::with_claimed_shell_leading_run`]), so a caller cannot come to measure one
    /// window while the emitter claims another — a dropped or double-printed comment.
    ///
    /// The **list and branch** gaps — a union member's `|` gap, a tuple element's and a
    /// type argument's list gap, a conditional's `?` / `:` branch gap, a function type's
    /// `=>` gap — take this narrow form rather than the whole
    /// [`Self::keyword_value_stripped_paren_hang`]: each already has its own answer for a
    /// shell that IS the item (a union member hoists it, a retained one keeps its parens),
    /// so only the leading-EDGE half is theirs to claim.
    ///
    /// ⚠️ With **one** exception, which [`Self::head_stripped_paren_shell`]'s last arm
    /// states: a shell that IS the item, holds a leading run, and wraps a **transparent**
    /// composite whose head gap holds a comment. There the two halves are one
    /// source-contiguous run and only this claim spans both, so the item's own emitter
    /// stands down on containment instead ([`Self::shell_leading_run_claimed`]).
    pub(super) fn leading_edge_shell_claim(&self, ty: &TSType) -> Option<Span> {
        self.leading_edge_region(ty, EdgeRun::Breaking)
    }

    /// The leading-edge shell's comment region on either axis — one body, so the two
    /// questions cannot come to measure different windows for the same descent
    /// ([`EdgeRun`]).
    pub(super) fn leading_edge_region(&self, ty: &TSType, run: EdgeRun) -> Option<Span> {
        let head = self.head_stripped_paren_shell(ty, run)?;
        Some(Span::new(head.region_start, head.region_end))
    }

    /// Whether a leading-EDGE shell inside `ty` prints a comment run ahead of `ty`'s first
    /// code token — [`Self::leading_edge_shell_claim`]'s kind-agnostic sibling, and a
    /// question about the OUTPUT rather than about who owns the bytes.
    ///
    /// A union member's layout splits on prettier's `hasComment(node, Leading)`, and once
    /// the shells strip, a run one link down (`((⏎// c⏎B)[] // t⏎)`) is in the member's own
    /// leading gap — which is exactly where the reparse reads it. Asked only about the
    /// member's own shell, pass 1 answered "no leading comments" and pass 2 "yes", so the
    /// member's lifted trailing run changed sides of the per-member `align(2)` between
    /// them. A **block** counts for the same reason a `//` does: what decides the split is
    /// that something prints first, not what kind of comment it is
    /// ([`EdgeRun::LineOrBlock`]).
    ///
    /// The descent's own declines are already the right ones inside `ty`: a shell the
    /// trailing-run rule retains, and one whose required pair OPENS around the run, both
    /// print a `(` before the comment — so nothing leads the item and the region is empty.
    ///
    /// Returns the region, not a verdict: a caller whose layout can RELOCATE part of the
    /// run has to read it. The union's later members do exactly that — an own-line comment
    /// goes above the `| `, where the reparse binds it to the member above — so they ask
    /// [`Printer::union_gap_inline_run_start`] of these bytes, the same split the gap arm
    /// takes ([`Printer::union_member_has_leading_comments`]).
    pub(super) fn leading_edge_printed_run(&self, ty: &TSType) -> Option<Span> {
        self.leading_edge_region(ty, EdgeRun::LineOrBlock)
    }

    /// The pair every gap that can hold a leading-edge shell's run needs, in one call: the
    /// claim to hand [`Self::with_claimed_shell_leading_run`], and the printed start of
    /// `ty` under it — the gap's widened window end.
    ///
    /// The two are one answer, and taking them separately is how they drift: the window
    /// moves the run into this gap and the claim silences the shell that would otherwise
    /// print it, so a site with one and not the other is a DROP or a DOUBLE-PRINT. Every
    /// caller destructures both here rather than re-deriving the start from the claim.
    ///
    /// `declined` is the caller's "some other emitter already owns these bytes" answer,
    /// and it takes away BOTH halves — no widening, no claim — for the same reason they
    /// come together. Two facts say it:
    ///
    /// - ⚠️ the item is **frozen**, and so is emitted as a verbatim source slice over its
    ///   OWN span, which physically contains the shell and its run: widening the window
    ///   makes the gap emitter print that run a second time, beside the copy inside the
    ///   slice. The verdict is the caller's because the predicate differs per family
    ///   (`member_gap_frozen`, `list_item_frozen`, `single_child_frozen`), but it must be
    ///   the SAME bool the caller then routes its verbatim slice on, and it must be read
    ///   on `ty`'s OWN start, never on the widened one — the rule
    ///   [`Self::single_child_frozen`] states for its own window, since an in-shell
    ///   directive belongs to the shell's interior seam
    ///   ([`Self::paren_interior_routed_inner`]) and never to the gap above it;
    /// - the run was already **hoisted** by an upstream emitter (a union member's
    ///   redundant-paren leading run, emitted ahead of its `| `).
    ///
    /// The freeze a gap CANNOT see — a composite's own Rule A leading-run freeze over the
    /// member the shell sits in — is declined one level down, in
    /// [`Self::head_stripped_paren_shell`]'s intersection link.
    pub(super) fn leading_edge_claim_and_start(
        &self,
        declined: bool,
        ty: &TSType,
    ) -> (Option<Span>, u32) {
        let claim = if declined {
            None
        } else {
            self.leading_edge_shell_claim(ty)
        };
        (
            claim,
            claim.map_or_else(|| ty.span().start, |shell| shell.end),
        )
    }

    /// A list item's **printed** span: its own, or — where a leading-edge shell's run is
    /// the LIST's to emit — one starting past that run.
    ///
    /// A list bounds every gap window off its item spans, so widening the span here is how
    /// the run lands in the item's own leading gap, which is exactly where the reparse
    /// finds it once the shell is gone. Pairs with
    /// [`Self::with_claimed_shell_leading_run`] around the item's doc: the span moves the
    /// window, the claim silences the shell, and one without the other is a drop or a
    /// double-print. `declined` declines the widening, per that seam.
    pub(super) fn list_item_printed_span(&self, declined: bool, ty: &TSType) -> Span {
        let (_, start) = self.leading_edge_claim_and_start(declined, ty);
        Span::new(start, ty.span().end)
    }

    /// Whether that claim holds a `//` — the ROUTER half of the question, for the list
    /// builders that pick an all-hardline layout from "is there a line comment in here?".
    /// Asked through the same claim the emitter uses, so a list cannot route on one window
    /// and emit on another: routing to the width path left the shell printing its own run
    /// at its own indent, which is the defect the claim exists to fix.
    pub(super) fn leading_edge_shell_line_comment(&self, ty: &TSType) -> bool {
        self.leading_edge_shell_line_comment_claim(ty).is_some()
    }

    /// [`Self::leading_edge_shell_line_comment`] with the claim it answered about — for
    /// the caller that must then EMIT that run rather than only route on it.
    pub(super) fn leading_edge_shell_line_comment_claim(&self, ty: &TSType) -> Option<Span> {
        self.leading_edge_shell_claim(ty)
            .filter(|claim| self.has_line_comments_between(claim.start, claim.end))
    }

    /// The descent [`Self::head_stripped_paren_shell_step`] takes one level of, unmemoized
    /// at this level: the twin every memo hit is graded against under test (`head_memo`).
    #[cfg(test)]
    pub(super) fn head_stripped_paren_shell_uncached(
        &self,
        ty: &TSType,
        run: EdgeRun,
    ) -> Option<HeadRegion> {
        match self.head_stripped_paren_shell_step(ty, run) {
            HeadStep::Answer(found) => found,
            HeadStep::Descend(head) => self.head_stripped_paren_shell(head, run),
        }
    }

    /// The redundant paren shell at a value's leading printed **edge**, where the shell is
    /// not the value itself — the shape [`Self::keyword_value_stripped_paren_hang`] widens
    /// over so the enclosing gap owns the run.
    ///
    /// Four links descend, and they are exactly the type constructors that print their
    /// head FIRST and at the enclosing gap's own indent, so a `//` in the head reaches
    /// that gap unchanged: an array type's element (`(⏎// c⏎A)[]`), an indexed access's
    /// object (`(⏎// c⏎A)['k']`), a conditional's check type
    /// (`(⏎// c⏎A) extends B ? C : D`), and an **intersection's** first member
    /// (`(⏎// c⏎A) & B`). They compose, so `(⏎// c⏎A)[][]` descends twice.
    ///
    /// ⚠️ A **union's** first member is not a fifth link, though it reads like the
    /// intersection's twin. The union owns its whole leading region — the gap from its own
    /// start to its first member — and reads it from four emitters across three layout
    /// paths, so an enclosing claim over any part of it double-printed every comment the
    /// author wrote between the leading `|` and the shell's `(`. The union's own member
    /// loop claims that member's shell instead (its `edge_claim`, routed to the multiline
    /// layout by `union_member_paren_leading_line_comment`), which is where the indent
    /// question belongs anyway. The residual
    /// is that a union's FIRST member reaches the union's own first-member form
    /// (`| // c⏎  L[]`) where the paren-free authoring of the same comment lands ahead of
    /// the union (`// c⏎L[] | N`) — two authorings, two fixed points, both stable. The
    /// intersection needs no such carve-out: its hoist relocates only where nothing above
    /// it claims (`intersection_first_member_hoist_comments`).
    ///
    /// A redundant paren **layer** is the sixth arm and the odd one: not a constructor at
    /// all, but a shell the comment-free rule strips, so the head it wraps is still at the
    /// leading edge. Leaving it out meant one extra pair from the author
    /// (`((⏎// c⏎A)[])`) suppressed the whole rule — the descent stopped at a node that
    /// prints nothing. It peels only a layer with no comments of its own: one carrying a
    /// leading run is the seam's FIRST branch (the shell IS the value), and one carrying a
    /// trailing run is retained by its own emitter.
    ///
    /// ⚠️ Each link declines where an emitter DOWNSTREAM of the gap already owns the run —
    /// [`Self::leading_edge_shell`]'s `downstream_owns_run`, which at three of the four
    /// links is "the position REQUIRES the pair, so it is emitted OPEN around the run by
    /// [`Self::build_open_required_paren_doc`]". Claiming there would print the comments
    /// twice, or (with the suppression) leave an empty pair. The intersection link asks a
    /// wider question, because its member builder answers a union operand differently —
    /// see [`Self::intersection_member_run_owned_downstream`]. A shell the trailing-run
    /// rule retains declines for the reason
    /// [`Self::keyword_value_stripped_paren_hang`] gives.
    ///
    /// A shell holding a **routed** format-ignore directive
    /// ([`Self::paren_interior_routed_inner`]) is claimed like any other, and the claim is
    /// what the directive needs: the run lands in the enclosing gap's own-line-preserving
    /// emitter at that gap's continuation indent, and the shell's emitter freezes the
    /// stripped inner under the claim ([`Self::build_parenthesized_type_unwrap_doc`]). The
    /// one link that declines it is the ARRAY element, whose own routed arm
    /// ([`Self::array_type_head`]) emits that run itself inside a re-synthesized pair.
    /// Declined at every link instead — the seam's first reading — the shell was left to
    /// print the run with a bare `hardline` at its own indent, the F1 break the ⚠️ above
    /// describes, and the directive landed glued to the enclosing head, where tsv's own
    /// placement floor reads it inert.
    ///
    /// Memoized per outermost call ([`head_memo`](super::head_memo)): a required-pair link asks its head
    /// twice, so the uncached descent doubles at every level a link nests in its own head.
    ///
    /// One LEVEL of the descent: its answer, or — at the four links whose answer IS their
    /// head's (an array type's element, an indexed access's object, a conditional's check
    /// type, an optional element's type) — the head to descend into, so the memoized entry
    /// point ([`Self::head_stripped_paren_shell`]) iterates a chain of them (`A[][]…`,
    /// `A['k']['k']…`) rather than spending a frame per link.
    pub(super) fn head_stripped_paren_shell_step<'t>(
        &self,
        ty: &'t TSType,
        run: EdgeRun,
    ) -> HeadStep<'t>
    where
        'a: 't,
    {
        tsv_lang::fanout_probe::predicate();
        let found = match ty {
            // The ONE link whose own arm owns a routed shell's run (see the ⚠️ above):
            // `array_type_head` keeps the pair and emits the interior run inside it.
            TSType::Array(a) => {
                let element_type = self.view.ty(a.element_type);
                return self.leading_edge_shell_step(
                    element_type,
                    self.required_paren_pair_opens_for_leading_run(
                        element_type,
                        type_needs_parens_for_array_element,
                    ) || self.paren_interior_routed_inner(element_type).is_some(),
                    run,
                );
            }
            TSType::IndexedAccess(i) => {
                return self.required_pair_head_shell_step(
                    self.view.ty(i.object_type),
                    type_needs_parens_for_indexed_access_object,
                    run,
                );
            }
            TSType::Conditional(c) => {
                return self.required_pair_head_shell_step(
                    self.view.ty(c.check_type),
                    type_needs_parens_for_conditional_check,
                    run,
                );
            }
            TSType::Optional(o) => {
                return self.required_pair_head_shell_step(
                    self.view.ty(o.type_annotation),
                    type_needs_parens_for_operator_operand,
                    run,
                );
            }
            TSType::Intersection(i) => {
                // ⚠️ The intersection's OWN Rule A leading-run freeze slices its first
                // member verbatim, shell and all — so widening an enclosing gap over that
                // shell prints its run beside the copy riding inside the slice. The
                // freeze is the intersection's own fact and no enclosing gap can see it:
                // a head's `single_child_frozen` declines for a composite child precisely
                // so the member rules apply one level down, which leaves this link as the
                // only place that can ask. Every other freeze is the enclosing gap's and
                // arrives as `frozen` at [`Self::leading_edge_claim_and_start`].
                if self
                    .composite_leading_run_freeze(i.span.start, self.view.ty_list(i.types))
                    .is_some()
                {
                    return HeadStep::Answer(None);
                }
                let Some(first) = self
                    .view
                    .opt_ty(self.view.ty_list(i.types).first().copied())
                else {
                    return HeadStep::Answer(None);
                };
                // ⚠️ A **leading-operator** MULTI-member intersection (`& /* c */ (⏎// d⏎A) & B`,
                // whose span opens at the `&`) owns bytes AHEAD of the shell — its own
                // leading-`&` gap, which the intersection emits itself. An enclosing gap's
                // window opens at ITS start and closes at the claim's END, so a claim over
                // only the shell would hand it that gap too and every comment in it printed
                // TWICE ([`comments.md`](../../../../docs/comments.md): the parent's share is
                // a partition, and an anchor shift is not one). Only where that gap actually
                // holds a comment, though — empty, the two windows coincide and the claim
                // is exactly the shell's, which is what the array / indexed-access /
                // conditional / value positions over a leading-`&` intersection need. Every
                // other spelling starts its span at the first member, where the question
                // cannot arise.
                //
                // A **one-member** intersection is the exception, and transparency is why:
                // it prints as its member — the `&` is dropped outright — so that gap is
                // not the intersection's to emit at all, it is the ENCLOSING gap's, exactly
                // as it would be for the `&`-less authoring. The region therefore opens at
                // the `&` ([`HeadRegion::region_start`]) and the composite declines its own
                // leading-gap emitter under the claim
                // ([`Printer::composite_head_region_claimed`]) — one emitter, one gap.
                if i.types.len() > 1
                    && i.span.start != first.span().start
                    && self.has_comments_on_page_between(i.span.start, first.span().start)
                {
                    return HeadStep::Answer(None);
                }
                self.leading_edge_shell(
                    first,
                    self.intersection_member_run_owned_downstream(i),
                    run,
                )
                .or_else(|| {
                    (i.types.len() == 1)
                        .then(|| self.composite_head_gap_region(i.span.start, first))
                        .flatten()
                })
                .map(|head| head.opened_at(i.span.start))
            }
            // A ONE-member union is the intersection link's twin, and only in the
            // one-member spelling: prettier drops the node in postprocess, so it prints as
            // its member with no `|` of its own and the member's head sits at the enclosing
            // gap's own indent. A MULTI-member union is NOT a link — see the ⚠️ above; the
            // union's own member loop claims its first member's shell instead. A FROZEN
            // head declines exactly as the intersection link does (`sole_member_peels`).
            TSType::Union(u)
                if self.sole_member_peels(u.span.start, self.view.ty_list(u.types)) =>
            {
                let Some(&first) = self.view.ty_list(u.types).first() else {
                    return HeadStep::Answer(None);
                };
                // The collapse builds the member with `union_member_parens(1)`, which
                // requires no pair of its own, so nothing downstream of this gap emits the
                // run.
                self.leading_edge_shell(self.view.ty(first), false, run)
                    .or_else(|| self.composite_head_gap_region(u.span.start, self.view.ty(first)))
                    .map(|head| head.opened_at(u.span.start))
            }
            // The region opens at the peeled layer's own `(`: a reader below asks
            // containment from ITS shell's `(` (`first_member_shell_run_claimed`), and a
            // layer that holds no comment of its own adds none to the claim — so opening
            // here is what lets `(| /* c */ a) & b`'s intersection see the `=` seam's
            // claim over the composite's head, instead of hoisting the run a second time.
            TSType::Parenthesized(p) if self.head_layer_peels(p) => self
                .head_stripped_paren_shell(self.view.ty(p.type_annotation), run)
                .map(|head| head.opened_at(p.span.start)),
            // The one shape where the region covers the shell of the node ASKED ABOUT
            // rather than one inside it: a layer the peel above declines because it holds
            // a leading run of its own, wrapping a transparent composite whose head gap
            // holds a comment. The two halves are then ONE run in the enclosing gap — the
            // shell's, and the dropped operator's — so a region over only the shell left
            // the composite printing the second half by its own rules
            // ([`Self::shell_printed_head_start`]), and a region over only the operator's
            // gap split one run across two emitters at two indents. Whichever side would
            // otherwise have printed the shell's half stands down on containment
            // ([`Self::shell_leading_run_claimed`]), so widening here de-duplicates rather
            // than doubling. A layer the trailing-run rule RETAINS is excluded for the
            // reason [`Self::head_layer_peels`] gives: its `(` prints ahead of everything.
            TSType::Parenthesized(p)
                if !self.paren_shell_retains_for_trailing_run(p)
                    && self.shell_head_past_operator(ty).is_some() =>
            {
                Some(self.shell_head_region(ty))
            }
            _ => None,
        };
        HeadStep::Answer(found)
    }

    /// Whether the descent peels a redundant paren LAYER — the sixth arm's own test.
    ///
    /// A layer carrying a **leading** run is never peeled: it is the seam's FIRST branch
    /// (the shell IS the value), so peeling would walk past the very run being asked about.
    ///
    /// A layer carrying a **trailing** run peels all the same, and only a layer the
    /// trailing rule RETAINS stops the descent — that pair prints its `(` ahead of
    /// everything, so nothing inside it is at the leading edge any more. ⚠️ The test was
    /// once "no comments at all", on the reading that a trailing run always retains its
    /// layer; it does not — a member a `|` / `&` separator follows STRIPS and defers the
    /// run past the `)` ([`Self::paren_retains_for_trailing_run`]), which is the whole
    /// carve-out that rule is built around. Read the coarse way, one extra pair from the
    /// author (`((⏎// c⏎B)[] // t⏎)`) stopped the descent at a node that prints nothing and
    /// the leading run went unseen at every reader of this seam.
    fn head_layer_peels(&self, p: &TSParenthesizedType) -> bool {
        !self.paren_inner_comment_flags(p).0 && !self.paren_shell_retains_for_trailing_run(p)
    }

    /// Where a stripped shell's interior actually starts PRINTING: its fully-unwrapped
    /// inner, or — past a **transparent** one-member composite whose head gap holds a
    /// comment — that composite's sole member.
    ///
    /// [`HeadRegion::region_end`]'s resolver, and the one statement of "a dropped operator
    /// does not print" that every leading-edge reader needs. A one-member union /
    /// intersection prints as its member with the `|` / `&` dropped outright, so the gap
    /// between that operator and the member is the ENCLOSING gap's, exactly as it would be
    /// for the operator-less authoring. A region that stopped at the operator left the
    /// composite to lay that gap out by its own rules — the union's leading-pipe layout,
    /// which after a `&` or a `|` **does not even reparse**, and the intersection's indent
    /// shell, read back one level shallower
    /// (`composite_head_line_comment_under_shell_run`).
    ///
    /// Only where the head gap actually holds a comment: with nothing in it the two
    /// answers coincide, and widening anyway would hand a shell's own glued run to the
    /// enclosing gap at every transparent composite for no gain. The loop is the honest
    /// shape of "through every dropped operator" — a sole member that is itself a bare
    /// composite needs no parens of its own only where the grammar allows it, and a
    /// parenthesized one stops the walk, since that layer prints its own `(` ahead of
    /// everything inside it ([`HeadRegion::region_end`]).
    fn shell_printed_head_start(&self, shell: &TSType) -> u32 {
        let mut cur = unwrap_parenthesized(self.view, shell);
        let mut start = cur.span().start;
        while let Some(sole) = self.transparent_sole_member(cur) {
            if self
                .composite_head_gap_region(cur.span().start, sole)
                .is_none()
            {
                break;
            }
            // ⚠️ The sole member's OWN shell run is the COMPOSITE's to compose with its
            // head gap and hoist as one run (`intersection_first_member_head_run`, whose
            // two windows are contiguous in source). A region that took only the head half
            // would split one source run across two emitters at two indents — the reverse
            // of the defect this resolver exists for, and measured as one: `F | (&
            // /* c */ (// d⏎G))` hoists all three comments together, and claiming the
            // first two stranded `// d` after the `| `. Where the member brings a run, the
            // composite keeps the whole region.
            if self.stripped_paren_hang_has_leading_run(
                sole,
                EdgeRun::LineOrBlock,
                ShellPair::Stripped,
            ) {
                break;
            }
            start = sole.span().start;
            cur = sole;
        }
        start
    }

    /// [`Self::shell_printed_head_start`] as the question its three readers actually ask:
    /// **did the interior's printed head reach PAST a dropped operator?** `Some(head)` when
    /// it did — the shape where a claim must widen and the composite must stand down —
    /// `None` for every ordinary shell, where the printed head and the unwrapped inner
    /// coincide.
    ///
    /// Named because the comparison was spelled three times — the descent's last arm, the
    /// keyword→value seam's breaking-run branch, and the union hoist's own narrowing — and
    /// three spellings of "is this the widening shape?" are three chances to answer one
    /// question two ways.
    pub(super) fn shell_head_past_operator(&self, shell: &TSType) -> Option<u32> {
        let head = self.shell_printed_head_start(shell);
        (head > unwrap_parenthesized(self.view, shell).span().start).then_some(head)
    }

    /// A shell whose own leading run is the claim: the region runs from the shell's `(` to
    /// where its interior starts printing ([`Self::shell_printed_head_start`]).
    fn shell_head_region(&self, shell: &TSType) -> HeadRegion {
        HeadRegion {
            region_start: shell.span().start,
            region_end: self.shell_printed_head_start(shell),
        }
    }

    /// A transparent one-member composite's OWN head gap — the authored `|` / `&` to its
    /// sole member — as a claimable region, where that gap holds a comment and the member
    /// carries no shell claim of its own.
    ///
    /// The composite prints as its member, the operator dropped, so a comment the author
    /// wrote after the operator (`: |⏎/* c */⏎{…}`, `=> | // c⏎T`) sits, once the pipe is
    /// gone, in the ENCLOSING gap — which is exactly where the reparse reads it. Left to the
    /// composite, its one-member arm laid the run out by the union's rules (an isolated block
    /// on its own line, a `//` in the leading-pipe layout) where the enclosing seam compacts
    /// the block and continuation-indents the `//`; pass 2, finding the bare member, then
    /// re-laid it — a two-pass F1 break at every value seam
    /// (`union_single_member_head_comment`). Claimed here, the seam's own emitter prints the
    /// run and the composite's stands down ([`Self::composite_head_region_claimed`]).
    ///
    /// Any comment kind claims, unlike a shell's run ([`EdgeRun`]): a block the composite
    /// would print is NOT where the seam prints it, so the seam must own it either way.
    fn composite_head_gap_region(&self, head: u32, first: &TSType) -> Option<HeadRegion> {
        self.has_comments_to_emit_between(head, first.span().start)
            .then_some(HeadRegion {
                region_start: head,
                region_end: first.span().start,
            })
    }

    /// One link of [`Self::head_stripped_paren_shell`]'s descent: `head` is the leading
    /// operand of a suffixed/composite type, and `downstream_owns_run` is that position's
    /// answer to "does an emitter below this gap already print the shell's leading run?".
    ///
    /// ⚠️ It is never "does the position require a pair". A required pair that stays CLOSED
    /// (`(⏎// c⏎A) & B` as a union member — the pair is the intersection's, the shell one
    /// link inside it) prints its `(` at the enclosing gap's own indent and leaves the run
    /// where the gap can own it; only a pair required around the SHELL is emitted open
    /// around the run by [`Self::build_open_required_paren_doc`] and is that run's own
    /// emitter. Asking the coarser question declined every composite head that needs its
    /// own parens, which is most of them.
    ///
    /// ⚠️ And it is the POSITION's question, not this function's — which is why the answer
    /// arrives as a bool rather than as a `needs_parens` fn. Three links resolve it as
    /// `required_paren_pair_opens_for_leading_run`; the intersection member's builder makes
    /// that reading false for a union operand, so it resolves its own
    /// ([`Self::intersection_member_run_owned_downstream`]). Deriving it here from one
    /// predicate declined an unowned run at five positions at once, each of which then
    /// hoisted it to wherever the intersection happened to be built and disagreed with its
    /// own reparse.
    fn leading_edge_shell(
        &self,
        head: &TSType,
        downstream_owns_run: bool,
        run: EdgeRun,
    ) -> Option<HeadRegion> {
        match self.leading_edge_shell_step(head, downstream_owns_run, run) {
            HeadStep::Answer(found) => found,
            HeadStep::Descend(head) => self.head_stripped_paren_shell(head, run),
        }
    }

    /// [`Self::leading_edge_shell`] short of its tail descent: the answer, or the head
    /// whose own descent answers it ([`Self::head_stripped_paren_shell_step`]).
    fn leading_edge_shell_step<'t>(
        &self,
        head: &'t TSType,
        downstream_owns_run: bool,
        run: EdgeRun,
    ) -> HeadStep<'t> {
        tsv_lang::fanout_probe::predicate();
        if downstream_owns_run {
            return HeadStep::Answer(None);
        }
        // [`ShellPair::Stripped`]: a shell at a value's leading EDGE is redundant by
        // construction — the link it descends through strips it — and the one shape whose
        // pair survives, a pair the position OPENS around the run, is `downstream_owns_run`
        // above, which has already returned.
        if self.stripped_paren_hang_has_leading_run(head, run, ShellPair::Stripped)
            && !self.paren_retains_for_trailing_run(head)
        {
            return HeadStep::Answer(Some(self.shell_head_region(head)));
        }
        HeadStep::Descend(head)
    }

    /// [`Self::leading_edge_shell`] for the three links whose head is rendered by the plain
    /// required-pair seam, where "does an emitter downstream own the run?" is exactly "does
    /// that pair OPEN around it?" ([`Self::required_paren_pair_opens_for_leading_run`]).
    /// The intersection's first member is the fourth link and resolves its own, because its
    /// builder answers a union operand differently
    /// ([`Self::intersection_member_run_owned_downstream`]).
    fn required_pair_head_shell_step<'t>(
        &self,
        head: &'t TSType,
        needs_parens: TypeParenRule,
        run: EdgeRun,
    ) -> HeadStep<'t> {
        self.leading_edge_shell_step(
            head,
            self.required_paren_pair_opens_for_leading_run(head, needs_parens),
            run,
        )
    }

    /// The `downstream_owns_run` answer for an **intersection's first member**, which is
    /// the one link whose head is built by the maybe-parens builder
    /// (`build_type_doc_maybe_bare_parens`) rather than by the plain required-pair seam.
    ///
    /// ⚠️ That builder's parenthesized-**union** arm runs BEFORE its open-pair arm, so a
    /// member whose unwrapped inner is a union never reaches
    /// [`Self::build_open_required_paren_doc`] — the coarse "the required pair opens around
    /// the run" reading is simply false of it, however required the pair is. What owns such
    /// a member's run instead is the pair the run physically sits in, and only where that
    /// pair SURVIVES: the keep-inside rule, `Printer::paren_union_line_comment_member`,
    /// asked here as the same accessor its three readers ask.
    ///
    /// Everything else that unwraps to a union has NO downstream emitter but the
    /// intersection's own first-member HOIST — a redundant outer layer
    /// (`((// c⏎ a | b)) & d`, `(// c⏎ (a | b)) & d`) or a pair the member rule strips —
    /// and the hoist is a fallback this gap outranks. Left to it, the run lands wherever
    /// the intersection is built: inside a required pair that never opens, glued to a `(`
    /// with the operand un-indented and the `)` welded to its tail. The reparse then reads
    /// the comment from that `(`'s own gap and prints the opened shape, so the two passes
    /// disagreed — at the optional tuple element, the union member, the array element, the
    /// indexed-access object and the conditional check type, all off this one decline.
    fn intersection_member_run_owned_downstream(&self, i: &TSIntersectionType) -> bool {
        // Both facts derive from the one node, so the member and the member-parens rule
        // asked about it cannot come from different intersections.
        let Some(first) = self
            .view
            .opt_ty(self.view.ty_list(i.types).first().copied())
        else {
            return false;
        };
        if matches!(unwrap_parenthesized(self.view, first), TSType::Union(_)) {
            return self
                .paren_union_line_comment_member(first, union_member_parens(i.types.len()))
                .is_some();
        }
        self.required_paren_pair_opens_for_leading_run(
            first,
            type_needs_parens_in_union_or_intersection,
        )
    }
}
