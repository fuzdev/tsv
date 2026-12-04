// Union type docs: the flat and broken layouts and the seam-facing entry points

use super::super::helpers::{
    find_separator_position, intersection_has_expanding_first_type,
    intersection_has_huggable_last_type, unwrap_parenthesized,
};
use super::super::{CommentFilter, CommentSpacing, Printer, TrailingBlock};
use super::{ShellRunOwnLine, UnionLeadingGap, UnionValueDoc, union_member_parens};
use crate::ast::{Comment, TSIntersectionType, TSType, TSUnionType};
use crate::printer::CommentVec;
use crate::printer::LeadingGlue;
use crate::printer::ShellLeadingRun;
use crate::printer::ignore::LeadingRunFreeze;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;

impl<'a> Printer<'a> {
    /// Build a Doc for a union type: `A | B | C` or `| A\n| B\n| C`
    ///
    /// When flat: `A | B | C`
    /// When broken: each type on its own line with leading `| `
    ///
    /// The broken-member doc is **always its own group** — Prettier's
    /// `printed = group(members)` (`union-type.js`). The caller owns the outer
    /// wrapper (the hang/`indent([softline, …])` that supplies the break after
    /// `=` / `:` / `as` / `extends` / a conditional branch) and nests this group
    /// inside it. Because the members form their own group, a union broken from
    /// its parent first re-fits on the indented continuation line
    /// (`type X =\n\tA | B | C`) and only explodes to leading-pipe members
    /// (`| A\n| B`) when that continuation line *also* overflows — Prettier 3.9's
    /// "don't break union type when it can fit" (#18827). Before 3.9 a parent
    /// break dragged the members straight to the leading-pipe form.
    ///
    /// The hug path (`{ … } | null`) and the line-comment path return bare,
    /// ungrouped docs — they have no flat/broken choice to make (the object owns
    /// its own expansion; line comments force multiline).
    /// A redundant paren shell around a member the next `|` separator follows can
    /// strip and let its trailing line comment trail that member — the per-member
    /// break ends the line right after it, the lossless carve-out of the preserve
    /// rule (§Comment Position Philosophy). The shell answers that structurally
    /// (`Printer::type_member_separator_follows`), so the LAST member — whose line
    /// ends only at the statement's tail — retains its shell instead.
    pub(in crate::printer) fn build_union_type_doc(&self, union: &TSUnionType) -> DocId {
        self.build_union_type_doc_inner(union, UnionLeadingGap::Parent)
    }

    /// Build a union VALUE doc for an enclosing seam whose gap opens at `gap_start` —
    /// just past its operator (`=` / `:` / `=>` / `as` / `extends` / `?` / `in`) or its
    /// opening delimiter (`<` / `[` / `(`) — handing the gap's glued leading block run into the union when
    /// [`Self::union_external_leading_run_start`] accepts — the value-seam analog of the
    /// intersection's [`LeadingGap`](super::LeadingGap) claim. With no authored leading `|` the union's span
    /// starts at its first member, so a run between the operator and the member is
    /// invisible to the in-span first-member gap — printed by the caller, it lands AHEAD
    /// of the `|` the broken layout synthesizes (`/* c */ | A`), a position prettier never
    /// produces (it binds the comment to the first member: `| /* c */ A`), while the same
    /// program with the `|` authored already prints prettier's form — two fixed points
    /// keyed on pure layout. Handed in, the first-member arm places the run's GLUED TAIL
    /// after its `if_break` pipe: the flat render keeps the caller's bytes
    /// (`/* c */ A | B`), the broken one matches prettier. Every layout emits ONE
    /// first-member run from the handed start (the collapse and the line-comment layout
    /// included), so a handed run and the in-span gap's own never print separately. With a
    /// leading `|` authored, the caller's gap ends at that pipe and the handed run joins
    /// the in-span run behind it.
    ///
    /// ⚠️ A handed run is not one claim: its UNION-bound part — what the author broke
    /// after, plus a multi-line block — is emitted **outside** the members' group
    /// ([`Self::union_bound_handed_run_end`] draws the split,
    /// [`Self::build_union_type_doc_inner`] emits it). That placement is the rule, not a
    /// detail: inside the group, a multi-line block's forced break fabricated the
    /// leading-`|` layout for every union that would otherwise fit flat. Prettier prints a
    /// leading comment through `printComments`, outside the `group` `printUnionType`
    /// returns — the same shape, and the same reason, as the expression side's
    /// [`Printer::hoist_owned_value_gap_run`].
    ///
    /// The result carries whether the run was handed in — the caller emits the gap's
    /// comments itself ONLY when it was not: exactly one of the two prints the run
    /// (docs/comments.md hazard 3) — and
    /// whether the SEAM keeps its operator glued ([`UnionValueDoc::hugged`]), the one
    /// answer the seam's own layout must agree with — read here, beside the doc, so a
    /// seam cannot pair the doc with a re-derivation: a block ahead of the first member
    /// declines it ([`UnionLeadingGap::Seam`]), handed in or authored after the pipe,
    /// which the bare [`Self::union_prints_hugged`] does not see.
    pub(in crate::printer) fn build_union_value_doc(
        &self,
        gap_start: u32,
        union: &TSUnionType,
    ) -> UnionValueDoc {
        let handed = self.union_external_leading_run_start(gap_start, union);
        let gap = UnionLeadingGap::Seam { gap_start, handed };
        UnionValueDoc {
            doc: self.build_union_type_doc_inner(union, gap),
            run_handed: handed.is_some(),
            hugged: self.union_seam_hugs(gap_start, union),
        }
    }

    /// Whether the union's own join HUGS under a seam whose gap opens at `gap_start` —
    /// [`Self::union_prints_hugged_with`]'s answer alone, without the seam-level "no block
    /// in the gap" clause of [`Self::union_seam_hugs`]: `true` for a block the author
    /// separated from the first member, where the seam takes its non-hug layout and the
    /// union hugs below the run. The one ask a seam's own run emitter makes.
    pub(in crate::printer) fn union_hugs_behind_seam_run(
        &self,
        gap_start: u32,
        union: &TSUnionType,
    ) -> bool {
        self.union_prints_hugged_with(
            union,
            UnionLeadingGap::Seam {
                gap_start,
                handed: None,
            },
        )
    }

