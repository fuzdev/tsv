// Composite type printing for TypeScript
//
// Handles:
// - Conditional types: `T extends U ? A : B`
// - Mapped types: `{ [K in T]: V }`
// - Tuple types: `[A, B, C]`
// - Array types: `T[]`
// - Type queries: `typeof x`
// - Entity names: `A.B.C`

use super::helpers::{
    array_run_negative_literal, outermost_paren, paren_shell_gaps,
    type_needs_parens_for_conditional_check, type_needs_parens_for_conditional_extends,
    unwrap_parenthesized,
};
use super::{
    ArrayTypeHead, BlankRule, CommentFilter, CommentSpacing, EdgeRun, KeywordValueHead, Printer,
    TrailingBlock, UnionValueDoc,
};
use crate::ast::AstView;
use crate::ast::{
    self, TSArrayType, TSConditionalType, TSMappedType, TSMappedTypeModifier, TSTupleType, TSType,
};
use crate::printer::comments::{ConditionalBranchPlacement, OwnLineBlock, TrailingBlank};
use crate::printer::ignore::RoutedScope;
use crate::printer::layout::bracketed_list_body;
use crate::printer::{AssumedBreak, LeadingGlue};
use crate::printer::{CommentVec, ShellLeadingRun, ShellPair};
use smallvec::{SmallVec, smallvec};
use tsv_lang::Comment;
use tsv_lang::INDENT;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::{find_char_skipping_comments, has_newline_after_position};

/// One tuple element's head, as the forced-multiline tuple builder resolves it ahead of its
/// loop ([`Printer::build_tuple_type_doc_with_line_comments`]): the Rule A freeze verdict,
/// the leading-edge claim the element's doc is built under, and its PRINTED start — the
/// end of the gap the emitter ahead of it owns (`[`-line prefix, comma, or leading run).
#[derive(Clone, Copy)]
struct TupleElementHead {
    frozen: bool,
    claim: Option<Span>,
    start: u32,
}

/// Whether a conditional-type branch renders as a **nested conditional** — the question
/// [`Printer::build_conditional_branch_tail_doc`] routes on and the branch closures in
/// [`Printer::build_conditional_type_doc_inner`] build from.
///
/// The peel is deliberately the comment-blind [`unwrap_parenthesized`]: what a branch *is*
/// is a fact about the grammar, and a shell the author wrote around it changes nothing.
/// Asking the comment-aware `unwrap_redundant_parens` here — which stops at a shell holding
/// comments — let a comment flip the branch out of this arm and into the generic one, whose
/// per-branch `indent` then doubled the nested conditional's own always-on indent.
fn conditional_branch_is_nested(view: AstView<'_>, branch: &TSType) -> bool {
    matches!(unwrap_parenthesized(view, branch), TSType::Conditional(_))
}

/// Which slot of a parent conditional type a conditional type fills — the axis prettier's
/// `printTernaryOld` keys a nested conditional's TEST geometry on (`printTernaryTest` +
/// `printBranch`), the type-side twin of the value ternary's `TernaryNesting`.
///
/// The `?`/`:` lines land one level past the parent's in every slot: tsv keeps them under
/// the nested conditional's OWN always-on `indent` rather than under a branch indent
/// ([`Printer::build_conditional_branch_tail_doc`]). Only the test — `check extends
/// extends` — differs, and only once it breaks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ConditionalNesting {
    /// Not a branch of another conditional type: the test sits at the conditional's own
    /// level.
    Root,
    /// A parent's true branch. Prettier's `printBranch` indents the whole nested
    /// conditional under the `? `, so its test continues one level past the `?`.
    Consequent,
    /// A parent's false branch — the chain `A extends B ? C : D extends E ? F : G`.
    /// `printBranch` indents it the same way and `printTernaryTest` adds an `align(2)`
    /// under the `: `, so the test continues one level plus two columns past the `:`; a
    /// type-argument list or object inside it flushes that align to a whole tab (two
    /// levels), its closer back at the two-column offset.
    Alternate,
}

/// How an array type renders its `[]` suffix — the verdict
/// [`Printer::array_suffix_layout`] resolves once for both the emitter and the
/// type-alias `=` gate.
#[derive(Clone, Copy)]
pub(in crate::printer) enum ArraySuffixLayout {
    /// One unsplit `[]` `text()` — the comment-free case.
    Fused,
    /// The `elementType → ]` region holds a comment, so the suffix splits at this
    /// `[`: the gap emits its comments and the bracket pair goes through the shared
    /// empty-brackets emitter.
    Split { bracket_open: u32 },
}

/// How an alone-on-line format-ignore directive ROUTES one conditional branch — the
/// verdict `build_conditional_type_doc_inner`'s break gate resolves (the directive forces
/// the broken layout) and hands to the broken builder rather than re-deriving there, so
/// the gate and the emission can never disagree about a branch.
#[derive(Clone, Copy)]
enum BranchRoute<'t> {
    /// No honored directive routes this branch.
    None,
    /// The directive sits in the operator→branch gap (the `?` / `:` inside the window):
    /// the branch child freezes whole, over its own span.
    Gap,
    /// The directive sits INSIDE the branch's redundant paren shell, past the branch's own
    /// span start, where the gap window cannot see it
    /// ([`Printer::paren_interior_routed_inner`]). The shell strips and the branch's window
    /// widens to the paren-stripped inner carried here — which is what puts the directive in
    /// the operator gap the routed emitter already owns — with that inner as the freeze
    /// target. Without it the branch's leading run relocated ACROSS the `?` / `:`, onto a
    /// construct the comment does not document, and landed there glued (hence inert), so the
    /// second pass lost the freeze.
    ShellInterior(&'t TSType),
}

impl<'t> BranchRoute<'t> {
    /// Whether this branch is routed at all — the emitters' arm test, and the term the
    /// seam that must decline for a routed branch reads (the leading-EDGE claim).
    fn routed(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Both branches' routes, resolved together by the break gate.
#[derive(Clone, Copy)]
struct BranchRoutes<'t> {
    /// The `extends`-type→true-branch gap (the `?` inside the window).
    true_route: BranchRoute<'t>,
    /// The true-branch→false-branch gap (the `:` inside the window).
    false_route: BranchRoute<'t>,
}

impl BranchRoutes<'_> {
    /// Whether either branch is routed — the break-gate term.
    fn any(self) -> bool {
        self.true_route.routed() || self.false_route.routed()
    }
}

impl<'a> Printer<'a> {
    //
    // Conditional Types
    //

