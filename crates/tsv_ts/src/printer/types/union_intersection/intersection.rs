// Intersection type docs: the layouts, line-comment variants, and first-member hoisting

use super::super::helpers::{
    TypeParenRule, is_huggable_type, outermost_paren, paren_shell_gaps, unwrap_parenthesized,
};
use super::super::{CommentFilter, CommentSpacing, Printer};
use super::{
    IntersectionHeadRun, IntersectionMemberBody, IntersectionMemberFacts, LeadingGap,
    union_member_parens,
};
use crate::ast::{Comment, TSIntersectionType, TSType};
use crate::printer::CommentVec;
use crate::printer::LeadingGlue;
use crate::printer::ShellLeadingRun;
use crate::printer::ignore::LeadingRunFreeze;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    //
    // Intersection Types
    //

    /// Build a Doc for an intersection type: `A & B & C` or `A &\n\tB &\n\tC`
    ///
    /// Prettier formatting for intersection types differs from union types:
    /// - Flat: `A & B & C`
    /// - Break: `A &\n\tB &\n\tC` (trailing `&`, continuation indented)
    ///
    /// When `wrap_in_group` is true (default), wraps in its own group for
    /// independent breaking decisions. When false, inherits from parent.
    ///
    /// `own_line` tells the first-member comment hoist that the caller has already
    /// placed this intersection on its own indented line (a tuple element), rather
    /// than trailing a prefix on the enclosing line (`type T = …`, `[K in …]: …`).
    /// The hoist's continuation indent hangs the run one level under a *trailing*
    /// prefix; on an own-line placement the caller's line indent already supplies
    /// that level, so a second one over-indents the reparsed bare form (the tuple
    /// non-idempotency). Almost every caller is a trailing-prefix context and passes
    /// `false`; only own-line element callers pass `true`. See
    /// `intersection_first_member_hoist_comments`.
    ///
    /// See also: `build_intersection_type_annotation_doc` in type_annotation.rs
    /// for the `: Type` annotation variant (shares continuation logic).
    pub(in crate::printer) fn build_intersection_type_doc(
        &self,
        intersection: &TSIntersectionType,
        wrap_in_group: bool,
        own_line: bool,
    ) -> DocId {
        let types = self.view.ty_list(intersection.types);
        let d = self.d();
        if intersection.types.is_empty() {
            return d.empty();
        }

        // Format-ignore leading run (Rule A), symmetric with `build_union_type_doc`: an
        // alone-on-line directive freezes only the first member. (There is no
        // whole-intersection arm — the intersection first member behaves like every
        // other honored list position.) Gated on the document-level flag; the in-span `has_comments`
        // gate below cannot see an out-of-span directive.
        let leading_freeze = self.composite_leading_run_freeze(intersection.span.start, types);
        let freeze_first = leading_freeze.is_some();

        // Single-member-intersection collapse under a freeze — the union's rule, mirrored
        // (see the matching branch in `build_union_type_doc`): a 1-element intersection
        // drops its `&` when reformatted, so a member-only freeze is non-idempotent —
        // pass 2 sees a bare member no longer routed through the intersection. A
        // leaf/object sole member freezes the WHOLE intersection span verbatim (keeps the
        // `&` → idempotent); a composite sole member is TRANSPARENT for directive binding
        // — fall through and build it normally so its own Rule A applies inside.
        if intersection.types.len() == 1
            && self.list_member_frozen(intersection.span.start, types, 0, freeze_first)
            && !matches!(
                unwrap_parenthesized(self.view, self.view.ty(types[0])),
                TSType::Union(_) | TSType::Intersection(_)
            )
        {
            return self.raw_source_range(intersection.span.start, intersection.span.end);
        }

        // One window search over the intersection, exactly as `build_union_type_doc`
        // does: every comment query below (the leading `&` gap, the gaps either side of
        // each separator, the trailing gap, the paren-hoist probe, and the line-comment
        // layout check) is bounded inside `intersection.span`, so a comment-free `A & B`
        // provably has none — no search, no empty child, and no `find_separator_position`
        // byte scan (the printed `&` is static text).
        //
        // On-page (not to-emit): a zero-comment fast gate is an on-page question per
        // docs/comments.md, matching `build_union_type_doc`. Byte-identical to the old
        // to-emit spelling today — no comment in a *type* gap is ever owned (ownership is
        // set only in expression position) — but on-page is the correct axis, so a future
        // owned comment in type position can't blind the layout gates this guards.
        let has_comments =
            self.has_comments_on_page_between(intersection.span.start, intersection.span.end);

        // An enclosing gap may own this node's whole transparent head region — a ONE-member
        // intersection prints as its member, so its leading-`&` gap is that gap's, not
        // this builder's (see `Printer::composite_head_region_claimed`). Every route below
        // that would emit the gap stands down; the member's own shell run is already
        // declined by the hoist's `first_member_shell_run_claimed`.
        let head_region_claimed =
            self.composite_head_region_claimed(intersection.span.start, types);

        // A LINE comment in the leading-`&` gap `[span.start, first.start)` can't be
        // carried by the compact path's block-only extraction (a `//` runs to EOL), and
        // no other route scans this gap for line comments — it was silently dropped
        // (docs/comments.md hazard 1), and a dropped alone-on-line directive left a
        // phantom one-pass freeze (member frozen on pass 1, freeze lost on pass 2).
        // Route through the leading-gap run emitter, which owns the WHOLE gap run.
        if has_comments
            && !head_region_claimed
            && let Some(&first_member) = types.first()
            && self.has_line_comments_between(
                intersection.span.start,
                self.view.ty(first_member).span().start,
            )
        {
            return self.build_intersection_leading_gap_line_comment_doc(
                intersection,
                wrap_in_group,
                own_line,
                leading_freeze,
            );
        }

        // Hoist leading line comments inside the first member's stripped parens
        // OUT of the intersection (e.g., `(// c\n a) & b` → `// c\n a & b`, and the
        // double-nested `((// c\n a)) & b` the same way). The comment goes on its own
        // line BEFORE the intersection so the intersection content itself can still fit
        // inline. The deep window scans the whole stripped shell, not just the outer
        // paren's own gap, so a comment nested one paren deeper still hoists.
        //
        // ⚠️ Suppressed for a FROZEN first member, whose shell comments ride inside its
        // verbatim slice — hoisting them too is a DOUBLE-PRINT, and hoisting them
        // *instead* strips the shell the freeze was meant to preserve. The rule this
        // module states (`ignore.rs` header) is that comment preservation outranks
        // redundant-paren removal under a freeze, and the union's member loop already
        // suppresses its own stripped-paren run the same way; this path was the one place
        // the hoist still won, so a `//` in the shell lost the freeze outright while the
        // block spelling kept it. `build_intersection_leading_gap_line_comment_doc` states
        // the identical suppression for the leading-gap route.
        //
        // A shell one link INSIDE the first member (`& /* c */ (// c2⏎A)[] & B`) is the
        // second shape [`IntersectionHeadRun`] resolves, reached only where the ENCLOSING
        // gap declined the claim — which for a multi-member intersection is exactly a
        // leading-`&` gap holding a comment of its own
        // ([`Printer::head_stripped_paren_shell`]'s ⚠️), leaving this the innermost gap
        // that can own the run.
        if has_comments && let Some(&first_member) = types.first() {
            let first_frozen =
                self.list_member_frozen(intersection.span.start, types, 0, freeze_first);
            let head = self.intersection_first_member_head_run(intersection, first_frozen);
            if !head.run.is_empty() {
                // The leading-`&` gap rides the SAME run, ahead of the hoisted shell comments
                // — the two windows are contiguous in source (`& /* c */ (// c2⏎ A)`), so one
                // emission in source order is the only way to keep it. Emitted by the body
                // instead, the hoisted run rendered FIRST and the pair came back REVERSED;
                // left to the body while an enclosing gap had widened over the shell, the
                // gap's own comments printed TWICE. `build_intersection_leading_gap_line_comment_doc`
                // states the identical composition for the route a `//` in that gap takes.
                // Unless an enclosing gap has claimed the whole transparent head region,
                // in which case the leading-`&` gap is ITS run and this route owes only
                // the hoisted shell half — the same stand-down the leading-gap route and
                // the compact body's `LeadingGap` take, stated here because this route
                // returns before either is reached. The two halves are one run in source,
                // so whoever owns the first half must own it alone.
                //
                // ⚠️ **Currently unreachable, and kept for the reason
                // [`Self::first_member_shell_run_claimed`] states about its own belts.**
                // `head.run` is non-empty exactly when the first member brings a shell run
                // of its own, and that is the case [`Printer::shell_printed_head_start`]
                // stops short of — so today no claim can span this gap. Probed: armed with a
                // panic, it fired on none of the 4,725 fixtures, on none of `gap_audit`'s
                // 5.2M injections, and on none of a 7,488-cell composite-under-shell-run
                // sweep. It stays because the claim is matched by CONTAINMENT, so a wider
                // claim from some other seam is the residue that argument does not cover.
                // ⚠️ The union-FIRST-member double-print this comment once named as the
                // change that would make it fire is CLOSED, and it did not: that arm was
                // routed through [`Self::paren_union_line_comment_member`] rather than by
                // relaxing the resolver's stop, so the stop still holds and the belt is
                // still a belt. Relaxing the stop itself remains the candidate.
                let mut run: CommentVec<'_> = if head_region_claimed {
                    smallvec![]
                } else {
                    self.comments_to_emit_between(
                        intersection.span.start,
                        self.view.ty(first_member).span().start,
                    )
                    .collect()
                };
                run.extend(head.run.iter().copied());
                // The compact inline body can't represent an *isolated* between-member
                // comment (a line/own-line comment forces multiline); route those through
                // the line-comment path with the first member's (now-hoisted) paren-leading
                // stripped, so the other comments aren't dropped. Otherwise stay compact
                // inline (block comments emitted in place). The shared builder answers all
                // of that once, for this route and the leading-gap one alike.
                let inner = self.build_intersection_claimed_body_doc(
                    intersection,
                    wrap_in_group,
                    &head,
                    leading_freeze,
                );
                let mut parts = DocBuf::new();
                for comment in &run {
                    parts.push(self.build_comment_doc(comment));
                    parts.push(d.hardline());
                }
                parts.push(inner);
                let body = d.concat(&parts);
                // The body renders flush-left; indent the hoisted comment(s) +
                // intersection under the alias `=` so continuation lines align
                // (`type T = // c⏎⇥A & B`) and the form stays idempotent — without it,
                // pass 2 re-indents the reparsed, no-longer-parenthesized body, whose
                // run now sits in the `=` gap and hangs the value there. An `own_line`
                // caller (a tuple element) already indents the whole element, so it is
                // the one skip.
                //
                // ⚠️ **The forced-multiline layout is NOT a second skip**, though it once
                // was, on the reading that it "self-indents per member". It indents
                // CONTINUATION members; the first member sits at the body's own base,
                // which is the line the hoisted run drops onto — so the skip left that
                // line one level short of every other and of the reparse
                // (`(// L⏎↹(p: 1) => void // c1⏎↹// c2⏎) &⏎// x⏎C`). One authoring reached
                // two fixed points depending on whether some unrelated gap happened to
                // carry an isolated comment, which is the standing twin-loop hazard read
                // one level out.
                return if own_line { body } else { d.indent(body) };
            }
        }

        let leading_gap = if head_region_claimed {
            LeadingGap::Claimed
        } else {
            LeadingGap::Emit
        };

        if has_comments && self.intersection_needs_line_comment_layout(intersection) {
            let doc =
                self.build_intersection_type_doc_with_line_comments(intersection, leading_gap);
            // The line-comment layout self-indents per member (mirroring the no-comment
            // loop and Prettier's `printIntersectionType`), so no outer indent is added.
            // The `wrap_in_group` path (type arguments, tuple elements, mapped-type
            // values, conditional branches) still groups it; the hanging callers add the
            // group.
            return if wrap_in_group { d.group(doc) } else { doc };
        }

        self.build_intersection_compact_doc(
            intersection,
            wrap_in_group,
            has_comments,
            leading_freeze,
            leading_gap,
        )
    }

    /// The compact (width-decided) intersection layout — the tail of
    /// `build_intersection_type_doc` once the leading-gap / hoist / line-comment routes
    /// have declined. Prettier uses a trailing `&` when breaking, with continuation
    /// types indented:
    /// - Flat: `A & B & C`
    /// - Break: `A &\n\tB &\n\tC`
    ///
    /// The per-member separator/indent (object-adjacency + `was_indented`) keeps a
    /// huggable boundary (`& {` / `} &`) space-hugged and un-indented — uniformly,
    /// whether the object is first, middle, or last.
    ///
    /// `leading_gap` says who emits the leading-gap block comments
    /// (`[span.start, first.start)`, e.g. `& /* c */ A & B`) — see [`LeadingGap`].
    fn build_intersection_compact_doc(
        &self,
        intersection: &TSIntersectionType,
        wrap_in_group: bool,
        has_comments: bool,
        leading_freeze: Option<LeadingRunFreeze>,
        leading_gap: LeadingGap,
    ) -> DocId {
        let types = self.view.ty_list(intersection.types);
        let d = self.d();
        let (freeze_first, freeze_first_multiline) =
            LeadingRunFreeze::first_member_flags(leading_freeze);

        // A single-member intersection collapses to its member — see the matching
        // note in `build_union_type_doc`. The lone member needs no precedence
        // parens (the parent context supplies any), while comment-aware paths
        // below still preserve comments around the `&`/parens.
        let member_parens = union_member_parens(intersection.types.len());

        // Build first type separately (not indented)
        let mut first_parts = DocBuf::new();
        let first_type = self.view.ty(types[0]);
        let first_type_start = first_type.span().start;
        let first_type_end = first_type.span().end;

        // Extract leading block comments before the first type
        // (e.g., `& /* c */ A & B` — comment between leading `&` and first member).
        // Skipped when the leading-gap run emitter already claimed the whole gap.
        if leading_gap == LeadingGap::Emit
            && has_comments
            && let Some(leading) = self.build_comments_between_filtered_opt(
                intersection.span.start,
                first_type_start,
                CommentSpacing::Trailing,
                CommentFilter::BlockOnly,
            )
        {
            first_parts.push(leading);
        }

        // Rule A first-member freeze: emit `types[0]` verbatim (paren-transparent). Frozen
        // via a leading-run directive (`freeze_first`) or an alone-on-line directive
        // in the in-span leading gap after a leading `&`.
        let first_frozen = self.list_member_frozen(intersection.span.start, types, 0, freeze_first);
        // A stripped shell's trailing run lifted off the FIRST member, held back from its
        // doc so the loop can build it inside the continuation `indent` when the boundary
        // takes one ([`Self::member_hoisted_trailing_shell`]). Held unconditionally and
        // placed by the loop, which is the same shape the forced-multiline path uses — the
        // boundary's own answer is the one thing that decides it, and re-deriving it here
        // would be that rule spelled twice.
        let mut held_trailing_run = None;
        if first_frozen {
            first_parts.push(self.build_frozen_member_doc(first_type, member_parens));
        } else if let Some(inner) =
            self.intersection_first_hoisted_shell(intersection, member_parens, has_comments)
        {
            held_trailing_run = Some(self.push_hoisted_member_doc(
                &mut first_parts,
                first_type,
                inner,
                self.build_type_doc_maybe_bare_parens(inner, member_parens),
            ));
        } else {
            first_parts.push(self.build_type_doc_maybe_bare_parens(first_type, member_parens));
        }

        // Add trailing block comments after first type
        if intersection.types.len() > 1 {
            if has_comments {
                let next_type_start = self.view.ty(types[1]).span().start;
                self.push_pre_separator_block_comments(
                    &mut first_parts,
                    first_type_end,
                    next_type_start,
                    b'&',
                );
            }
            first_parts.push(d.text(" &"));
        } else if has_comments
            && let Some(trailing) = self.build_comments_between_filtered_opt(
                // Single type - include trailing comments
                first_type_end,
                intersection.span.end,
                CommentSpacing::Leading,
                CommentFilter::BlockOnly,
            )
        {
            first_parts.push(trailing);
        }

        // Special case: expanding first type with 3+ members
        //
        // Matches prettier's per-member indent logic for object-to-non-object transitions:
        // - First successor (i=1) is hugged: `} & B` (space, no indent)
        // - Further successors (i>=2) get per-member indent: `indent(" &" line C)`
        //
        // Example: `type T = { a: A } & B & C` formats as:
        //   type T = {
        //       a: A;
        //   } & B &
        //       C;
        // Continuation members follow Prettier's `printIntersectionType`
        // (`intersection-type.js`) per boundary between member `i - 1` and `i`:
        //
        // - **neither is an object** — a breakable `line` and the member indented
        //   (`indent([" &", line, doc])`); this is the only spot the intersection
        //   itself breaks.
        // - **object-adjacent** (a transition object↔non-object, or object↔object)
        //   — a hard `& ` (never breaks; the object owns its own expansion), and the
        //   member indented only once the `was_indented` latch is set.
        //
        // `was_indented` mirrors Prettier's flag: it flips on the first *transition
        // past index 1*, and gates the indent of every object-adjacent member. So an
        // object hugging the first member (`A & { … }`) — or a run of objects
        // starting at index 1 (`A & { … } & { … }`) — stays at base and its body
        // indents just one level, while a `}`→non-object tail and every later member
        // carry the continuation indent. `is_huggable_type` is Prettier's
        // `isObjectType` (`TSTypeLiteral`/`TSMappedType`), and it reads through the
        // member's redundant parens — asking it on the RAW member instead hands
        // `({ … }) & B` the breakable `line` of the neither-object arm, so pass 1 breaks
        // the `&` and pass 2 (no paren left) hugs it. The rule and its reason live on
        // `is_huggable_type`; ask it directly and never re-derive the check here.
        //
        // This subsumes the old huggable-pair / last-huggable separator special-cases
        // and the blanket `indent(continuations)`; the first member always stays at
        // base (built into `first_parts`), so a first member that breaks internally
        // is never double-indented.
        //
        // `build_intersection_type_doc_with_line_comments` ports the same per-boundary
        // object-adjacency + `was_indented` rule for the forced-multiline line-comment
        // case — keep the two in sync. They stay separate because the comment path
        // forces `hardline` (not the group-decided `line`) and emits the `&` *before*
        // the gap comments (this loop emits it after, which would swallow a line
        // comment), so a merge is not byte-identical.
        let mut parts = first_parts;
        let mut was_indented = false;
        // Whether the PREVIOUS boundary took a continuation `indent` — read only by the
        // leading-own-line-comment disjunct below, for the indent a later member's lifted
        // run was queued at.
        let mut prev_indent_member = false;
        let mut needs_group = wrap_in_group;
        // Rule A must-break, as in `build_union_type_doc`: a frozen slice is
        // `will_break`-opaque, so a multi-line frozen member forces the broken layout
        // explicitly. Seeded by the leading-run/first-gap freeze; the loop ORs in any
        // other frozen multi-line member.
        let mut freeze_multiline = freeze_first_multiline
            || self.frozen_member_forces_break(first_frozen, first_type, member_parens);
        for i in 1..intersection.types.len() {
            let prev_type = self.view.ty(types[i - 1]);
            let prev_is_object = is_huggable_type(self.view, prev_type);
            let cur_is_object = is_huggable_type(self.view, self.view.ty(types[i]));
            let neither_is_object = !prev_is_object && !cur_is_object;
            // Everything the boundary rules below read about this member, resolved once
            // by the seam the forced-multiline twin also calls
            // ([`Self::intersection_member_facts`]).
            let facts = self.intersection_member_facts(intersection, i, has_comments, false);
            let frozen = facts.frozen;
            if self.frozen_member_forces_break(frozen, self.view.ty(types[i]), member_parens) {
                freeze_multiline = true;
            }

            let (mut breaks, mut indent_member) = if neither_is_object {
                (true, true)
            } else if prev_is_object && cur_is_object {
                (false, was_indented)
            } else {
                // object↔non-object transition: indented (and opens the latch) only
                // past index 1; the index-1 transition hugs the first member at base.
                if i > 1 {
                    was_indented = true;
                    (false, true)
                } else {
                    (false, false)
                }
            };
            // The boundary must open for a relocated shell run, whichever of the two
            // hidden regions holds it ([`Self::intersection_boundary_opens_for_shell_run`]).
            //
            // A HELD run always satisfies the previous member's indent qualifier — the loop
            // queues it at this very boundary — and every member's run is now held
            // ([`Self::build_intersection_member_body_doc`]), so what remains for
            // `prev_indent_member` is the run this loop never took: a member whose pair
            // EXPANDS keeps it between its own `(`…`)`, at the level the PREVIOUS boundary
            // set. That is the whole of that flag's job now; it used to carry a later
            // member's own lifted run too, and turning that half away is what left
            // `Z & ({ x: X } // c1⏎// c2⏎) & C` carrying its run out past the `;` and
            // `{ x: X } & (a // c1⏎// c2⏎) & b` non-idempotent. Holding the run answers
            // both, which is why the decline's shapes are gone rather than sanctioned.
            if !breaks
                && self.intersection_boundary_opens_for_shell_run(
                    prev_type,
                    self.view.ty(types[i]),
                    facts.shell_run.as_ref(),
                    held_trailing_run.is_some() || (i > 1 && prev_indent_member),
                )
            {
                breaks = true;
                indent_member = true;
            }
            prev_indent_member = indent_member;
            let mut member: DocBuf = DocBuf::new();
            // The PREVIOUS member's held run, now that the boundary has answered. Inside
            // the indent it enters AHEAD of `sep`, because the run is a `line_suffix` and
            // must be queued before the `line` it flushes at — queued after it, it would
            // ride to the next break instead. Outside, it goes straight back beside the
            // member. Every comment in it is deferred (the predicate requires a leading
            // `//`), so neither placement can reorder it against the `&` already emitted
            // above. The `take` empties the slot before this iteration's own member fills
            // it below, so each run is placed exactly once, at the boundary that FOLLOWS
            // the member it came off.
            if let Some(run) = held_trailing_run.take() {
                if indent_member {
                    member.push(run);
                } else {
                    parts.push(run);
                }
            }
            let sep =
                self.push_member_shell_run_boundary(&mut member, facts.shell_run.as_ref(), || {
                    if breaks {
                        // A breakable line is the only thing that needs the group to choose
                        // between flat and broken.
                        needs_group = true;
                        d.line()
                    } else {
                        d.text(" ")
                    }
                });
            member.push(sep);
            let body = self.build_intersection_member_body_doc(
                intersection,
                i,
                has_comments,
                member_parens,
                facts,
            );
            // This member's own lifted run, held for the NEXT boundary — the slot the
            // `take` above just emptied. A last member holds nothing (there is no boundary
            // after it), so the slot is empty when the loop ends.
            held_trailing_run = body.held_run;
            // A leading run the author broke after carries a breakable `line`, which only
            // a group can decide — an object-adjacent boundary supplies no `line` of its
            // own, so the group has to be asked for here.
            needs_group |= body.run_breaks;
            member.extend(body.parts);
            if indent_member {
                parts.push(d.indent(d.concat(&member)));
            } else {
                parts.extend(member);
            }
        }

        // A one-member intersection runs no loop, so nothing above placed the run — and a
        // lifted run nobody prints is a DROPPED comment (docs/comments.md hazard 1).
        parts.extend(held_trailing_run);

        // A multi-line frozen member forces the broken layout (Rule A must-break):
        // the frozen slice is a `will_break`-opaque verbatim span, so force it here. No
        // fixture reaches this for an intersection (every frozen member is single-line),
        // but it keeps the union / intersection must-break rule symmetric.
        if freeze_multiline {
            d.group_break(d.concat(&parts))
        } else if needs_group {
            d.group(d.concat(&parts))
        } else {
            d.concat(&parts)
        }
    }

    /// The leading-`&` gap holds a LINE comment (`type T =⏎\t&⏎\t// c⏎\t{x: 1} & b;`):
    /// emit the WHOLE gap run (blocks and lines, in source order) here, then the body
    /// with the gap claimed — the compact path's block-only extraction can't carry a
    /// line comment, so it was dropped (docs/comments.md hazard 1). Two emission modes,
    /// both the hosts' own fixed points (pass 2 re-reads these comments OUTSIDE the
    /// intersection span — the bare leading `&` never survives formatting — via the
    /// alias `=`-gap force-break loop / the annotation continuation indent):
    ///
    /// - **plain** — trailing-prefix: the first comment trails the caller's `=`/`:`
    ///   prefix and the rest go own-line (`type T = // c⏎⇥{ x: 1 } & b;`);
    /// - **frozen first member** (an alone-on-line directive in the gap, Rule A) — the
    ///   run is emitted OWN-LINE, a hardline BEFORE it, so the directive never trails
    ///   the prefix: a trailing placement is inert, and the relocated form would lose
    ///   the freeze on pass 2 (`type T =⏎⇥// prettier-ignore⏎⇥{x: 1} & b;`). At an
    ///   `own_line` caller the run already starts its line, so no extra break.
    ///
    /// The run uses the paren-hoist path's hand-rolled `[comment, hardline]` shape, not
    /// `push_leading_comment_run`: the run always ends in a line comment's forced
    /// break, and the plain-hardline shape (author blanks between run comments
    /// collapsed) is the one-pass fixed point at BOTH hosts — blank preservation
    /// converges only at the alias (`build_trailing_comments_hang_next`, the
    /// annotation's pass-2 emitter, drops the blank: a 2-pass transient).
    ///
    /// A parenthesized first member's stripped-shell run
    /// (`intersection_first_member_hoist_comments`) rides the same emission — the shell
    /// window is contiguous with the gap, so source order holds — suppressed for a
    /// frozen first member, whose shell comments ride inside the verbatim slice.
    ///
    /// The whole doc is indented one level under the trailing prefix so continuation
    /// lines align and pass 2 reproduces the bytes; an `own_line` caller (tuple
    /// element) already supplies that level and skips it.
    fn build_intersection_leading_gap_line_comment_doc(
        &self,
        intersection: &TSIntersectionType,
        wrap_in_group: bool,
        own_line: bool,
        leading_freeze: Option<LeadingRunFreeze>,
    ) -> DocId {
        let d = self.d();
        let freeze_first = leading_freeze.is_some();
        let first_member = self.view.ty(self.view.ty_list(intersection.types)[0]);
        let first_frozen = self.list_member_frozen(
            intersection.span.start,
            self.view.ty_list(intersection.types),
            0,
            freeze_first,
        );
        let head = self.intersection_first_member_head_run(intersection, first_frozen);
        // To-emit axis: this is the gap's emitter (docs/comments.md).
        let mut run: CommentVec<'_> = self
            .comments_to_emit_between(intersection.span.start, first_member.span().start)
            .collect();
        run.extend(head.run.iter().copied());

        // The body, with the leading gap (and the first member's own head run) claimed
        // by the run above — the print-once seam: exactly one of the two emits it.
        let body = self.build_intersection_claimed_body_doc(
            intersection,
            wrap_in_group,
            &head,
            leading_freeze,
        );

        let mut parts = DocBuf::new();
        if first_frozen && !own_line {
            parts.push(d.hardline());
        }
        for comment in &run {
            parts.push(self.build_comment_doc(comment));
            parts.push(d.hardline());
        }
        parts.push(body);
        let doc = d.concat(&parts);
        if own_line { doc } else { d.indent(doc) }
    }

    /// Build a Doc for an intersection type with line comments between members.
    ///
    /// A line comment (or an own-line block comment) between two members forces the
    /// intersection multiline. Within that forced-multiline layout the per-member
    /// separator and indent follow Prettier's `printIntersectionType`
    /// (`intersection-type.js`), exactly as the no-comment loop in
    /// `build_intersection_type_doc` does: object-adjacent members stay space-hugged
    /// (`} & B` / `A & {`) and only a neither-object boundary — or a member with a
    /// leading own-line comment (`hasLeadingOwnLineComment`) — breaks, with
    /// continuation members indented once the `was_indented` latch is set.
    ///
    /// The one intersection-specific rule is comment **preservation**: a line comment
    /// in a member gap can never share a line with the next member, so its boundary
    /// always breaks — even where object-adjacency would otherwise glue
    /// (`{ c } // c⏎& D`, `B // c⏎& { c }`). Prettier instead `lineSuffix`-relocates
    /// that comment past the glued members to the end of the visual line (across a
    /// member boundary, even past `;`); tsv keeps it on its member's line. See
    /// conformance_prettier_ts_comments.md §Comment relocation.
    ///
    /// The doc self-indents per member (mirroring `build_intersection_type_doc`), so
    /// the caller adds no outer indent.
    ///
    /// `leading_gap` says who emits the `[span.start, first.start)` run — see
    /// [`LeadingGap`]. The first member's own shell run is answered the same way, by the
    /// claim its emitter sets ([`Self::build_intersection_claimed_body_doc`]), so this
    /// builder needs no separate "was the leading run hoisted?" input: the shell simply
    /// declines its copy and the ordinary hoist strips it for its trailing run.
    fn build_intersection_type_doc_with_line_comments(
        &self,
        intersection: &TSIntersectionType,
        leading_gap: LeadingGap,
    ) -> DocId {
        let d = self.d();
        let member_parens = union_member_parens(intersection.types.len());
        let types = self.view.ty_list(intersection.types);
        let last = types.len() - 1;

        // Rule A first-member freeze in the forced-multiline path (recomputed, gated on
        // `has_format_ignore`; the `Whole` case is returned early upstream). A frozen
        // first member and the hoist are already mutually exclusive:
        // `intersection_first_member_head_run` returns an empty run for one, so no route
        // can arrive here with both — and a freeze that lost to the hoist would have
        // double-printed the run riding inside its verbatim slice.
        let freeze_first = self
            .composite_leading_run_freeze(intersection.span.start, types)
            .is_some();
        let frozen_first = self.list_member_frozen(intersection.span.start, types, 0, freeze_first);

        // First member: leading block comments (`& /* c */ A`) + its type. Its
        // trailing `&` is emitted by the next member's iteration (it sits on this line).
        // The leading-gap route claims the whole gap run, so nothing is emitted here.
        let mut parts = DocBuf::new();
        let first = self.view.ty(types[0]);
        if leading_gap == LeadingGap::Emit {
            parts.push(self.build_comments_between_filtered(
                intersection.span.start,
                first.span().start,
                CommentSpacing::Trailing,
                CommentFilter::BlockOnly,
            ));
        }
        // The first member's lifted paren-shell trailing run, held back from its doc so
        // the loop can build it at the indent the flush lands on — the same hold the
        // no-comment path takes, and for the same reason
        // ([`Self::member_hoisted_trailing_shell`]). Unlike there, this path cannot decide
        // the boundary ahead of the member (a comment in the gap can force it open), so
        // the run is always held and the loop puts it back where the member's own doc had
        // it — byte for byte — when the boundary turns out not to indent.
        let mut held_trailing_run = None;
        let first_doc = if frozen_first {
            self.build_frozen_member_doc(first, member_parens)
        } else if let Some(inner) =
            self.intersection_first_hoisted_shell(intersection, member_parens, true)
        {
            let mut member_parts = DocBuf::new();
            held_trailing_run = Some(self.push_hoisted_member_doc(
                &mut member_parts,
                first,
                inner,
                self.build_intersection_line_comment_member_doc(inner, member_parens),
            ));
            d.concat(&member_parts)
        } else {
            self.build_intersection_line_comment_member_doc(first, member_parens)
        };
        parts.push(first_doc);

        let mut was_indented = false;
        // Whether the PREVIOUS boundary took a continuation `indent` — read only by the
        // shell disjunct below, for the indent a run left inside an expanding pair was
        // queued at (the compact loop's own `prev_indent_member`).
        let mut prev_indent_member = false;
        for i in 1..types.len() {
            let prev = self.view.ty(types[i - 1]);
            let cur = self.view.ty(types[i]);
            let prev_end = prev.span().end;
            let cur_start = cur.span().start;
            let is_last = i == last;

            // Everything the boundary rules below read about this member, resolved once by
            // the seam the compact twin also calls ([`Self::intersection_member_facts`]).
            // `true`: this layout is reached only because a comment is in play, so the
            // whole-intersection gate is satisfied by construction.
            let facts = self.intersection_member_facts(intersection, i, true, freeze_first);
            let amp = facts.separator;

            // The after-`&` comments the author did NOT put on the operator's line: they
            // lead the member, and are emitted by the shared leading-run emitter below.
            // (Same-line ones trail the `&` inline and are emitted further down; the split
            // is by LINE, which is monotonic in source position, so the two emissions can
            // never reorder the gap the way a glue-keyed one can —
            // see [`Self::union_gap_inline_run_start`] for the sibling that could.)
            //
            // ⚠️ This is a newline BEFORE the comment, which is **not** prettier's
            // `hasLeadingOwnLineComment` (a newline AFTER) though it was once labelled so —
            // and the second arm of the chain below was gated on it under that label, which
            // was a live divergence. This collection now decides only WHICH comments lead
            // the member; whether they force the boundary open is `leading_run_ends_line`.
            let own_line_leading: CommentVec<'_> = match amp {
                Some(amp_pos) => self
                    .comments_to_emit_between(amp_pos + 1, cur_start)
                    .filter(|c| !self.is_same_line(amp_pos, c.span.start))
                    .collect(),
                None => smallvec![],
            };

            // Prettier's `hasLeadingOwnLineComment`: does any comment in the member's
            // leading run carry a newline AFTER its `*/`, so that the run ENDS A LINE?
            // Asked in two places below, so it is resolved once.
            //
            // ⚠️ **Not `!own_line_leading.is_empty()`**, which was what the second arm used
            // and is the newline BEFORE — whether the author started a fresh line for the
            // comment. The two part on a comment glued FORWARD to its member from a line of
            // its own (`&⏎/* c */ cc`): tsv broke the boundary, prettier hugs, and since
            // the glued spelling on the operator's line already hugged in both, tsv held
            // two fixed points for one program keyed on a newline that stops meaning
            // anything once the comment is glued to what follows it.
            let leading_run_ends_line = own_line_leading.iter().any(|c| !self.comment_hugs_next(c));

            // Per Prettier's `printIntersectionType` per-boundary branch, on the members'
            // `isObjectType` (matching the no-comment loop — `is_huggable_type` reads
            // through a member's redundant parens, and its doc says why):
            // - both objects → space-hug, indent only once `was_indented` is latched;
            // - neither object, or a leading own-line comment → break + indent;
            // - object↔non-object transition → space-hug, indent (and latch) past index 1.
            //
            // ⚠️ The order matters beyond which arm prints: only the THIRD arm latches
            // `was_indented`, so moving the own-line-comment test out of the second arm
            // would change every later boundary. It stays where prettier asks it.
            let prev_obj = is_huggable_type(self.view, prev);
            let cur_obj = is_huggable_type(self.view, cur);
            let (mut should_break, mut indent_member) = if prev_obj && cur_obj {
                (false, was_indented)
            } else if (!prev_obj && !cur_obj) || leading_run_ends_line {
                (true, true)
            } else {
                let ind = i > 1;
                if ind {
                    was_indented = true;
                }
                (false, ind)
            };
            // Preserve: an isolated comment (any line comment, or an own-line block) in
            // the gap can't be inline, so its boundary breaks even where object-adjacency
            // would glue — the tsv/Prettier divergence this path exists for.
            //
            // ⚠️ The break carries the INDENT with it. The two are one decision in every
            // arm above — a hug arm answers `false` to both — so forcing only the break
            // here left the member at the enclosing indent, i.e. column 0 for a type-alias
            // RHS (`type T = a & // c⏎{ x: X };`). It reads as an un-indented continuation
            // only at the boundaries a hug arm chose (`i == 1`, or object-adjacency before
            // `was_indented` latches); one member later the same shape indents, which is
            // what made it look like an object-member quirk rather than this pairing.
            //
            // ⚠️ **A leading run that ENDS A LINE cannot ride the FIRST arm either**, which
            // the arm chain cannot express: prettier's own chain answers a both-objects
            // boundary before `hasLeadingOwnLineComment` is ever asked, so the same
            // predicate has to be re-applied to whatever the chain hugged.
            //
            // A run whose last comment carries a newline (or a blank) after its `*/` makes
            // [`Printer::push_leading_comment_run`] end the line, and a hug arm that keeps
            // the member on the operator's line then reads its OWN output back as a
            // same-line-after-`&` run on pass 2 — where the separator is an unconditional
            // space, so the break (and any author blank inside it) is eaten. Two passes,
            // two forms. The isolation guard above cannot answer it: a run's second half
            // has a comment before it on its line, so it is not isolated, yet the run still
            // ends the line.
            //
            // ⚠️ Prettier reaches the OPPOSITE answer here and does not converge on it —
            // its first arm hugs a both-objects boundary before this question is asked, so
            // the run re-binds across the `&` on the next pass. tsv's break is the stable
            // form, pinned by `intersection_object_adjacent_own_line_run_prettier_divergence`.
            if !should_break
                && (leading_run_ends_line
                    || self
                        .comments_on_page_between(prev_end, cur_start)
                        .any(|c| self.comment_isolated_on_its_line(c)))
            {
                should_break = true;
                indent_member = true;
            }
            // The same question over the two regions `own_line_leading` cannot see — the
            // members' own paren shells, whose runs are inside those members' spans
            // ([`Self::intersection_boundary_opens_for_shell_run`], which the compact loop
            // asks too, and which carries the previous member's indent qualifier).
            if !should_break
                && self.intersection_boundary_opens_for_shell_run(
                    prev,
                    cur,
                    facts.shell_run.as_ref(),
                    held_trailing_run.is_some() || (i > 1 && prev_indent_member),
                )
            {
                should_break = true;
                indent_member = true;
            }
            prev_indent_member = indent_member;

            // The previous member's TRAILING RUN in the `prev_end`→`&` gap, claimed once
            // by the shared last-item→closer walk ([`Printer::closer_trailing_comment_run`],
            // via its `_end` boundary): the prefix of comments that FOLLOW CONTENT on their
            // line, whether that content is the member itself or the `*/` of a comment the
            // run already claimed. A **block** in it stays on the previous member's side of
            // the operator (`prev /* b */ &`) — matching the no-comment loop and Prettier;
            // a **line** comment trails the `&` instead (below), the only lossless place
            // for it. Everything past the run is on a line the author gave it and keeps it.
            //
            // ⚠️ **One walk, because the two emissions must PARTITION the gap.** Asking
            // `is_same_line(prev_end, …)` on each side of the operator — the two spellings
            // this replaces — is blind to every byte no member span covers, so a comment
            // glued to a preceding comment's `*/` read as own-line to *both* arms and was
            // MOVED across the `&` (`docs/comments.md` §Own-line-ness is a SOURCE
            // question). The union's member gap never had the bug: it routes through
            // `build_trailing_gap_comments`, which is the same claim.
            // The FIRST member's held run, now that the boundary has answered. It heads
            // `unit` when this boundary indents, so its deferred break renders at the
            // continuation level the flush lands on; otherwise it goes straight back
            // beside the member, ahead of the before-`&` blocks — its own source position,
            // and the concat the member's doc used to hold. `take` is a no-op past `i ==
            // 1`, so the run is placed exactly once.
            let mut indented_first_run = None;
            if let Some(run) = held_trailing_run.take() {
                if indent_member {
                    indented_first_run = Some(run);
                } else {
                    parts.push(run);
                }
            }

            let trailing_run_end = amp.map_or(prev_end, |amp_pos| {
                self.closer_trailing_run_end(prev_end, amp_pos)
            });
            if let Some(amp_pos) = amp {
                for comment in self
                    .comments_to_emit_between(prev_end, amp_pos)
                    .filter(|c| c.is_block && c.span.end <= trailing_run_end)
                {
                    parts.push(d.text(" "));
                    parts.push(self.build_comment_doc(comment));
                }
            }
            parts.push(d.text(" &"));

            let mut unit = DocBuf::new();
            unit.extend(indented_first_run);
            if let Some(amp_pos) = amp {
                // The rest of the before-`&` gap follows the operator: the run's *line*
                // comment trails it inline (a `//` can't precede the `&` without commenting
                // it out — a lossless separator-trail), and everything past the run drops to
                // its own line, keeping a glued pair together and preserving an author blank
                // ([`Printer::push_trailing_run_separator`], the rule every end-of-container
                // run reads). Then the same-line-after-`&` comments trail the operator
                // inline.
                //
                // ⚠️ **The FIRST of those own-line comments takes a plain `hardline`,
                // because it is the one that CROSSES the `&`.** An author blank ahead of it
                // was written between the previous member and the comment — a gap the
                // printer does not reproduce, since the operator is pulled back onto the
                // member's line — so re-emitting it *after* the `&` fabricates a blank the
                // author never wrote there, and prettier writes none. It is fabrication
                // rather than a stable divergence: the emitted blank lands after the `&`,
                // where the next pass reads it as the after-operator gap and drops it, so
                // the form never reaches a fixed point (F1). Every LATER separator keeps the
                // blank — a blank *between* two own-line comments never crosses anything and
                // is the author's (`& // c1⏎⏎// c2`, which both formatters hold stable).
                let mut scan_from = prev_end;
                let mut prev_comment: Option<&Comment> = None;
                let mut crossed_operator = false;
                for comment in self.comments_to_emit_between(prev_end, amp_pos) {
                    if comment.span.end <= trailing_run_end {
                        if !comment.is_block {
                            // Via `line_suffix`: the layout below breaks after a trailing
                            // `//` regardless, so the suffix flushes there byte-identically
                            // — and a run the FIRST member's stripped shell already
                            // deferred flushes ahead of it in source order instead of
                            // welding behind an inline emission
                            // (`(a // x⏎) // inj⏎& b` welded as `& // inj // x`); the
                            // flush's run separator breaks between the two
                            // (`doc/arena_render_suffix.rs`).
                            unit.push(self.build_trailing_comment_doc(comment));
                        }
                        // A block in the run went before the `&` and is not on this line at
                        // all, so nothing can be glued to it. A `//` IS on this line, and
                        // the next comment must not land behind it — it is tracked for the
                        // separator below, where `trailing_run_hugs_previous` answers "a
                        // line comment never hugs" and gives that comment its own line.
                        prev_comment = (!comment.is_block).then_some(comment);
                    } else {
                        if crossed_operator {
                            self.push_trailing_run_separator(
                                &mut unit,
                                prev_comment,
                                scan_from,
                                comment.span.start,
                            );
                        } else {
                            unit.push(d.hardline());
                        }
                        unit.push(self.build_comment_doc(comment));
                        prev_comment = Some(comment);
                        crossed_operator = true;
                    }
                    scan_from = comment.span.end;
                }
                // The comments the author wrote on the `&`'s own line, trailing it inline.
                //
                // ⚠️ **The separator asks what this unit last emitted, not the operator.**
                // A space is right only while the line still ends in the `&` — once
                // anything above emitted a comment, appending with a space WELDS this one
                // onto it, and where that predecessor is a `//` the weld is CONTENT LOSS:
                // `A⏎// x⏎& // c⏎B` printed `// x // c`, one comment whose text contains
                // the second. It reparses, it is idempotent, and the ledger still counts
                // both as printed once, so F1, round-trip, the census and the fuzzer are
                // all blind — only a prettier differential sees it. Routed through the
                // shared run rule, which hugs only a block the author glued.
                for comment in self
                    .comments_to_emit_between(amp_pos + 1, cur_start)
                    .filter(|c| self.is_same_line(amp_pos, c.span.start))
                {
                    if prev_comment.is_none()
                        || self.trailing_run_hugs_previous(prev_comment, comment.span.start)
                    {
                        // Glued at end of line (or opening it): a block inline with its
                        // space, a `//` via `line_suffix` — deferred so the FIRST
                        // member's stripped-shell run, already pending in the buffer,
                        // flushes ahead of it in source order instead of welding behind
                        // an inline emission (`(a // x⏎) & // inj⏎b` welded as
                        // `& // inj // x`); the flush's run separator breaks between the
                        // two (`doc/arena_render_suffix.rs`).
                        unit.push(self.build_trailing_comment_doc(comment));
                    } else {
                        // The run separator's non-glue arm is a real break, which flushes
                        // any pending run before this comment prints — no weld exposure.
                        self.push_trailing_run_separator(
                            &mut unit,
                            prev_comment,
                            scan_from,
                            comment.span.start,
                        );
                        unit.push(self.build_comment_doc(comment));
                    }
                    prev_comment = Some(comment);
                    scan_from = comment.span.end;
                }
            }
            // ⚠️ **The leading run is emitted OUTSIDE the break/hug choice**, because it
            // is a comment question and the choice above is a layout one. Prettier's arm
            // chain (`intersection-type.js`) asks `hasLeadingOwnLineComment` only in its
            // second arm, so an object-adjacent boundary HUGS past a leading comment —
            // and its `print()` still carries that comment, since the arms pick the
            // separator, never whether the member's own comments exist. tsv's hug arm had
            // the run inside the `else`, so every comment in it was DROPPED
            // (`{ x: 1 } &⏎/* c */ { y: 2 }` printed `{ x: 1 } & { y: 2 }`) — hazard 4,
            // an alternate-layout arm that emits only the member. The isolation guard
            // above masked the common spellings: a comment on a line of its own forces
            // the break and so reaches the other arm, leaving exactly the run GLUED
            // forward to the member to fall through — the one shape a line comment
            // cannot take, so no `//` repro exists and the ledger stayed green.
            //
            // The member's own stripped-shell leading run, where the MEMBER GAP owns it
            // ([`Self::intersection_member_shell_run`]) — the compact loop's twin question,
            // asked at the same point, so one authoring cannot reach two fixed points
            // depending on which loop some other gap routed it to.
            let sep =
                self.push_member_shell_run_boundary(&mut unit, facts.shell_run.as_ref(), || {
                    if should_break {
                        d.hardline()
                    } else {
                        d.text(" ")
                    }
                });
            unit.push(sep);
            self.push_leading_comment_run(
                &mut unit,
                own_line_leading.iter().copied(),
                cur_start,
                LeadingGlue::Adjacent,
            );
            let shell_claim = self.push_member_shell_run_body(&mut unit, facts.shell_run.as_ref());
            // Rule A between-members freeze: an own-line directive in this member's gap
            // freezes the member (paren-transparent). The directive is emitted by the
            // separator / leading-comment machinery above; only the member DOC is
            // replaced. Intersection members take no `align(2)` offset, so the bare
            // paren-transparent doc matches a reformatted sibling.
            //
            // A non-last member's lifted trailing run is HELD for the boundary that follows
            // it, exactly as the compact loop holds one — the run is a deferred
            // `line_suffix` and only that boundary can queue it at the indent it will flush
            // at ([`Self::push_hoisted_member_doc`]). This loop is the compact one's twin
            // and the two must answer one question one way; held at only one of them, the
            // same authoring reached two fixed points depending on whether some OTHER gap
            // happened to carry an isolated comment.
            let mut member_held = None;
            if facts.frozen {
                unit.push(self.build_frozen_member_doc(cur, member_parens));
            } else if let Some(claim) = self.later_member_transparent_head_line_comment_claim(cur) {
                self.push_transparent_head_member_doc(&mut unit, cur, claim, member_parens);
            } else if let Some(inner) = (!is_last)
                .then(|| self.intersection_member_hoisted_shell(cur, member_parens))
                .flatten()
            {
                member_held = self.with_claimed_shell_leading_run(shell_claim, || {
                    Some(self.push_hoisted_member_doc(
                        &mut unit,
                        cur,
                        inner,
                        self.build_intersection_line_comment_member_doc(inner, member_parens),
                    ))
                });
            } else {
                unit.push(self.with_claimed_shell_leading_run(shell_claim, || {
                    self.build_intersection_line_comment_member_doc(cur, member_parens)
                }));
            }
            if is_last {
                for comment in self.comments_to_emit_between(cur.span().end, intersection.span.end)
                {
                    unit.push(d.text(" "));
                    unit.push(self.build_comment_doc(comment));
                }
            }

            if indent_member {
                parts.push(d.indent(d.concat(&unit)));
            } else {
                parts.extend(unit);
            }
            // This member's own held run, for the NEXT boundary — the slot the `take`
            // above emptied.
            held_trailing_run = member_held;
        }

        // A one-member intersection runs no loop, so nothing above placed the run — and a
        // lifted run nobody prints is a DROPPED comment (docs/comments.md hazard 1).
        parts.extend(held_trailing_run);

        d.concat(&parts)
    }

    /// Build a single intersection member's type doc for the line-comment path. A
    /// parenthesized-**union** member whose parens hold a leading line comment
    /// (`(// c⏎ a | b)`) is built through `build_parenthesized_union_doc` with the
    /// inner leading line comment emitted (it breaks the paren open, keeping the
    /// comment in place); `build_type_doc_maybe_parens` would re-wrap the parens but
    /// drop that comment. Every other member (block-only / non-union parens) uses the
    /// default.
    ///
    /// ⚠️ The claim question ([`Self::first_member_shell_run_claimed`]) is asked HERE and
    /// not only at the router: this layout is reached by TWO triggers, and the isolated
    /// member-comment one never asks it (`(// c⏎ | A) // x⏎ & B` routes on the `// x` in
    /// the operator gap). A claimed run built here is a SECOND emitter for one comment —
    /// the enclosing seam prints it, then the pair prints it again
    /// ([`comments.md`](../../../../docs/comments.md) hazard 3). Declining hands the
    /// member to the default builder, which is the shape the seam already assumed.
    fn build_intersection_line_comment_member_doc(
        &self,
        t: &TSType,
        member_parens: TypeParenRule,
    ) -> DocId {
        if let Some((p, inner_union)) = self.paren_union_line_comment_member(t, member_parens)
            && !self.first_member_shell_run_claimed(t)
        {
            self.build_parenthesized_union_doc(inner_union, Some(p), ShellLeadingRun::Here)
        } else {
            self.build_type_doc_maybe_bare_parens(t, member_parens)
        }
    }

    /// The leading line-comment run the intersection hoist relocates out of the first
    /// member's stripped paren shell. Its render safety differs from the shared
    /// [`Self::stripped_paren_leading_line_comments`] by inner shape:
    ///
    /// - a **union** inner re-wraps through `build_parenthesized_union_doc`, which
    ///   re-emits the shell's leading block comments and trailing comments in place — so
    ///   the shell can hold anything and only the leading line run needs hoisting (no
    ///   block/trailing decline);
    /// - a **bare** inner strips its parens entirely, so the whole leading run (block +
    ///   line) hoists here and the stripped inner is built via `build_hang_value_doc`
    ///   (which re-attaches any trailing comment) — mirroring the keyword→value
    ///   seam. Gated on a leading **line** comment (the hang trigger): a mixed
    ///   (`(/* b */ // c⏎ A) & B`) or trailing (`(// c⏎ A /* t */) & B`) shell hoists and
    ///   settles on the same fixed point the bare authoring does; a block-only or
    ///   trailing-block-only shell has no line comment, so it stays on the idempotent
    ///   no-hoist path.
    ///
    /// Without the union carve-out, a mixed shell (`(/* b */ // c⏎ a | b) & d`) declined
    /// and dropped the line comment its inner union would have kept.
    pub(super) fn intersection_first_member_hoist_comments(
        &self,
        intersection: &TSIntersectionType,
    ) -> CommentVec<'_> {
        // Both facts derive from the one node, so a caller cannot pair a first member with
        // another intersection's member-parens rule.
        let member_parens = union_member_parens(intersection.types.len());
        let Some(first_member) = self
            .view
            .opt_ty(self.view.ty_list(intersection.types).first().copied())
        else {
            return smallvec![];
        };
        let Some(shell) = outermost_paren(first_member) else {
            return smallvec![];
        };
        let inner = unwrap_parenthesized(self.view, first_member);
        // The hoist's window is [`paren_shell_gaps`]' deep leading half — the one spelling
        // of "the author's shell", so this collector cannot drift from the predicates that
        // decide the strip below.
        let (leading, _) = paren_shell_gaps(self.view, shell);
        // An ENCLOSING gap may already own this run: the intersection's first member is a
        // descent link of the leading-edge seam (`Printer::head_stripped_paren_shell`), so
        // at a gap that claimed it the hoist here would be a second emitter for one comment.
        // The hoist's own relocation is the fallback — correct only while nothing above it
        // has a better answer about the indent
        // ([`comments.md`](../../../../docs/comments.md) hazard 3).
        if self.first_member_shell_run_claimed(first_member) {
            return smallvec![];
        }
        // The pair the run sits in is RETAINED by the trailing-run rule, so it emits the
        // run inside itself ([`Printer::paren_retains_for_trailing_run`]). Hoisting would
        // strip a shell that survives, and its trailing `//` — deferred by the strip —
        // would then escape past the construct's own terminator, which is the relocation
        // that rule exists to prevent (`docs/comments.md`: a deferred run must not leave
        // the construct it was written in).
        if self.paren_retains_for_trailing_run(first_member) {
            return smallvec![];
        }
        // The pair that DIRECTLY holds the run SURVIVES, so
        // `build_intersection_line_comment_member_doc` emits the run inside it — declining
        // here is what keeps the comment where the author wrote it, the answer every LATER
        // member already gives. Hoisting it instead was also non-idempotent: it relocated
        // the run into an enclosing retained shell's `(`→member gap, which the next pass
        // renders through that gap's own emitter.
        //
        // Asked through `paren_union_line_comment_member`, the same accessor the routing
        // gate and the member emitter ask — the decline and the layout that answers it are
        // one shape by construction, and its two ⚠️s are why a redundant outer layer
        // (`(// c⏎ (a | b)) & c`, `((// c⏎ a | b)) & c`) and a pair the member rule strips
        // (`(// c⏎ | b) & c`) both still hoist below.
        if self
            .paren_union_line_comment_member(first_member, member_parens)
            .is_some()
        {
            return smallvec![];
        }
        if matches!(inner, TSType::Union(_)) {
            return self
                .comments_to_emit_between(leading.start, leading.end)
                .filter(|c| !c.is_block)
                .collect();
        }
        // Bare inner: hoist the full leading run (block + line), but only when a leading
        // line comment forces the hang — a block-only leading gap keeps its block inline
        // and is already idempotent. Collect the run once and gate on it directly (the
        // hang trigger is a line comment in the run). The trailing comment is not dropped:
        // the member is built by the ordinary hoist under this run's claim, which lifts it
        // to the boundary that follows ([`Self::push_hoisted_member_doc`]).
        let lead: CommentVec<'_> = self
            .comments_to_emit_between(leading.start, leading.end)
            .collect();
        if lead.iter().any(|c| !c.is_block) {
            return lead;
        }
        smallvec![]
    }

    /// Resolve [`IntersectionHeadRun`] for `intersection` — the first member's own leading
    /// run and the edge shell (if any) it was taken from. Empty for a frozen first member.
    fn intersection_first_member_head_run(
        &self,
        intersection: &TSIntersectionType,
        first_frozen: bool,
    ) -> IntersectionHeadRun<'_> {
        let empty = IntersectionHeadRun {
            run: smallvec![],
            claimed_shell: None,
        };
        if first_frozen {
            return empty;
        }
        let hoist = self.intersection_first_member_hoist_comments(intersection);
        if !hoist.is_empty() {
            return IntersectionHeadRun {
                run: hoist,
                // The member's OWN shell — the only shape the hoist returns a run for.
                claimed_shell: self.intersection_first_member_shell_claim(intersection),
            };
        }
        let Some(first_member) = self
            .view
            .opt_ty(self.view.ty_list(intersection.types).first().copied())
        else {
            return empty;
        };
        // An ENCLOSING gap may already own the edge shell's run — the whole intersection
        // can itself sit at some outer gap's leading edge — in which case this route would
        // be a second emitter for one run (docs/comments.md hazard 3), exactly as the
        // hoist's own `first_member_shell_run_claimed` decline is.
        let Some(claim) = self
            .leading_edge_shell_line_comment_claim(first_member)
            .filter(|claim| !self.shell_leading_run_claimed(claim.start, claim.end))
        else {
            return empty;
        };
        IntersectionHeadRun {
            run: self
                .comments_to_emit_between(claim.start, claim.end)
                .collect(),
            claimed_shell: Some(claim),
        }
    }

    /// The intersection body for a route that has already emitted the leading-`&` gap and
    /// `head`'s run — the print-once seam: the body takes [`LeadingGap::Claimed`], and the
    /// first member is either rebuilt paren-stripped (the hoist shape) or built whole with
    /// its edge shell silenced. Shared by both such routes so they cannot answer the shape
    /// question differently.
    ///
    /// ⚠️ **The hoist shape is a CLAIM, not a third layout.** It once had a body builder of
    /// its own, whose separator was the literal `" & "` — so no boundary in it could ever
    /// open, and the first member's lifted trailing run had nowhere to flush but past the
    /// `;` (`(// L⏎↹(p: 1) => void // c1⏎↹// c2⏎) & C`, and the same for every other inner
    /// the member position parenthesizes). Saying instead that the shell's leading run is
    /// already claimed hands the whole shape to [`Self::build_intersection_compact_doc`],
    /// which strips the shell for its trailing run
    /// ([`Self::member_hoisted_trailing_shell`]), holds that run for the boundary that
    /// follows, and answers the per-boundary object-adjacency rule — three answers that
    /// were being spelled a second time, or not at all. `intersection_shell_leading_run_boundary`.
    fn build_intersection_claimed_body_doc(
        &self,
        intersection: &TSIntersectionType,
        wrap_in_group: bool,
        head: &IntersectionHeadRun<'_>,
        leading_freeze: Option<LeadingRunFreeze>,
    ) -> DocId {
        // Set around the ROUTING too, not only around the body —
        // `intersection_needs_line_comment_layout` reads the claim
        // ([`Self::first_member_shell_run_claimed`]), so one set later would route on one
        // state and build in another.
        self.with_claimed_shell_leading_run(head.claimed_shell, || {
            if self.intersection_needs_line_comment_layout(intersection) {
                self.build_intersection_type_doc_with_line_comments(
                    intersection,
                    LeadingGap::Claimed,
                )
            } else {
                self.build_intersection_compact_doc(
                    intersection,
                    wrap_in_group,
                    true,
                    leading_freeze,
                    LeadingGap::Claimed,
                )
            }
        })
    }

    /// The first member's paren-shell leading region, as a claim for the route that has
    /// already emitted that run ([`Self::build_intersection_claimed_body_doc`]). The
    /// window is [`paren_shell_gaps`]' deep leading half, the one spelling of "the
    /// author's shell", so it covers exactly what the hoist collected.
    fn intersection_first_member_shell_claim(
        &self,
        intersection: &TSIntersectionType,
    ) -> Option<Span> {
        let shell = outermost_paren(
            self.view
                .ty(*self.view.ty_list(intersection.types).first()?),
        )?;
        let (leading, _) = paren_shell_gaps(self.view, shell);
        Some(Span::new(shell.span.start, leading.end))
    }

    /// Build the body of an intersection continuation member (everything except
    /// separator) for `build_intersection_type_doc`'s single per-boundary loop: leading
    /// comments + the member doc (frozen verbatim when `frozen` — Rule A) + trailing
    /// comments/`&` separator.
    ///
    /// `has_comments` is the caller's whole-intersection window answer: `false` proves both
    /// gaps around this member are bare, so neither is searched. `separator` is the `&`
    /// this member follows, found once by that same caller behind the same gate and shared
    /// with the shell-run resolver ([`Self::intersection_member_shell_run`]) — `None` both
    /// where there is nothing to bound and where the byte is not there to find, and either
    /// way the leading-gap run has no window and is skipped. `frozen` is the caller's
    /// `list_member_frozen` answer (also feeding its must-break tracking), threaded so the
    /// question is asked once per member. All three are the loop's answers, threaded rather
    /// than re-derived: a builder that re-scanned for its own `&` was a second byte walk
    /// over the range the loop had just walked.
    ///
    /// The third return is this member's **held trailing run**, and the reason the loop
    /// carries one at all. A member's lifted run is a deferred `line_suffix` that renders
    /// its break at the indent it was QUEUED at, so the only place it can be queued is the
    /// boundary that FOLLOWS the member — which this builder has not reached. Emitting it
    /// inside the member doc queued it one level short and left the two passes disagreeing
    /// (`{ x: X } & (a // c1⏎// c2⏎) & b`), or, at a boundary that hugs, carried it out
    /// past the `;` (`Z & ({ x: X } // c1⏎// c2⏎) & C`). The FIRST member was already held
    /// this way; every later one now is, which is the same rule at every position rather
    /// than at one ([`Self::intersection_member_hoisted_shell`]).
    ///
    /// A **last** member holds nothing: no boundary follows it, so there is nowhere better
    /// to put the run than where the member's own doc has it.
    fn build_intersection_member_body_doc(
        &self,
        intersection: &TSIntersectionType,
        i: usize,
        has_comments: bool,
        member_parens: TypeParenRule,
        facts: IntersectionMemberFacts,
    ) -> IntersectionMemberBody {
        let t = self.view.ty(self.view.ty_list(intersection.types)[i]);
        let type_start = t.span().start;
        let type_end = t.span().end;
        let is_last = i == intersection.types.len() - 1;
        let mut parts = DocBuf::new();

        // Leading block comments (after the `&` separator), each followed by prettier's
        // `printLeadingComment` separator — a space where the author glued the member to
        // the comment, a breakable `line` where they broke after it. That `line` is what
        // keeps a run the author gave its own line ON that line once the intersection
        // breaks for width, while collapsing it when the intersection fits; a hardcoded
        // space glued a member onto the run's `*/` line. Only the *hardline* case (a
        // comment isolated on both sides) forces the break, and that one never reaches
        // here — `intersection_needs_line_comment_layout` routes it to the multiline
        // builder. The union's between-member path keeps its hardcoded space because its
        // one-sided gate leaves it only comments glued after the `|`; the intersection's
        // two-sided gate deliberately leaves the broke-after ones here.
        let mut run_breaks = false;
        if let Some(sep_pos) = facts.separator {
            let (run, breaks) =
                self.build_member_leading_block_comments(sep_pos + 1, type_start, type_start);
            parts.push(run);
            run_breaks = breaks;
        }

        // The member's own stripped-shell run, past the half the separator above already
        // took ([`Self::intersection_member_shell_run`]). Emitted here — after the
        // pre-member gap's own run, which is where source order puts it — and the member
        // is then built with the whole region CLAIMED, so the shell's own emitters stand
        // down ([`comments.md`](../../../../docs/comments.md) hazard 3).
        let shell_claim = self.push_member_shell_run_body(&mut parts, facts.shell_run.as_ref());

        // Rule A member freeze (paren-transparent). The directive itself was emitted by
        // the post-separator run above. Which placements reach this width-decided path
        // is gated by `intersection_has_isolated_member_comment` — a directive isolated
        // on BOTH sides routes to the line-comment path first (a narrower routing than
        // the union's one-sided `is_own_line_comment` gate); the freeze itself is
        // placement-keyed identically in both families (alone-on-line only).
        let mut held_run = None;
        if facts.frozen {
            parts.push(self.build_frozen_member_doc(t, member_parens));
        } else if let Some(claim) = self.later_member_transparent_head_line_comment_claim(t) {
            self.push_transparent_head_member_doc(&mut parts, t, claim, member_parens);
        } else if let Some(inner) = (!is_last)
            .then(|| self.intersection_member_hoisted_shell(t, member_parens))
            .flatten()
        {
            held_run = self.with_claimed_shell_leading_run(shell_claim, || {
                Some(self.push_hoisted_member_doc(
                    &mut parts,
                    t,
                    inner,
                    self.build_type_doc_maybe_bare_parens(inner, member_parens),
                ))
            });
        } else {
            parts.push(self.with_claimed_shell_leading_run(shell_claim, || {
                self.build_type_doc_maybe_bare_parens(t, member_parens)
            }));
        }

        // Trailing block comments + `&` separator (or end-of-intersection comments)
        if !is_last {
            if has_comments {
                let next_type_start = self
                    .view
                    .ty(self.view.ty_list(intersection.types)[i + 1])
                    .span()
                    .start;
                self.push_pre_separator_block_comments(&mut parts, type_end, next_type_start, b'&');
            }
            parts.push(self.d().text(" &"));
        } else if has_comments
            && let Some(trailing) = self.build_comments_between_filtered_opt(
                type_end,
                intersection.span.end,
                CommentSpacing::Leading,
                CommentFilter::BlockOnly,
            )
        {
            parts.push(trailing);
        }

        IntersectionMemberBody {
            parts,
            run_breaks,
            held_run,
        }
    }
}