    /// [`UnionValueDoc::hugged`] without building the doc — the seam-level hug answer,
    /// for a gate that chooses its path before it builds (a type argument's inline arm,
    /// a cast's or bound's hanging tail): the union prints hugged
    /// ([`Self::union_prints_hugged_with`]) and the seam's gap `[gap_start, first
    /// member)` holds no block comment SEPARATED from what follows it. Equal to the answer
    /// [`Self::build_union_value_doc`] pairs with its doc, by construction.
    pub(in crate::printer) fn union_seam_hugs(&self, gap_start: u32, union: &TSUnionType) -> bool {
        let Some(first) = self
            .view
            .opt_ty(self.view.ty_list(union.types).first().copied())
        else {
            return false;
        };
        // Only a block the author SEPARATED from the union's head declines the seam's
        // glue — the hug arm would glue it, which the next pass reads as the glued
        // spelling. A glued block that leaves the hug standing (a multi-line block, the
        // sole member's leading comment) rides the hug arm glued, as prettier prints it
        // (`: /* c⏎d */ { … } | null`).
        self.union_hugs_behind_seam_run(gap_start, union)
            && !self
                .comments_on_page_between(gap_start, first.span().start)
                .any(|c| c.is_block && !self.comment_hugs_next(c))
    }

    /// Whether `comment` lies wholly AHEAD of the union's span — before its authored
    /// leading pipe, or before the first member when none is authored — i.e. in the
    /// enclosing seam's gap rather than the union's own. The one distinction prettier's
    /// binding draws for a multi-line block: outside the span it is the union's, inside
    /// it the first member's.
    pub(super) fn union_comment_precedes_head(
        &self,
        union: &TSUnionType,
        comment: &Comment,
    ) -> bool {
        comment.span.end <= union.span.start
    }

    /// The caller-side gate for [`Self::build_union_value_doc`]:
    /// `Some(run start)` when `[gap_start, first member)` holds a to-emit run the
    /// union should print instead of the caller. Declines — the caller keeps its
    /// own seam — when:
    ///
    /// - the run holds a line comment (those routes own mandatory-break layouts);
    /// - the run is not GLUED to what follows it — the union's head token: an
    ///   AUTHORED leading pipe (`/* c */ | { … }`, where the handed run lands after
    ///   the synthesized pipe beside the in-span gap's own, the two emitted as ONE run
    ///   from the handed start), else the member, or an owned comment leading it (the
    ///   physical next, not the emit-set's view): a broke-after run is the value seam's
    ///   own break-materialization question, not this binding one;
    /// - a leading-run freeze is active: the directive's placement belongs to the
    ///   freeze machinery, and moving it past a synthesized `|` would flip it
    ///   trailing and lose the freeze on the next pass.
    pub(in crate::printer) fn union_external_leading_run_start(
        &self,
        gap_start: u32,
        union: &TSUnionType,
    ) -> Option<u32> {
        if union.types.is_empty() {
            return None;
        }
        // The caller's gap ends at the union's head: the authored pipe, else the member.
        let head_start = union.span.start;
        let comments: CommentVec<'_> = self
            .comments_to_emit_between(gap_start, head_start)
            .collect();
        let (first, last) = (comments.first()?, comments.last()?);
        if !comments.iter().all(|c| c.is_block)
            || !self.is_same_line(last.span.end, self.blank_scan_end_after(last, head_start))
            || self
                .composite_leading_run_freeze(union.span.start, self.view.ty_list(union.types))
                .is_some()
        {
            return None;
        }
        Some(first.span.start)
    }

