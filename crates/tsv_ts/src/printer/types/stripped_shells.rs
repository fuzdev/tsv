// A redundant paren shell the output drops, and the operator or keyword gap its comments move to: the hang decision, the claim handed to the value's builder, and the shell's trailing run.

use super::helpers::{
    outermost_paren, paren_shell_gaps, type_operator_operand_rule, unwrap_parenthesized,
};
use super::type_annotation::AnnotationParens;
use super::{EdgeRun, Printer};
use crate::ast::{TSType, TyId};
use crate::printer::comments::TrailingBlank;
use crate::printer::ignore::{RoutedScope, is_freeze_target};
use crate::printer::{CommentVec, ShellPair};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// How [`Printer::with_stripped_paren_trailing`] emits a trailing **block**
/// comment lifted from a stripped shell's gap (a trailing **line** comment
/// always defers — a `//` must end its line).
#[derive(Debug, Clone, Copy)]
pub(in crate::printer) enum TrailingBlock {
    /// Trail inline (`X /* c */`) — a **type** position, where the enclosing
    /// construct keeps a value-trailing block before its terminator, so inline
    /// is that position's fixed point.
    Inline,
    /// Defer via `line_suffix` past the statement terminator — a **value**
    /// position (an `as`/`satisfies` cast), matching the declarator's own
    /// value→`;` trailing-comment handling.
    Deferred,
}

/// What the shared paren-strip hang seam made of a keyword→value's value — see
/// [`Printer::keyword_value_stripped_paren_hang`].
///
/// The three fields answer one question each and must be read together: `value_start` is
/// both the caller's gate window and its emitter's claim end, `value_type` is what it
/// builds, and `claimed_shell` names the shell whose own leading run that claim covers.
/// Deriving any of them separately is how a gate comes to measure one window while the
/// emitter claims another — a dropped or double-printed comment.
pub(in crate::printer) struct StrippedParenHang<'t> {
    /// Where the gap's emitter claim ends: the fully-unwrapped inner's start when the
    /// hang fires, the value's own start otherwise.
    pub(in crate::printer) value_start: u32,
    /// The type to build — the unwrapped inner where the shell WAS the value, the value
    /// unchanged where the shell sits at its leading edge (nothing to substitute) or
    /// where no hang fires at all.
    pub(in crate::printer) value_type: &'t TSType,
    /// The comment region of a leading-edge shell that the claim above covers — from the
    /// shell's `(` to `value_start` — so the caller can suppress the shell's own copy of
    /// that run for the duration of the build
    /// ([`Printer::with_claimed_shell_leading_run`]). `None` where the shell was
    /// substituted away, and where no hang fired.
    pub(in crate::printer) claimed_shell: Option<Span>,
    /// Whether the strip above was forced by an alone-on-line **format-ignore directive**
    /// in the shell's interior ([`Printer::paren_interior_routed_inner`]), in which case
    /// `value_type` is not only what the caller builds but what it must FREEZE.
    ///
    /// The two travel together because a head that stripped the shell and forgot the
    /// freeze loses the directive outright: the run lands in the head's gap, where the
    /// next pass reads it and freezes — so the first pass must too, or the author's bytes
    /// are normalized once and the two passes disagree about what the directive did. Each
    /// caller still spells its own frozen build (the paren rule differs per position); the
    /// verdict and the window are resolved here, once.
    pub(in crate::printer) routed: bool,
}

impl<'t> StrippedParenHang<'t> {
    /// The hang for a value taken WHOLE — no shell claim, the window opening at the value's
    /// own start. Three sites: the paren-STRIPPED inner (twice, `routed` saying whether a
    /// format-ignore directive in the stripped shell's interior is what stripped it, and so
    /// whether the caller owes the freeze) and a frozen head's child, where the freeze is
    /// the head's own and the strip probe never ran.
    fn for_value(value: &'t TSType, routed: bool) -> Self {
        Self {
            value_start: value.span().start,
            value_type: value,
            claimed_shell: None,
            routed,
        }
    }
}

/// The [`ShellPair`] a prefix type operator's operand sits at — the one position that
/// RE-MINTS the pair a redundant shell's strip would drop, so the one whose hang seam and
/// gates must be told ([`ShellPair`]'s claim reading). Reads through the author's shell
/// exactly as the operator's paren rule does ([`type_operator_operand_rule`]), since what the pair is
/// re-minted around is the unwrapped operand. Named rather than spelled twice so the
/// emitter and the alias-`=` gate cannot come to different answers about one operand.
pub(in crate::printer) fn prefix_operator_shell_pair(
    p: &Printer<'_>,
    operator: crate::ast::TSTypeOperatorKind,
    operand: &TSType,
) -> ShellPair {
    if type_operator_operand_rule(operator)(p, operand) {
        ShellPair::Kept
    } else {
        ShellPair::Stripped
    }
}

