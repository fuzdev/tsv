// Union and intersection queries: hug decisions, comment-presence predicates, and operator-gap comments

use super::super::Printer;
use super::super::helpers::{
    TypeParenRule, find_separator_position, outermost_paren, paren_shell_gaps,
    union_has_brace_member, union_hug_shape, unwrap_parenthesized,
};
use super::{UnionLeadingGap, union_member_parens};
use crate::ast::{TSIntersectionType, TSParenthesizedType, TSType, TSTypeLiteral, TSUnionType};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;

impl<'a> Printer<'a> {
    /// Whether a **type argument** actually prints hugged — [`Self::union_prints_hugged`]
    /// (which owns the whole hug question, shape *and* comments) narrowed by
    /// [`union_has_brace_member`] (the type-argument-only extra clause).
    ///
    /// The single gate every type-argument position asks, so none of them has to
    /// remember that a shape predicate is only half the question. Asking a bare shape
    /// instead inlines the argument atomically while the printer expands its members,
    /// gluing the `<` to a dangling `|` (`Foo<| {…} /* c */⏎| null>`) — which is exactly
    /// what `type_arguments.rs` and `type_params.rs` both did.
    ///
    /// `gap_start` is the byte after the list's `<`: the seam's glue answer
    /// ([`Self::union_seam_hugs`]) — a block in the `<`→argument gap declines the hug at
    /// the seam, the union taking the list's group path with the run handed in.
    pub(in crate::printer::types) fn type_arg_union_prints_hugged(
        &self,
        gap_start: u32,
        ty: &TSType,
    ) -> bool {
        // `union_seam_hugs` subsumes `union_hug_shape`, so the shape is not re-tested
        // here — the brace clause is the only thing this position adds.
        matches!(unwrap_parenthesized(self.view, ty), TSType::Union(u)
            if self.union_seam_hugs(gap_start, u) && union_has_brace_member(self.view, u))
    }

    /// The run a seam's list emitter must LEAVE to a union item: `Some(run start)` when
    /// `ty` is a bare union whose gap from `gap_start` holds a glued block run
    /// [`Self::build_union_value_doc`] will hand into it (the same test that call makes,
    /// [`Self::union_external_leading_run_start`], so the claim and the handoff cannot
    /// disagree); `None` for any other type, whose gap the emitter prints whole.
    pub(in crate::printer) fn union_seam_run_handoff(
        &self,
        gap_start: u32,
        ty: &TSType,
    ) -> Option<u32> {
        match ty {
            TSType::Union(u) => self.union_external_leading_run_start(gap_start, u),
            _ => None,
        }
    }