    fn build_union_type_doc_inner(&self, union: &TSUnionType, gap: UnionLeadingGap) -> DocId {
        let types = self.view.ty_list(union.types);
        let d = self.d();
        let external_run_start = match gap {
            UnionLeadingGap::Seam { handed, .. } => handed,
            UnionLeadingGap::Parent => None,
        };
        if union.types.is_empty() {
            return d.empty();
        }
        let first_member_start = self.view.ty(types[0]).span().start;
        // Where the first member's leading run STARTS: the handed run's start when the
        // enclosing seam handed one in ([`Self::union_external_leading_run_start`]), else
        // the union's own head. One run from there to the member, whichever layout emits
        // it — a handed run and the in-span gap's own (`/* c1 */ | /* c2 */ {`) are one
        // run, so no layout prints the head twice (docs/comments.md hazard 3).
        let run_start = external_run_start.unwrap_or(union.span.start);

        // Format-ignore leading run (Rule A): an alone-on-line directive in the
        // out-of-span region before the union freezes its first member. Gated on the
        // document-level flag — the in-span `has_comments` gate below cannot see an
        // out-of-span directive. `freeze_first` is applied in the main loop and the
        // single-member branch.
        let leading_freeze = self.composite_leading_run_freeze(union.span.start, types);
        let (freeze_first, freeze_first_multiline) =
            LeadingRunFreeze::first_member_flags(leading_freeze);

        // Single-member-union collapse under a freeze. A 1-element union drops its `|`
        // when reformatted, so a member-only freeze is non-idempotent — pass 2 sees a
        // bare member no longer routed through the union (`| {a:1}` → `{a:1}` → `{ a: 1 }`).
        // The 1-element union is TRANSPARENT for directive binding: if the sole member is
        // itself a Union/Intersection, fall through and build it normally so its own Rule A
        // applies inside (`| a1&a2` → `a1 & a2`, `a1` frozen, idempotent, a design_choice
        // divergence from prettier's `| a1&a2`); a leaf/object sole member freezes the
        // WHOLE union span verbatim (keeps the `|` → idempotent AND matches prettier's
        // whole-freeze). Handles the hug path too (a lone object hugs), which is why this
        // precedes it.
        if union.types.len() == 1
            && self.list_member_frozen(union.span.start, types, 0, freeze_first)
            && !matches!(
                unwrap_parenthesized(self.view, self.view.ty(types[0])),
                TSType::Union(_) | TSType::Intersection(_)
            )
        {
            return self.raw_source_range(union.span.start, union.span.end);
        }

        // One window search over the union gates every comment query below. All of them
        // — the leading `|`→first-member gap, the gaps either side of each separator, the
        // trailing gap, and the line-comment probes (including those that look inside a
        // parenthesized member) — are bounded inside `union.span`, and a comment only
        // counts when it lies fully inside the queried range. So a comment-free union
        // provably has none in any of them: the searches are skipped, the `empty()`
        // children they would feed into the member list are never pushed, and — the
        // larger cost — the per-separator `find_separator_position` byte scans never run.
        // Those scans exist only to bound the comment ranges; the printed `|` is static
        // text. Byte-identical, and unions are the most common non-trivial TS type.
        let has_comments = self.has_comments_on_page_between(union.span.start, union.span.end);
        // The first member's leading run exists when the in-span window holds anything
        // OR a run was handed in from outside it.
        // An enclosing gap may own this node's whole transparent head region — a ONE-member
        // union prints as its member, so its leading-`|` gap is that gap's, not this
        // builder's (see [`Printer::composite_head_region_claimed`]). Every route below —
        // the hug's leading run, the multiline route, the collapse's own leading emitter —
        // stands down under it: the seam's emitter prints that run, and a second copy here
        // is a DOUBLE-PRINT (docs/comments.md hazard 3).
        let head_region_claimed = self.composite_head_region_claimed(union.span.start, types);
        let has_leading_run =
            !head_region_claimed && (has_comments || external_run_start.is_some());

        // A single-member union collapses to its member — Prettier drops
        // single-element `TSUnionType`/`TSIntersectionType` nodes in postprocess
        // (`parse/postprocess/index.js`). The member prints in the union's own
        // position, so any precedence parens around a nested union/intersection
        // member fall away (`| (A | B)` → `A | B`); required parens come from the
        // union's parent context one level up. The member still flows through the
        // normal comment-aware paths so comments clinging to the `|`/parens are
        // preserved.
        let member_parens = union_member_parens(union.types.len());

        // Prettier's shouldHugUnionType: when one member is object-like and the
        // rest are void types (null, void), format as inline `A | B | C` where
        // the object type handles its own expansion.
        // Example: `{ name: string; value: number } | null` stays hugged.
        //
        // Comments disqualify the hug only when attached to a *member node* —
        // prettier bails on `types.some((t) => hasComment(t))`. In our detached
        // model those live in the gap between consecutive members. A comment
        // nested *inside* a member (e.g. `{ /* c */ a: 1 }`) attaches to a child
        // node, not the member, so it must not block the hug — the member's own
        // doc renders it.
        //
        // Under a seam a block GLUED ahead of the first member (`: /* c */ { … } | null`,
        // handed in from the seam's gap, or `: | /* c */ { … }` after an authored pipe)
        // is such a member comment too (`gap`): the union then does not hug — it breaks
        // after the operator and, once the member overflows, takes the one-per-line form
        // with the run after the synthesized pipe (`| /* c */ {`), which is where a
        // handed run lands. The seam reads its own glue answer off `UnionValueDoc::hugged`.
        if self.union_prints_hugged_with(union, gap) {
            let mut parts = DocBuf::new();
            // Leading block comments before the first type (`| /* c */ A` — between the
            // authored `|` and the first member; a line comment there declines the hug
            // above). Through the shared leading-run emitter, so a block the author BROKE
            // AFTER (`| /* c */⏎{ … }` — the seam's rule keeps the hug for it) takes its
            // soft `line` and stays on its own line when the enclosing seam hangs; glued
            // onto the member instead, it came back as the glued spelling, which the next
            // pass binds to the member and declines (`blanks:audit`, `*/⟨⟩{`).
            if has_leading_run {
                self.push_leading_comment_run(
                    &mut parts,
                    self.comments_to_emit_between(run_start, first_member_start),
                    first_member_start,
                    LeadingGlue::AdjacentValueGap,
                );
            }
            for (i, &t) in types.iter().enumerate() {
                let t = self.view.ty(t);
                if i > 0 {
                    parts.push(d.text(" | "));
                }
                // A hugged member (object / void) frozen by a directive — first member via
                // `freeze_first` or the in-span leading gap, a later member via its gap.
                // The hug path can't hold a composite member (only object-like huggables),
                // so `build_frozen_member_doc` freezes it verbatim without the collapse
                // question the len==1 branch answers below.
                let frozen = self.list_member_frozen(union.span.start, types, i, freeze_first);
                if frozen {
                    parts.push(self.build_frozen_member_doc(t, member_parens));
                } else {
                    parts.push(self.build_type_doc_maybe_parens(t, member_parens));
                }
            }
            return d.concat(&parts);
        }

        // Check for line comments that force the multiline layout:
        // - Between union members (`A | B // c\n  | C`)
        // - Before the first member (`| // c\n  A | B`)
        // - Inside a member's parens (`A | (// c\n  B)`) — a retained paren keeps the
        //   comment inside; a redundant one leads its member on its own line. Either way
        //   the comment is a line comment, so the multiline layout is required.

        if has_comments && !head_region_claimed {
            let first_type_start = self
                .view
                .ty_list(union.types)
                .first()
                .map(|&t| self.view.ty(t).span().start);
            let has_leading_line_comments = first_type_start
                .is_some_and(|start| self.has_line_comments_between(union.span.start, start));
            // A line comment inside a member's parens (before the — possibly nested —
            // inner type), matching the window `build_union_type_doc_with_line_comments`
            // reads for its retained-paren, stripped-redundant-paren and leading-edge arms.
            //
            // ⚠️ Asked only of a MULTI-member union. With one member the union collapses to
            // that member below, so a `//` in the member's own shell is a question about
            // the MEMBER — which parens it keeps and where its run lands — and the answer
            // is the enclosing gap's, reached through the leading-edge seam. Routed here
            // instead, the multiline layout emitted a `| ` the collapse would have dropped
            // and asked the retained-paren rule as if the union had two members, so the
            // pair came back retained and the pipe fabricated purely because of the
            // comment (`single_member_union_shell_line_comment`).
            //
            // ⚠️ The member's own STRIPPED shell is asked through the hoist's own
            // resolver ([`Self::member_shell_own_line_run_region`]), not through the
            // `//`-keyed predicate beside it: the two keyed the same question while both
            // read [`Printer::block_comment_isolated_own_line`], and the union's own-line
            // test is one-sided ([`Self::member_shell_run_keeps_its_line`]), so a block
            // the author opened a line for and then glued to its member
            // (`B | (⏎/* c */ C)`) routes to the width path under the narrower reading
            // and the hoist below never runs — the collapse the shell-free authoring of
            // the same comment does not take. Routing and emission ask one predicate,
            // which is the discipline this module keeps paying for.
            let has_paren_inner_leading_line_comments = union.types.len() > 1
                && self
                    .view
                    .ty_list(union.types)
                    .iter()
                    .enumerate()
                    .any(|(i, &t)| {
                        self.union_member_paren_leading_line_comment(self.view.ty(t))
                            || (i > 0
                                && self
                                    .member_shell_own_line_run_region(
                                        self.view.ty(t),
                                        ShellRunOwnLine::PrecedingMember,
                                    )
                                    .is_some())
                    });
            if has_leading_line_comments
                || self.union_has_own_line_member_comment(union)
                || has_paren_inner_leading_line_comments
            {
                return self.build_union_type_doc_with_line_comments(union, run_start);
            }
        }

        // A single-member union has no `|` of its own: prettier drops single-element
        // `TSUnionType` nodes in postprocess, so the lone member prints in the union's
        // position with NO leading pipe and NO per-member offset. Rendering it
        // transparently collapses a nested `| (| (| A | B))` to the innermost
        // multi-member union (`| A | B`) instead of stacking a leading `|` per level —
        // the flat form already collapses, but the loop below emits each level's
        // `if_break("| ")` + offset once a nested comment forces the union multiline.
        // Placed after the hug/line-comment paths so a leading line comment (which the
        // block-only comment helper can't carry) still routes there. A block comment
        // between the dropped `|` and the member is preserved. `member_parens` is the
        // single-member predicate here, so any required parens come from the parent one
        // level up.
        if union.types.len() == 1 {
            let member = self.view.ty(types[0]);
            // A single-member union collapses to its member. When frozen, the resolution
            // is handled above, at the leaf/object arm of the `len() == 1` branch (whole
            // union frozen, `|` kept); a composite sole member falls through here and
            // builds normally so its OWN leading-run walk applies Rule A inside — the
            // transparency doctrine.
            if !has_leading_run {
                return self.build_type_doc_maybe_parens(member, member_parens);
            }
            // Block comments only, and that is complete: a `//` in this gap routed to
            // the multiline layout above. The run's own break flag is dropped — the
            // union's own group decides its `line`; the flag is the caller's only where
            // no group is guaranteed (the intersection's boundaries). Under an enclosing
            // gap's head-region claim the run is that gap's, so this branch adds nothing.
            let leading = if head_region_claimed {
                d.empty()
            } else {
                self.build_member_leading_block_comments(
                    run_start,
                    first_member_start,
                    first_member_start,
                )
                .0
            };
            let member_doc = self.build_type_doc_maybe_parens(member, member_parens);
            return d.concat(&[leading, member_doc]);
        }

        // Build parts: each type prefixed conditionally with `| ` or nothing
        // Flat: T1 | T2 | T3
        // Break: | T1
        //        | T2
        //        | T3
        let mut parts = d.pooled_docbuf();

        // The UNION-bound part of a handed run — what the author broke after, and a
        // multi-line block glued or not ([`Self::union_bound_handed_run_end`], prettier's
        // per-comment binding): it stays ahead of the pipe (`/* c1 */⏎| /* c2 */ A`), the
        // glued tail and the in-span part after.
        //
        // ⚠️ It is emitted OUTSIDE the members' group below, and that placement is the rule,
        // not a detail. A multi-line block reprints to a body the layout memo answers
        // `LAYOUT_BREAKS_FORCED`, so inside the group it FABRICATED the leading-`|` layout
        // for every union that would otherwise fit flat — at every seam that hands its gap
        // run in (`union_leading_multiline_block_comment_flat`). Prettier prints a leading
        // comment through `printComments`, outside the `group(members)` `printUnionType`
        // returns; this is that shape. The broken layout is unaffected: the run still lands
        // ahead of the `if_break` pipe, which is where prettier puts it.
        let first_frozen = self.list_member_frozen(union.span.start, types, 0, freeze_first);
        let union_bound_end = if first_frozen {
            run_start
        } else {
            self.union_bound_handed_run_end(union, run_start)
        };
        let union_bound_run = (union_bound_end > run_start).then(|| {
            self.build_member_leading_block_comments(run_start, union_bound_end, first_member_start)
                .0
        });

        // A multi-line frozen member forces the broken one-member-per-line layout (Rule A
        // must-break): a frozen slice is `will_break`-opaque, so the force is explicit.
        // Seeded by the leading-run freeze; the loop ORs in any other frozen multi-line
        // member.
        let mut freeze_multiline = freeze_first_multiline;

        for (i, &t) in types.iter().enumerate() {
            let t = self.view.ty(t);
            let type_start = t.span().start;
            let type_end = t.span().end;

            // Rule A member freeze: the first member via a leading-run directive
            // (`freeze_first`, before `span.start`) or an alone-on-line directive in the
            // in-span leading gap after the `|` (`|⏎// prettier-ignore⏎member`). A later
            // member's alone-on-line directive routes the union to the line-comment path
            // before this loop (the one-sided `union_has_own_line_member_comment` gate —
            // broader than the placement floor), so the i>0 half of this ask is expected
            // never to fire here; it stays for the one-predicate discipline.
            let frozen = self.list_member_frozen(union.span.start, types, i, freeze_first);
            if self.frozen_member_forces_break(frozen, t, member_parens) {
                freeze_multiline = true;
            }

            if i > 0 {
                // Between types: newline + "| " when broken, " | " when flat
                // Use if_break with line() instead of hardline() to avoid triggering will_break
                parts.push(d.if_break(d.concat(&[d.line(), d.text("| ")]), d.text(" | ")));

                // Add leading block comments for this type (after the `|` separator).
                // Uses a hardcoded trailing space (not the source-aware separator
                // used for the FIRST member): a block comment between two members
                // is a separate, pre-existing divergence — Prettier relocates it to
                // trail the previous member (`| a /* c */`), the block-comment analog
                // of `union_infix_pipe_line_comment`. tsv keeps it leading this
                // member; changing the separator here would only reshape that
                // already-divergent form, not match Prettier.
                if has_comments {
                    let prev_type_end = self.view.ty(types[i - 1]).span().end;
                    self.push_post_separator_block_comments(&mut parts, prev_type_end, type_start);
                }
            } else {
                // A FROZEN first member emits its leading block comments (the own-line
                // directive) BEFORE the `| ` so the directive stays own-line and
                // re-recognizes on pass 2; emitting it after `| ` (the general path below)
                // relocates it to trail the pipe (`| /* prettier-ignore */`), flipping it
                // trailing and losing the freeze next pass. The own-line block's own
                // hardline forces the group broken, so the `if_break` `| ` appears.
                if has_comments && frozen {
                    let (run, _) = self.build_member_leading_block_comments(
                        union.span.start,
                        type_start,
                        type_start,
                    );
                    parts.push(run);
                }

                // First type: "| " when broken, nothing when flat
                parts.push(d.if_break(d.text("| "), d.empty()));

                // Extract leading block comments before the first type
                // (e.g., `| /* c */ A | B` — comment between leading `|` and first member).
                //
                // The offset is the shared leading-run rule
                // ([`Self::union_member_leading_run_offset_doc`]); what is specific here is
                // WHY this run needs it: when the run ends in a break — an own-line
                // multi-line block, or its soft `line` breaking as the union expands — it is
                // the run, not the `| `, that places the member's own first line. Splitting
                // the offset across the two siblings is sound because `align` is a per-line
                // property, so it agrees with the member's own wrapper below.
                // A frozen first member emitted its run before the `| ` above. An
                // EXTERNAL glued run handed in from the value seam takes this same
                // position — after the `if_break` pipe, bound to the member it leads
                // (`| /* c */ A` when broken, `/* c */ A | B` flat) — as the head of the
                // one run from `run_start`, less its union-bound part emitted above.
                if has_leading_run && !frozen {
                    let (run, _) = self.build_member_leading_block_comments(
                        union_bound_end,
                        type_start,
                        type_start,
                    );
                    parts.push(self.union_member_leading_run_offset_doc(run));
                }
            }

            // Apply Prettier's per-member `align(2, …)` offset (a sub-tab alignment —
            // see `build_union_member_offset_doc`). The first member's leading run takes
            // that offset separately, above: the run is aligned, never this call's
            // result, so the object-literal and default-paren members that supply their
            // own indent keep declining it.
            //
            // Rule A member freeze: emit the member verbatim (paren-transparent)
            // instead of reformatting it. Same offset shape, so it aligns with the
            // reformatted siblings in the broken layout.
            if frozen {
                parts.push(self.build_frozen_union_member_offset_doc(t, member_parens));
            } else {
                // A comment-free union pays none of the hoist's questions: the one window
                // search above (`has_comments`) already proved no gap in this union holds
                // anything, and a union is the most common non-trivial TS type — the same
                // argument every other comment query in this builder rides on.
                parts.push(if has_comments {
                    // An EXTERNAL run handed in from the value seam leads this member as
                    // surely as an in-span one (it exists only for the first member, where
                    // it is emitted above), and it is always glued after the `| `, so it
                    // counts whatever the source spelling.
                    let has_leading = self.union_member_has_leading_run(union, i, run_start);
                    self.build_union_member_doc(t, member_parens, has_leading)
                } else {
                    self.build_union_member_offset_doc(t, member_parens)
                });
            }

            // Add trailing block comments after this type (before the next `|` separator)
            if has_comments {
                if i + 1 < union.types.len() {
                    let next_type_start = self.view.ty(types[i + 1]).span().start;
                    self.push_pre_separator_block_comments(
                        &mut parts,
                        type_end,
                        next_type_start,
                        b'|',
                    );
                } else if let Some(trailing) = self.build_comments_between_filtered_opt(
                    // Last type - include all trailing comments up to union span end
                    type_end,
                    union.span.end,
                    CommentSpacing::Leading,
                    CommentFilter::BlockOnly,
                ) {
                    parts.push(trailing);
                }
            }
        }

        // Always group the broken-member doc (Prettier's `printed = group(members)`).
        // The group makes the union's own flat/broken decision independently of the
        // parent's break, so it re-fits on the continuation line before exploding.
        //
        // A multi-line frozen member forces the broken one-member-per-line layout
        // (Rule A must-break): the frozen slice is a `will_break`-opaque verbatim span,
        // so the break is forced explicitly here rather than propagating from the slice.
        // A single-line frozen member keeps the width-decided layout.
        let members = if freeze_multiline {
            d.group_break(d.concat(&parts))
        } else {
            d.group(d.concat(&parts))
        };
        match union_bound_run {
            Some(run) => d.concat(&[run, members]),
            None => members,
        }
    }