    /// How a format-ignore directive routes one conditional BRANCH: the operator→branch
    /// gap first, then the branch's own paren shell.
    ///
    /// The two windows are disjoint by construction — the gap ends at the branch's span
    /// start, the shell interior opens just past the `(` — so the order only fixes which
    /// answer a directive in each position gets, never which of two claims wins.
    fn branch_route<'t>(&self, gap_start: u32, branch: &'t TSType) -> BranchRoute<'t>
    where
        'a: 't,
    {
        if self.member_gap_frozen(gap_start, branch.span().start) {
            BranchRoute::Gap
        } else if let Some(inner) = self.paren_interior_routed_inner(branch) {
            BranchRoute::ShellInterior(inner)
        } else {
            BranchRoute::None
        }
    }

    /// [`Printer::leading_edge_claim_and_start`] for a conditional branch — the claim to
    /// suppress and the branch's printed start, per its route.
    ///
    /// A [`BranchRoute::Gap`] branch declines the widening: it is emitted as a verbatim
    /// slice over its own span, which already carries the shell, so nothing is left for an
    /// enclosing window to own. A [`BranchRoute::ShellInterior`] branch widens to the
    /// paren-stripped inner instead — the shell it would otherwise claim IS the branch, and
    /// the run inside it is the directive this route exists to keep in the operator gap.
    ///
    /// A redundant shell that IS the branch, holding a run that FORCES a break — any `//`
    /// inside the shell, glued to the `(` or on its own line, or a block run that does
    /// ([`Printer::block_run_forces_break`]) with no `//` — is claimed whole: the run is the
    /// `?`/`:` gap's — the gate below routes on it (`comments_force_own_line_between`) and
    /// the breaking layout's branch emitter ([`Self::push_conditional_branch_gap_run`]) lays
    /// it out by the gap's own rule at the branch's own indent, which is where the reparse,
    /// the shell gone, finds it — the same answer the paren-free authoring gets: a glued
    /// `//` trails the operator (`? // c⏎V`), an own-line one keeps its line below it.
    /// Left to the shell's emitter the run printed at the shell's indent inside the flat
    /// layout, and pass 2 re-laid it: a two-pass convergence at every such branch,
    /// measured; and a `//` relocated to trail the node BEFORE the operator, a comment the
    /// author wrote leading the branch moved across the `?`/`:` — the one cell where the
    /// shell alone moved a comment, since the paren-free spelling and the value ternary's
    /// shelled one both keep it in the gap
    /// (`branch_paren_leading_line_comment_prettier_divergence`). The extends-type's shell
    /// keeps its trail-on-inner relocation ([`Self::extends_relocatable_run`]): that gap
    /// has no operator between the comment and its operand.
    /// The leading-EDGE descent deliberately does not reach a shell that is the value itself
    /// (that is the keyword→value seam's first branch), so this arm claims it.
    fn branch_claim_and_start(
        &self,
        route: BranchRoute<'_>,
        branch: &TSType,
    ) -> (Option<Span>, u32) {
        match route {
            BranchRoute::ShellInterior(inner) => (None, inner.span().start),
            BranchRoute::Gap => self.leading_edge_claim_and_start(true, branch),
            BranchRoute::None => {
                if let Some(shell) = outermost_paren(branch)
                    && !self.branch_shell_retains(branch)
                {
                    let (leading, _) = paren_shell_gaps(self.view, shell);
                    if self.has_line_comments_between(leading.start, leading.end)
                        || self.block_run_forces_break(leading.start, leading.end)
                    {
                        let inner_start = unwrap_parenthesized(self.view, branch).span().start;
                        return (
                            Some(Span::new(branch.span().start, inner_start)),
                            inner_start,
                        );
                    }
                }
                // A nested conditional's leading-edge shell — around its check type, the
                // first thing it prints — gives up ANY run, a glued block included, to this
                // gap: the gap prints it inside the nested test's indent and outside its
                // `align(2)` ([`Self::place_conditional_test`]), where the reparse finds it
                // once the shell is gone. Left to the shell, a multi-line block printed
                // inside the align, two columns past where the shell-free spelling lands
                // it, so the output took a second pass — prettier's own two passes
                // (`conditional/nested_check_shell_comment_prettier_divergence`).
                if conditional_branch_is_nested(self.view, branch)
                    && let Some(claim) = self.leading_edge_region(branch, EdgeRun::LineOrBlock)
                {
                    return (Some(claim), claim.end);
                }
                self.leading_edge_claim_and_start(false, branch)
            }
        }
    }

    /// Whether a conditional branch's redundant shell is **retained** for its trailing run —
    /// so the shell's own emitter owns both of its gaps and the `?`/`:` gap claims nothing.
    /// A nested-conditional branch answers by its own reading
    /// ([`Self::nested_branch_shell_retains`]: a trailing `//` in the TRUE position strips,
    /// the enclosing `:` flushing it), every other branch by the shell rule in general
    /// ([`Printer::paren_retains_for_trailing_run`]).
    ///
    /// The claim gate and the branch builder must read the SAME predicate. Reading the
    /// general rule at the gate declined the claim for a nested branch the builder then
    /// stripped (`? (// c1⏎V extends W ? X : Y // c2⏎) : Z`), so the shell's own emitter
    /// printed the leading run at the shell's indent — the flat-layout placement the claim
    /// exists to avoid — and pass 2, the shell gone, hung the branch below it (F1).
    fn branch_shell_retains(&self, branch: &TSType) -> bool {
        if conditional_branch_is_nested(self.view, branch) {
            self.nested_branch_shell_retains(branch)
        } else {
            self.paren_retains_for_trailing_run(branch)
        }
    }

    /// The doc for a ROUTED conditional branch — frozen WHOLE either way, which is the
    /// branch position's own rule (see [`BranchRoute`] and [`RoutedScope::Whole`]): a
    /// composite branch cannot bind the directive through the member rules, because the
    /// interposing `?` / `:` blocks their leading-run walk.
    fn build_routed_branch_doc(&self, route: BranchRoute<'_>, branch: &TSType) -> DocId {
        match route {
            BranchRoute::ShellInterior(inner) => {
                self.build_routed_inner_doc(branch, inner, RoutedScope::Whole)
            }
            BranchRoute::Gap | BranchRoute::None => self.build_frozen_single_child_doc(branch),
        }
    }

    /// Build doc for conditional type WITHOUT the outer group wrapper.
    /// This is used for nested conditionals which should inherit breaking from their parent.
    ///
    /// Structure: `check extends extends_type [indent: line, "? ", true_type, line, ": ", false_type]`
    pub(super) fn build_conditional_type_doc_inner(&self, c: &TSConditionalType) -> DocId {
        self.build_conditional_type_doc_in(c, ConditionalNesting::Root)
    }

    /// [`Self::build_conditional_type_doc_inner`] for a conditional in `nesting`'s slot —
    /// the slot gives the TEST its geometry ([`Self::place_conditional_test`]).
    fn build_conditional_type_doc_in(
        &self,
        c: &TSConditionalType,
        nesting: ConditionalNesting,
    ) -> DocId {
        let d = self.d();
        let extends_type = self.view.ty(c.extends_type);

        let extends_type_end = extends_type.span().end;
        let true_type = self.view.ty(c.true_type);
        let true_type_end = true_type.span().end;
        // An alone-on-line format-ignore directive in either branch gap (previous node's
        // span end → branch span start, the `?`/`:` inside the window) forces the broken
        // layout: the own-line-preserving emission + freeze live there, and the flat
        // path's trailing emitters would relocate the directive to an inert placement. A
        // block-spelling directive is the only shape the comment terms below miss (a line
        // directive already breaks as a line comment). Resolved FIRST — before the branch
        // starts widen — and handed to the broken builder, which routes each branch on it:
        // the window a freeze is read on is the branch's OWN, never the widened one, so an
        // in-shell directive stays the shell's business.
        let false_type = self.view.ty(c.false_type);
        let routes = BranchRoutes {
            true_route: self.branch_route(extends_type_end, true_type),
            false_route: self.branch_route(true_type_end, false_type),
        };
        // A redundant shell at a branch's leading printed EDGE strips, so its `//` lands in
        // the `?`/`:`→branch gap and the reparse finds it there. Widening the branch START
        // over it is what puts it in every window below — this builder bounds each of its
        // comment scans off these two positions — and the branch doc then declines the
        // shell's own copy ([`Printer::leading_edge_claim_and_start`]).
        let (true_claim, true_type_start) =
            self.branch_claim_and_start(routes.true_route, true_type);
        let (false_claim, false_type_start) =
            self.branch_claim_and_start(routes.false_route, false_type);

        // Find ? and : token positions for comment categorization. These positions only
        // bound the comment scans below, so a conditional type with no comment anywhere in
        // the extends→false-branch span skips both position scans — `None` collapses to the
        // same empty comment docs a comment-free `Some` would (the arm builder emits nothing
        // for `None`, and every `needs_breaking` term that consults them scans a comment-free
        // sub-range either way). Paren-leading-line-comment terms below stay independent.
        //
        // The window reaches the false branch's FIRST MEMBER, not just its start: a
        // union branch with an authored leading pipe starts at the `|`, and a block
        // glued after it (`: | /* c */ {…}`) is the `:` seam's hug question
        // (`build_conditional_branch_tail_doc`), which needs the `:` position to ask.
        let false_gate_end = match unwrap_parenthesized(self.view, false_type) {
            TSType::Union(u) => self
                .view
                .ty_list(u.types)
                .first()
                .map_or(false_type_start, |&t| self.view.ty(t).span().start),
            _ => false_type_start,
        };
        let (question_pos, colon_pos) =
            if self.has_comments_to_emit_between(extends_type_end, false_gate_end) {
                (
                    self.find_char_outside_comments(extends_type_end, true_type_start, b'?'),
                    self.find_char_outside_comments(true_type_end, false_type_start, b':'),
                )
            } else {
                (None, None)
            };

        // Check for comments that force breaking layout.
        // Line comments anywhere in the conditional force breaking (they end the line).
        // A multiline block between extends_type and ? forces breaking; a single-line
        // block there rides the flat path and trails the extends type.
        // Block comments between true_type and : are trailing (don't force breaking).
        // Also: leading line comments inside stripped parens around extends_type
        // (e.g., `a extends (// c\n  b)`, or the double-nested `((// c\n  b))`) —
        // these are relocated to trail extends_type and force breaking. The deep
        // predicate scans the whole stripped shell, not just the outer paren's own
        // gap, so a comment hiding one layer in still forces the break. A `//` inside a
        // BRANCH's shell needs no term of its own: the branch start is widened over a
        // claimed shell ([`Self::branch_claim_and_start`]), so the gap scans below see it.
        let extends_paren_has_leading_line_comment =
            self.stripped_paren_has_leading_line_comment(extends_type);
        // In the `?`/`:`→branch gaps, only a comment that HANGS its branch breaks the
        // layout: a line comment, or a multiline block the author broke after
        // (`comments_force_own_line_between` — the shared keyword→value gate). A glued
        // multiline block stays inline (`? /* …⏎… */ B`, the way prettier keeps it),
        // and a single-line block in any position rides the inline path, whose
        // branch-gap run preserves an authored break after the comment as a
        // collapsible line (`build_branch_comment_run`). Before `?`, any multiline
        // block still breaks (it trails the extends-type, a different gap).
        let has_breaking_comments_around_question = self
            .has_line_comments_between(extends_type_end, true_type_start)
            || match question_pos {
                Some(q) => {
                    self.has_multiline_block_comments_on_page_between(extends_type_end, q)
                        || self.comments_force_own_line_between(q + 1, true_type_start)
                }
                None => self.has_multiline_block_comments_on_page_between(
                    extends_type_end,
                    true_type_start,
                ),
            }
            || extends_paren_has_leading_line_comment;
        let colon_end = colon_pos.map_or(true_type_end, |c| c + 1);
        // `comments_force_own_line_between` also covers line comments (`!is_block`
        // hangs), so no separate line-comment scan is needed for this gap.
        let has_breaking_comments_after_colon =
            self.comments_force_own_line_between(colon_end, false_type_start);
        // Trailing line comments on true_type also force breaking (they end the line)
        let has_trailing_line_comment_on_true =
            colon_pos.is_some_and(|c| self.has_line_comments_between(true_type_end, c));

        let needs_breaking = has_breaking_comments_around_question
            || has_breaking_comments_after_colon
            || has_trailing_line_comment_on_true
            || self.nested_branch_shell_forces_break(true_type)
            || self.nested_branch_shell_forces_break(false_type)
            || routes.any();

        if needs_breaking {
            return self.build_conditional_type_doc_with_line_comments(c, routes, nesting);
        }

        // Branch docs, built lazily inside the arms: a union / intersection branch
        // rebuilds its doc from parts and never consults the one built here (see
        // `build_conditional_branch_tail_doc`).
        //
        // true_type: if it's a conditional (possibly wrapped in parens), don't wrap in group.
        // Add parens for readability only when flat (single-line), not when broken (multi-line).
        let true_type_doc = || {
            if let TSType::Conditional(inner) = unwrap_parenthesized(self.view, true_type) {
                // Nested conditional in true position:
                // - Flat: add parens for readability: `T extends A ? (T extends B ? C : D) : E`
                // - Broken: no parens (the line breaks provide clarity)
                let inner_doc = self.build_nested_conditional_branch_doc(
                    true_type,
                    inner,
                    ConditionalNesting::Consequent,
                );
                if d.will_break(inner_doc) {
                    // Inner doc forces breaking — use broken layout directly
                    inner_doc
                } else {
                    d.if_break(inner_doc, d.parens(inner_doc))
                }
            } else {
                self.build_type_doc(true_type)
            }
        };

        // No parens needed for nested conditionals in false position (right-associative),
        // so the false branch is the plain branch doc in both layouts.
        let false_type_doc =
            || self.build_conditional_branch_doc(false_type, ConditionalNesting::Alternate);

        // Comments trailing on extends_type (between extends_type and ?). The mirror
        // of `trailing_on_true` below: this path assembles the conditional from its
        // parts, so it must claim every gap on its own seam (`docs/comments.md`
        // hazard 1). Only single-line blocks reach here — anything that hangs a
        // branch took the breaking path above.
        let trailing_on_extends = if let Some(q) = question_pos {
            self.build_inline_comments_between_doc(extends_type_end, q)
        } else {
            d.empty()
        };

        // Comments trailing on true_type (between true_type and :)
        // These stay with the true branch, preserving user intent. Kept separate from
        // `trailing_on_extends` above rather than folded into a shared helper: the
        // expression printer's parallel pair differs (its `?` arm falls back to a
        // scan when no `?` is located), so a common helper would either drop that
        // fallback or grow a parameter for it. Each seam is canary-covered on its own.
        let trailing_on_true = if let Some(c) = colon_pos {
            self.build_inline_comments_between_doc(true_type_end, c)
        } else {
            d.empty()
        };
        let check_type = self.view.ty(c.check_type);

        // Build extends_type doc - unions need special handling to avoid trailing space
        // after "extends" when the union breaks (e.g., `T extends\n\t| A\n\t| B`)
        // Comments around `extends`: `check /* c1 */ extends /* c2 */ extends_type`
        let check_type_end = check_type.span().end;
        let extends_type_start = extends_type.span().start;
        let extends_kw_start = find_char_skipping_comments(
            self.source.as_bytes(),
            check_type_end as usize,
            extends_type_start as usize,
            b'e',
        );
        let extends_kw_start = extends_kw_start.map_or(check_type_end, |p| p as u32);
        let extends_kw_end = extends_kw_start + "extends".len() as u32;
        let comments_before_extends =
            self.build_comments_between(check_type_end, extends_kw_start, CommentSpacing::Leading);
        let extends_type_doc = self.build_conditional_type_extends_doc(c, extends_kw_end);

        // The claim wraps the whole ARM, not just the branch thunk: the union and
        // intersection arms of the tail rebuild the branch from parts and never call the
        // thunk, so a wrapper on it alone left those two printing the shell's own copy
        // beside the gap's — a double-print. The arm's own gap-run emitter reads ranges,
        // not the claim, so it is unaffected by sitting inside.
        let true_arm = self.with_claimed_shell_leading_run(true_claim, || {
            self.build_conditional_arm_doc(
                "?",
                true_type,
                true_type_doc,
                question_pos,
                true_type_start,
            )
        });
        let false_arm = self.with_claimed_shell_leading_run(false_claim, || {
            self.build_conditional_arm_doc(
                ":",
                false_type,
                false_type_doc,
                colon_pos,
                false_type_start,
            )
        });

        let test = d.concat(&[
            self.build_conditional_check_doc(check_type),
            comments_before_extends,
            d.text(" extends"),
            extends_type_doc,
            trailing_on_extends,
        ]);
        d.concat(&[
            self.place_conditional_test(nesting, test),
            d.indent(d.concat(&[d.line(), true_arm, trailing_on_true, d.line(), false_arm])),
        ])
    }

    /// Give a conditional type's TEST the geometry its slot takes ([`ConditionalNesting`]):
    /// the indent prettier's `printBranch` gives a nested conditional, plus the alternate's
    /// `align(2)` (`conditional/nested_test_long`). One seam for both layouts, around the
    /// whole test — check type, the comments before `extends`, the extends type and what
    /// trails it — since prettier's `printTernaryTest` carries all of those inside its
    /// `align`.
    ///
    /// The `?`/`:`→branch gap's comment run is the other half of the same geometry: it
    /// leads the nested conditional, so prettier prints it inside `printBranch`'s indent
    /// but outside the test's `align(2)`. [`Self::build_conditional_branch_tail_doc`]
    /// places it there, ahead of this doc.
    fn place_conditional_test(&self, nesting: ConditionalNesting, test: DocId) -> DocId {
        let d = self.d();
        match nesting {
            ConditionalNesting::Root => test,
            ConditionalNesting::Consequent => d.indent(test),
            ConditionalNesting::Alternate => d.indent(d.align(2, test)),
        }
    }

    /// The doc for a conditional branch that renders as a **nested conditional**
    /// ([`conditional_branch_is_nested`]), with its redundant paren shell's own interior
    /// comments claimed on this seam.
    ///
    /// The shell is ordinarily stripped — a nested conditional prints the clarity pair the
    /// *branch* decides on, not the one the author typed — so its two interior gaps have
    /// no other emitter, and everything written in them was DROPPED
    /// ([`comments.md`](../../../../docs/comments.md) hazard 4, head and tail variants at
    /// once): `? (/* c */ B extends C ? D : E)` lost the comment, `? (B extends C ? D : E
    /// /* c */)` lost it, and a `//` in either gap was lost with the code after it.
    ///
    /// The one shell that is NOT stripped ([`Self::nested_branch_shell_retains`]) hands
    /// both gaps back to its own emitter instead — this seam claims neither there.
    ///
    /// A shell the `?`/`:` gap CLAIMED whole ([`Self::branch_claim_and_start`], read back
    /// through [`Printer::shell_leading_run_claimed`] like every other branch) has no
    /// leading run left for this seam at all — the gap printed the blocks along with the
    /// `//`. What remains for this seam is a leading run with no `//` and no forced break,
    /// which the shell's own emitter lays out. The trailing gap is this seam's in every
    /// layout.
    fn build_nested_conditional_branch_doc(
        &self,
        branch: &TSType,
        inner: &TSConditionalType,
        nesting: ConditionalNesting,
    ) -> DocId {
        let d = self.d();
        let Some((leading, trailing)) =
            outermost_paren(branch).map(|shell| paren_shell_gaps(self.view, shell))
        else {
            return self.build_conditional_type_doc_in(inner, nesting);
        };
        if self.nested_branch_shell_retains(branch) {
            // The shell survives, so its own emitter owns BOTH gaps — this seam claims
            // neither.
            return self.build_type_doc(branch);
        }
        let mut parts: DocBuf = DocBuf::new();
        // `Stripped`: this branch's shell is gone (the retained one returned above), so
        // the run's layout is the branch gap's. A shell the gap claimed whole owes nothing.
        //
        // The run leads the nested conditional, so it takes the level the gap's own run
        // does ([`Self::build_conditional_branch_tail_doc`]): inside the indent the nested
        // test takes, outside its `align(2)`. At the parent's level an indentable block's
        // continuation lines landed one level short of where the reparse — the shell gone,
        // the comment in the gap — puts them, so the output took a second pass.
        if !self.shell_leading_run_claimed(branch.span().start, leading.end) {
            let mut run: DocBuf = DocBuf::new();
            self.push_paren_shell_leading_run(
                &mut run,
                leading.start,
                leading.end,
                ShellLeadingRun::Here,
                ShellPair::Stripped,
            );
            if !run.is_empty() {
                parts.push(self.d().indent(self.d().concat(&run)));
            }
        }
        parts.push(self.build_conditional_type_doc_in(inner, nesting));
        self.push_trailing_comments_in_range(&mut parts, trailing.start, trailing.end);
        d.concat(&parts)
    }

    /// Whether a nested-conditional branch's stripped shell holds a comment that cannot
    /// share its line — one the flat layout has no room for.
    ///
    /// The gate and the emitter must read the SAME region. A shell the `?`/`:` gap claims
    /// ([`Self::branch_claim_and_start`]) widens the branch start past its leading gap, so
    /// the `needs_breaking` scans read a `//` there themselves; this gate is the reading
    /// for the shells the claim declines — one RETAINED for its trailing `//`, whose run
    /// [`Self::build_nested_conditional_branch_doc`] hands back to the shell's own emitter,
    /// and a leading run the claim's own two tests pass over (an honored block-spelled
    /// directive glued to the `(` hangs the branch without being a `//` or a breaking block
    /// run) — landing a deferred comment in a FLAT branch, where it swallows the `: …`
    /// behind it, is what a missed reading costs.
    ///
    /// Only a nested-conditional branch asks: every other branch keeps its shell and routes
    /// through `build_parenthesized_type_unwrap_doc`, which answers retain-vs-defer itself.
    /// A **trailing block** stays inline (prettier keeps `? (A extends B ? C : D /* c */)`
    /// flat), so only the leading gap consults the wider own-line gate.
    fn nested_branch_shell_forces_break(&self, branch: &TSType) -> bool {
        let Some((leading, trailing)) =
            outermost_paren(branch).map(|shell| paren_shell_gaps(self.view, shell))
        else {
            return false;
        };
        conditional_branch_is_nested(self.view, branch)
            && (self.comments_force_own_line_between(leading.start, leading.end)
                || self.has_line_comments_between(trailing.start, trailing.end))
    }

    /// Whether a nested-conditional branch's redundant paren shell must be **retained**
    /// instead of stripped: it holds a trailing **line** comment and the enclosing
    /// conditional has no `:` left to flush that comment against
    /// ([`Printer::conditional_branch_colon_follows`]).
    ///
    /// The branch-position reading of the rule
    /// [`Printer::paren_shell_retains_for_trailing_run`] states for a shell in general —
    /// asked separately because that one folds in the *member* carve-out (`|`/`&`
    /// follows), which is never the question here. In the TRUE position the outer arm's
    /// own break ends the line right after the branch, so the deferred run flushes on the
    /// branch it was written on and the strip is lossless (prettier agrees, and
    /// `conditional/branch_paren_comment` case K pins it). In the FALSE position nothing
    /// but the statement tail follows: the same deferral carried the `//` past the `;`,
    /// where the reparse — the shell now gone — re-collapses the conditional onto one
    /// line, so the output was not a fixed point. The pair an arrow's return type keeps ahead
    /// of its `=>` is retained whatever the comment's kind.
    fn nested_branch_shell_retains(&self, branch: &TSType) -> bool {
        let Some((_, trailing)) =
            outermost_paren(branch).map(|shell| paren_shell_gaps(self.view, shell))
        else {
            return false;
        };
        if self.is_arrow_tail_shell(branch) {
            return true;
        }
        self.has_line_comments_between(trailing.start, trailing.end)
            && !self.conditional_branch_colon_follows(branch.span().end)
    }

    /// Build the conditional check-type doc. A redundant-paren-stripped union or
    /// intersection check uses the hanging layout Prettier applies via
    /// `printTernaryTest` + `shouldIndentUnionType`: a (non-hug) union breaks
    /// after the keyword and indents its leading-pipe members one level
    /// (`group(indent([softline, …]))`), while an intersection keeps its first
    /// member inline and wraps continuations one level
    /// (`intersection_hanging_with_indent`). Every other check keeps the inline
    /// `build_type_doc_maybe_parens` form (which still parenthesizes
    /// function/constructor/nested-conditional checks). Redundant comment-free
    /// parens are stripped via the shared `unwrap_redundant_parens`.
    fn build_conditional_check_doc(&self, check: &TSType) -> DocId {
        let d = self.d();
        match self.unwrap_redundant_parens(check) {
            // `union_prints_hugged`, not the bare syntactic `union_hug_shape`: a comment
            // that makes the printer expand the members must make this gate hang too, or
            // `extends` keeps its operand glued while they explode below it.
            TSType::Union(u) if !self.union_prints_hugged(u) => {
                let union_doc = self.build_union_type_doc(u);
                d.group(d.indent(d.concat(&[d.softline(), union_doc])))
            }
            TSType::Intersection(i) => self.intersection_hanging_with_indent(i),
            _ => self
                .build_type_doc_maybe_bare_parens(check, type_needs_parens_for_conditional_check),
        }
    }

    /// Assemble one conditional arm in the non-breaking layout: `?`/`:`, any block
    /// comments between the operator and the branch (the only comment kind that
    /// reaches this path — they trail the operator, `? /* c */ …`), then the
    /// branch tail. The comments form a branch-gap run
    /// (`build_branch_comment_run`): a glued comment keeps its branch on the
    /// line, an authored break after a comment becomes a collapsible line that
    /// holds while the conditional is broken.
    fn build_conditional_arm_doc(
        &self,
        op: &'static str,
        branch_type: &TSType,
        branch_doc: impl FnOnce() -> DocId,
        op_pos: Option<u32>,
        branch_start: u32,
    ) -> DocId {
        let d = self.d();
        let tail = match op_pos {
            Some(p) => {
                self.build_conditional_arm_tail_doc(branch_type, branch_doc, p + 1, branch_start)
            }
            None => self.build_conditional_branch_tail_doc(
                branch_type,
                branch_doc,
                ConditionalBranchPlacement::INLINE,
                None,
                None,
            ),
        };
        d.concat(&[d.text(op), tail])
    }

    /// The arm's tail past its operator: the operator→branch gap's block run
    /// ([`Self::build_branch_comment_run`]) and the branch, the gap handed to the tail so
    /// a union branch answers from the seam ([`Self::build_conditional_branch_tail_doc`]).
    ///
    /// Shared by the non-breaking layout ([`Self::build_conditional_arm_doc`]) and the
    /// breaking one, for a gap that holds no hanging comment: the breaking layout's own
    /// gap emitter (`push_conditional_branch_gap_run`) knows only a space or a
    /// forced new line, so through it a glued multi-line block hung the union below it,
    /// a block glued to the operator with the author's break after it compacted, and a
    /// block ahead of a non-hug union — never handed in — printed AHEAD of the pipe the
    /// broken union synthesizes (`/* c */ | A`), three answers the width-broken layout
    /// and prettier give the other way for the identical branch
    /// (`conditional/branch_union_gap_block_comment_breaking_layout`).
    fn build_conditional_arm_tail_doc(
        &self,
        branch_type: &TSType,
        branch_doc: impl FnOnce() -> DocId,
        op_end: u32,
        branch_start: u32,
    ) -> DocId {
        let d = self.d();
        // Every branch nests its run inside an indent with a bare `line` — the branch's
        // structural indent, or for a nested conditional the indent its test takes (the
        // Conditional arm of the tail).
        let run = self.build_branch_comment_run(op_end, branch_start, d.line());
        self.build_conditional_branch_tail_doc(
            branch_type,
            branch_doc,
            ConditionalBranchPlacement::INLINE,
            run,
            Some(op_end),
        )
    }

    /// The branch tail of a conditional arm: the separator after `?`/`:` (and
    /// any comments already emitted by the caller) plus the branch itself.
    /// Matches Prettier's `printBranch` = `indent(print(branch))` layered over
    /// the arm `indent`:
    /// - A **union** branch puts its leading-pipe members ONE level past the
    ///   operator, with the first member glued to `? `/`: ` — Prettier 3.9's
    ///   "remove extra indention for union type in conditional type" (#18827):
    ///   `shouldIndentUnionType` is false for a conditional branch, so
    ///   `printUnionType` returns the bare `printed = group(members)` and only the
    ///   `printBranch` indent applies (pre-3.9 added a second `indent([line, …])`,
    ///   dropping the operator onto its own line with members two levels in).
    /// - An **intersection** branch keeps its first member on the operator's line
    ///   with continuations two levels in (unchanged).
    /// - Every other branch stays inline after the separator.
    ///
    /// `placement` is the breaking layout's gap answer
    /// ([`ConditionalBranchPlacement`], from
    /// [`Self::push_conditional_branch_gap_run`]): `on_own_line` starts the branch on a
    /// fresh line one level in (the first union member then taking its leading `| `), and
    /// `blank_before` keeps the author's blank line above it. The non-breaking arm tail
    /// passes [`ConditionalBranchPlacement::INLINE`], whose branch follows the operator's
    /// space.
    ///
    /// `run` is the operator's branch-gap comment run (inline layout only —
    /// mutually exclusive with `placement.on_own_line`), separators included; it rides
    /// inside the branch's structural indent so a comment's collapsible break
    /// lands the branch one level past the operator, except for a
    /// nested-conditional branch, which levels itself (the run's own
    /// `indent(line)` separator shifts only its first line).
    ///
    /// `branch_doc` is a THUNK because the union and intersection arms rebuild the
    /// branch from parts and never consult it — building eagerly left a dead subtree in
    /// the arena for every such branch (build-once-reuse).
    ///
    /// `gap_start` is the operator's end — the `?`/`:`→branch gap is this seam's, and a
    /// union branch routes through `build_union_value_doc` on it: a block run glued to
    /// the first member is handed into the union, declining its hug and landing after
    /// the pipe (`: | /* c */ {…}⏎| null`, `union_hug_gap_block_comment_keyword`), and
    /// `run` (which then holds the same comments) is dropped so exactly one of the two
    /// prints it. `None` in the breaking layout, whose caller emits the gap itself ahead
    /// of the tail, so the union there answers from its own span.
    fn build_conditional_branch_tail_doc(
        &self,
        branch_type: &TSType,
        branch_doc: impl FnOnce() -> DocId,
        placement: ConditionalBranchPlacement,
        run: Option<DocId>,
        gap_start: Option<u32>,
    ) -> DocId {
        let d = self.d();
        debug_assert!(
            !(placement.on_own_line && run.is_some()),
            "the breaking layout emits its own comments"
        );
        // An author blank between the run and the branch survives above it, exactly as at
        // the ternary's own gaps (`Printer::push_ternary_branch_value`): the `literalline`
        // ends the run's line with no indent, and the own-line break below it then leaves
        // that line empty.
        let blank_lead = |own_line: DocId| {
            if placement.blank_before {
                d.concat(&[d.literalline(), own_line])
            } else {
                own_line
            }
        };
        // Union and intersection branches share one hang: the inner doc sits one
        // level past the operator (`indent`) — on a fresh line when the gap's run hangs it
        // (`placement.on_own_line`, first union member then taking its leading `| `), or
        // glued after the operator's space.
        let hang = |inner: DocId, run: Option<DocId>| {
            if placement.on_own_line {
                blank_lead(d.indent_hardline(inner))
            } else {
                d.concat(&[d.text(" "), d.indent(self.prepend_opt(run, inner))])
            }
        };
        // Every other branch: an own-line placement puts it one level in via literal tab
        // text (not `d.indent`, which would shift nested content too), otherwise it follows
        // the operator's space. `structural_indent` is Prettier's `printBranch` =
        // `indent(print(branch))` under useTabs — every non-conditional branch (tuple,
        // mapped, object, function/constructor type, …) sits one level past the operator.
        let plain = |branch_doc: DocId, structural_indent: bool, run: Option<DocId>| {
            if placement.on_own_line {
                blank_lead(d.concat(&[d.hardline(), d.text(INDENT), branch_doc]))
            } else {
                let tail = self.prepend_opt(run, branch_doc);
                d.concat(&[
                    d.text(" "),
                    if structural_indent {
                        d.indent(tail)
                    } else {
                        tail
                    },
                ])
            }
        };
        // A nested conditional branch is the one that declines that structural indent: it
        // is already leveled by its OWN always-on `indent(parts)` (the `d.indent` at the
        // tail of `build_conditional_type_doc_inner`). This mirrors Prettier's
        // `forceNoIndent`: a conditional in true/false position drops its own
        // `indent(parts)` (`forceNoIndent ? parts : indent(parts)`) precisely so the outer
        // `printBranch` indent lands it one level in — tsv reaches the same
        // one-level-per-nesting result from the other side (parts always indented, branch
        // never), so adding an indent here would double it. Guarded by
        // `conditional/branch_nested_chain`.
        //
        // Asked ahead of the match, and through the comment-BLIND
        // [`conditional_branch_is_nested`], because the answer is the branch closure's
        // too: `unwrap_redundant_parens` stops at a shell holding comments, so a comment
        // there dropped the branch into the generic arm and double-indented it while the
        // closure went on building the bare nested conditional.
        //
        // Its operator→branch run is the exception to declining: the run leads the nested
        // conditional, so prettier prints it inside `printBranch`'s indent — one level past
        // the operator, where an indentable block's continuation lines and the run's
        // collapsible break land — and outside the test's `align(2)`
        // ([`Self::place_conditional_test`]). Indenting the run alone gives it that level
        // without shifting the nested conditional's own `?`/`:` lines.
        if conditional_branch_is_nested(self.view, branch_type) {
            return plain(branch_doc(), false, run.map(|run| d.indent(run)));
        }
        match self.unwrap_redundant_parens(branch_type) {
            // The seam's glue answer (or, with no gap on hand, `union_prints_hugged`),
            // not the bare syntactic `union_hug_shape` — see
            // `build_conditional_check_doc`; here a bare ask left the members one indent
            // level short of prettier's. A hugging union is the plain arm's: the branch
            // doc IS the hugged union, glued after the operator.
            TSType::Union(u) => match gap_start {
                Some(gap_start) if !self.union_seam_hugs(gap_start, u) => {
                    // `build_union_value_doc` already returns `group(members)` (the bare
                    // `printed`); the branch supplies only one `indent`, so the member
                    // group breaks its continuations one level past the operator. A
                    // handed run is the union's to print (hazard 3).
                    let UnionValueDoc {
                        doc, run_handed, ..
                    } = self.build_union_value_doc(gap_start, u);
                    hang(doc, if run_handed { None } else { run })
                }
                None if !self.union_prints_hugged(u) => hang(self.build_union_type_doc(u), run),
                _ => plain(branch_doc(), true, run),
            },
            TSType::Intersection(i) => hang(self.intersection_hanging_with_indent(i), run),
            _ => plain(branch_doc(), true, run),
        }
    }

    /// The extends-type shell's leading line-comment run, when relocating it to trail the
    /// extends-type is LICENSED — `None` where it is not, leaving the mixed/trailing hang
    /// to keep the run in place.
    ///
    /// The licence is losslessness, and it holds exactly while the destination line ends
    /// up holding **one** `//`. Two runs land on that line and the count is their sum:
    ///
    /// - the shell's own run — more than one comment in it welds on arrival
    ///   (`T extends (// c1⏎// c2⏎U)`);
    /// - the extends-type→`?` gap's **same-line** prefix, which trails the extends-type
    ///   (`T extends (// c1⏎U) // c2`). Only the same-line prefix: an own-line comment
    ///   there keeps its own line above the `?`
    ///   ([`Printer::build_own_line_preserving_run`], the seam that splits this very gap),
    ///   so it can never share the destination — reading the whole gap declined a
    ///   relocation both formatters perform losslessly.
    ///
    /// The TRUE branch's own shell run is never a contributor: glued or own-line, it is the
    /// `?`→branch gap's and stays there ([`Self::branch_claim_and_start`]), so
    /// `T extends (// c1⏎U) ? (// c2⏎V) : W` relocates `// c1` alone.
    ///
    /// The cheap `matches!` + line-comment scan fail-fast
    /// ([`Printer::stripped_paren_hang_has_breaking_leading_run`]) gates the collector, so
    /// a comment-free conditional — the overwhelming case — allocates nothing here; the
    /// collector's own emptiness is the `len` test's.
    fn extends_relocatable_run(&self, c: &TSConditionalType) -> Option<CommentVec<'_>> {
        if !self.stripped_paren_hang_has_breaking_leading_run(self.view.ty(c.extends_type)) {
            return None;
        }
        let run = self.stripped_paren_leading_line_comments(self.view.ty(c.extends_type));
        if run.len() != 1 {
            return None;
        }
        let extends_end = self.view.ty(c.extends_type).span().end;
        let gap_welds = self
            .comments_to_emit_between(extends_end, self.view.ty(c.true_type).span().start)
            .any(|cm| !cm.is_block && self.is_same_line(extends_end, cm.span.start));
        (!gap_welds).then_some(run)
    }

    /// Build the extends clause doc for a conditional type, including comments
    /// between the `extends` keyword and the extends_type.
    /// Comments before `extends` are handled by the caller.
    /// `extends_kw_end` is the position after the `extends` keyword (caller already found it).
    fn build_conditional_type_extends_doc(
        &self,
        c: &TSConditionalType,
        extends_kw_end: u32,
    ) -> DocId {
        let d = self.d();
        // A transparent one-member composite is its member here, the `|` dropped and its
        // head gap folded into the `extends`→type gap ([`Printer::transparent_value`]).
        let extends_type = self.transparent_value(self.view.ty(c.extends_type));
        let extends_type_start = extends_type.span().start;

        // A comment that can't share the `extends` line — a line comment or a
        // multiline block — stays with `extends`, the extends-type hanging on the next
        // line indented one level (the shared keyword→value layout), forcing the
        // conditional to break. A single-line block comment (own-line, trailing, or
        // glued) collapses inline (`extends /* c */ Y`, the fall-through below);
        // prettier relocates the collapsed comment before `extends`. See
        // check_extends_line_comment / extends_own_line_block_comment.
        //
        // The second disjunct is the run the author GLUED — a multi-line block ahead of a
        // single-line one — and then BROKE AFTER
        // ([`Printer::broke_after_run_holds_multiline_block`]): the multi-line body cannot
        // print flat, so the run's break is forced whichever comment carries it, and
        // `comments_force_own_line_between`, which reads each comment against its own
        // neighbour, answers no. The shelled spelling of that run is CLAIMED by this gap
        // (the leading-edge seam), so a gate that declined it printed the hang on pass 1
        // and welded the type back onto the `*/` line on pass 2 — an F1 break. Both
        // spellings ask here, so both land on the hang. Only that half: an isolated
        // own-line block stays collapsed (`extends⏎/* c */⏎Y` → `extends /* c */ Y`), at
        // the bare and shelled authorings alike.
        if self.comments_force_own_line_between(extends_kw_end, extends_type_start)
            || self.broke_after_run_holds_multiline_block(extends_kw_end, extends_type_start)
        {
            // An alone-on-line format-ignore directive in the `extends`→type gap
            // freezes a non-composite extends type verbatim (`single_child_frozen`;
            // a union/intersection extends type declines and freezes via its own
            // leading-run walk). This emitter already keeps the directive own-line
            // (a keyword-trailing placement is inert, so the relocated form would
            // lose the freeze on the second pass). The required-paren rule matches
            // the unfrozen arm (`type_needs_parens_for_conditional_extends`); the
            // head builder carries the multi-line must-break.
            let value_doc = if self.single_child_frozen(extends_kw_end, extends_type) {
                self.build_frozen_head_doc(extends_type, type_needs_parens_for_conditional_extends)
            } else {
                self.build_type_doc_maybe_parens(
                    extends_type,
                    type_needs_parens_for_conditional_extends,
                )
            };
            let mut parts = smallvec![];
            self.append_keyword_value_line_comments(
                &mut parts,
                extends_kw_end,
                extends_type_start,
                value_doc,
            );
            return d.concat(&parts);
        }

        // An alone-on-line directive inside a redundant paren SHELL around the extends
        // type is the shell's own interior seam ([`Printer::paren_interior_routed_inner`]),
        // invisible to the `single_child_frozen` gate above (whose window ends at the
        // shell's own span start). The shell strips, the directive keeps the line the
        // author gave it through the very emitter the bare authoring takes — its window
        // widened to the paren-stripped inner — and the inner is the freeze target, so the
        // shelled and paren-free spellings converge on one form. The relocation below would
        // instead trail the directive on the inner, a placement that is inert under the
        // floor and loses the freeze on the second pass.
        if let Some(inner) = self.paren_interior_routed_inner(extends_type) {
            let value_doc = self.build_routed_inner_doc(
                extends_type,
                inner,
                RoutedScope::TransparentParens(type_needs_parens_for_conditional_extends),
            );
            let mut parts: DocBuf = smallvec![];
            self.append_keyword_value_line_comments(
                &mut parts,
                extends_kw_end,
                inner.span().start,
                value_doc,
            );
            return d.concat(&parts);
        }

        // Comments between `extends` keyword and extends_type
        let comments_after_extends = self.build_comments_between(
            extends_kw_end,
            extends_type_start,
            CommentSpacing::Trailing,
        );

        // Special case: parenthesized extends_type with a **pure** leading line-comment
        // run inside the parens (`extends (// c\n  b)`, or the double-nested
        // `((// c\n  b))`). Strip EVERY redundant layer, build the fully-unwrapped
        // inner type, and append the line comment(s) as trailing on it — matching
        // prettier's relocation. The deep window catches a comment hiding one layer
        // in, which the shallow paren-own-gap window missed (non-idempotent). This
        // pure-line trail-on-inner is the conditional-extends' own canonical, pinned by
        // the non-divergence `extends_paren_leading_line_comment`; a mixed/trailing shell
        // declines it (below).
        //
        // ⚠️ It applies only where the destination line ends up holding exactly ONE `//`
        // ([`Self::extends_relocatable_run`]). The relocation's whole argument is that
        // trailing the run on the extends-type is lossless, and that stops being true as
        // soon as two line comments share the destination: they render back to back and
        // the second `//` becomes text of the first — one comment where the author wrote
        // two, irreversibly, the merged form being a fixed point in both formatters.
        // Prettier welds in every such authoring; tsv keeps the shell instead, via the
        // mixed/trailing hang below, where every comment stays distinct and on its own
        // line. A licence stops where its argument stops.
        if let Some(relocated_run) = self.extends_relocatable_run(c) {
            let inner = unwrap_parenthesized(self.view, extends_type);
            let mut parts: DocBuf = smallvec![d.text(" "), comments_after_extends];
            // The strip sheds only the REDUNDANT layers: a required pair is re-added, on
            // the same rule the unfrozen arm below and the general extends path use. A
            // bare `build_type_doc` here shed them all, and for a **conditional** inner
            // that is not a layout difference but invalid output — `W extends (// c⏎X
            // extends Y ? Z : A1) ? B1 : C1` printed `W extends X extends Y ? Z : A1 // c
            // ⏎? B1 : C1`, which the canonical parser REJECTS (the `?` rebinds). The
            // prefix-operator hang seam already recomputes its own `needs_parens` on the
            // unwrapped operand for exactly this reason; this was its lagging twin.
            parts.push(
                self.build_type_doc_maybe_parens(inner, type_needs_parens_for_conditional_extends),
            );
            for comment in &relocated_run {
                parts.push(self.build_trailing_line_comment_doc(comment));
            }
            return d.concat(&parts);
        }

        // A MIXED (`(/* b */ // c\n B)`) or TRAILING (`(// c\n B /* t */)`) paren shell
        // carries a leading line comment alongside a leading block and/or a trailing
        // comment, so it declines the narrow trail-on-inner above — trailing a leading
        // block would move it from leading to trailing, and the trailing case would
        // reorder (a `//` must end its line). Instead it HANGS the unwrapped inner at the
        // same fixed point the bare (paren-free) authoring settles on — the shared
        // keyword→value seam (mirroring the prefix-operator site). `value_hang_start !=`
        // the shell start means the wide seam stripped it; pure-line already returned
        // above, so only mixed/trailing reach here.
        //
        // The hang gate is the keyword→value one, both halves: a comment that forces its own
        // line, OR a block run the author BROKE AFTER holding a multi-line block
        // ([`Printer::broke_after_run_holds_multiline_block`] — the half of the function the
        // shell's ownership claim reads that this gap does not already answer; the other
        // half, an isolated own-line block, this gap deliberately COLLAPSES, at both
        // authorings alike). Asking only the first left the run the author GLUED — a multi-line block
        // ahead of a single-line one, broken after that — to the flat arms below while the
        // claim still took it, so pass 1 printed the shell's soft `line` at the enclosing
        // group's own indent and pass 2, reading the bare bytes, welded the type back onto
        // the `*/` line: the F1 shape docs/comments.md names.
        let hang = self.keyword_value_stripped_paren_hang(extends_type);
        let (value_hang_start, value_hang_type) = (hang.value_start, hang.value_type);
        if value_hang_start != extends_type_start
            && (self.comments_force_own_line_between(extends_kw_end, value_hang_start)
                || self.broke_after_run_holds_multiline_block(extends_kw_end, value_hang_start))
        {
            // A re-added extends-type paren carries the conditional check/extends indent
            // depth (`build_type_doc_maybe_parens`), matching this builder's other arms —
            // not the prefix operator's bare `d.parens`. Type position, so a trailing block
            // lifted from the shell trails the inner inline.
            let value_doc = self.with_stripped_shell_value(
                hang.claimed_shell,
                extends_type,
                value_hang_type,
                TrailingBlock::Inline,
                || {
                    self.build_type_doc_maybe_parens(
                        value_hang_type,
                        type_needs_parens_for_conditional_extends,
                    )
                },
            );
            let mut parts: DocBuf = smallvec![];
            self.append_keyword_value_line_comments(
                &mut parts,
                extends_kw_end,
                value_hang_start,
                value_doc,
            );
            return d.concat(&parts);
        }

        // A redundant, comment-free paren LAYER around the union is stripped by
        // `build_type_doc` anyway, so the bare and layered authorings must reach this arm
        // alike — [`Printer::unwrap_redundant_parens`] is the same strip the `=>` return
        // site applies for the same reason. Matching `extends_type` directly sent the
        // layered form (`extends ((⏎// c⏎C) | D)`) to the general arm below, where the
        // union rendered flush after `extends ` with no break and no indent: one program,
        // two fixed points, and the one an author is most likely to write is the one that
        // lost the layout.
        if let TSType::Union(union) = self.unwrap_redundant_parens(extends_type) {
            if union.types.is_empty() {
                d.text(" ")
            } else {
                // Extends-type union: `shouldIndentUnionType` is true (extendsType
                // is not in the false list), so Prettier wraps the bare
                // `printed = group(members)` in `group(indent([softline, printed]))`
                // — break after `extends` onto an indented continuation line where
                // the member group re-fits before exploding to leading-pipe members
                // (Prettier 3.9 #18827). `build_union_value_doc` supplies the inner
                // `group(members)` (with the per-member offset and member-paren rules
                // the old hand-rolled loop lacked); the `softline` after the `text(" ")`
                // keeps a single space when flat (the loop double-spaced `extends  A`).
                //
                // The `extends`→union gap is this seam's (`build_union_value_doc`): a
                // hugging union keeps `extends {` glued and the member owns its
                // expansion, exactly as a hugging union does at every other operator; a
                // block run in the gap rides INSIDE the hang — glued to the first member
                // it is handed into the union (declining the hug, `| /* c */ {` once the
                // member overflows), otherwise it leads the union through the value-gap
                // emitter, own-line when the hang breaks. Emitted ahead of the `softline`
                // instead, a run the author glued to the member came back glued to
                // `extends` with the union below it, a spelling this seam then read
                // differently (`union_hug_gap_block_comment_keyword`).
                let UnionValueDoc {
                    doc: union_doc,
                    run_handed,
                    hugged,
                } = self.build_union_value_doc(extends_kw_end, union);
                if hugged {
                    d.concat(&[d.text(" "), union_doc])
                } else {
                    let hung = if run_handed {
                        union_doc
                    } else {
                        self.prepend_rhs_comments(union_doc, extends_kw_end, union.span.start)
                    };
                    d.concat(&[
                        d.text(" "),
                        d.group(d.indent(d.concat(&[d.softline(), hung]))),
                    ])
                }
            }
        } else {
            d.concat(&[
                d.text(" "),
                comments_after_extends,
                self.build_type_doc_maybe_parens(
                    extends_type,
                    type_needs_parens_for_conditional_extends,
                ),
            ])
        }
    }

    /// Emit one branch of the breaking layout past its `?` / `:` — the operator→branch gap
    /// (`gap_start` to `branch_start`, the branch's leading-edge-widened start) and the
    /// branch, under the branch's shell `claim` — into `parts`.
    ///
    /// A gap holding a hanging comment (a `//`, a multi-line block the author broke after)
    /// takes this layout's own emitter ([`Self::push_conditional_branch_gap_run`])
    /// and drops the branch to a fresh line; any other gap is the arm's, answered exactly
    /// as the non-breaking layout answers it ([`Self::build_conditional_arm_tail_doc`]).
    ///
    /// The claim wraps the whole TAIL, not just the branch thunk: the union and
    /// intersection arms rebuild the branch from parts and never call it, so a wrapper on
    /// the thunk alone left those two arms printing the shell's own copy beside the gap's
    /// — a double-print. The `?` and `:` branches share this so they cannot drift.
    fn push_breaking_conditional_branch(
        &self,
        parts: &mut DocBuf,
        gap_start: u32,
        branch_type: &TSType,
        branch_start: u32,
        claim: Option<Span>,
        nesting: ConditionalNesting,
    ) {
        let branch_doc = || self.build_conditional_branch_doc(branch_type, nesting);
        if self.comments_force_own_line_between(gap_start, branch_start) {
            let placement = self.push_conditional_branch_gap_run(parts, gap_start, branch_start);
            parts.push(self.with_claimed_shell_leading_run(claim, || {
                self.build_conditional_branch_tail_doc(
                    branch_type,
                    branch_doc,
                    placement,
                    None,
                    None,
                )
            }));
        } else {
            parts.push(self.with_claimed_shell_leading_run(claim, || {
                self.build_conditional_arm_tail_doc(
                    branch_type,
                    branch_doc,
                    gap_start,
                    branch_start,
                )
            }));
        }
    }

    /// Build conditional type doc when comments force a breaking layout.
    /// This handles: line comments, multiline block comments, and comments
    /// before `?` or `:` operators.
    fn build_conditional_type_doc_with_line_comments(
        &self,
        c: &TSConditionalType,
        routes: BranchRoutes<'_>,
        nesting: ConditionalNesting,
    ) -> DocId {
        let d = self.d();
        let extends_type = self.view.ty(c.extends_type);

        let extends_type_end = extends_type.span().end;
        let true_type = self.view.ty(c.true_type);
        let true_type_end = true_type.span().end;

        // An alone-on-line format-ignore directive in a branch gap (previous node's
        // span end → branch span start, the `?`/`:` inside the window) ROUTES that
        // branch's emission own-line and freezes the branch child verbatim. The
        // default emitters below trail-relocate every pre-operator comment onto the
        // extends/true line — an inert placement that would lose the freeze on the
        // second pass.
        //
        // The branch freezes WHOLE even when the child is a union or intersection —
        // the one head where composite-transparency (`single_child_frozen`, which
        // declines so the member rules apply instead) would be wrong. Those rules
        // only reach a directive the composite's OWN leading run finds, and that run
        // crosses whitespace and the transparent `|` / `&` / `(` alone: the interposing
        // `?` / `:` token stops it. Declining here would freeze nothing at all.
        //
        // So route and freeze coincide — the caller's gate already answered the gap
        // question for this exact window, and no freeze-TARGET arm is left to ask, so
        // `true_route` / `false_route` ARE the freeze verdicts.
        let BranchRoutes {
            true_route,
            false_route,
        } = routes;

        // The branch starts widen over a leading-edge shell's run exactly as in the flat
        // builder above, and for the same reason: every window here is bounded off them,
        // and the branch doc declines the shell's own copy of what they now cover. A
        // ROUTED branch takes neither — it is the verbatim slice, which already carries
        // the shell (see the ⚠️ on `Printer::leading_edge_claim_and_start`).
        let (true_claim, true_type_start) = self.branch_claim_and_start(true_route, true_type);
        let false_type = self.view.ty(c.false_type);
        let (false_claim, false_type_start) = self.branch_claim_and_start(false_route, false_type);
        let check_type = self.view.ty(c.check_type);

        // Find `extends` keyword position (reused for both extends_type_doc and comments_before_extends)
        let check_type_end = check_type.span().end;
        let extends_type_start = extends_type.span().start;
        let extends_kw_start = find_char_skipping_comments(
            self.source.as_bytes(),
            check_type_end as usize,
            extends_type_start as usize,
            b'e',
        )
        .map_or(check_type_end, |p| p as u32);
        let extends_kw_end = extends_kw_start + "extends".len() as u32;

        let extends_type_doc = self.build_conditional_type_extends_doc(c, extends_kw_end);

        let mut q_parts = DocBuf::new();

        // What trails the extends-type on its own line — the `?` gap's same-line run,
        // `empty()` when there is none.
        let trailing_on_extends_doc = if true_route.routed() {
            let (trailing, branch) = self.build_routed_conditional_branch(
                extends_type_end,
                true_type_start,
                "?",
                self.build_routed_branch_doc(true_route, true_type),
            );
            q_parts.push(branch);
            trailing
        } else {
            // Split comments around the `?` token by position so trailing line
            // comments on extends_type (e.g., `b // comment\n? c`) stay on
            // extends_type's line rather than being relocated past `?`.
            let q_pos = self.find_char_outside_comments(extends_type_end, true_type_start, b'?');
            let (before_q_end, after_q_start) = match q_pos {
                Some(q) => (q, q + 1),
                None => (true_type_start, extends_type_end),
            };

            // Comments BEFORE the `?` token, split by where the author put them: one on
            // the extends-type's line trails it, one on its own line keeps that line,
            // above the `?`. `build_own_line_preserving_run` is the seam for exactly this
            // question — what follows the run in the OUTPUT is the `?` operator, not the
            // node the comments lead — and it is what the value-level conditional already
            // does for the identical authoring.
            //
            // Emitting the whole gap as trailing (what this replaced) pulled an own-line
            // run up onto the extends-type's line, where the second `//` became text of
            // the first (`B extends C // c1 // c2`) and a comment was lost.
            let (extends_trailing, own_line_before_q) =
                self.build_own_line_preserving_run(extends_type_end, before_q_end);

            // Own-line comments sit above the `?`, at the branch indent.
            q_parts.extend(own_line_before_q);

            // ? on new line
            q_parts.push(d.hardline());
            q_parts.push(d.text("?"));

            // Comments AFTER the `?` token — emit between `?` and the true branch.
            self.push_breaking_conditional_branch(
                &mut q_parts,
                after_q_start,
                true_type,
                true_type_start,
                true_claim,
                ConditionalNesting::Consequent,
            );
            extends_trailing
        };

        if false_route.routed() {
            // The `:` branch mirrors the routed `?` emission, except that its
            // same-line comments trail the TRUE branch's line — already inside
            // `q_parts` — instead of a separate buffer.
            let (trailing, branch) = self.build_routed_conditional_branch(
                true_type_end,
                false_type_start,
                ":",
                self.build_routed_branch_doc(false_route, false_type),
            );
            q_parts.push(trailing);
            q_parts.push(branch);
        } else {
            // Comments trailing on true_type (between true_type and :) — preserve position.
            // Split the same way as the `?` gap above — a comment on the true-branch's
            // line trails it, an own-line one keeps its line above the `:`. The two arms
            // ask one question through one seam, so they cannot drift.
            let colon = self.find_char_outside_comments(true_type_end, false_type_start, b':');
            if let Some(c_pos) = colon {
                let (true_trailing, own_line_before_colon) =
                    self.build_own_line_preserving_run(true_type_end, c_pos);
                q_parts.push(true_trailing);
                q_parts.extend(own_line_before_colon);
            }

            // : on new line
            q_parts.push(d.hardline());
            q_parts.push(d.text(":"));

            // Comments after : only (between : and false_type) — the `?` gap's split.
            let colon_end = colon.map_or(true_type_end, |c| c + 1);
            self.push_breaking_conditional_branch(
                &mut q_parts,
                colon_end,
                false_type,
                false_type_start,
                false_claim,
                ConditionalNesting::Alternate,
            );
        }

        // Comments between check_type and `extends` keyword (reuses extends_kw_start from above)
        let comments_before_extends =
            self.build_comments_between(check_type_end, extends_kw_start, CommentSpacing::Leading);

        let test = d.concat(&[
            self.build_conditional_check_doc(check_type),
            comments_before_extends,
            d.text(" extends"),
            extends_type_doc,
            trailing_on_extends_doc,
        ]);
        d.concat(&[
            self.place_conditional_test(nesting, test),
            d.indent(d.concat(&q_parts)),
        ])
    }

    /// The ordinarily-built doc for a conditional branch — the `?` and `:` arms of the
    /// breaking layout and the flat layout's false branch (its true branch adds the
    /// clarity pair around a nested conditional and so builds the inner itself). A shell
    /// the `?`/`:` gap CLAIMED ([`Self::branch_claim_and_start`]) is read back by the
    /// branch's own builder — [`Self::build_nested_conditional_branch_doc`] and
    /// `build_parenthesized_type_unwrap_doc` alike ask `shell_leading_run_claimed`.
    ///
    /// Built lazily by [`Self::build_conditional_branch_tail_doc`], whose union /
    /// intersection arms rebuild the branch from parts and would discard it.
    fn build_conditional_branch_doc(&self, branch: &TSType, nesting: ConditionalNesting) -> DocId {
        // The nested-conditional question comes FIRST, and unconditionally: routing a
        // branch through the grouped `build_type_doc` instead gave the nested
        // conditional a group of its own, so it printed FLAT inside an already-broken
        // parent where prettier breaks it with the parent.
        if let TSType::Conditional(inner) = unwrap_parenthesized(self.view, branch) {
            self.build_nested_conditional_branch_doc(branch, inner, nesting)
        } else {
            self.build_type_doc(branch)
        }
    }

    /// The routed branch-gap emission shared by the `?` and `:` arms of
    /// [`Self::build_conditional_type_doc_with_line_comments`], for a gap holding an
    /// alone-on-line format-ignore directive: own-line-preserving
    /// ([`Self::build_own_line_preserving_run`]), so the placement that earned the
    /// freeze survives.
    ///
    /// Returns `(trailing, branch)` — the caller places them, since the two arms differ
    /// only in where a same-line comment goes (the `?` arm's trails the extends line, a
    /// separate buffer; the `:` arm's trails the true branch, already inside `q_parts`).
    /// Every own-line comment (the directive among them) sits ABOVE the operator's
    /// line, and the branch follows the operator on that line. The whole gap
    /// `[gap_start, branch_start)` is claimed here, both sides of the operator, so no
    /// comment is emitted twice (print-once).
    ///
    /// `branch_doc` is the frozen verbatim slice — a routed branch always freezes — so
    /// the branch tail is spelled out here rather than taken from
    /// [`Self::build_conditional_branch_tail_doc`], whose union / intersection arms
    /// rebuild their doc from parts and would discard it. The shape is that function's
    /// `_` arm: a space, then the branch one level past the operator (an `indent` a
    /// verbatim span carries no doc lines to consume, kept so the two read alike).
    fn build_routed_conditional_branch(
        &self,
        gap_start: u32,
        branch_start: u32,
        operator: &'static str,
        branch_doc: DocId,
    ) -> (DocId, DocId) {
        let d = self.d();
        let (trailing, mut parts) = self.build_own_line_preserving_run(gap_start, branch_start);
        parts.push(d.hardline());
        parts.push(d.text(operator));
        parts.push(d.text(" "));
        parts.push(d.indent(branch_doc));
        (trailing, d.concat(&parts))
    }

    //
    // Mapped Types
    //

    /// Push one of a mapped type's two keyword clauses — the key's `in <constraint>`
    /// and the `as <name type>` rename — with the gaps on **both** sides of the
    /// keyword. The two clauses are the same shape end to end, so they share one
    /// emitter: locate the keyword outside comments, route the pre-keyword gap
    /// ([`Printer::route_pre_keyword_gap`] — a line comment there keeps the comment
    /// trailing the head and defers the whole `<keyword> <value>` tail to a
    /// continuation line indented one level; a block trails the head in place), then
    /// the keyword, the keyword→value gap's comments (hang-aware, so a `//` can't
    /// swallow the value), and the value.
    ///
    /// `keyword` / `spaced_keyword` are the same literal with and without its leading
    /// space: the continuation arm's leading space is `build_continuation_indent`'s, so
    /// emitting a second one after the run's hardline would be a stray leading space on
    /// the continuation line — while the inline arm keeps its single text node. The
    /// keyword's own first byte and length drive the scan, so neither can drift from
    /// the text actually emitted.
    fn push_mapped_keyword_clause(
        &self,
        parts: &mut DocBuf,
        head_end: u32,
        keyword: &'static str,
        spaced_keyword: &'static str,
        value: &TSType,
    ) {
        let d = self.d();
        // A transparent one-member composite is its member here, the `|` dropped and its
        // head gap folded into the keyword→value gap ([`Printer::transparent_value`]).
        let value = self.transparent_value(value);
        let value_start = value.span().start;
        // The keyword's first byte, skipping comments before it, so a matching byte
        // inside a comment (`K /* in */ in T`) isn't read as the keyword.
        let keyword_pos = find_char_skipping_comments(
            self.source.as_bytes(),
            head_end as usize,
            value_start as usize,
            keyword.as_bytes()[0],
        );
        let keyword_end = keyword_pos.map_or(head_end, |p| (p + keyword.trim_end().len()) as u32);
        let keyword_pos = keyword_pos.map_or(head_end, |p| p as u32);
        let gap = self.route_pre_keyword_gap(parts, head_end, keyword_pos);
        let keyword_text = if gap.is_some() {
            keyword
        } else {
            spaced_keyword
        };
        // A union value hangs after the keyword (prettier's `shouldIndentUnionType`
        // holds for a mapped constraint), the keyword→union gap riding inside the hang
        // (`build_union_hanging_indent_doc`: a block glued to the first member is handed
        // into the union and declines its hug, `K in⏎| /* c */ {…}⏎| null`,
        // `union_hug_gap_block_comment_keyword`); a hugging union keeps `in {` glued
        // through the general tail below.
        let tail = if let Some(hanging) =
            self.build_union_hanging_indent_doc(keyword_end, self.unwrap_redundant_parens(value))
        {
            d.concat(&[d.text(keyword_text.trim_end()), hanging])
        } else {
            let mut tail: DocBuf = smallvec![d.text(keyword_text)];
            tail.push(self.build_trailing_comments_hang_next(keyword_end, value_start));
            tail.push(self.build_type_doc(value));
            d.concat(&tail)
        };
        parts.push(match gap {
            Some((start, end)) => self.build_continuation_indent(start, end, tail),
            None => tail,
        });
    }

    /// Build doc for mapped type: `{ [K in T]: V }`
    ///
    /// Source-fidelity aware: preserves multi-line formatting when source is multi-line.
    /// - Source one-line, fits: `{[K in keyof T]: T[K]}`
    /// - Source one-line, long: `{\n\t[K in keyof T]: T[K];\n}`
    /// - Source multi-line: `{\n\t[K in keyof T]: T[K];\n}` (always)
    pub(super) fn build_mapped_type_doc(&self, m: &TSMappedType) -> DocId {
        let d = self.d();
        // Check if source was multi-line (preserve author's formatting choice).
        //
        // Not gated by `self.canonical`: mapped-type multi-line-ness is an un-erased residual
        // of the canonicalizer, recorded as a contract hole in `format_canonical`'s docs.
        // Unreachable for the current consumer (compiled JS carries no TS types).
        //
        // TODO: the residual is likely erasable. The assignment classifier
        // (`is_call_with_complex_type_arguments`, printer/expressions/assignment.rs) asks
        // this doc's `will_break` rather than a source-newline test of its own, so a
        // canonical gate here stays consistent with it — including the one forced break
        // canonical mode keeps (a comment inside the mapped type), which the doc carries
        // and the classifier reads. Erasing it needs a `canonicalize:audit` cell showing the
        // inline and multi-line authorings converge, and `format_canonical`'s docs updated.
        //
        // A convergence state's build reads it as broken after its `{` whatever the source
        // holds (`Printer::assumed_break`), exactly as an authored break.
        let source_is_multiline = super::super::is_brace_block_multiline(self.source, m.span)
            || self.assumed_break.get() == Some(AssumedBreak::MappedType(m.span.start));
        // Find the start of the mapping content (after `{`)
        let content_start = m.span.start + 1; // after `{`
        let param_name_start = m.type_parameter.span.start; // start of `K`

        // The mapped bracket `[` splits the header comments into two positions:
        //  - between `{` and `[`: LEADING the mapped type — prettier 3.9 (#18731)
        //    keeps an inline-authored block comment before `[` (`{ /* c */ [K in T] }`);
        //  - between `[` and the key: INSIDE the brackets, before the key
        //    (`{ [/* c */ K in T] }`) — these stay after `[`.
        let bracket_pos = find_char_skipping_comments(
            self.source.as_bytes(),
            content_start as usize,
            param_name_start as usize,
            b'[',
        )
        .map_or(param_name_start, |p| p as u32);
        // A comment sharing the `{` line of a mapped type the author broke stays on it —
        // the open-delimiter family's pull, as at the type literal — so a directive there
        // keeps the line its placement makes it inert on rather than being moved onto one
        // where the next pass would honor it. See conformance_prettier_ts_comments.md
        // §Comment relocation (Mapped type `{`). A fired pull (a `//`, or a block directive
        // ending the line) always has a newline between the `{` and the `[`, so it breaks
        // the shell as an authored break does.
        let (brace_line_prefix, brace_pull_pos) =
            self.delimiter_line_comment_prefix(m.span.start, bracket_pos);
        let source_is_multiline = source_is_multiline || brace_pull_pos.is_some();
        let leading_comments: CommentVec<'_> = self
            .comments_to_emit_between(content_start, bracket_pos)
            .filter(|c| !brace_pull_pos.is_some_and(|pos| self.comment_on_delimiter_line(pos, c)))
            .collect();
        // The shell's own question — the source test above, OR a trailing run that deferred
        // and so has to land inside the braces (`TrailingRun::deferred`, at the value
        // branch's emission below). Only that branch can raise it.
        let mut shell_is_multiline = source_is_multiline;
        let bracket_inner_comments: CommentVec<'_> = self
            .comments_to_emit_between(bracket_pos + 1, param_name_start)
            .collect();

        // Leading comments (before `[`): the node-adjacent (LAST) comment stays
        // inline iff it's a block comment with no newline after it; every earlier
        // comment, and any line/own-line comment, goes on its own line (and in a
        // single-line source forces the mapped type to break).
        let leading_n = leading_comments.len();
        let leading_last_inline = leading_comments
            .last()
            .is_some_and(|c| c.is_block && !has_newline_after_position(self.source, c.span.end));
        let leading_own_line_end = if leading_last_inline {
            leading_n - 1
        } else {
            leading_n
        };

        // Build the mapping body (starting from `[`)
        let mut body_parts = d.pooled_docbuf();

        // The node-adjacent inline block comment leads the body, before the
        // `readonly` modifier and `[` (prettier: `/* c */ readonly [K in T]`).
        if leading_last_inline {
            body_parts.push(self.build_comment_doc(leading_comments[leading_n - 1]));
            body_parts.push(d.text(" "));
        }

        // Whole-signature freeze: an alone-on-line format-ignore directive between `{`
        // and the `[` (`mapped_gap_frozen`) freezes the whole `[K in ...]: V` clause,
        // the mapped type's sole-member analog of Rule A. The braces and the member
        // `;` stay parent-emitted outside the slice, and the directive itself was
        // just emitted with the leading comments. A `readonly` modifier declines for
        // now — the slice would need the modifier's own start position.
        // TODO: extend the freeze slice to a `readonly`/`+`/`-` modifier.
        if m.readonly.is_none()
            && let Some(type_ann) = m.type_annotation
            && self.mapped_gap_frozen(content_start, bracket_pos)
        {
            let type_end = self.view.ty(type_ann).span().end;
            body_parts.push(self.raw_source_range(bracket_pos, type_end));
            // The directive's own line breaks the shell whether or not the run deferred.
            self.push_mapped_trailing_run(&mut body_parts, type_end, m);
            return self.build_mapped_type_shell(
                source_is_multiline,
                brace_line_prefix,
                &leading_comments[..leading_own_line_end],
                &body_parts,
            );
        }

        // readonly modifier: `readonly`, `+readonly`, or `-readonly`
        if let Some(readonly) = m.readonly {
            body_parts.push(d.text(match readonly {
                TSMappedTypeModifier::True => "readonly ",
                TSMappedTypeModifier::Plus => "+readonly ",
                TSMappedTypeModifier::Minus => "-readonly ",
            }));
        }

        // [K in constraint] — build the bracket interior (key + `in` + constraint +
        // optional `as` + pre-`]` comments) into a buffer so a leading line comment in
        // the `[`→key gap can break the whole `[…]` (mirrors `build_computed_key_bracket_doc`).
        let mut interior_parts: DocBuf = smallvec![];

        // Binding freeze: an alone-on-line format-ignore directive inside the
        // bracket (`mapped_gap_frozen` over the `[`→key gap) freezes
        // just the `K in ...` binding — the value keeps formatting normally, and the
        // directive itself is emitted by the bracket's own comment machinery (the
        // line-comment break shell, or the inline loop below).
        let constraint = self.view.ty(m.type_parameter.constraint);
        if self.mapped_gap_frozen(bracket_pos + 1, param_name_start) {
            interior_parts.push(self.raw_source_range(param_name_start, constraint.span().end));
        } else {
            interior_parts
                .push(self.ident_name_doc(m.type_parameter.name, m.type_parameter.span.start));
            // Comments around the `in` keyword: `key /* c1 */ in /* c2 */ Constraint`
            let name_len = self.with_ident_name_at(
                m.type_parameter.name,
                m.type_parameter.span.start,
                str::len,
            );
            let name_end = m.type_parameter.span.start + name_len as u32;
            self.push_mapped_keyword_clause(
                &mut interior_parts,
                name_end,
                "in ",
                " in ",
                constraint,
            );
        }

        // as clause: `as NewKeyType`
        // Track the end of the last element inside brackets (for bracket-close comments)
        let mut last_inner_end = constraint.span().end;
        if let Some(name_type) = self.view.opt_ty(m.name_type) {
            // Comments around the `as` keyword: `Constraint /* c1 */ as /* c2 */ NewKey`
            // — the same clause shape as key→`in` above, same emitter.
            self.push_mapped_keyword_clause(
                &mut interior_parts,
                constraint.span().end,
                "as ",
                " as ",
                name_type,
            );
            last_inner_end = name_type.span().end;
        }

        // Comments between last inner element and `]`
        let bracket_close = self
            .find_char_outside_comments(last_inner_end, m.span.end, b']')
            .unwrap_or(last_inner_end);
        interior_parts.push(self.build_comments_between(
            last_inner_end,
            bracket_close,
            CommentSpacing::Leading,
        ));
        let after_key_line = self.has_line_comments_between(last_inner_end, bracket_close);

        // A line comment in the `[`→key gap (`[ // c⏎K in T]`) forces the whole bracket
        // to break: emitting the key inline right after a `//` would swallow `K in T`
        // (content loss, non-idempotent). Break so each comment and the key take their
        // own line and `]` drops — the same in-place break index signatures already use
        // (both match prettier); prettier only relocates the comment for value positions.
        // A same-line block comment (`[/* c */ K in T]`) keeps the flat inline form.
        let bracket_leading_line =
            self.has_line_comments_between(bracket_pos + 1, param_name_start);
        if bracket_leading_line {
            // The pre-`]` comments are already inside `interior_parts` (built above via
            // `build_comments_between`), so the shared helper takes the whole interior as
            // the body and owns only the `[`→key prefix and the break shell.
            body_parts.push(self.build_bracket_line_comment_break(
                "[",
                bracket_pos,
                param_name_start,
                after_key_line,
                d.concat(&interior_parts),
            ));
        } else {
            // Prettier's bracket group — `group(["[", indent([softline, key, " in ",
            // constraint, as?]), softline, "]"])`: a binding too wide for its line
            // breaks inside the brackets, the key one level in and `]` back on its own
            // line, so a long constraint union hangs after `in` INSIDE the bracket rather
            // than exploding beside `[K in`. Flat it is the inline `[K in T]`.
            let mut interior: DocBuf = smallvec![];
            // Same-line block comments before the key stay inline (`[/* c */ K in T]`).
            for comment in &bracket_inner_comments {
                interior.push(self.build_comment_doc(comment));
                interior.push(d.text(" "));
            }
            interior.push(d.concat(&interior_parts));
            // A line comment trailing the key constraint (before `]`) drops `]` to its
            // own line (`[K in T // c⏎]`) so emitting `]` inline can't swallow it.
            let close_sep = if after_key_line {
                d.hardline()
            } else {
                d.softline()
            };
            body_parts.push(d.group(d.concat(&[
                d.text("["),
                d.indent_softline(d.concat(&interior)),
                close_sep,
                d.text("]"),
            ])));
        }

        // optional modifier text: `?`, `+?`, or `-?`. Emitted per arm below — the
        // value path places the `]`→`:` region's comments around it; the frozen and
        // no-value paths keep it glued to `]`.
        let marker_text = m.optional.map(|optional| match optional {
            TSMappedTypeModifier::True => "?",
            TSMappedTypeModifier::Plus => "+?",
            TSMappedTypeModifier::Minus => "-?",
        });

        // Comments and value type
        if let Some(type_ann) = self.view.opt_ty(m.type_annotation) {
            let type_start = type_ann.span().start;
            let type_end = type_ann.span().end;

            // A format-ignore directive in the `]`→value gap freezes a non-composite
            // value verbatim (`single_child_frozen`; a union/intersection value
            // declines and freezes via its own walk). The frozen path keeps the
            // UNWIDENED window so an in-shell directive stays on the ordinary paths.
            let head = self.keyword_value_head(bracket_close, type_ann);

            if head.frozen {
                // Frozen: keep the unsplit emission — marker glued, `:`, then the
                // whole gap's comments own-line-preserving
                // (`append_keyword_value_line_comments`) so the directive keeps the
                // line that earned the freeze; the value is the verbatim slice.
                if let Some(marker) = marker_text {
                    body_parts.push(d.text(marker));
                }
                body_parts.push(d.text(":"));
                if self.has_line_comments_between(bracket_close, head.value_start) {
                    let value_doc = self.build_keyword_value_doc(&head, TrailingBlock::Inline);
                    self.append_keyword_value_line_comments(
                        &mut body_parts,
                        bracket_close,
                        head.value_start,
                        value_doc,
                    );
                } else {
                    body_parts.push(self.build_comments_between(
                        bracket_close,
                        head.value_start,
                        CommentSpacing::Leading,
                    ));
                    body_parts.push(d.text(" "));
                    body_parts.push(self.build_frozen_single_child_doc(type_ann));
                }
            } else {
                // The `]`→value region splits at the `:` (and the optional marker): a
                // comment before the `:` trails the `]`/marker in its authored slot —
                // the index-signature treatment (`[K in T] /* c */ : V`,
                // `[K in T]? /* c */ : V`, `[K in T] /* c */?: V`) — never re-binding
                // across the `:`; a comment after the `:` leads the value (the tail).
                // Prettier relocates all of these into the brackets, trailing the key
                // constraint (conformance_prettier_ts_comments.md §Comment relocation).
                let colon_pos = self
                    .find_char_outside_comments(bracket_close, type_start, b':')
                    .unwrap_or(bracket_close);
                // The marker's `?`; a comment between a `+`/`-` sign and its `?` sits
                // before `marker_pos` and folds to before the whole marker.
                let (marker_pos, after_marker) = if marker_text.is_some() {
                    let q = self
                        .find_char_outside_comments(bracket_close, colon_pos, b'?')
                        .unwrap_or(colon_pos);
                    (q, q + 1)
                } else {
                    (bracket_close, bracket_close)
                };

                let tail = self.build_mapped_value_tail_doc(&head, colon_pos, type_ann);

                // A comment that hangs ahead of the marker drops it with the `: V` tail to the
                // continuation line.
                let tail_with_marker = || match marker_text {
                    Some(marker) => d.concat(&[d.text(marker), tail]),
                    None => tail,
                };
                if !self.push_mapped_marker(
                    &mut body_parts,
                    (bracket_close, marker_pos),
                    colon_pos,
                    marker_text,
                    tail_with_marker,
                ) {
                    if self.comments_force_own_line_between(after_marker, colon_pos) {
                        // A line comment (or broke-after multiline block) between the
                        // `]`/marker and the `:`: the comment trails in place, the
                        // `: V` tail drops to a continuation line indented one level
                        // (uniform forced-continuation indent).
                        body_parts.push(self.build_continuation_indent(
                            after_marker,
                            colon_pos,
                            tail,
                        ));
                    } else {
                        // Block-only comments stay inline before the `:`, spaced
                        // (`] /* c */ : V`); a comment-free gap keeps `:` glued.
                        if let Some(doc) = self.build_comments_between_filtered_opt(
                            after_marker,
                            colon_pos,
                            CommentSpacing::Leading,
                            CommentFilter::All,
                        ) {
                            body_parts.push(doc);
                            body_parts.push(d.text(" "));
                        }
                        body_parts.push(tail);
                    }
                }
            }

            shell_is_multiline |= self.push_mapped_trailing_run(&mut body_parts, type_end, m);
        } else {
            // No value type (`{ [K in T] }`): a comment ahead of the optional modifier keeps its
            // side of it, as with a value, and one after the member trails it the same way.
            let member_end = match marker_text {
                Some(marker) => {
                    let marker_pos = self
                        .find_char_outside_comments(bracket_close, m.span.end, b'?')
                        .unwrap_or(bracket_close);
                    self.push_mapped_marker(
                        &mut body_parts,
                        (bracket_close, marker_pos),
                        marker_pos,
                        marker_text,
                        || d.text(marker),
                    );
                    marker_pos + 1
                }
                None => bracket_close,
            };
            shell_is_multiline |= self.push_mapped_trailing_run(&mut body_parts, member_end, m);
        }

        self.build_mapped_type_shell(
            shell_is_multiline,
            brace_line_prefix,
            &leading_comments[..leading_own_line_end],
            &body_parts,
        )
    }

    /// Push the comments of a mapped member's `]`→marker `gap` and the optional `marker` behind
    /// them, on their authored side of it — the property-signature key→`?` treatment — and
    /// return whether they **hang**.
    ///
    /// Comments that stay inline are spaced off the `]`, the marker glued after
    /// (`] /* c */?`). One that forces its own line (a `//`, a broke-after multiline block) ends
    /// that line so it can't swallow what follows, and `hung` — the marker, with any tail that
    /// rides it — drops to a continuation line past the comments up to `hang_end`.
    fn push_mapped_marker(
        &self,
        body_parts: &mut DocBuf,
        gap: (u32, u32),
        hang_end: u32,
        marker: Option<&'static str>,
        hung: impl FnOnce() -> DocId,
    ) -> bool {
        let (from, marker_pos) = gap;
        let hangs = self.comments_force_own_line_between(from, marker_pos);
        if hangs {
            body_parts.push(self.build_continuation_indent(from, hang_end, hung()));
        } else {
            body_parts.push(self.build_comments_between(from, marker_pos, CommentSpacing::Leading));
            if let Some(marker) = marker {
                body_parts.push(self.d().text(marker));
            }
        }
        hangs
    }

    /// Push the comments trailing a mapped member — from `from`, the end of its last part, to the
    /// `}` — and return whether any of them **deferred**, which decides the shell.
    ///
    /// The one emission of that gap, whichever part the member ends on (a value type, the `]`
    /// of a member without one, a frozen signature), via the shared trailing-gap
    /// emitter: a block on the member's line trails inline before the
    /// `;` (`V /* c */;`), a line comment rides `line_suffix` so it floats to
    /// end-of-line *after* the `;` (`V; // c`) instead of swallowing it — the `;`
    /// is emitted separately by the shell. Open-coding
    /// the loop here dropped the emitter's separator and ordering rules, welding
    /// a run onto one line (`V; // c1 // c2`) and reordering an inline block
    /// ahead of a deferred line comment; see
    /// [docs/comments.md](../../../../../docs/comments.md) §Trailing and
    /// dangling runs.
    ///
    /// This gap SPANS the member's `;` and closes inside the braces, so a block
    /// the author gave its own line is the member's trailing comment the way a
    /// type literal's own-line comment after its last member is, and keeps that
    /// line (`OwnLineBlock::Defer`, landing after the `;` at the shell's closing
    /// hardline); the inline arm pulled it across the `;` (`V /* c */;`), and a
    /// multi-line one then welded with the run deferred ahead of it.
    ///
    /// A run that DEFERRED also decides the shell: the one-line group form can stay
    /// flat and glue `};` on the member's line, which flushed the run past the closer
    /// at its inner indent — a non-idempotent escape for the own-line block
    /// (`{[K in T]: V⏎/* c */}` → `{ [K in T]: V };⏎\t\t/* c */`), a STABLE one for
    /// the `//` spelling for as long as the shell existed. The multi-line shell's
    /// closing `hardline` is where the run belongs; prettier reaches the same shape
    /// by propagating the `breakParent` inside its `lineSuffix`, which tsv's suffix
    /// deliberately does not carry (the caller answers the break question).
    ///
    /// An author blank above an own-line comment of the run survives: the run lands
    /// after the member's `;` inside the braces, the gap it was written in, so the reparse
    /// reads it back as this same trailing run — the stationary destination
    /// [`TrailingBlank::Keep`] names, and where a type literal keeps the blank after its
    /// last member too.
    fn push_mapped_trailing_run(
        &self,
        body_parts: &mut DocBuf,
        from: u32,
        m: &TSMappedType,
    ) -> bool {
        self.push_trailing_comments_in_range_with(
            body_parts,
            from,
            m.span.end.saturating_sub(1), // before `}`
            TrailingBlank::Keep,
            OwnLineBlock::Defer,
        )
        .deferred
    }

    /// The mapped type's `: V` tail — the value `:` plus the `:`→value gap's comments
    /// and the value itself; the caller owns everything before the `:` (the `]`, the
    /// optional marker, and the pre-`:` comment slots).
    ///
    /// A line comment after the `:` stays trailing it, with the value type on the
    /// next line (preserve-in-place; prettier relocates the comment to trail the
    /// member `;`). A redundant paren shell with a leading line-comment run
    /// (`]: (// c\n V)`) strips to the same hang as bare `]: // c\n V`; the shared
    /// keyword→value seam routes it so the paren form is idempotent (the outer paren
    /// would otherwise hide the comment from the gate). A mixed / trailing shell
    /// hoists losslessly too — the trailing comment via `build_hang_value_doc`
    /// (`defer = false`: a type position keeps a lifted trailing block inline before
    /// the member `;`).
    ///
    /// A union/intersection value breaks after `:` and hangs (leading `| ` for
    /// unions, indented continuations for intersections) instead of gluing to the
    /// colon when it exceeds print width — matching prettier's `shouldIndent` →
    /// `indent(parts)`. Redundant comment-free parens around the value are stripped
    /// first (prettier does the same). A hugging union (`{ ... } | null`) keeps its
    /// inline `: ` since the object owns its own expansion.
    ///
    /// ⚠️ **The union arm IS the annotation `:` seam** — the same window, handed to
    /// [`Printer::build_annotation_union_doc`] rather than restated here. The hug
    /// question, the handed-run split (docs/comments.md hazard 3) and the gap run's
    /// place INSIDE the hang group are one answer for the mapped value, the
    /// index-signature value and every other annotation, because a mapped `:` is that
    /// seam wearing a different node. The copy this replaced differed in exactly one
    /// respect — it pushed the gap run outside the hang — and that alone destroyed an
    /// authored break after a multi-line block and made the seam converge only on the
    /// second pass (`mapped_value_own_line_block_comment`).
    ///
    /// The intersection and plain arms keep their own emission: prettier is
    /// NON-CONVERGENT on the mapped seam for every non-union value (it hangs the value
    /// under a comment it leaves on the `:` line, at an indent that is not a fixed
    /// point), so there is no oracle to route them toward, and as written they answer
    /// exactly as the index signature's identical arms do.
    fn build_mapped_value_tail_doc(
        &self,
        head: &KeywordValueHead<'_>,
        colon_pos: u32,
        type_ann: &TSType,
    ) -> DocId {
        let d = self.d();
        if self.has_line_comments_between(colon_pos + 1, head.value_start) {
            let mut tail_parts: DocBuf = smallvec![d.text(":")];
            let value_doc = self.build_keyword_value_doc(head, TrailingBlock::Inline);
            self.append_keyword_value_line_comments(
                &mut tail_parts,
                colon_pos + 1,
                head.value_start,
                value_doc,
            );
            return d.concat(&tail_parts);
        }
        let type_start = type_ann.span().start;
        let value_type = self.unwrap_redundant_parens(type_ann);
        if let TSType::Union(u) = value_type {
            return self.build_annotation_union_doc(colon_pos + 1, type_start, u, true);
        }
        // A gap whose run FORCES a break — an own-line block, or a multi-line block the
        // author broke after ([`Printer::block_run_forces_break`]) — takes the union arm's
        // hang, the run riding INSIDE the hang group through the value-gap leading emitter,
        // so the value drops below the block at the member's continuation indent as a
        // union value does (`mapped_value_own_line_block_comment`). Emitted here with a
        // kind-keyed space instead, the value stayed glued to the block's `*/` line. The
        // window is the HEAD's (`head.value_start`, the hang seam's possibly widened start)
        // and the value is built through the head, so a redundant shell holding such a run
        // is this gap's too and stands down under the claim — read to the shell's `(`
        // instead, the shell printed the run at its own indent and pass 2 hung it. Every
        // other gap keeps the inline `: <run> <value>`: a glued block — a multi-line one
        // included — and a single-line block the author broke after collapse onto the
        // value in both formatters, and a shell holding a glued run prints it glued too, so
        // hanging those would make the bare and the shelled authoring two fixed points.
        // The comment-free gap keeps the plain concat for the same reason: the hang group
        // would also break an over-width value after the `:`, a layout question this seam
        // does not ask.
        if self.block_run_forces_break(colon_pos + 1, head.value_start) {
            let value_doc = self.build_keyword_value_doc(head, TrailingBlock::Inline);
            return self.hang_annotation_union_doc(
                colon_pos + 1,
                head.value_start,
                value_doc,
                true,
            );
        }
        // One emission for both remaining kinds — they differ only in the value doc, and
        // spelling the `: <run> <value>` shape twice is how the two would drift.
        let value_doc = match value_type {
            TSType::Intersection(i) => self.intersection_hanging_with_indent(i),
            _ => self.build_type_doc(type_ann),
        };
        d.concat(&[
            d.text(":"),
            self.build_comments_between(colon_pos + 1, type_start, CommentSpacing::Leading),
            d.text(" "),
            value_doc,
        ])
    }

    /// The mapped type's brace shell around an already-built member body: own-line
    /// leading comments each take their own line before the body, then the member `;`
    /// and `}` — hardlines in the multi-line-source form, a width-decided group with
    /// bracketSpacing boundaries and an `if_break` `;` in the one-line form. A
    /// `brace_line_prefix` (the `{`-line pull, which makes the source multi-line) rides
    /// behind the `{`.
    fn build_mapped_type_shell(
        &self,
        source_is_multiline: bool,
        brace_line_prefix: Option<DocId>,
        own_line_leading: &[&Comment],
        body_parts: &[DocId],
    ) -> DocId {
        let d = self.d();
        if source_is_multiline {
            // Multi-line source: preserve multi-line format with hardlines.
            // Own-line leading comments each take their own line before `[`; the
            // node-adjacent inline block comment (if any) already leads `body_parts`.
            let mut inner_parts: DocBuf = smallvec![];
            for comment in own_line_leading {
                inner_parts.push(d.hardline());
                inner_parts.push(self.build_comment_doc(comment));
            }
            inner_parts.push(d.hardline());
            inner_parts.push(d.concat(body_parts));
            inner_parts.push(d.text(";"));

            self.build_delimited_doc(
                d.text("{"),
                brace_line_prefix,
                d.indent(d.concat(&inner_parts)),
                d.hardline(),
                d.text("}"),
            )
        } else {
            debug_assert!(
                brace_line_prefix.is_none(),
                "a `{{`-line pull needs a multi-line source"
            );
            // One-line source: width-aware (stays inline if fits, wraps if too long).
            // bracketSpacing boundaries: a space when flat (`{ [K in T]: U }`), a
            // newline when broken. An own-line leading comment (a line comment, or a
            // non-adjacent block) forces the break via its `hardline`.
            let mut all_parts: DocBuf = smallvec![];
            for comment in own_line_leading {
                all_parts.push(d.hardline());
                all_parts.push(self.build_comment_doc(comment));
            }
            all_parts.push(d.line());
            all_parts.extend(body_parts.iter().copied());
            all_parts.push(d.if_break(d.text(";"), d.empty()));

            d.group(d.concat(&[
                d.text("{"),
                d.indent(d.concat(&all_parts)),
                d.line(),
                d.text("}"),
            ]))
        }
    }

    //
    // Tuple Types
    //

    /// Render one tuple element. A tuple that breaks places each element on its own
    /// indented line, so an intersection element is an `own_line` context: its
    /// first-member comment hoist must not add a second continuation indent on top of
    /// the tuple's element indent (see `build_intersection_type_doc`'s `own_line`).
    /// Non-intersection elements — and intersections without a hoisting first-member
    /// comment, for which `own_line` is a no-op — route through the shared
    /// `build_type_doc` unchanged.
    ///
    // TODO: the sibling own-line container positions — a type-argument list `<…>`, an
    // arrow/function return type, and an `(A & B)[]` array element — still route their
    // intersection through the trailing-prefix `build_type_doc` default and so hit the
    // same first-member-hoist over-indent (a latent non-idempotency, near-zero real-code
    // frequency). Each needs the same own-line routing (plus, for the conditional branch,
    // the separate un-glue fix) as part of the intersection-printer convergence.
    ///
    /// `multi_element` is the tuple's own `element_types.len() > 1`, and it gates the ONE
    /// thing a tuple element adds to an ordinary type: a **UNION** member of a multi-element
    /// tuple takes disambiguating parens when it breaks. Prettier's `printUnionType`
    /// (`print/union-type.js`, the `key === "elementTypes" && isTupleType(parent) &&
    /// parent.elementTypes.length > 1` branch) — `group([indent([ifBreak(["(", softline]),
    /// printed]), softline, ifBreak(")")])`. It is a readability rule and nothing more: a
    /// broken union's last line is `| b,` , which alone does not show where the element ends.
    ///
    /// The three neighbours it deliberately excludes stay excluded, and each is a control in
    /// the fixture: a **one**-element tuple (nothing to disambiguate from), a **named**
    /// member (its key is `elementType` of the `TSNamedTupleMember`, not `elementTypes`, and
    /// the label already marks the boundary), and an **intersection** (`printIntersectionType`
    /// has no such branch). The parens are `ifBreak`, so a union that fits inside an expanded
    /// tuple takes none either.
    ///
    /// The union test reads the element through [`unwrap_parenthesized`] — a redundant shell
    /// is stripped, so the parens this rule adds are the ONLY ones the element can carry, and
    /// asking the raw node would make tsv's own output authoring-dependent: `[(A | B), d]`
    /// would print bare where `[A | B, d]` printed the pair, two fixed points for one program.
    fn build_tuple_element_doc(&self, elem: &TSType, multi_element: bool) -> DocId {
        match elem {
            TSType::Intersection(i) => self.build_intersection_type_doc(i, true, true),
            _ if multi_element
                && matches!(unwrap_parenthesized(self.view, elem), TSType::Union(_)) =>
            {
                let d = self.d();
                let printed = self.build_type_doc(elem);
                let open = d.if_break(d.concat(&[d.text("("), d.softline()]), d.empty());
                d.group(d.concat(&[
                    d.indent(d.concat(&[open, printed])),
                    d.softline(),
                    d.if_break(d.text(")"), d.empty()),
                ]))
            }
            _ => self.build_type_doc(elem),
        }
    }

    /// The **effective** tuple element — the node left once the element's redundant paren
    /// shell is stripped ([`unwrap_parenthesized`]), which is the node
    /// [`Self::build_tuple_type_doc_with_line_comments`] emits.
    ///
    /// Shared by that builder and by [`Self::build_tuple_type_doc`]'s expansion gate so the
    /// two cannot disagree about where an element starts. The width path below that gate
    /// deliberately does NOT use its span — see the ⚠️ on `build_tuple_type_doc`.
    ///
    /// ⚠️ One shell deep, at the element's own top. A shell **nested inside** the element is
    /// stripped by that inner node's printer instead, so a comment the author wrote in it still
    /// falls inside this span and the tuple's own gaps never see it — an array-type element
    /// (`[a, (⏎/* c */⏎number)[]]`) and a rest element (`[a, ...(⏎/* c */⏎T)]`) both collapse
    /// inline where their bare authoring expands, and prettier expands both.
    /// TODO: reach those by asking each element printer for the span it will emit from, rather
    /// than peeling only the top shell here.
    fn tuple_elem<'t>(&self, ty: &'t TSType) -> &'t TSType
    where
        'a: 't,
    {
        unwrap_parenthesized(self.view, ty)
    }

    /// Whether the author left a blank line below the comma in `[from, next_start)`, the gap
    /// between two tuple elements. Measured past the comma, as in an array: a blank ahead of
    /// it is dropped.
    fn tuple_comma_has_blank_below(&self, from: u32, next_start: u32) -> bool {
        self.spans_two_newlines(from, next_start)
            && self
                .find_comma_in_range(from, next_start)
                .is_some_and(|comma| self.item_gap_has_blank_line(comma + 1, next_start))
    }

    /// Build a Doc for a tuple type: `[A, B, C]`
    ///
    /// Uses width-aware breaking: inline if fits, one element per line if not.
    ///
    /// ⚠️ Below the expansion gate this builder reads **raw** `TSType::span`s, not
    /// [`Self::tuple_elem`], and the asymmetry with its expanding twin is deliberate:
    /// here each element's doc is `build_type_doc`, so a shell that survives to this path
    /// emits its own interior comments ([`Self::build_parenthesized_type_unwrap_doc`]) and
    /// the gaps this loop scans must stop at the shell, not inside it. Unwrapping the spans
    /// here without also unwrapping the docs would double-print every one of those comments
    /// ([`comments.md`](../../../../docs/comments.md) hazard 3).
    pub(super) fn build_tuple_type_doc(&self, t: &TSTupleType) -> DocId {
        let d = self.d();
        if t.element_types.is_empty() {
            return self.build_empty_brackets_inline_with_comments_doc(t.span);
        }
        // The union-element paren rule's own term ([`Self::build_tuple_element_doc`]).
        let multi_element = t.element_types.len() > 1;

        // Zero-comment fast gate (see `build_params_doc_with_comments`): every
        // comment sub-query below is bounded within the tuple's span, so with no
        // comment there the expansion checks are provably false and the list is
        // plain elements joined by `,` + line (renders identically — the skipped
        // pushes are empty comment docs and the empty after-comma buffer).
        // **On-page**: a layout builder's zero-comment fast gate (an emit-keyed
        // answer would blind every gate it guards — same axis note as
        // `build_type_arguments_doc`; equivalent today, since ownership is set only
        // in expression position and a `[…]` window holds types).
        let element_types = self.view.ty_list(t.element_types);
        if !self.has_comments_on_page_between(t.span.start, t.span.end) {
            let mut parts = DocBuf::new();
            for (i, &elem) in element_types.iter().enumerate() {
                let elem = self.view.ty(elem);
                if i > 0 {
                    let prev_end = self.view.ty(element_types[i - 1]).span().end;
                    let blank = self.tuple_comma_has_blank_below(prev_end, elem.span().start);
                    parts.push(d.text(","));
                    parts.push(self.bracket_list_separator(blank));
                }
                parts.push(self.build_tuple_element_doc(elem, multi_element));
            }
            return d.group(bracketed_list_body(
                d,
                d.text("["),
                d.text("]"),
                d.concat(&parts),
                false,
            ));
        }

        // Check for comments that force expansion: line comments, multiline block comments,
        // or own-line single-line block comments. Also check for line comments BEFORE the
        // first element (between `[` and first element), e.g., `[// leading\n a, b]`.
        //
        // Every clause asks the **effective** element span ([`Self::tuple_elem`]) —
        // the node left once the element's redundant paren shell is stripped, the
        // same node the expansion builder emits. A comment the author wrote inside that
        // shell physically lands in one of the tuple's own gaps (`[`→element,
        // element→element, element→`]`) and must route the list here like any other
        // comment there. Asking `TSType::span` left those gaps empty, so the shape fell
        // through to the width path and the comment rendered from the element's own doc —
        // reaching a different fixed point than the same comment written without the
        // parens (`[A, (⏎/* c */⏎B)]` collapsing inline where the bare authoring expands).
        // Both spellings are idempotent, so only a bare-vs-paren comparison shows the
        // split — the `unformatted_parens` variants are that claim.
        //
        // Own-line-ness is measured on the SOURCE, so a block glued to the shell's `(`
        // (`[A,⏎(/* c */⏎B)]`) still collapses inline, matching prettier: the `(` occupies
        // the comment's line whether or not the item span covers it — see
        // `has_own_line_block_comments_in_bracket_list`.
        //
        // The shell peels whatever it carries — [`unwrap_parenthesized`], not
        // [`Self::leading_paren_unwrapped`], so a **trailing** run comes here too. That
        // stops short of the type-argument family for a reason: the deferred-run rule
        // ([`Self::paren_retains_for_trailing_run`]) retains a shell only where the
        // comment would escape the construct it was written in, and a tuple element's
        // trailing gap is one the enclosing `[…]` DOES emit — the same argument
        // `type_member_separator_follows` makes for a `|`/`&` member, since the per-element
        // break ends the output line right where the shell ends. Routed here, the run
        // lands in the element→`,` / element→`]` gap and prints from the seam that already
        // owns it (`[A, (B // c⏎)]` → `[⏎A,⏎B // c⏎]`), inside the brackets either way.
        let has_leading_line_comment =
            self.view
                .ty_list(t.element_types)
                .first()
                .is_some_and(|&first| {
                    self.has_line_comments_between(
                        t.span.start + 1,
                        self.tuple_elem(self.view.ty(first)).span().start,
                    )
                });
        if has_leading_line_comment
            || self.has_line_comments_in_delimited_list(
                element_types,
                |&ty| self.tuple_elem(self.view.ty(ty)).span(),
                t.span.end - 1,
            )
            // A `//` inside a shell at an element's leading printed EDGE is in that
            // element's own gap once the shell strips, so it forces this layout exactly as
            // one written bare there does ([`Printer::leading_edge_shell_line_comment`]).
            || self.view.ty_list(t.element_types
                ).iter()
                .any(|&e| self.leading_edge_shell_line_comment(self.tuple_elem(self.view.ty(e))))
            || self.has_own_line_block_comments_in_bracket_list(
                t.span,
                element_types,
                |&ty| self.tuple_elem(self.view.ty(ty)).span(),
            )
        {
            return self.build_tuple_type_doc_with_line_comments(t);
        }

        // Build element docs with commas, inline block comments, and line breaks
        let mut parts = DocBuf::new();
        let mut prev_end = t.span.start + 1; // After opening `[`
        let mut force_break = false;
        // Block comment trailing the last element after its source comma — preserved
        // past where the comma was (no trailing comma; prettier relocates before; see
        // conformance_prettier_ts_comments.md §Comment relocation).
        let mut last_after_comma = DocBuf::new();
        // Whether the author left a blank line below the previous element's comma, or below the
        // comment run that ends the comma's line. The blank is kept where the tuple breaks.
        let mut blank_below_comma = false;
        for (i, &elem) in element_types.iter().enumerate() {
            let elem = self.view.ty(elem);
            if i > 0 {
                parts.push(self.bracket_list_separator(blank_below_comma));
            }

            // Rule A: an alone-on-line directive in this element's gap freezes it
            // (the directive itself is emitted by the gap emitter below); a
            // multi-line frozen slice forces the broken layout (a verbatim span is
            // `will_break`-opaque, so the forcing is explicit).
            let frozen = self.list_member_frozen(t.span.start + 1, element_types, i, false);

            // The `[`/`,`→element gap is this seam's: a block run glued to a union
            // element's first member is handed into the union
            // (`build_union_value_doc`), declining its hug and landing after the pipe
            // once the element breaks (`union_hug_gap_block_comment_container`); the
            // gap emitter then stops at the claim so exactly one of the two prints it.
            let handed = (!frozen)
                .then(|| self.union_seam_run_handoff(prev_end, elem))
                .flatten();

            // Add inline leading block comments (after previous comma or `[`). A union
            // element whose run was NOT handed (a block the author broke after,
            // `[/* c */⏎{ … } | null]`) takes the shared leading-run emitter, whose
            // separator keeps that break when the tuple breaks (prettier's soft `line`);
            // glued onto the union, the broke-after block came back as the glued
            // spelling, which the next pass binds to the first member and declines.
            if matches!(elem, TSType::Union(_)) && handed.is_none() && !frozen {
                self.push_leading_comment_run(
                    &mut parts,
                    self.comments_to_emit_between(prev_end, elem.span().start),
                    elem.span().start,
                    LeadingGlue::Adjacent,
                );
            } else if handed.is_some() || frozen {
                let leading = self.build_inline_comments_between_doc_trailing_space(
                    prev_end,
                    handed.unwrap_or_else(|| elem.span().start),
                );
                parts.push(leading);
            }

            if frozen {
                if self.frozen_list_member_multiline(elem) {
                    force_break = true;
                }
                parts.push(self.build_frozen_list_member_doc(elem));
            } else if let TSType::Union(u) = elem {
                parts.push(self.build_union_value_doc(prev_end, u).doc);
            } else {
                // The array family's element: its leading run plus the element in one
                // per-element group ([`Self::build_list_element_group_from_comments`]), so a
                // block the author broke after takes prettier's soft `line` — collapsing onto
                // the element while the element alone fits, and dropping it below a
                // multi-line block, whose forced break opens the group. The kind-keyed space
                // this replaced glued the element onto a multi-line block's closing line.
                parts.push(self.build_list_element_group_from_comments(
                    self.comments_to_emit_between(prev_end, elem.span().start),
                    elem.span().start,
                    self.build_tuple_element_doc(elem, multi_element),
                ));
            }

            let elem_end = elem.span().end;
            prev_end = if i + 1 < t.element_types.len() {
                let next_start = self.view.ty(element_types[i + 1]).span().start;
                let item = parts.last().copied();
                let run_end = self.push_item_trailing_run(&mut parts, elem_end, next_start);
                let comma_line_end =
                    self.push_comma_and_line_run(&mut parts, item, run_end, next_start);
                blank_below_comma = match comma_line_end {
                    Some(end) => self.item_gap_has_blank_line(end, next_start),
                    None => self.tuple_comma_has_blank_below(run_end, next_start),
                };
                comma_line_end.unwrap_or(run_end)
            } else {
                let before_close = t.span.end - 1;
                self.append_last_trailing_block_comments_split(
                    &mut parts,
                    &mut last_after_comma,
                    elem_end,
                    before_close,
                );
                before_close
            };
        }

        // Width-aware breaking: inline if fits, one-per-line if not (no trailing
        // comma; trailingComma: 'none'). A multi-line frozen element forces the
        // broken form (see `bracketed_list_body`).
        let inner = d.concat(&[d.concat(&parts), d.concat(&last_after_comma)]);
        d.group(bracketed_list_body(
            d,
            d.text("["),
            d.text("]"),
            inner,
            force_break,
        ))
    }

    /// Build tuple type with expanding comments (line comments or own-line block comments)
    ///
    /// Spans and docs both come from [`Self::tuple_elem`],
    /// so this builder's gap emitters and the item docs agree on where each element starts —
    /// see [`Self::build_tuple_type_doc`]'s expansion gate for why a paren shell must not
    /// reach here.
    fn build_tuple_type_doc_with_line_comments(&self, t: &TSTupleType) -> DocId {
        let d = self.d();
        // The union-element paren rule's own term ([`Self::build_tuple_element_doc`]).
        let multi_element = t.element_types.len() > 1;
        // A comment trailing the opening `[` on its own line is kept on the `[`
        // line when the tuple expands (divergence from prettier, which relocates
        // it to its own line as the first element's leading comment). A
        // line/own-line comment is itself what forces this path. Tuple types have
        // no elision, so the first element is always present. See
        // conformance_prettier_ts_comments.md §Comment relocation (Tuple type `[`).
        let elem_span_at = |i: usize| {
            self.tuple_elem(self.view.ty(self.view.ty_list(t.element_types)[i]))
                .span()
        };
        // Each element's freeze verdict, leading-edge claim and PRINTED start, resolved
        // ahead of the loop because two of the gap emitters read the NEXT element's start:
        // the `[`-line prefix reads the first element's, the comma emitter each
        // successor's. A redundant shell at the element's leading printed EDGE strips, and
        // a transparent one-member composite drops its operator, so a `//` the author
        // wrote there is in this element's own gap and the reparse finds it here — on the
        // `[` line or the comma's line when that is where it sits. Bounding those two
        // emitters at the element's OWN span instead left the run to the leading emitter,
        // which gave it a line of its own: `[| // c⏎A]` printed `[⏎// c⏎A⏎]` where the
        // operator-less `[// c⏎A]` prints `[ // c⏎A⏎]`, two fixed points for one program
        // (`tuple/element_single_member_head_line_comment`). Rule A: an alone-on-line
        // directive in the element's gap freezes it; the directive itself is emitted by the
        // gap's leading run. No must-break question — this layout is already all-hardline.
        // The shell's own emitter would otherwise print the run at the shell's indent and
        // force a `flush_break` this list cannot reproduce
        // ([`Printer::leading_edge_claim_and_start`]).
        let elem_heads: SmallVec<[TupleElementHead; 8]> = (0..t.element_types.len())
            .map(|i| {
                let frozen = self.list_item_frozen(t.span.start + 1, &elem_span_at, i);
                let (claim, start) = self.leading_edge_claim_and_start(
                    frozen,
                    self.tuple_elem(self.view.ty(self.view.ty_list(t.element_types)[i])),
                );
                TupleElementHead {
                    frozen,
                    claim,
                    start,
                }
            })
            .collect();
        let (bracket_line_prefix, delimiter_pull_pos) =
            self.delimiter_line_comment_prefix(t.span.start, elem_heads[0].start);

        let mut inner_parts = DocBuf::new();
        let mut prev_end = t.span.start + 1; // After the opening `[`

        for (i, &raw_elem) in self.view.ty_list(t.element_types).iter().enumerate() {
            let elem = self.tuple_elem(self.view.ty(raw_elem)); // pairs with `elem_span_at`
            let elem_end = elem.span().end;
            let is_last = i == t.element_types.len() - 1;

            // Leading comments (after previous comma or `[`). For the first
            // element, drop comments pulled onto the `[` line (emitted as the
            // bracket-line prefix below).
            let skip_delim = if i == 0 { delimiter_pull_pos } else { None };
            let TupleElementHead {
                frozen,
                claim,
                start: gap_end,
            } = elem_heads[i];
            let leading = self.build_leading_comments_multiline(prev_end, gap_end, skip_delim);
            let elem_doc = if frozen {
                self.build_frozen_list_member_doc(elem)
            } else {
                self.with_claimed_shell_leading_run(claim, || {
                    self.build_tuple_element_doc(elem, multi_element)
                })
            };
            inner_parts.push(self.build_list_element_group(leading, elem_doc));

            if !is_last {
                // The next element's PRINTED start, so a `//` in its stripped head region
                // that shares the comma's line trails the comma here rather than leading
                // the element from the gap emitter above.
                let next_start = elem_heads[i + 1].start;
                // Tuples preserve an author blank line before a member's own-line
                // leading comment (prettier does; type-param/arg lists do not).
                prev_end = self.emit_multiline_comma_with_comments(
                    &mut inner_parts,
                    elem_end,
                    next_start,
                    BlankRule::AfterComma,
                );
            } else {
                // Last element: no trailing comma under `trailingComma: 'none'`, then
                // comments before `]`.
                let before_close = t.span.end - 1;
                inner_parts.extend(self.build_trailing_gap_comments(elem_end, before_close));
                prev_end = before_close;
            }
        }

        self.build_delimited_doc(
            d.text("["),
            bracket_line_prefix,
            d.indent_hardline(d.concat(&inner_parts)),
            d.hardline(),
            d.text("]"),
        )
    }

    //
    // Array Types
    //

    /// An array type's own arms (e.g., `number[]`): the whole doc where a terminal arm
    /// builds it, else the `[]` suffix its element is followed by
    /// ([`Self::build_postfix_type_doc`]).
    pub(super) fn array_type_head(&self, arr: &TSArrayType) -> ArrayTypeHead {
        let d = self.d();
        let element_type = self.view.ty(arr.element_type);
        // A comment-free parenthesized union element EXPANDS its parens when it breaks
        // (`(⏎\t| A⏎\t| B⏎)[]`) instead of gluing the leading `|` to the `(`. Any other
        // parenthesized element (conditional / function / intersection) keeps glued
        // parens and breaks internally (`(T extends X⏎\t? Y⏎\t: Z)[]`). See the shared
        // `build_expanded_parenthesized_union_opt`.
        if let Some(union_doc) = self.build_expanded_parenthesized_union_opt(element_type) {
            return ArrayTypeHead::Whole(d.concat(&[union_doc, self.build_array_suffix_doc(arr)]));
        }
        // An alone-on-line format-ignore directive INSIDE a paren-shell element
        // (`(⏎⇥// prettier-ignore⏎⇥(a: T) => void⏎)[]`) freezes the fully-unwrapped
        // inner only (`paren_interior_routed_inner`; a composite inner declines and freezes
        // via its own `(`-transparent leading-run walk). The parens expand around the
        // own-line run — the fall-through below would glue the synthesized `(` onto
        // the comment with a cascading over-break — and are always kept: the shell
        // holds a comment, and comment preservation outranks redundant-paren removal
        // under a freeze. Trailing shell-gap comments are lifted after the inner
        // (`with_stripped_paren_trailing`), so every shell comment prints once.
        if let Some(inner) = self.paren_interior_routed_inner(element_type) {
            let value_doc =
                self.build_routed_inner_doc(element_type, inner, RoutedScope::Transparent);
            let mut parts: DocBuf = smallvec![d.text("(")];
            self.append_keyword_value_line_comments(
                &mut parts,
                element_type.span().start + 1,
                inner.span().start,
                value_doc,
            );
            parts.push(d.hardline());
            parts.push(d.text(")"));
            parts.push(self.build_array_suffix_doc(arr));
            return ArrayTypeHead::Whole(d.concat(&parts));
        }
        // A bare negative literal leading the element's run of indexed accesses takes a
        // pair of its own (`-1[K][]` → `(-1)[K][]`): recorded here, ahead of the element's
        // build, for the indexed-access object rule that prints it.
        if let Some(literal) = array_run_negative_literal(self.view, element_type) {
            self.negative_literal_pair_targets.mark(literal.span());
        }
        // The `[]` suffix rides OUTSIDE the required-pair decision — the shell may already
        // print the pair, but the suffix is the array type's own and always emits. Built
        // ahead of the element, which the caller builds in its required pair
        // (`build_required_paren_pair_doc`) or, bare, by descending the chain
        // ([`Self::build_postfix_type_doc`]).
        ArrayTypeHead::Element {
            suffix: self.build_array_suffix_doc(arr),
        }
    }

    /// Everything after an array type's element: the element→`[` gap and the `[]`
    /// pair.
    ///
    /// The single suffix emitter for every route through
    /// [`Self::array_type_head`] — the expanded parenthesized union, the
    /// paren-interior freeze, and the fall-through that prints the element bare or in
    /// its required pair. Each route closes its own element; what follows is this one
    /// question, so a commented suffix can't survive on one route and be dropped on
    /// another.
    ///
    /// The element→`[` gap can hold only a **single-line block** comment: a `//` or a
    /// multiline block puts a line break in front of the `[`, and a type's array
    /// suffix may not follow one, so the construct stops being an array type at all
    /// (§Comment relocation's array-type entry carries the rule and its
    /// indexed-access sibling). That is why `CommentSpacing::Leading`'s missing tail
    /// separator cannot swallow the suffix here, the way it can at an ordinary
    /// pre-token gap. The bracket pair routes through the shared empty-brackets
    /// emitter the empty tuple type uses, so `[/* c */]` and a `//`-forced break are
    /// decided in one place for both bracket forms.
    ///
    /// The gap is measured from the element's own span end, which for a
    /// source-parenthesized element is already past its `)` — so a comment the author
    /// wrote *inside* the parens belongs to the element's doc, and only what follows
    /// the `)` lands here. An element the author left bare (`typeof x /* c */[]`)
    /// has no source `)` in the region at all: the comment simply follows the one the
    /// printer synthesizes.
    fn build_array_suffix_doc(&self, arr: &TSArrayType) -> DocId {
        let d = self.d();
        match self.array_suffix_layout(arr) {
            ArraySuffixLayout::Fused => d.text("[]"),
            ArraySuffixLayout::Split { bracket_open } => d.concat(&[
                self.build_inline_comments_between_doc(
                    self.view.ty(arr.element_type).span().end,
                    bracket_open,
                ),
                self.build_empty_brackets_inline_with_comments_doc_range(
                    bracket_open,
                    arr.span.end,
                ),
            ]),
        }
    }

    /// How an array type renders its `[]` suffix.
    ///
    /// One question, one predicate, for two callers that must agree: whether
    /// [`Self::array_type_head`] splits its fused suffix, and whether the
    /// type-alias `=` gate counts the suffix as an internal break point
    /// (`type_has_internal_breaking`). Answering them apart is the disagreement
    /// that gate's `Parenthesized` arm already records — the same `(…)[]` hugging
    /// `=` on a width-driven break and hanging after it on a comment-driven one.
    /// Returning the `[` position rather than a bool is what keeps the emitter
    /// from needing a second, silently-dropping fallback when the scan declines.
    ///
    /// **On-page**: a layout gate (the bracket body's group decides
    /// break-vs-inline), so an emit-keyed answer would blind it — same axis note
    /// as [`Self::build_tuple_type_doc`]. Comment-free input answers `Fused`
    /// before the byte scan, so the suffix stays one unsplit `text()`.
    ///
    /// Whether the element takes parens is a **separate** question, asked by the
    /// builder alone (`type_needs_parens_for_array_element`): the suffix region
    /// starts past the element's span either way, so folding paren-ness in here only
    /// ever excluded routes from the split — which is how three of them came to drop
    /// their comment.
    pub(in crate::printer) fn array_suffix_layout(&self, arr: &TSArrayType) -> ArraySuffixLayout {
        let elem_end = self.view.ty(arr.element_type).span().end;
        if self.has_comments_on_page_between(elem_end, arr.span.end)
            // The `[` is FOUND, never computed from `arr.span.end - 2`: the brackets
            // may hold a comment (`string[/* c */]`) and the gap before them
            // whitespace or another comment, so the arithmetic form lands mid-token
            // (fixture `array_bracket_comment`).
            && let Some(bracket_open) = find_char_skipping_comments(
                self.source.as_bytes(),
                elem_end as usize,
                (arr.span.end as usize).min(self.source.len()),
                b'[',
            )
        {
            return ArraySuffixLayout::Split {
                bracket_open: bracket_open as u32,
            };
        }
        ArraySuffixLayout::Fused
    }

    //
    // Type Query and Entity Names
    //

    /// Build doc for type query expression name
    pub(super) fn build_type_query_expr_name_doc(
        &self,
        expr_name: &ast::TSTypeQueryExprName,
    ) -> DocId {
        match expr_name {
            ast::TSTypeQueryExprName::EntityName(entity) => self.build_entity_name_doc(entity),
            // `typeof import(...)` — identical to `TSType::Import`, including comment
            // preservation around the specifier, qualifier, and type arguments.
            &ast::TSTypeQueryExprName::Import(_, i) => {
                self.build_import_type_doc(self.view.import_type(i))
            }
        }
    }
}