    /// Whether [`Self::build_union_type_doc`] will actually take its **hug** path —
    /// the inline `{ … } | null` form where the object member owns its own expansion.
    ///
    /// The single source of truth for that question, because two places must agree on
    /// it: the union printer (which lays the members out) and the type-alias RHS
    /// (`build_type_alias_eq_value_doc`, which decides whether to break after `=`). Asking the
    /// bare syntactic [`union_hug_shape`] at the alias while the printer declines
    /// the hug for a comment splits them — the alias keeps `= ` while the union expands,
    /// yielding `type A = | // c⏎{ a: 1 }⏎| null` where a non-hugging union of the same
    /// shape correctly breaks after the `=`.
    ///
    /// Beyond the syntactic shape, a comment prettier's `shouldHugUnionType` would bail
    /// on disqualifies the hug:
    ///
    /// - **between two members** — prettier's `types.some((t) => hasComment(t))`, which
    ///   in the detached model lives in the inter-member gap;
    /// - a **line** comment in the leading `|`→first-member gap — the hug emits that gap
    ///   block-only, so a line comment there would be silently DROPPED, and it could not
    ///   be inlined regardless (a `//` runs to end-of-line and would swallow the member).
    ///   `union_has_comments_between_members` cannot answer this: the gap is *before* the
    ///   first member, not *between* two. A **block** glued ahead of the first member —
    ///   `| /* c */ { … } | null` in that gap, or `/* c */ { … } | null` in the enclosing
    ///   seam's gap, outside `union.span` (for the plain spelling the span starts AT the
    ///   first member) — is prettier's `hasComment` on the member too: it binds such a
    ///   comment to the member, unless a parent starts where the union does (the
    ///   predicate's annotation at `is`, a conditional's check), and the union expands
    ///   one-member-per-line with the comment after the pipe. Every enclosing seam asks
    ///   it ([`UnionLeadingGap::Seam`] — the value seams, the containers, the keywords;
    ///   `union_hug_gap_block_comment` and its `_container` / `_cast` / `_keyword`
    ///   siblings) and hands the run into the union; the two parent positions ask the
    ///   bare span ([`UnionLeadingGap::Parent`]) and keep hugging behind it. A block
    ///   the author separated from the member by a newline is not glued: it binds to
    ///   the union (prettier's own-line binding) and the hug stands. "Glued" is the
    ///   comment's own forward glue ([`Self::comment_hugs_next`]) against whatever follows
    ///   it — the member, an authored leading pipe (prettier's union span starts there,
    ///   so `/* c */ | {` binds like `| /* c */ {`), or the next comment. Two glued shapes
    ///   still keep the hug: a MULTI-LINE block ahead of the span, which prettier binds to
    ///   the union (inside the span it is the member's), and the sole member of a
    ///   single-member union, which is its member (`union_hug_gap_block_comment_multiline`,
    ///   `_leading_pipe`);
    /// - inside a member's own redundant **paren shell** (`({ … } /* c */) | null`) —
    ///   [`Self::union_member_shell_holds_comment`], the other half of
    ///   `types.some((t) => hasComment(t))` that the between-member scan cannot reach.
    ///
    /// A comment nested *inside* a member (`{ /* c */ a: 1 }`) attaches to a child node,
    /// not the member, so it never blocks the hug — the member's own doc renders it.
    ///
    /// **Axis.** This is a layout gate, so it asks the **on-page** question — an owned
    /// comment occupies the page and must block the hug like any other. The delegates it
    /// guards read the **to-emit** axis, which is sound here only because ownership is
    /// set exclusively in expression position (`parser/expression.rs`): no comment in a
    /// *type*'s gaps is ever owned, so within a union the two axes coincide. Should
    /// ownership ever reach type position, `union_has_comments_between_members` becomes
    /// the weak link — the on-page fast path would fall through and the emit-keyed
    /// pairwise scan would report "no comments" for an owned one, hugging a union whose
    /// members the printer expands.
    pub(in crate::printer) fn union_prints_hugged(&self, union: &TSUnionType) -> bool {
        self.union_prints_hugged_with(union, UnionLeadingGap::Parent)
    }