    /// Hanging-indent layout for a union used in a position where Prettier's
    /// `printUnionType` applies `shouldIndentUnionType` — an `as`/`satisfies`
    /// cast type, or a type-parameter `extends` constraint / `=` default. The
    /// union breaks after the keyword with leading-pipe members indented one
    /// level:
    ///
    /// ```text
    /// value as
    ///     | A
    ///     | B
    /// ```
    ///
    /// Returns `None` when the type is not an indentable union — hugging unions
    /// (`{ ... } | null`, which expand the object member inline) and non-union
    /// types use the caller's default inline layout.
    ///
    /// `gap_start` is the keyword's end: the keyword→union gap is this seam's, and its
    /// block run rides INSIDE the hang — a run glued to the first member is handed into
    /// the union ([`Self::build_union_value_doc`], where it declines the hug and lands
    /// after the synthesized pipe), any other run leads the union through the value-gap
    /// emitter, whose separators keep a broke-after or own-line block on its own line
    /// when the hang breaks. Either way the seam's glue answer
    /// ([`UnionValueDoc::hugged`]) decides the hang, so a block in the gap never welds
    /// `/* c */ | {` onto the keyword.
    pub(in crate::printer) fn build_union_hanging_indent_doc(
        &self,
        gap_start: u32,
        ty: &TSType,
    ) -> Option<DocId> {
        let TSType::Union(union) = ty else {
            return None;
        };
        // The seam's glue answer, not the bare syntactic `union_hug_shape`: this must
        // agree with the layout `build_union_value_doc` actually takes. A comment can
        // make it decline the hug and expand, and then the keyword has to break like any
        // other non-hugging union — asking the syntactic form alone keeps `as ` glued
        // while the members explode below it.
        let UnionValueDoc {
            doc: union_doc,
            run_handed,
            hugged,
        } = self.build_union_value_doc(gap_start, union);
        if hugged {
            return None;
        }
        // The union members form their own group (`build_union_type_doc`), nested
        // inside the hang's `group(indent([line, …]))`. When the hang breaks after
        // the keyword, the member group still re-fits on the indented continuation
        // line (`as\n\tA | B | C`) before exploding to leading-pipe members.
        let hung = if run_handed {
            union_doc
        } else {
            self.prepend_rhs_comments(union_doc, gap_start, union.span.start)
        };
        Some(hang_after_operator(self.d(), hung))
    }