/// A resolved keyword→value head — see [`Printer::keyword_value_head`].
pub(in crate::printer) struct KeywordValueHead<'t> {
    /// The head gap's start — the keyword's end. `None` only at a site that PROVED its
    /// whole construct comment-free and therefore never located the keyword (the
    /// type-parameter constraint / default, whose `extends` / `=` byte scan is skipped
    /// on that path — see [`KeywordValueHead::without_gap`]): with no gap there is no
    /// comment to emit and no directive to honor.
    pub(in crate::printer) gap_start: Option<u32>,
    /// Whether an alone-on-line directive in the head gap freezes the child verbatim.
    pub(in crate::printer) frozen: bool,
    /// The head gap's end — the window the caller's gate measures AND its leading-run
    /// emitter claims. The child's own start under a freeze, else the paren-strip hang
    /// seam's (possibly widened) start.
    pub(in crate::printer) value_start: u32,
    /// The head's own child, pre-strip — the freeze slice and the trailing-lift anchor.
    pub(super) child: &'t TSType,
    /// The type to build: the child itself under a freeze, else the hang seam's
    /// (possibly paren-stripped) inner.
    pub(in crate::printer) value_type: &'t TSType,
    /// The hang seam's [`StrippedParenHang::claimed_shell`], carried so the value
    /// builders that emit this gap's run suppress the shell's own copy of it.
    pub(in crate::printer) claimed_shell: Option<Span>,
    /// Whether the child was a paren shell whose INTERIOR holds an alone-on-line
    /// format-ignore directive ([`Printer::paren_interior_routed_inner`]), in which case
    /// `value_type` is the paren-stripped inner AND the freeze target: the shell drops and
    /// the run routes through this gap's own-line-preserving emitter, where a second pass
    /// reads the directive back. A head-glued placement is inert under the floor, so a
    /// stripped-but-unfrozen inner loses the freeze outright.
    pub(in crate::printer) routed: bool,
}

impl<'t> KeywordValueHead<'t> {
    /// The head for a site that proved its construct comment-free and so never located
    /// its keyword: no gap, hence no freeze (a directive is a comment) and no
    /// paren-strip probe (the seam only fires on a leading LINE comment) — the window
    /// collapses to the child's own start and the value is the child itself. Scan-free
    /// by construction, which is the point: it is the head shape of the path that
    /// deliberately pays nothing.
    pub(super) fn without_gap(child: &'t TSType) -> Self {
        Self {
            gap_start: None,
            frozen: false,
            value_start: child.span().start,
            child,
            value_type: child,
            claimed_shell: None,
            routed: false,
        }
    }
}

impl<'a> Printer<'a> {
    /// Does a possibly multiply-nested redundant paren shell (`((// c\n X))`) hold a
    /// **relocatable** leading line-comment run — one it is safe to hoist while stripping
    /// the shell?
    /// True exactly when [`Self::stripped_paren_leading_line_comments`] returns a run.
    ///
    /// This is the predicate every caller that will **strip** the paren layers wants:
    /// the comment can't stay "inside" parens that don't survive, so it must relocate
    /// with the strip. Using the shallow window here was the bug — a double-nested
    /// paren's comment fell between the two `(`s and the caller relocated nothing,
    /// placing it non-idempotently. Mirrors `build_union_type_doc`'s
    /// `has_paren_inner_leading_line_comments` router probe.
    pub(super) fn stripped_paren_has_leading_line_comment(&self, ty: &TSType) -> bool {
        // The narrow analog is exactly the hang predicate (a paren shell with a leading
        // line comment) PLUS the content-loss check that the run is safe to hoist — no
        // leading block, no trailing comment (`stripped_paren_leading_line_comments`
        // returns empty otherwise). The hang predicate's cheap `matches!` + line-comment
        // scan fail-fast before the collector's `CommentVec` allocates (this runs
        // unconditionally, 3× per conditional type), so composing stays as cheap as the
        // hand-inlined gates were. Its widening to an isolated own-line BLOCK cannot change
        // the conjunction: the collector returns a run only for an all-`//` leading gap,
        // which the gate's line-comment half already implies.
        self.stripped_paren_hang_has_breaking_leading_run(ty)
            && !self.stripped_paren_leading_line_comments(ty).is_empty()
    }