    /// [`Self::union_prints_hugged`] with the enclosing seam's word on a block glued
    /// ahead of the first member ([`UnionLeadingGap`]) — the one clause that lives
    /// outside the union's own span, or ahead of its authored pipe, and so cannot be read
    /// off the union alone. The seams ask it through [`Self::build_union_value_doc`] /
    /// [`Self::union_seam_hugs`], beside the doc it governs; the two parent positions ask
    /// [`Self::union_prints_hugged`] (`Parent`).
    pub(super) fn union_prints_hugged_with(
        &self,
        union: &TSUnionType,
        gap: UnionLeadingGap,
    ) -> bool {
        if !union_hug_shape(self.view, union) {
            return false;
        }
        let Some(first) = self
            .view
            .opt_ty(self.view.ty_list(union.types).first().copied())
        else {
            return false;
        };
        let first_start = first.span().start;
        // Under a seam, a block GLUED to the first member — the comment nearest the
        // member, between the operator and the member, ending on the member's line —
        // declines (see the doc above), wherever it sits: in the seam's own gap, outside
        // the span, or around an authored pipe. Asked before the in-span fast path, which
        // cannot see the seam's gap; one range from the operator, so a handed run and the
        // in-span spellings are one question. A block the author separated from the
        // member by a newline binds to the union instead (prettier's own-line binding)
        // and keeps the hug — the seam's non-hug layout carries it on its own line
        // (`UnionValueDoc::hugged`).
        // "Glued" is the comment's own forward glue (`comment_hugs_next`, prettier's
        // `hasNewline` after the comment): what follows it may be the member, an authored
        // leading pipe, or another comment — prettier's union span starts at that pipe, so
        // `/* c */ | {` and `/* c */ |⏎{` bind to the member like `| /* c */ {`. Two shapes
        // keep the hug: a SINGLE-member union (it is its member — prettier drops the node —
        // whose leading comment blocks no hug), and a MULTI-LINE block outside the span
        // (`: /* c⏎d */ { … } | null`), which prettier binds to the union; inside the span
        // (after an authored pipe) a multi-line block is the member's like any other.
        if let UnionLeadingGap::Seam { gap_start, .. } = gap
            && union.types.len() > 1
            && self
                .comments_on_page_between(gap_start, first_start)
                .last()
                .is_some_and(|c| {
                    c.is_block
                        && self.comment_hugs_next(c)
                        && !(c.multiline && self.union_comment_precedes_head(union, c))
                })
        {
            return false;
        }
        // Zero-comment fast path — an **on-page** question, since it short-circuits the
        // comment gates below.
        if !self.has_comments_on_page_between(union.span.start, union.span.end) {
            return true;
        }
        !self.union_has_comments_between_members(union)
            && !self.union_member_shell_holds_comment(union)
            // A line comment in the leading `|`→first-member gap declines everywhere
            // (the hug path could not print it); a block there is the seam's question
            // above, and hugs at a parent position.
            && !self.has_line_comments_between(union.span.start, first_start)
    }

    /// Whether any member carries a comment in its own redundant **paren shell** — either
    /// of [`paren_shell_gaps`]' two windows, so a doubly-nested `((/* c */ { … }))` counts
    /// like the single layer it strips to.
    ///
    /// The detached-model half of prettier's `types.some((t) => hasComment(t))` that the
    /// between-member scan cannot see: prettier's TS AST drops the paren node, so a comment
    /// the author wrote in a member's shell attaches to that member as an ordinary leading
    /// or trailing comment and `shouldHugUnionType` bails.
    ///
    /// ⚠️ **This is a paren-INDEPENDENCE clause, not a paren-sensitivity one.** Prettier's
    /// output for `({ … } /* c */) | null` is byte-identical to `{ … } /* c */ | null`'s, and
    /// likewise at the other two placements (`(/* c */ { … })`, `| (/* c */ null)`) — it
    /// expands all six. Without this clause the unwrap in `helpers::is_object_like_type`
    /// would let the paren'd spellings hug while their bare twins expand, which is the
    /// divergence, not the parity. The bare twins are already declined by
    /// [`Self::union_has_comments_between_members`] — except the leading placement, which
    /// that scan cannot reach: a value seam declines it by handing the run into the union
    /// (see [`Self::union_prints_hugged`]), and the positions with no handoff still hug it.
    ///
    /// A comment nested deeper inside the member (`({ /* c */ a: 1 })`) sits within the
    /// unwrapped inner's own span and never counts, matching the rule
    /// [`Self::union_prints_hugged`] states for the paren-free spelling.
    ///
    /// **Axis**: on-page, like every other clause of that layout gate.
    fn union_member_shell_holds_comment(&self, union: &TSUnionType) -> bool {
        self.view
            .ty_list(union.types)
            .iter()
            .filter_map(|&member| outermost_paren(self.view.ty(member)))
            .any(|shell| {
                let (leading, trailing) = paren_shell_gaps(self.view, shell);
                self.has_comments_on_page_between(leading.start, leading.end)
                    || self.has_comments_on_page_between(trailing.start, trailing.end)
            })
    }