    /// The intersection counterpart to a hanging operator layout: the first member
    /// hugs the operator and continuation members wrap one level in
    /// (`A &\n\tB &\n\tC`). Shared by the type-alias RHS and `as`/`satisfies` cast
    /// intersection arms. The bare printer owns both the continuation indent (the
    /// first member stays at base — a first member that breaks internally is not
    /// double-indented) and, via its `needs_group` flag, the group. A boundary type
    /// that owns its own expansion (TypeLiteral/Mapped at the first or last position)
    /// opts out of the group (`wrap_in_group = false`) so it isn't re-wrapped.
    pub(in crate::printer) fn intersection_hanging_with_indent(
        &self,
        intersection: &TSIntersectionType,
    ) -> DocId {
        let boundary_owns_expansion = intersection_has_huggable_last_type(self.view, intersection)
            || intersection_has_expanding_first_type(self.view, intersection);
        // A hanging caller trails a prefix (`= …`), so the hoist keeps its continuation indent.
        self.build_intersection_type_doc(intersection, !boundary_owns_expansion, false)
    }

    /// Build a Doc for a union type with line comments between members.
    ///
    /// Line comments force the union to be multiline because a line comment
    /// cannot be followed by content on the same line.
    ///
    /// Structure:
    /// ```text
    /// | A
    /// // comment before B
    /// | B
    /// ```
    ///
    /// `run_start` is where the first member's leading run begins — the union's own head,
    /// or a handed run's start ahead of it ([`Self::build_union_type_doc_inner`]).
    fn build_union_type_doc_with_line_comments(
        &self,
        union: &TSUnionType,
        run_start: u32,
    ) -> DocId {
        let types = self.view.ty_list(union.types);
        let d = self.d();
        let mut parts = DocBuf::new();
        let member_parens = union_member_parens(union.types.len());

        // Rule A first-member freeze in the forced-multiline path (an in-span comment
        // routed here, plus a leading-run alone-on-line directive before the union).
        // Recomputed rather than threaded — gated on `has_format_ignore`, so it costs
        // nothing in the common case.
        let freeze_first = self
            .composite_leading_run_freeze(union.span.start, types)
            .is_some();

        for (i, &t) in types.iter().enumerate() {
            let t = self.view.ty(t);
            let type_start = t.span().start;
            let type_end = t.span().end;

            // A LATER member that is a REDUNDANT parenthesized type (`a | (// c⏎ b)`): its
            // leading line comment can't stay "inside" parens the comment-free rule strips,
            // so it leads the member on its own line before the `| ` (emitted below,
            // rendered from the stripped inner). The wide collector also hoists a mixed
            // (`(/* b */ // c⏎ b)`) or trailing (`(// c⏎ b /* t */)`) run losslessly: the
            // leading block + line each on their own line here, the trailing comment
            // appended to the member below. Empty for a retained-paren member (whose comment
            // stays inside, the arms further down) or a block-only leading gap (stays
            // inline).
            // Rule A member freeze (paren-transparent): the first member via a leading-run
            // directive or the in-span leading gap, a later member via its own gap. Hoisted
            // here so the redundant-paren leading run below is suppressed for a frozen
            // member — its comments ride out INSIDE the frozen verbatim slice, so emitting
            // the run separately too would DOUBLE-PRINT them (`| (// c⏎ b)` frozen).
            let frozen_member = self.list_member_frozen(union.span.start, types, i, freeze_first);

            let stripped_paren_leading = if i > 0 && !frozen_member {
                self.stripped_redundant_paren_member_leading_run(t)
            } else {
                smallvec![]
            };

            // A shell at the member's leading printed EDGE rather than being the member —
            // an array suffix over it (`(⏎// c⏎B)[]`), an indexed access, an intersection
            // whose first member it is. The shell strips, so its run is physically in THIS
            // gap and the reparse finds it here; left to its own emitter it printed with a
            // bare `hardline` after the `| `, where this gap puts its own run above the
            // `| `. The window widens over the shell and the member declines its copy —
            // one emitter for one gap, on both passes.
            //
            // The union owns this even for its FIRST member, and no enclosing gap may take
            // it: the leading region here is read by four emitters across three layout
            // paths, so an outer claim over any part of it double-printed whatever the
            // author wrote between the `|` and the shell's `(`. See the ⚠️ on
            // [`Printer::head_stripped_paren_shell`], which is why a union's first member is
            // not one of its descent links.
            // Declined for a FROZEN member (whose verbatim slice already carries the
            // shell) and for one whose redundant-paren run was hoisted above — either
            // way another emitter owns those bytes.
            let run_owned_above = frozen_member || !stripped_paren_leading.is_empty();
            let (edge_claim, gap_end) = self.union_member_leading_claim(run_owned_above, i == 0, t);

            // The **first** member's leading-comment run, built here rather than at the
            // `| ` prefix below so the arm that emits it decides whether it takes the
            // per-member offset — the paren-union arm declines it, the general arm takes
            // it. Both block and line comments are emitted from here; a line comment
            // requires multiline and places the member on the next line (`| // c⏎  A`).
            //
            // ⚠️ Empty for every later member, and the arm chain below consumes it by
            // move — an arm that neither extends nor inspects it is a **dropped comment**
            // (`comments:audit` is the corpus-wide guard).
            //
            // `None` for `skip_delim`: the union's leading `|` is not run through
            // `delimiter_line_comment_prefix`, unlike the bracket/angle/paren lists, so
            // no comment was pulled onto a delimiter line to exclude here.
            let mut first_leading = if i == 0 {
                self.build_leading_comments_multiline(run_start, gap_end, None)
            } else {
                DocBuf::new()
            };

            if i > 0 {
                // Get previous type end and find the pipe position
                let prev_type_end = self.view.ty(types[i - 1]).span().end;

                // Collect comments between previous type and this type's pipe
                if let Some(pipe_pos) =
                    find_separator_position(self.source, prev_type_end, type_start, b'|')
                {
                    // Comments before the pipe (trailing on previous type's line or on
                    // own lines). A same-line line comment is line_suffix'd (zero width)
                    // so it can't force the previous member to break — the leading-`|`
                    // form puts the next separator on a new line, where it flushes.
                    //
                    // The run takes the PREVIOUS member's per-member `align(2)` when that
                    // member carries leading comments, and sits flush under the `|`
                    // otherwise — prettier's `hasComment(node, Leading)` split
                    // (`union-type.js`), asked here of the member the run trails because
                    // that is the member prettier's `handleUnionTypeComments` binds it to.
                    // The two arms are one program's two authorings of the same comment:
                    // the flush form is what the lifted-shell run settles to
                    // ([`Self::member_hoisted_trailing_shell`]), and the aligned form is
                    // what a shell with a leading comment settles to — so a gap emitter
                    // that answered only one of them made the other non-idempotent.
                    let gap_run = self.build_trailing_gap_comments(prev_type_end, pipe_pos);
                    if self.union_member_has_leading_run(union, i - 1, run_start) {
                        parts.push(d.align(2, d.concat(&gap_run)));
                    } else {
                        parts.extend(gap_run);
                    }

                    // Comments after the pipe lead this member. Line comments (and
                    // own-line block comments) go on their own line BEFORE the `| `
                    // separator so the pipe stays attached to the type
                    // (`| A\n// c\n| B`). Inline block comments stay after `| `
                    // (`| /* c */ B`). Prettier instead relocates such comments to
                    // trail the previous member — see
                    // union_infix_pipe_line_comment_prettier_divergence.
                    //
                    // The partition keys on the comment's OWN placement, not only its
                    // forward glue: an own-line-authored block glued forward to the
                    // member (`a |⏎/* c */ {x:1}`) stays own-line — filtering it out on
                    // `comment_hugs_next` alone emitted it glued after `| `, and the
                    // next pass (seeing no own-line comment) collapsed the union flat —
                    // a 2-pass oscillation (the `|⟨⟩␣` blank-audit shape; prettier's
                    // fixed point keeps it own-line, and that form is stable here).
                    // A comment glued on BOTH sides still takes the post-`| ` path.
                    //
                    // ⚠️ The two sides bracket the `| `, so the split is a PREFIX/SUFFIX
                    // partition of the run — see [`Self::union_gap_inline_run_start`].
                    let after_pipe = pipe_pos + 1;
                    let run: CommentVec<'_> =
                        self.comments_to_emit_between(after_pipe, gap_end).collect();
                    let inline_start = self.union_gap_inline_run_start(&run);
                    let (own_line, inline) = run.split_at(inline_start);
                    // A blank line the author left *before* the first own-line comment
                    // (`A |⏎⏎/* c */⏎B`) and *between* two own-line comments is preserved,
                    // matching prettier — but NOT one after the last comment before the
                    // member (prettier emits none there). This mirrors the intersection
                    // own-line path with the axes swapped: prettier's union and
                    // intersection printers preserve blanks in opposite member-gap
                    // positions.
                    //
                    // ⚠️ **The question is prettier's `isPreviousLineEmpty`, asked OF THE
                    // COMMENT: is the line directly above it blank?** A gap-wide scan
                    // anchored at the previous member's end read every intervening line
                    // break as the author's blank — a `|` the author gave a line of its
                    // own (`A⏎|⏎// c⏎B`) fabricated a blank prettier doesn't write, the
                    // comma-on-its-own-line failure `previous_line_is_empty`'s own doc
                    // names. Asking the comment's own neighbour also covers the
                    // earlier-comment shape (`A⏎// x⏎| // c⏎B`) the old scan needed a
                    // `blank_scan_start` compensation for: the line above the run's first
                    // comment holds that comment (or the pipe), so it is non-empty and
                    // nothing is measured across it.
                    if let Some(first) = own_line.first()
                        && self.previous_line_is_empty(prev_type_end, first.span.start)
                    {
                        parts.push(d.literalline());
                    }
                    // Both runs at this seam take one rule — see
                    // [`Self::push_union_member_leading_run`]. The last comment of either
                    // breaks, so the two compose without a separator of their own.
                    //
                    // Relocated above the `| `, the run is read back on the next pass as
                    // the PREVIOUS member's trailing run (`T /* b */⏎⏎/* c */⏎| U`), which
                    // the gap emitter above aligns under that member's own offset when it
                    // carries a leading run — prettier's `hasComment(node, Leading)`
                    // split. So the same offset is taken here, on the same question, or
                    // the two passes disagree by two columns (the `|⟨⟩␣` blank-audit
                    // shape, reached once a seam-handed run prints after the first `| `).
                    // `align` offsets the lines opened INSIDE it: the break opening the
                    // run goes in, the run's closing break — which opens the `| ` line,
                    // flush — comes back out.
                    let mut relocated = DocBuf::new();
                    relocated.push(d.hardline());
                    self.push_union_member_leading_run(&mut relocated, own_line);
                    self.push_union_member_leading_run(&mut relocated, &stripped_paren_leading);
                    let closing = relocated.pop();
                    if self.union_member_has_leading_run(union, i - 1, run_start) {
                        parts.push(d.align(2, d.concat(&relocated)));
                    } else {
                        parts.extend(relocated);
                    }
                    parts.extend(closing);
                    parts.push(d.text("| "));
                    // These lead the member, so they take its offset — the same rule the
                    // block layout's two leading-run sites take
                    // ([`Self::union_member_leading_run_offset_doc`]). The `| ` stays
                    // outside it: the pipe is flush and the offset begins after it.
                    if !inline.is_empty() {
                        let mut run = DocBuf::new();
                        for comment in inline {
                            run.push(self.build_comment_doc(comment));
                            run.push(d.text(" "));
                        }
                        parts.push(self.union_member_leading_run_offset_doc(d.concat(&run)));
                    }
                } else {
                    // No pipe found, just add separator
                    parts.push(d.hardline());
                    self.push_union_member_leading_run(&mut parts, &stripped_paren_leading);
                    parts.push(d.text("| "));
                }
            } else {
                // First type: always has `| ` prefix when multiline. A FROZEN first member
                // emits its leading run — the own-line directive — BEFORE the `| ` so the
                // directive stays own-line and re-recognizes on pass 2; emitting it after
                // `| ` (the general path, below) would relocate it to trail the pipe
                // (`| // prettier-ignore`), flipping it trailing and losing the freeze next
                // pass. `mem::take` hands the run over here so the frozen arm doesn't
                // re-emit it.
                if frozen_member {
                    parts.extend(std::mem::take(&mut first_leading));
                }
                parts.push(d.text("| "));
            }

            // Add the type with the same per-member offset as the main path
            // (`build_union_member_offset_doc`). A parenthesized union member with a
            // leading line comment inside the parens keeps the comment there — for
            // EVERY member, not just the first (`| (⏎ // c⏎ inner⏎)`). Per the comment
            // position philosophy tsv associates the comment with the member it
            // documents rather than hoisting it out; prettier hoists it onto its own
            // line above the member. `true` to `build_parenthesized_union_doc` emits
            // the leading line comment inside so it is not dropped; the per-member
            // `align(2)` offset lines it up like any other paren-union member (the
            // `is_paren_union_member` arm of `build_union_member_offset_doc`). See
            // union_intersection_retained_paren_leading_line_comment_prettier_divergence.
            // Rule A member freeze (paren-transparent), the `frozen_member` hoisted above:
            // the first member via a leading-run directive or the in-span gap, a later
            // member via its own gap. The directive is emitted by the separator /
            // leading-comment machinery above; only the member DOC is replaced, and the
            // frozen member takes the same `align(2)` offset as a reformatted one. A frozen
            // first member's own-line leading run (`first_leading`) was emitted before the
            // `| ` above (and taken by `mem::take`), so extending it here is a no-op that
            // preserves the arm chain's consume-by-move invariant.
            if frozen_member {
                parts.extend(first_leading);
                parts.push(self.build_frozen_union_member_offset_doc(t, member_parens));
            } else if !stripped_paren_leading.is_empty() {
                // Redundant-paren member: its leading run was already emitted before the
                // `| ` above, so render the member as its fully STRIPPED inner — building
                // `t` (the parens) instead would emit the comment a second time.
                // `unwrap_parenthesized` peels every redundant layer (`((// c⏎ b))` → `b`),
                // matching the detection window. `first_leading` is empty here (later
                // member), extended only to keep the consume-by-move invariant the arm
                // chain relies on.
                parts.extend(first_leading);
                let inner = unwrap_parenthesized(self.view, t);
                // The hoist's own widened window, read from the same resolver: a
                // transparent composite whose head gap rode out with the shell's run must
                // decline its copy ([`Printer::composite_head_region_claimed`]). `None` —
                // the ordinary case — leaves the build exactly as it was.
                let hoist_claim = self
                    .stripped_shell_hoist_composite_head(t, ShellRunOwnLine::PrecedingMember)
                    .map(|end| Span::new(t.span().start, end));
                let member_doc = self.with_claimed_shell_leading_run(hoist_claim, || {
                    self.build_union_member_offset_doc(inner, member_parens)
                });
                // A trailing comment lifted from the shell (`(// c⏎ b /* t */)`) trails the
                // member inline (`| b /* t */`) — a type position. A no-op for the
                // pure-line / mixed cases (no comment in the trailing gap).
                parts.push(self.with_stripped_paren_trailing(
                    member_doc,
                    t,
                    inner,
                    TrailingBlock::Inline,
                ));
            } else if let Some((p, inner_union)) =
                // Asked through [`Self::paren_union_line_comment_member`], the accessor the
                // intersection's three readers ask — this is the fourth. Its first question
                // is `member_parens`, which reads [`Printer::printed_operand`] and so sees
                // THROUGH a transparent one-member composite: a pair around `| C` is not
                // required, so it does not survive, and the keep-inside layout is not this
                // member's. Spelled here as its own triple, the arm answered a shape
                // `member_pair_layout` routes to `MemberPairLayout::None`, retaining a pair
                // that strips and printing the shell's run INSIDE it — beside the copy the
                // widened `edge_claim` had already given the gap emitter above. Every pass
                // re-read the retained pair and added another copy, so a `//` in the
                // composite's head gap grew the run WITHOUT BOUND.
                //
                // ⚠️ Both halves of the accessor read THROUGH the author's extra layers,
                // because the ROUTER above does
                // ([`Self::union_member_paren_leading_line_comment`]) and a member it routed
                // here must find an emitter. A direct-child match plus the shallow one-paren
                // window missed `X | ((// c⏎A | B))`: the run fell to the default arm, whose
                // `ShellLeadingRun::Upstream` licence is granted on an upstream emitter
                // EXISTING — this arm — so nothing printed it and the comment was DROPPED.
                // The pair the shells collapse into is the outermost, and
                // `build_parenthesized_union_doc`'s window already spans from it to the
                // union, so any nesting depth emits the whole run.
                self.paren_union_line_comment_member(t, member_parens)
            {
                // `first_leading` is non-empty only for the first member (see its
                // declaration); a later member's leading comments were emitted on their
                // own line above, so this extends nothing there.
                parts.extend(first_leading);
                parts.push(d.align(
                    2,
                    self.build_parenthesized_union_doc(inner_union, Some(p), ShellLeadingRun::Here),
                ));
            } else {
                // The leading run takes the member's per-member offset. Whenever the run
                // ends in a break it is the run — not the `| ` prefix — that places the
                // member's own first line, so an unindented run would strand that line
                // one level shallower than the member's internal breaks. Prettier has the
                // same shape: `align(2, print())`, whose `print()` carries the leading
                // comments.
                //
                // The wrapper is applied whenever there IS a run, never keyed on whether
                // the run breaks: `indent` binds only the line breaks *inside* it, so a
                // run whose comments all hug the member is pure text and the wrapper is
                // inert. "Does this run drop the member onto its own line?" is a question
                // the doc structure already answers — asking it again with a predicate
                // would be a second gate that can drift from this one.
                //
                // Align the RUN, never `build_union_member_offset_doc`'s result: that
                // function owns the opt-outs (an object literal and a default-paren
                // member supply their own indent and decline the offset), so wrapping
                // its result would double-offset exactly those two — the member's body
                // two columns past prettier, its closing delimiter out of line with its
                // opener. Sound because `align` is a per-line property, so
                // `align(concat([run, member]))` and `concat([align(run), member])`
                // agree wherever the member does take the offset.
                if !first_leading.is_empty() {
                    parts.push(d.align(2, d.concat(&first_leading)));
                }
                // The lifted trailing run of a stripped shell leaves the offset here too
                // ([`Self::build_union_member_doc`]): this layout is reached whenever
                // ANY member's gap holds a `//`, so a clean shell on a different member
                // must not be indented by a neighbour's comment.
                let has_leading = self.union_member_has_leading_run(union, i, run_start);
                parts.push(self.with_claimed_shell_leading_run(edge_claim, || {
                    self.build_union_member_doc(t, member_parens, has_leading)
                }));
            }

            // Trailing comments on last type
            if i == union.types.len() - 1 {
                for comment in self.comments_to_emit_between(type_end, union.span.end) {
                    parts.push(d.text(" "));
                    parts.push(self.build_comment_doc(comment));
                }
            }
        }

        d.concat(&parts)
    }
}