    /// Collect the leading line-comment run in a stripped paren shell — the deep-window
    /// collector paired with [`Self::stripped_paren_has_leading_line_comment`]. Scans
    /// the whole discarded shell via [`paren_shell_gaps`], where the shallow predicate
    /// [`Self::paren_inner_comment_flags`] sees only one paren's own gap.
    ///
    /// Returns the run ONLY when stripping the shell would relocate it losslessly: the
    /// leading gap holds ≥1 comment, ALL line comments, AND there is no comment in the
    /// trailing gap between the inner type and the outermost `)`. A block comment in
    /// the leading gap, or any trailing comment, would be silently DROPPED by the
    /// stripped-inner render the caller uses — so the run is declined (empty), and the
    /// caller builds the parenthesized type normally, preserving every comment in
    /// place. Empty when `ty` is not a parenthesized type.
    ///
    /// The union counterpart is [`Self::stripped_redundant_paren_member_leading_run`],
    /// deliberately WIDER on three axes: it hoists the full block+line run (not line-only),
    /// tolerates a trailing comment (relocated separately onto the member), and adds the
    /// union-specific redundancy check this caller's context already implies. This narrow
    /// form serves the conditional-`extends` and intersection-first-member callers.
    pub(super) fn stripped_paren_leading_line_comments(&self, ty: &TSType) -> CommentVec<'_> {
        let Some(shell) = outermost_paren(ty) else {
            return smallvec![];
        };
        // Both halves come from [`paren_shell_gaps`] — the one spelling of this window, so
        // this collector cannot drift from the predicates that gate the same strip.
        let (leading, trailing) = paren_shell_gaps(self.view, shell);
        let lead: CommentVec<'_> = self
            .comments_to_emit_between(leading.start, leading.end)
            .collect();
        // Non-empty + all line comments ⇒ ≥1 leading line comment and no block comment
        // in the leading gap; the trailing check rules out a comment between the inner
        // and the outermost `)`.
        if !lead.is_empty()
            && lead.iter().all(|c| !c.is_block)
            && !self.has_comments_to_emit_between(trailing.start, trailing.end)
        {
            return lead;
        }
        smallvec![]
    }

    /// Hang-seam analog of [`Self::stripped_paren_has_leading_line_comment`], but
    /// **wider**: true when a possibly multiply-nested redundant paren shell holds a
    /// leading comment that ENDS ITS OWN LINE anywhere in its (deep) leading gap — a `//`,
    /// or a block the author isolated on its own line ([`EdgeRun::Breaking`]) — the hang
    /// trigger — *regardless* of whether it also carries a glued leading **block**
    /// comment (a mixed shell, `(/* b */ // c\n X)`) or a **trailing** comment
    /// (`(// c\n X /* t */)`).
    ///
    /// The narrower predicate declines those two shapes to avoid dropping the extra
    /// comment when the caller renders only the stripped inner; the hang seam instead
    /// hoists the whole run losslessly — the leading block + line via the caller's own
    /// leading-comment emitter (the gap window widens to the unwrapped inner's start,
    /// which spans the stripped parens), the trailing comment via
    /// [`Self::with_stripped_paren_trailing`]. So the seam only needs to know the run ends
    /// a line; a glued leading block and a trailing comment no longer decline it.
    ///
    /// Kept separate from the narrow predicate so the union-member / conditional-`extends`
    /// callers of the `stripped_*_leading_line_comments` pair — which retain the paren and
    /// preserve every comment *in place* — are unaffected.
    ///
    /// Read by the hang seam as "a line-ending comment forces the hang", and by
    /// [`Self::build_open_required_paren_doc`]'s gate as the same underlying fact — the
    /// deep leading gap holds one — so the two cannot drift on where that gap ends.
    pub(super) fn stripped_paren_hang_has_breaking_leading_run(&self, ty: &TSType) -> bool {
        self.stripped_paren_hang_has_breaking_leading_run_with_pair(ty, ShellPair::Stripped)
    }

    /// [`Self::stripped_paren_hang_has_breaking_leading_run`] told what the POSITION does
    /// with the pair ([`ShellPair`]) — the form the hang seam and the gates at a
    /// re-minting position ask, so the two cannot answer differently about one shell.
    pub(in crate::printer) fn stripped_paren_hang_has_breaking_leading_run_with_pair(
        &self,
        ty: &TSType,
        pair: ShellPair,
    ) -> bool {
        self.stripped_paren_hang_has_leading_run(ty, EdgeRun::Breaking, pair)
    }

    /// [`Self::stripped_paren_hang_has_breaking_leading_run`] on either axis
    /// ([`EdgeRun`]) — the one window read, so widening the KIND cannot also move the
    /// window.
    pub(super) fn stripped_paren_hang_has_leading_run(
        &self,
        ty: &TSType,
        run: EdgeRun,
        pair: ShellPair,
    ) -> bool {
        tsv_lang::fanout_probe::predicate();
        outermost_paren(ty).is_some_and(|shell| {
            let (leading, _) = paren_shell_gaps(self.view, shell);
            match run {
                EdgeRun::Breaking => {
                    self.has_line_comments_between(leading.start, leading.end)
                        || (pair == ShellPair::Stripped
                            && self.block_run_forces_break(leading.start, leading.end))
                }
                EdgeRun::LineOrBlock => {
                    self.has_comments_to_emit_between(leading.start, leading.end)
                }
            }
        })
    }

    /// The shared keyword→value seam for a hang position whose caller strips redundant
    /// parens off `value` before laying it out (`as`/`satisfies` cast, `: T` annotation,
    /// mapped-type value, type-parameter `=` default / `extends` constraint, predicate
    /// `is`, prefix operators): if `value` is a redundant paren shell whose leading gap
    /// holds a line comment (mixed and trailing shells included), return the
    /// fully-unwrapped inner type and its start, so the leading run falls into the
    /// keyword→value gap and hangs idempotently (the same fixed point the bare,
    /// paren-free form already settles on); otherwise return `value` and its own start,
    /// unchanged.
    ///
    /// Losslessness: the caller's leading-comment emitter (fed the widened gap window)
    /// prints the leading block + line run, and [`Self::with_stripped_paren_trailing`]
    /// prints any comment in the shell's trailing gap — so no comment is dropped by the
    /// strip. Gated by [`Self::stripped_paren_hang_has_breaking_leading_run`].
    ///
    /// ⚠️ Except a shell the trailing-run rule RETAINS
    /// ([`Self::paren_retains_for_trailing_run`]) — the seam declines the hang there and
    /// hands the shell back whole, so its own emitter owns the retain/strip question.
    /// Lifting a trailing `//` out of the shell puts it on the enclosing construct's
    /// closing line, where a comment authored in that construct's own trailing gap is
    /// already waiting: the two render back to back and the second `//` becomes text of
    /// the first, irreversibly (`as (// c1⏎ C // c2⏎) // c3` → `as // c1⏎C; // c2 // c3`).
    /// One gap's comment is not the other's to move. The rule is the one every bracketed
    /// type region already follows for its own trailing gap
    /// ([`comments.md`](../../../../docs/comments.md) §"a deferred run must not leave the
    /// construct it was written in"), and this seam is where it is otherwise lost: the hang
    /// fires on a LEADING `//`, so a shell carrying both satisfies the retain rule while
    /// already being gone.
    ///
    /// ⚠️ The shell need not BE the value: it can sit at the value's leading printed
    /// **edge** — an array type's element, an indexed access's object, a conditional's
    /// check type ([`Self::head_stripped_paren_shell`]). The shell strips there just the
    /// same, so its `//` lands in this very gap; what it cannot get on its own is the
    /// gap's continuation INDENT, which is the enclosing construct's fact and not the
    /// shell's. The seam therefore widens `value_start` over the shell for those too and
    /// hands the value back **unchanged** — there is no node to substitute — naming the
    /// shell in `claimed_shell` so the caller can suppress its leading run while it
    /// builds. Left to itself the shell emitted a bare `hardline` at whatever indent it
    /// was built at, and the reparse — which finds the comment right here — applied the
    /// indent, so the two passes disagreed (an F1 violation at every site this seam
    /// serves).
    ///
    /// The plain spelling answers [`ShellPair::Stripped`] — the position lays the
    /// stripped inner out bare, which is every caller but the prefix operator. One that
    /// re-mints the pair takes [`Self::keyword_value_stripped_paren_hang_with_pair`] instead, and
    /// must pass the same answer to any GATE it asks about the same shell.
    pub(super) fn keyword_value_stripped_paren_hang<'t>(
        &self,
        value: &'t TSType,
    ) -> StrippedParenHang<'t>
    where
        'a: 't,
    {
        self.keyword_value_stripped_paren_hang_with_pair(value, ShellPair::Stripped)
    }

    /// [`Self::keyword_value_stripped_paren_hang`] told what the position does with the
    /// pair ([`ShellPair`]).
    pub(in crate::printer) fn keyword_value_stripped_paren_hang_with_pair<'t>(
        &self,
        value: &'t TSType,
        pair: ShellPair,
    ) -> StrippedParenHang<'t>
    where
        'a: 't,
    {
        // A transparent one-member composite IS its member at this seam: the operator is
        // dropped, so its head gap (`: |⏎/* c */⏎{…}`) is the keyword→value gap the caller
        // emits, and the member is what it lays out and builds. Substituted here, ahead of
        // every read below, so every caller reading the pair gets the member and a window
        // that reaches it; a caller that kept building the
        // composite laid the run out by the composite's rules where pass 2, reading the
        // bare member, re-laid it by the seam's (`union_single_member_head_comment`).
        let value = self.transparent_value(value);
        // An alone-on-line format-ignore DIRECTIVE in the shell's interior strips the shell
        // whatever the breaking-run question below answers — the `//` spelling it already
        // answers yes for, and the own-line BLOCK spelling it does not, which is a
        // placement the floor honors all the same. The head then freezes the inner
        // ([`StrippedParenHang::routed`]), so the shelled authoring lands on the fixed
        // point the bare, paren-free one already holds.
        //
        // A composite inner is left to the question below: its own `(`-transparent
        // leading-run walk reaches the same directive and Rule A freezes its first member,
        // so routing it here would make the head and the member rules both claim one
        // directive. A shell the trailing-run rule RETAINS is left to it too — that pair
        // survives on the trailing `//`'s account, and stripping it would carry that
        // comment out of the construct it was written in.
        //
        // Read once, because it is the same precondition on both strips below.
        let retains_for_trailing_run = self.paren_retains_for_trailing_run(value);
        if !retains_for_trailing_run
            && let Some(inner) = self
                .paren_interior_routed_inner(value)
                .filter(|inner| is_freeze_target(self.view, inner))
        {
            return StrippedParenHang::for_value(inner, true);
        }
        if !retains_for_trailing_run
            && self.stripped_paren_hang_has_breaking_leading_run_with_pair(value, pair)
        {
            let inner = unwrap_parenthesized(self.view, value);
            // The shell is substituted away, but a **transparent** composite inside it
            // still prints as its member, so its dropped operator's gap is this seam's
            // too: the window reaches the member and the composite's own head-gap emitter
            // stands down under the claim ([`Self::composite_head_region_claimed`]).
            // Without it the seam emitted its own half of the run and the composite laid
            // out the rest by the union's leading-pipe rule, which after a `&` or a `|`
            // does not reparse ([`Self::shell_printed_head_start`]).
            if let Some(printed_head) = self.shell_head_past_operator(value) {
                return StrippedParenHang {
                    value_start: printed_head,
                    value_type: inner,
                    claimed_shell: Some(Span::new(inner.span().start, printed_head)),
                    routed: false,
                };
            }
            return StrippedParenHang::for_value(inner, false);
        }
        // `false`: a frozen head never reaches here — [`Self::keyword_value_head`] is the
        // freeze-aware resolver every such head goes through, and it substitutes its own
        // unwidened window. The three sites that call this seam directly (the annotation
        // `:`, the prefix operator, the conditional `extends`) each route a directive in
        // their gap to an own-line-preserving emitter before the claim is read.
        let (claimed_shell, value_start) = self.leading_edge_claim_and_start(false, value);
        StrippedParenHang {
            value_start,
            value_type: value,
            claimed_shell,
            routed: false,
        }
    }

    /// Build `value` with `shell`'s leading run marked as ALREADY CLAIMED by the
    /// keyword→value gap around it, so [`Self::build_parenthesized_type_unwrap_doc`]
    /// declines to print it a second time. A no-op for `None`, which is every head whose
    /// shell was substituted away and every head with no shell at all.
    ///
    /// Save/restored rather than set-and-leave: the mark is read by position, so a stale
    /// one can only match the same shell — but a shell built outside any emitter's window
    /// would then print nothing at all, and a suppression with no counterpart emitter is a
    /// DROP, not a de-duplication ([`comments.md`](../../../../docs/comments.md) hazard 1).
    /// Pairs with [`Self::shell_leading_run_claimed`], the read side.
    ///
    /// Generic in what `build` yields, so a caller that must also hand something BACK out
    /// of the claimed scope — an intersection member's lifted trailing run, which only the
    /// NEXT boundary can place — does not have to smuggle it through a scratch buffer.
    pub(super) fn with_claimed_shell_leading_run<T>(
        &self,
        shell: Option<Span>,
        build: impl FnOnce() -> T,
    ) -> T {
        if shell.is_none() {
            return build();
        }
        let saved = self.claimed_shell_leading_run.replace(shell);
        let doc = build();
        self.claimed_shell_leading_run.set(saved);
        doc
    }

    /// Whether an enclosing gap has claimed a ONE-member union / intersection's
    /// transparent head REGION — its leading `|` / `&` gap, and its member's shell where
    /// the descent claimed that too (see [`HeadRegion`](super::HeadRegion)).
    ///
    /// Such a composite prints as its member, the operator dropped, so that region belongs
    /// to the enclosing gap and the composite's own leading-gap emitter must stand down —
    /// otherwise the two print it twice ([`comments.md`](../../../../docs/comments.md)
    /// hazard 3). Read on the composite's OWN span start, the same byte
    /// [`Self::head_stripped_paren_shell`] opened the region at, so the claim and the
    /// decline cannot name different regions. `Printer::first_member_shell_run_claimed`
    /// is the member-side twin, opening at the node's own `(` — the same distinction
    /// [`HeadRegion::region_start`](super::HeadRegion::region_start) makes on the claiming side.
    pub(super) fn composite_head_region_claimed(&self, span_start: u32, types: &[TyId]) -> bool {
        // Keyed on the member's OWN start: a claim over only the composite's head gap
        // ends there ([`HeadRegion::region_end`]), and a claim that also covers the
        // member's shell contains it a fortiori.
        types.len() == 1
            && types.first().is_some_and(|&first| {
                self.shell_leading_run_claimed(span_start, self.view.ty(first).span().start)
            })
    }

    /// Whether the leading gap of the shell at `paren_open` wrapping a type at
    /// `inner_start` falls inside the comment region an enclosing keyword→value gap
    /// claimed ([`Self::with_claimed_shell_leading_run`]).
    ///
    /// Containment, not equality: the claim names the OUTERMOST shell while the comment
    /// may sit in an inner layer (`((⏎// c⏎A))`), and `unwrap_parenthesized` peels to the
    /// same inner from either, so both layers must decline. The claimed region ENDS at
    /// that fully-unwrapped inner's start, which is what keeps a shell deeper inside the
    /// value out (`(⏎// c⏎Array<(⏎// d⏎B)>)[]` — `// d`'s shell wraps a type starting past
    /// the region, so only `// c`'s is suppressed). Bounding the region by the outer
    /// shell's `)` instead would swallow it, and a suppressed run nobody else emits is a
    /// DROP.
    pub(super) fn shell_leading_run_claimed(&self, paren_open: u32, inner_start: u32) -> bool {
        self.claimed_shell_leading_run
            .get()
            .is_some_and(|claim| paren_open >= claim.start && inner_start <= claim.end)
    }

    /// Append the trailing comment lifted out of a stripped redundant-paren shell to an
    /// already-built hung value doc. A no-op unless `original` is a paren shell the hang
    /// seam stripped to `inner` (`original.span() != inner.span()`) that carries a
    /// comment in its trailing gap `(inner.end, original.end)` — the gap the leading-run
    /// emitters ([`Self::append_keyword_value_line_comments`] et al.) never reach.
    ///
    /// A trailing **line** comment always uses `line_suffix` (a `//` must end its line);
    /// a trailing **block** comment follows `trailing_block` — see [`TrailingBlock`] for
    /// the position rationale.
    /// Mirrors [`Self::build_parenthesized_type_unwrap_doc`]'s trailing arm.
    ///
    /// ⚠️ The run is emitted by [`Self::push_trailing_comments_in_range`], the shared
    /// trailing-gap seam, whose policy this gap's [`TrailingBlock::Inline`] spelling
    /// exactly is — never by a loop of its own. Open-coding it dropped the seam's own-line
    /// rule, and back-to-back `line_suffix`es WELD: `(// c⏎ T // t⏎ // x)` lifted
    /// `// t // x` onto one line, the second `//` becoming text of the first. The
    /// [`TrailingBlock::Deferred`] arm below is the one thing the seam cannot express — a
    /// **block** deferring past a value position's terminator — and it carries the same
    /// own-line rule for the same reason.
    pub(in crate::printer) fn with_stripped_paren_trailing(
        &self,
        value_doc: DocId,
        original: &TSType,
        inner: &TSType,
        trailing_block: TrailingBlock,
    ) -> DocId {
        self.with_stripped_paren_trailing_blank(
            value_doc,
            original,
            inner,
            trailing_block,
            TrailingBlank::Drop,
        )
    }

    /// [`Self::with_stripped_paren_trailing`] with the author-BLANK policy named. The plain
    /// spelling answers [`TrailingBlank::Drop`] — every hang seam's run lands at the end of
    /// the value it trails, where nothing reads a blank above it back. A union member's
    /// lifted run is the one destination that keeps it; see [`TrailingBlank`].
    pub(super) fn with_stripped_paren_trailing_blank(
        &self,
        value_doc: DocId,
        original: &TSType,
        inner: &TSType,
        trailing_block: TrailingBlock,
        blank: TrailingBlank,
    ) -> DocId {
        // Not a stripped shell → nothing was lifted out of a trailing gap.
        if original.span() == inner.span() {
            return value_doc;
        }
        self.with_stripped_paren_trailing_range(
            value_doc,
            inner.span().end,
            original.span().end,
            trailing_block,
            blank,
        )
    }

    /// [`Self::with_stripped_paren_trailing_blank`] over an explicit window, for the one
    /// caller that lifts only PART of a shell's trailing gap.
    ///
    /// The whole gap is the default because a lifted run normally travels intact: it ends
    /// up trailing the member either way, so nothing is emitted between the member and the
    /// run to split it around. An INTERSECTION member is the exception — its loop has
    /// already emitted `" &"` by the time it places the run — so the run's inline prefix
    /// must be emitted back at the member and only the deferred tail travels. ⚠️ The
    /// two emitters must PARTITION the gap: whatever the caller emits itself has to end
    /// exactly where `trailing_start` begins, or the comments between are dropped, and
    /// overlap double-prints them ([`comments.md`](../../../../docs/comments.md) hazard 3).
    pub(super) fn with_stripped_paren_trailing_range(
        &self,
        value_doc: DocId,
        trailing_start: u32,
        trailing_end: u32,
        trailing_block: TrailingBlock,
        blank: TrailingBlank,
    ) -> DocId {
        // A run a retained arrow-return shell claims is that shell's to print.
        if self.type_trailing_gap_claimed(trailing_start, trailing_end)
            || !self.has_comments_to_emit_between(trailing_start, trailing_end)
        {
            return value_doc;
        }
        let d = self.d();
        let mut parts: DocBuf = smallvec![value_doc];
        let needs_break = match trailing_block {
            TrailingBlock::Inline => self.push_trailing_comments_in_range_blank(
                &mut parts,
                trailing_start,
                trailing_end,
                blank,
            ),
            TrailingBlock::Deferred => {
                let mut has_line_comment = false;
                // The in-source cursor the own-line question is asked against — it
                // advances over every comment emitted here, deferred or not.
                let mut prev_end = trailing_start;
                for comment in self.comments_to_emit_between(trailing_start, trailing_end) {
                    // Everything defers at a value position, so the break that separates
                    // two of them must ride INSIDE the `line_suffix` — a real one between
                    // them would land in the enclosing construct instead.
                    parts.push(
                        if self.comment_has_newline_between(prev_end, comment.span.start) {
                            self.build_trailing_comment_doc_own_line(comment)
                        } else {
                            d.line_suffix(d.concat(&[d.text(" "), self.build_comment_doc(comment)]))
                        },
                    );
                    // A trailing LINE comment must end its own line, so force the group the
                    // run flushes in open; a deferred trailing BLOCK rides `line_suffix`
                    // alone (it flushes before the statement's own terminator/newline) and
                    // must NOT force a break — at an inline value position that would split
                    // the value onto its own line.
                    has_line_comment |= !comment.is_block;
                    prev_end = comment.span.end;
                }
                has_line_comment
            }
        };
        if needs_break {
            // Flush-SCOPED (`DocArena::flush_break`), not the unscoped `break_parent`.
            // The force is redundant for these callers in the first place — every one is
            // a hang seam whose leading comment already emits real hardlines — but
            // "redundant" is not "inert": `arena_fits` returns false the moment its walk
            // reaches a `BreakParent`, and that walk continues into the REST commands, so
            // an unscoped node here also collapses the flat measurement of every SIBLING
            // group before it. The hung value's own group is exactly such a sibling — a
            // conditional constraint printed `(A extends B⏎↹? C⏎↹: D) // t` where its
            // comment-free twin, and prettier, print it flat. The scoped node arms a
            // pending flush instead: the group owning the next line opportunity breaks,
            // one with none stays flat.
            parts.push(d.flush_break());
        }
        d.concat(&parts)
    }

    /// Convenience over [`Self::with_stripped_paren_trailing`] for the hang site that
    /// emits the shell's leading run ITSELF (`as` / `satisfies`, whose own loop prints it
    /// inline): build `inner`'s type doc and append any trailing comment lifted from a
    /// stripped `original` shell in one call, so the caller doesn't repeat `inner`.
    /// `original` / `inner` are the seam's `(shell, unwrapped)` pair — equal when nothing
    /// was stripped, a no-op then.
    ///
    /// The lift's other half is [`Self::with_stripped_shell_value`], for the seams whose
    /// GAP emits that run: there the claim must travel with the lift, and one without the
    /// other is a double-print or a DROP. A site that reaches for this one is asserting it
    /// has no claim to make.
    pub(in crate::printer) fn build_hang_value_doc(
        &self,
        original: &TSType,
        inner: &TSType,
        trailing_block: TrailingBlock,
    ) -> DocId {
        self.with_stripped_paren_trailing(
            self.build_type_doc(inner),
            original,
            inner,
            trailing_block,
        )
    }

    /// Resolve a keyword→value head: the freeze verdict and the value window, together.
    /// The `as`/`satisfies` keyword, the predicate `is`, the mapped-type `]:` value and
    /// the alias `=` all face the same two-way choice —
    ///
    /// - **frozen** (an alone-on-line directive in the gap, `single_child_frozen`): the
    ///   window is the child's OWN start, deliberately UNWIDENED, so an in-shell
    ///   directive stays on the ordinary paths (`paren_interior_routed_inner` is the
    ///   seam that honors those), and the value is the verbatim slice;
    /// - **not frozen**: the shared paren-strip hang seam
    ///   ([`Self::keyword_value_stripped_paren_hang`]) picks the window and the value.
    ///
    /// One resolver because the two answers must agree: `value_start` is both the gate's
    /// window end and the emitter's claim end, and a head that derived them separately
    /// could gate on one window while claiming another — a dropped or double-printed
    /// comment. [`Self::build_keyword_value_doc`] is the matching value builder.
    ///
    /// A shell the trailing-run rule RETAINS is left whole by the hang seam itself, so
    /// every head gets it back unchanged and the shell's own emitter owns the
    /// retain/strip question. A **frozen** head still wins over both: a directive in the
    /// keyword gap freezes the child verbatim, which is a stronger claim on the same
    /// bytes.
    pub(in crate::printer) fn keyword_value_head<'t>(
        &self,
        gap_start: u32,
        child: &'t TSType,
    ) -> KeywordValueHead<'t>
    where
        'a: 't,
    {
        let frozen = self.single_child_frozen(gap_start, child);
        let hang = if frozen {
            StrippedParenHang::for_value(child, false)
        } else {
            self.keyword_value_stripped_paren_hang(child)
        };
        KeywordValueHead {
            gap_start: Some(gap_start),
            frozen,
            value_start: hang.value_start,
            child,
            value_type: hang.value_type,
            claimed_shell: hang.claimed_shell,
            routed: hang.routed,
        }
    }

    /// The two halves a STRIPPED shell owes its caller, around the caller's own value
    /// build: the **claim** that stands the shell's copy of the leading run down while this
    /// gap emits it ([`Self::with_claimed_shell_leading_run`]), and the **lift** that
    /// carries the shell's trailing gap out past the value
    /// ([`Self::with_stripped_paren_trailing`]).
    ///
    /// They travel together for the same reason
    /// [`Self::leading_edge_claim_and_start`] hands out its own pair in one call: the claim
    /// alone leaves the shell's trailing comment with no emitter (a DROP), and the lift
    /// alone leaves the leading run printed twice. Both are no-ops where nothing was
    /// stripped — `original` and `inner` are then the same node — so a caller reaching a
    /// hang seam can hand its build through unconditionally.
    ///
    /// `build` is the caller's value doc: the plain type doc at most seams
    /// ([`Self::build_keyword_value_doc`]), the annotation's union / intersection / simple
    /// arms at the `:`, the re-parenthesized operand at a prefix operator.
    pub(in crate::printer) fn with_stripped_shell_value(
        &self,
        claimed_shell: Option<Span>,
        original: &TSType,
        inner: &TSType,
        trailing_block: TrailingBlock,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        self.with_claimed_shell_leading_run(claimed_shell, || {
            let value_doc = build();
            self.with_stripped_paren_trailing(value_doc, original, inner, trailing_block)
        })
    }

    /// The value doc for a resolved [`Self::keyword_value_head`]: the frozen verbatim
    /// slice, or the hung value under the stripped shell's claim + lift
    /// ([`Self::with_stripped_shell_value`] — `trailing_block` per that seam).
    /// Reads the child off the head, so no caller can pair a head with the wrong node.
    pub(in crate::printer) fn build_keyword_value_doc(
        &self,
        head: &KeywordValueHead<'_>,
        trailing_block: TrailingBlock,
    ) -> DocId {
        self.build_keyword_value_doc_with(head, trailing_block, |value| {
            self.build_annotation_value_doc(value, AnnotationParens::AsWritten)
        })
    }

    /// [`Self::build_keyword_value_doc`] with the caller's own builder for the unfrozen
    /// value — the angle-bracket assertion's, whose union prints flat rather than by the
    /// annotation's hanging-indent rule. The freeze, the route, the claim and the lift are
    /// the head's and stay here.
    pub(in crate::printer) fn build_keyword_value_doc_with<'t>(
        &self,
        head: &KeywordValueHead<'t>,
        trailing_block: TrailingBlock,
        build: impl FnOnce(&'t TSType) -> DocId,
    ) -> DocId {
        if head.frozen {
            self.build_frozen_single_child_doc(head.child)
        } else if head.routed {
            // The paren-stripped inner, frozen, with any trailing shell-gap comment lifted
            // out after it so the strip stays lossless. `value_type` is already filtered to
            // a freeze target, which is the arm this scope takes here.
            self.build_routed_inner_doc(head.child, head.value_type, RoutedScope::Transparent)
        } else {
            self.with_stripped_shell_value(
                head.claimed_shell,
                head.child,
                head.value_type,
                trailing_block,
                || build(head.value_type),
            )
        }
    }
}