    /// Whether any comment sits in a gap *between* two consecutive members — the
    /// detached-model spelling of prettier's `types.some((t) => hasComment(t))`
    /// (`shouldHugType`'s bail).
    ///
    /// Private, and deliberately so: it answers one clause of "does this union hug",
    /// never that question itself. [`Self::union_prints_hugged`] owns the whole answer,
    /// and is the only caller — a layout gate that reaches past it to this clause is
    /// re-deriving the layout with a subset of the rule, which is exactly how the
    /// leading-`|` line comment was missed.
    fn union_has_comments_between_members(&self, union: &TSUnionType) -> bool {
        // Zero-comment window gate: one binary search over the whole union span before
        // the N-1 pairwise between-member searches. Each pairwise range lies within
        // `[union.span.start, union.span.end]`, so with no comment inside the union
        // every pairwise check is provably false — skip them on the common
        // comment-free `A | B | C`.
        if !self.has_comments_to_emit_between(union.span.start, union.span.end) {
            return false;
        }
        self.view.ty_list(union.types).windows(2).any(|pair| {
            self.has_comments_to_emit_between(
                self.view.ty(pair[0]).span().end,
                self.view.ty(pair[1]).span().start,
            )
        })
    }

    /// True when an **own-line comment** sits between two consecutive members —
    /// a line comment (which can never be inline), or a block comment with a
    /// newline before it (`| 'x'⏎/* c */⏎| 'y'`), on either side of the `|`.
    ///
    /// Prettier emits such a comment via `printComments` with a hardline
    /// (`union-type.js`), forcing the whole union group to break
    /// one-member-per-line. A *same-line* block comment (`a /* c */ | b`) does
    /// not count — it stays inline, matching `union_intersection_parens_comment`.
    /// Catches own-line *block* comments too, which the default (groupable) path would
    /// otherwise keep flat.
    pub(super) fn union_has_own_line_member_comment(&self, union: &TSUnionType) -> bool {
        // Zero-comment window gate (see `union_has_comments_between_members`): every
        // pairwise range lies within the union span, so no comment inside the union
        // means every member-gap lookup below is empty — skip the N-1 scans on the
        // common comment-free union.
        if !self.has_comments_to_emit_between(union.span.start, union.span.end) {
            return false;
        }
        self.view.ty_list(union.types).windows(2).any(|pair| {
            let (prev_end, next_start) = (
                self.view.ty(pair[0]).span().end,
                self.view.ty(pair[1]).span().start,
            );
            self.comments_on_page_between(prev_end, next_start)
                .any(|c| self.is_own_line_comment(c))
        })
    }

    /// True when a comment between two consecutive intersection members forces the
    /// whole intersection one-member-per-line.
    ///
    /// A **line** comment always forces it. A **block** comment forces it only when it
    /// OWNS its line in source — a newline both before and after it
    /// ([`Printer::comment_isolated_on_its_line`], prettier's `printLeadingComment`
    /// hardline condition). Anything sharing its line keeps it inline, whichever side:
    /// the previous member (`A /* c */⏎& B`), the following one (`A &⏎/* c */ B`), the
    /// `&` itself (`A⏎& /* c */⏎B` and `A⏎/* c */ &⏎B`), or another comment
    /// (`A &⏎/* c1 */ /* c2 */⏎B`). Only the isolated block (`A &⏎/* c */⏎B`) breaks
    /// (`intersection-type.js`).
    ///
    /// ⚠️ The `&` spellings are why this reads the SOURCE rather than the member spans:
    /// the operator is re-emitted structure no member span covers, so an item-boundary
    /// anchor calls a comment sharing the `&`'s line isolated and breaks an intersection
    /// that fits — output tsv's own second pass then collapsed, the break having put the
    /// comment back on the previous member's line.
    ///
    /// This deliberately differs from the union's `union_has_own_line_member_comment`
    /// (which keys on `is_own_line_comment` — the preceding newline alone, no glue half):
    /// prettier's **union** printer expands a block adjacent to its member, but the
    /// **intersection** printer collapses it, so asking the glue half there would
    /// under-expand the `A |⏎/* c */ B` case the union breaks.
    fn intersection_has_isolated_member_comment(&self, intersection: &TSIntersectionType) -> bool {
        // Zero-comment window gate (see `union_has_comments_between_members`): every
        // pairwise range lies within the intersection span, so no comment inside it
        // means every member-gap lookup below is empty — skip the N-1 scans.
        if !self.has_comments_to_emit_between(intersection.span.start, intersection.span.end) {
            return false;
        }
        self.view
            .ty_list(intersection.types)
            .windows(2)
            .any(|pair| {
                let (prev_end, next_start) = (
                    self.view.ty(pair[0]).span().end,
                    self.view.ty(pair[1]).span().start,
                );
                self.comments_on_page_between(prev_end, next_start)
                    .any(|c| self.comment_isolated_on_its_line(c))
            })
    }

    /// True when the intersection must use the multiline, comment-aware layout
    /// (`build_intersection_type_doc_with_line_comments`) rather than the inline form —
    /// because a comment can't be inline. Two triggers:
    ///
    /// - an **isolated** comment between two members (any line comment, or an own-line
    ///   block — see `intersection_has_isolated_member_comment`); a block inline-adjacent
    ///   to either member stays inline (unlike the union path, which expands it);
    /// - a parenthesized *union* member with a leading line comment inside its parens
    ///   (`(a | b) & (// c⏎ c | d)`) — a line comment can't be inline, and tsv preserves it
    ///   inside the parens (the member breaks open), which the inline form would otherwise
    ///   drop. Asked of **every** member including the first — the pair SURVIVES into the
    ///   output and can host the run ([`Self::paren_union_line_comment_member`] is what
    ///   checks that, and its ⚠️ is why), and
    ///   `intersection_first_member_hoist_comments` declines that shape for exactly this
    ///   arm to answer it — save where an enclosing seam has already claimed the first
    ///   member's run ([`Self::first_member_shell_run_claimed`]). Restricted to a union
    ///   inner — the only shape the multiline path renders comment-aware
    ///   (`build_parenthesized_union_doc`). A paren-intersection / paren-function member
    ///   with a leading line comment still drops it — extend when a real case appears.
    ///
    /// ⚠️ **Not context-free: this reads the `claimed_shell_leading_run` cell**, through
    /// [`Self::first_member_shell_run_claimed`]. So every caller must ask it in the SAME
    /// [`Printer::with_claimed_shell_leading_run`] scope the layout it routes to will build
    /// in — otherwise the router and [`Self::build_intersection_line_comment_member_doc`]
    /// answer different questions, and the member's run is dropped or printed twice. The
    /// three callers inside `build_intersection_type_doc` /
    /// `build_intersection_leading_gap_line_comment_doc` satisfy it by construction (no
    /// claim is set between the ask and the build). The fourth,
    /// [`Self::aligned_trailing_object_shell`], routes from OUTSIDE the intersection
    /// builder — and its own union-member call site sits inside that member's `edge_claim`
    /// scope, which is exactly what keeps the two in step there.
    pub(super) fn intersection_needs_line_comment_layout(
        &self,
        intersection: &TSIntersectionType,
    ) -> bool {
        let member_parens = union_member_parens(intersection.types.len());
        self.intersection_has_isolated_member_comment(intersection)
            || self
                .view
                .ty_list(intersection.types)
                .iter()
                .enumerate()
                .any(|(i, &t)| {
                    self.paren_union_line_comment_member(self.view.ty(t), member_parens)
                        .is_some()
                        && (i > 0 || !self.first_member_shell_run_claimed(self.view.ty(t)))
                })
    }

    /// The paren-union member shape a leading `//` is answered in FOUR times: the routing
    /// gate above, [`Self::build_intersection_line_comment_member_doc`] (which emits the
    /// run inside the pair), [`Self::intersection_first_member_hoist_comments`] (which
    /// declines to hoist it out of one), and — one level out —
    /// [`Printer::intersection_member_run_owned_downstream`], which is the leading-edge
    /// seam declining to claim a run this shape already owns. ONE accessor, so the four
    /// cannot drift: a decline whose shape is wider than the layout answering it is a
    /// DROPPED comment, and one that is narrower is a DOUBLE-PRINTED one.
    ///
    /// ⚠️ The pair must actually SURVIVE, and being a paren-union does not say that —
    /// `member_parens` does (the intersection's own rule, [`union_member_parens`]). The
    /// whole keep-inside answer rests on the run having a pair to sit in, and **a comment
    /// never changes which parens are retained**, so a member the comment-free rule strips
    /// must relocate the run instead. Two shapes strip, and each falsifies the premise a
    /// different way: a **single-member** union (`a & (// c⏎ | b)`, the leading-`|`
    /// spelling) is semantically just its member, so
    /// `type_needs_parens_in_union_or_intersection` sees through it; and in a **one-member
    /// intersection** (`& (// c⏎ | a | b)`) `member_parens` is `|_| false` outright, so
    /// even a real union's pair goes. Kept inside anyway, both retained a paren the
    /// reparse then strips — pass 1 printing `a &⏎ ( // c⏎ b⏎ )` and pass 2 `a &⏎ // c⏎ b`,
    /// an F1 violation rather than a divergence. Pinned by
    /// `types/intersection_redundant_paren_member_line_comment_prettier_divergence`.
    ///
    /// ⚠️ And the window is the **whole shell**, not the outermost paren's own gap: the
    /// printer emits ONE pair however many layers the author nested, and the run renders
    /// inside it (`build_parenthesized_union_doc` scans `[outermost (, union.start)`). So
    /// `((// c⏎ a | b)) & d` and `(// c⏎ a | b) & d` are one authoring with one answer —
    /// which is what the union family already gave at every member, and what prettier gives
    /// too (it converges all three spellings, hoisting the run in each). Asked of the
    /// paren's DIRECT child instead, the nested spelling matched nothing: at a LATER member
    /// the router did not fire, the default builder reached
    /// `build_type_doc_maybe_parens_impl`'s union arm with `ShellLeadingRun::Upstream` on
    /// the strength of an upstream emitter that only a FIRST member has, and the comment
    /// was silently **DROPPED** ([`comments.md`](../../../../docs/comments.md) hazard 1).
    /// A layer count is not authorship, and a rule keyed on one answers two ways for one
    /// authored comment.
    ///
    /// The survival question is also what [`Printer::head_stripped_paren_shell`]'s
    /// intersection link asks this about: where no pair survives, an enclosing gap owns the
    /// run instead of the member.
    pub(in crate::printer::types) fn paren_union_line_comment_member<'t>(
        &self,
        t: &'t TSType,
        member_parens: TypeParenRule,
    ) -> Option<(&'t TSParenthesizedType, &'t TSUnionType)>
    where
        'a: 't,
    {
        if !member_parens(self, t) {
            return None;
        }
        let p = outermost_paren(t)?;
        let TSType::Union(union) = unwrap_parenthesized(self.view, t) else {
            return None;
        };
        self.stripped_paren_hang_has_breaking_leading_run(t)
            .then_some((p, union))
    }

    /// Whether an ENCLOSING leading-edge seam has already claimed the run inside the
    /// intersection's **first** member's paren shell
    /// ([`Self::shell_leading_run_claimed`]). Only the first member can be claimed — it
    /// is the descent link of `Printer::head_stripped_paren_shell`, and a later member
    /// is never on that path.
    ///
    /// ⚠️ Asked by all THREE readers of the paren-union member shape — the routing gate
    /// above, [`Self::build_intersection_line_comment_member_doc`], and
    /// [`Self::intersection_first_member_hoist_comments`] — which is the whole point:
    /// where the seam has claimed, the keep-inside layout is a SECOND emitter for one
    /// comment. Asking it at the router alone is not enough, since the isolated
    /// member-comment trigger reaches that layout without consulting the router's arm
    /// (`(// c⏎ | A) // x⏎ & B` routes on the `// x` in the operator gap).
    ///
    /// It is load-bearing at the **hoist**, which every enclosing seam outranks — a claimed
    /// run hoisted here is a SECOND emitter for one comment
    /// ([`comments.md`](../../../../docs/comments.md) hazard 3), and removing the read
    /// alone breaks ten fixtures. At the two **paren-union** readers it is the belt to
    /// [`Printer::head_stripped_paren_shell`]'s braces: that seam declines the descent for
    /// exactly the shape they answer ([`Self::paren_union_line_comment_member`], its fourth
    /// reader), so no gap should be able to claim a surviving pair's run in the first place
    /// — but the claim is matched by CONTAINMENT rather than equality, and a claim over a
    /// wider region is the residue that argument does not cover.
    pub(super) fn first_member_shell_run_claimed(&self, first_member: &TSType) -> bool {
        // The region opens at the member's own `(` and ends at its fully-unwrapped inner
        // — the shell-side twin of `Printer::composite_head_region_claimed`, which opens
        // at a transparent composite's dropped operator instead.
        self.shell_leading_run_claimed(
            first_member.span().start,
            unwrap_parenthesized(self.view, first_member).span().start,
        )
    }

    /// Emit one intersection member→member gap — the comments before the `&`, the `&`
    /// itself, and the comments after it leading the next member — for a caller that
    /// prints the operator as its own text rather than through
    /// [`Self::build_intersection_member_body_doc`] (the aligned trailing-object shell).
    /// The two runs are that method's, so both paths answer "which side of the `&` does
    /// this comment keep?" the same way.
    pub(in crate::printer) fn push_intersection_operator_gap_comments(
        &self,
        parts: &mut DocBuf,
        prev_member_end: u32,
        next_member_start: u32,
    ) {
        self.push_pre_separator_block_comments(parts, prev_member_end, next_member_start, b'&');
        parts.push(self.d().text(" & "));
        if let Some(sep_pos) =
            find_separator_position(self.source, prev_member_end, next_member_start, b'&')
        {
            // The run's own `breaks` flag is dropped, not ignored: a comment isolated on
            // its line is exactly what `intersection_needs_line_comment_layout` routes
            // away from this layout, so every comment reaching here is inline-able and
            // the flag is always false.
            let (run, _) = self.build_member_leading_block_comments(
                sep_pos + 1,
                next_member_start,
                next_member_start,
            );
            parts.push(run);
        }
    }

    /// The object-trailing intersection shell (`(A & { … })`) when it takes the
    /// **aligned** layout — [`Self::build_parenthesized_intersection_trailing_object_doc`],
    /// which prints its own `(`…`)` and supplies the member's `align(2)` offset itself
    /// (on its own closing `})`), so such a member must not be wrapped in that offset
    /// again or its body and closing double-shift.
    ///
    /// One predicate for one question, asked by both readers — the builder selection in
    /// `build_type_doc_maybe_parens_impl` and the offset opt-out in
    /// [`Self::build_union_member_offset_doc`]. They were two spellings of the shape test
    /// before, and the comment condition below is exactly the kind of clause that can only
    /// be added to one of two spellings.
    ///
    /// A **line** comment in the opening's member gaps, or in the redundant shell around the
    /// trailing object, declines the layout: that opening is
    /// fused text (`" & "`, `" & {"`) whose `{` cannot leave the `&`'s line, and a `//` runs
    /// to end-of-line. Declining hands the shell to the general retained-paren path, which
    /// already lays out exactly this — the same shape the no-trailing-object sibling
    /// (`(a & // c⏎b)`) takes, matching prettier where prettier preserves. The gate is the
    /// ordinary intersection printer's own ([`Self::intersection_needs_line_comment_layout`]),
    /// so the two paths cannot disagree about which comments can be inline. ⚠️ That gate
    /// reads the `claimed_shell_leading_run` cell, so this predicate must be asked in the
    /// scope the builder will run in — see its own ⚠️.
    ///
    /// The third return is the **leading-edge shell claim** this shell's own `(` gap owns.
    /// The builder prints that `(` and emits the gap behind it, so it is the enclosing gap
    /// for a redundant shell at the intersection's head — and it widens over that shell's
    /// run and claims it, exactly as every other gap that can hold one does
    /// ([`Printer::leading_edge_claim_and_start`]). Resolved HERE rather than in the
    /// builder because it is also what lets the first-member decline below stand down: a
    /// run this gap claims has an emitter after all. Filtered on
    /// [`Printer::shell_leading_run_claimed`] for the licence every EDGE claim carries —
    /// where a gap ABOVE already owns the run (a union member's `|` gap does, for this very
    /// shape), claiming it again prints it twice.
    pub(in crate::printer) fn aligned_trailing_object_shell<'t>(
        &self,
        ts_type: &'t TSType,
    ) -> Option<(&'t TSIntersectionType, &'t TSTypeLiteral, Option<Span>)>
    where
        'a: 't,
    {
        let unwrapped = unwrap_parenthesized(self.view, ts_type);
        let TSType::Intersection(intersection) = unwrapped else {
            return None;
        };
        // A **one-member** intersection (`& { x: X }`, the leading-`&` form) declines too:
        // there is no `&` in the output — prettier drops a single-element intersection node
        // in postprocess and so does the ordinary path, which reaches the same collapse in
        // every other context. Taking it here instead printed the operator as pure text with
        // nothing on its left (`[( & { x: X })?]`, reachable as an OPTIONAL tuple element)
        // and dropped any comment after that `&`, since the arm had no member gap to scan.
        if intersection.types.len() < 2 {
            return None;
        }
        let last = self.view.ty(*self.view.ty_list(intersection.types).last()?);
        let TSType::TypeLiteral(obj) = unwrap_parenthesized(self.view, last) else {
            return None;
        };
        // The builder reads the object through its redundant shell, so the shell's leading
        // gap (`(a & (⟨⟩{ x: X })) | c`) joins the window of its last `&`, which holds only
        // comments that print inline. The member-gap gate below ends at the shell's `(` and
        // cannot see in there: a `//` that reached the builder was dropped. The general path
        // builds the shell as an ordinary member, which prints its own run.
        if self
            .comments_on_page_between(last.span().start, obj.span.start)
            .any(|c| self.comment_isolated_on_its_line(c))
        {
            return None;
        }
        // The shell's own `(` gap owns a redundant head shell's run (see the doc above);
        // resolved only where there IS such a gap, since the builder emits one only for a
        // paren it was handed.
        let claim = outermost_paren(ts_type).and_then(|_| {
            self.leading_edge_shell_claim(unwrapped)
                .filter(|c| !self.shell_leading_run_claimed(c.start, c.end))
        });
        // A first-member paren holding a leading `//` that this gap does NOT claim declines
        // the layout. The aligned builder reassembles the intersection from its members'
        // docs, so a hoist run `build_intersection_type_doc` would have lifted out has no
        // emitter here and the comment was DROPPED (`docs/comments.md` hazard 4) —
        // invisibly, because the hoist's own shape is a REQUIRED pair
        // (`((⟨⟩b | c) & { x: X }) | e`), which the redundant-shell claims the union's
        // routing gate asks about cannot see.
        //
        // ⚠️ The two arms partition rather than race: where the claim exists it covers
        // exactly the hoist's window (the claim opens at the shell's `(`, the hoist one
        // byte in, and both end at the fully-unwrapped inner's start), and where the shell
        // is deeper than the first member the hoist is empty by construction — so a claimed
        // run is never also hoisted, and an unclaimed one is never lost.
        (!self.intersection_needs_line_comment_layout(intersection)
            && (claim.is_some()
                || self
                    .intersection_first_member_hoist_comments(intersection)
                    .is_empty()))
        .then_some((intersection, obj, claim))
    }
}
