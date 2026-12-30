// Paren pairs the output keeps: pairs the type's position requires, and redundant shells retained for a comment they hold.

use super::helpers::{TypeParenRule, outermost_paren, paren_shell_gaps, unwrap_parenthesized};
use super::{ArrowTailShell, Printer};
use crate::ast::{TSParenthesizedType, TSType};
use crate::printer::comments::TrailingBlank;
use crate::printer::{ShellLeadingRun, ShellPair};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::printing::has_newline_between;
use tsv_lang::source_scan::whole_word_at;

/// Which shell supplies the leading `//` run a **required** paren pair opens over — see
/// [`Printer::required_paren_open_run`], which resolves it, and
/// [`Printer::build_open_required_paren_doc`], which emits from it.
#[derive(Clone, Copy)]
pub(super) enum RequiredParenRun {
    /// The operand IS a redundant shell: the required pair collapses onto it and renders
    /// the shell's own deep interior gaps, carried here as [`paren_shell_gaps`]' two
    /// windows so the resolver and the emitter cannot come to mean different shells.
    Shell { leading: Span, trailing: Span },
    /// The shell sits at the operand's leading printed EDGE, and this is its claim: the
    /// pair opens over that region and the operand prints whole inside it.
    Edge(Span),
}

/// What [`Printer::after_closers`] found past a position: the first significant byte's
/// index, and the fact about the walk that [`Printer::restricted_type_token_follows`] reads.
struct AfterClosers {
    /// The first significant byte's index — past trivia and past every `)` crossed.
    index: usize,
    /// A line terminator between the last crossed `)` (or the start) and `index` — a
    /// newline inside an enclosing pair is reset by the `)` that closes it.
    newline_since_closer: bool,
}

impl<'a> Printer<'a> {
    /// Whether a `TSParenthesizedType` carries comments inside its parens, as
    /// `(has_leading, has_trailing)` flags — leading = between `(` and the inner
    /// type, trailing = between the inner type and `)`. Used both to decide
    /// whether redundant parens can be stripped and to emit the comments in place
    /// when they can't.
    ///
    /// ⚠️ **This is the SHALLOW, per-layer question, and its twin is deep.** The window
    /// stops at the DIRECT child, so on `((/* c */ T))` the outer layer reads `(false,
    /// false)` and the comment belongs to the inner one. That is right for every caller
    /// here — each is a per-layer descent or a per-layer emitter, and a layer that answers
    /// "clean" is precisely the one that may be peeled. A caller asking about the shell as
    /// a WHOLE — which is what a layout gate reading "does the author's shell hold a
    /// comment" wants, since redundant layers strip as a unit — must take
    /// [`paren_shell_gaps`] instead; asking this one
    /// there has twice produced a dropped or double-printed comment. The axis differs too:
    /// these flags are **to-emit**, while `paren_shell_gaps` returns bare spans the caller
    /// queries on whichever axis its question needs.
    pub(super) fn paren_inner_comment_flags(&self, p: &TSParenthesizedType) -> (bool, bool) {
        let inner = self.view.ty(p.type_annotation).span();
        (
            self.has_comments_to_emit_between(p.span.start, inner.start),
            // A pair an arrow's return type keeps holds the runs of the shells inside it.
            self.tail_shell_of(p).is_some()
                || !self.type_trailing_gap_claimed(inner.end, p.span.end)
                    && self.has_comments_to_emit_between(inner.end, p.span.end),
        )
    }

    /// What the arrow return type being built decided about `p`, when `p` is the pair it keeps
    /// ([`Printer::arrow_tail_shell`]).
    fn tail_shell_of(&self, p: &TSParenthesizedType) -> Option<ArrowTailShell> {
        self.arrow_tail_shell
            .get()
            .filter(|tail| tail.span == p.span)
    }

    /// Whether `ty`'s outermost shell is the pair the arrow return type being built keeps.
    pub(super) fn is_arrow_tail_shell(&self, ty: &TSType) -> bool {
        outermost_paren(ty).is_some_and(|p| self.tail_shell_of(p).is_some())
    }

    /// Whether the trailing gap `[start, end)` of a shell lies inside the region a retained
    /// arrow-return shell claims ([`Printer::claimed_type_trailing_run`]).
    pub(super) fn type_trailing_gap_claimed(&self, start: u32, end: u32) -> bool {
        self.claimed_type_trailing_run
            .get()
            .is_some_and(|claim| claim.start <= start && end <= claim.end)
    }

    /// Whether `ty` is a `TSParenthesizedType` that [`Self::build_parenthesized_type_unwrap_doc`]
    /// **retains** for a trailing comment that spans a line — a `//` anywhere but ahead of a
    /// member separator, or a multiline block ahead of a `[no LineTerminator here]` token
    /// ([`Self::paren_shell_retains_for_trailing_run`]) — the shell keeps its parens and
    /// opens over real hardlines, so the value owns its own break.
    ///
    /// The retention is what keeps the comment inside the parens the author wrote it in
    /// rather than deferring it past the closer (see that function). An enclosing layout
    /// reads this to know the value breaks *internally* and should therefore hug its `=`,
    /// exactly as a tuple or type literal does. The single predicate for the retain/strip
    /// question — that function consults this too, so an enclosing layout and the shell's
    /// own emission cannot disagree.
    pub(in crate::printer) fn paren_retains_for_trailing_run(&self, ty: &TSType) -> bool {
        outermost_paren(ty).is_some_and(|p| self.paren_shell_retains_for_trailing_run(p))
    }

    /// Build `ty`'s doc and wrap it in the parens an enclosing construct **requires**
    /// around it — unless `ty`'s own doc already prints a pair, in which case the required
    /// one is already on the page and `wrap` is skipped.
    ///
    /// The ENCLOSING-side reading of [`Self::paren_retains_for_trailing_run`]: a shell that
    /// rule retains emits its own `(`…`)`, so a caller adding the required pair on top
    /// minted a SECOND one the author never wrote — `keyof ((⏎↹A extends B ? C : D // c⏎))`
    /// where the comment-free authoring prints `keyof (A extends B ? C : D)`. Four sites
    /// asked the question independently (prefix-operator operand, the shared
    /// `build_type_doc_maybe_parens` default arm, array element, indexed-access object) and
    /// all four were wrong the same way; they share it here instead, so a fifth cannot
    /// drift. The rule the divergence catalog states for the shell's own side is the same
    /// one: *a comment never changes which parens are retained, only where it renders once
    /// they are.*
    ///
    /// `wrap` receives the operand doc and supplies the pair — callers differ in what rides
    /// inside it (a bare pair, an `indent`, a following `[]` suffix), so the shape is the
    /// caller's and only the *decision* is shared.
    ///
    /// The prefix operator needs that decision a **second** time, before this: it is the
    /// only required-pair position that also has a keyword→value hang seam, and the hang
    /// would strip the shell before it ever reached here. Both asks read the one predicate.
    pub(super) fn build_required_paren_operand_doc(
        &self,
        ty: &TSType,
        wrap: impl FnOnce(DocId) -> DocId,
    ) -> DocId {
        let operand_doc = self.build_type_doc(ty);
        if self.paren_retains_for_trailing_run(ty) {
            return operand_doc;
        }
        wrap(operand_doc)
    }

    /// `ty` in the pair `needs_parens` asks for ([`Self::build_required_paren_pair_doc`]),
    /// or bare where it asks for none — the entry an annotation's arrow return takes
    /// ([`Self::build_annotation_value_doc`]). The postfix chain asks `needs_parens` itself
    /// at each level ([`Self::build_postfix_type_doc`]), since its bare arm descends the
    /// chain rather than re-entering [`Self::build_type_doc`].
    pub(super) fn build_required_paren_pair_operand_doc(
        &self,
        ty: &TSType,
        needs_parens: TypeParenRule,
    ) -> DocId {
        if !needs_parens(self, ty) {
            return self.build_type_doc(ty);
        }
        self.build_required_paren_pair_doc(ty)
    }

    /// [`Self::build_required_paren_operand_doc`] for the sites that OWN their shell's
    /// leading run and wrap the operand in the plain pair — an **array element** and an
    /// **indexed-access object** ([`Self::build_postfix_type_doc`]), each hanging its own
    /// suffix (`[]`, `[K]`) outside it, and an arrow return
    /// ([`Self::build_required_paren_pair_operand_doc`]). The optional tuple element is
    /// another such site and already asks this question, one layer up
    /// (`ShellLeadingRun::Here`); the other callers of the seam have an upstream emitter for
    /// the run (the prefix operator's keyword→value hang, the shared default arm's union /
    /// conditional callers) and must not.
    ///
    /// A shell whose leading gap holds a `//` opens over hardlines
    /// ([`Self::build_open_required_paren_doc`]). Without that these sites reached the
    /// shell's STRIPPED arm — which emits the run and the inner with no parens of its own —
    /// and closed the caller's bare pair around the result: `(// c⏎N extends O ? P : Q)[]`,
    /// the `(` glued on the comment's line with no space, the operand never indented into
    /// the shell, and the `)` welded onto its tail. That is exactly the third form
    /// `build_open_required_paren_doc` exists to prevent, and it was reached at the
    /// required-pair positions that never asked for it — a fixed point that reparses, so no
    /// gate sees it.
    pub(super) fn build_required_paren_pair_doc(&self, ty: &TSType) -> DocId {
        let d = self.d();
        if !self.paren_retains_for_trailing_run(ty)
            && let Some(run) = self.required_paren_open_run(ty)
        {
            return self.build_open_required_paren_doc(ty, run);
        }
        // The other half — a shell RETAINED for its trailing run — opens downstream:
        // `build_required_paren_operand_doc` hands it to its own emitter untouched.
        self.build_required_paren_operand_doc(ty, |operand| {
            d.concat(&[d.text("("), operand, d.text(")")])
        })
    }

    /// Whether the pair [`Self::build_required_paren_pair_doc`] emits renders OPEN
    /// over hardlines — the shell **retained** for its trailing run (which opens wherever
    /// it is built), or **opened** for a leading `//`, which needs the pair to be required
    /// in the first place.
    ///
    /// Paired with that builder so the enclosing `=`'s hug gate
    /// (`value_owns_its_comment_break`) asks the same question the builder answers: a value
    /// that breaks *internally* keeps its head on the `=` line. When the two disagreed the
    /// indexed access printed `type A =⏎↹( // c⏎↹↹B extends C ? D : E⏎↹)[K]` where its array
    /// twin — the same shell, the same comment — printed `type A = ( // c⏎↹B …⏎)[]`, so one
    /// question had two answers at sibling positions.
    pub(in crate::printer) fn required_paren_pair_opens(
        &self,
        ty: &TSType,
        needs_parens: TypeParenRule,
    ) -> bool {
        self.paren_retains_for_trailing_run(ty)
            || self.required_paren_pair_opens_for_leading_run(ty, needs_parens)
    }

    /// The LEADING-`//` half of [`Self::required_paren_pair_opens`], and the half
    /// [`Self::build_required_paren_pair_doc`] opens itself — deliberately
    /// disjoint from the retained half, which opens downstream through the shell's own
    /// emitter, so the builder's two arms partition rather than race.
    pub(super) fn required_paren_pair_opens_for_leading_run(
        &self,
        ty: &TSType,
        needs_parens: TypeParenRule,
    ) -> bool {
        !self.paren_retains_for_trailing_run(ty)
            && needs_parens(self, ty)
            && self.required_paren_open_run(ty).is_some()
    }

    /// Which shell supplies the leading `//` run a **required** pair around `ty` opens
    /// over — the whole question [`Self::build_open_required_paren_doc`] then emits from.
    ///
    /// Both answers are the same fact one link apart: a redundant shell strips, so its
    /// run lands where the required pair's own `(` now sits, and the pair is therefore
    /// that run's only emitter. The shell is not always `ty` itself — it can sit at
    /// `ty`'s leading printed EDGE (`(⏎// c⏎B) extends C ? D : E` as an optional tuple
    /// element or a later intersection member), where the run still lands just inside the
    /// pair. Reading only the first spelling left the edge case in the glued third form
    /// `build_open_required_paren_doc` exists to prevent, at exactly the positions that
    /// have no enclosing gap to widen instead.
    ///
    /// ⚠️ "no enclosing gap" is the whole licence for the EDGE arm, so it declines
    /// wherever a gap above already claimed that run — a union member's `|` gap does
    /// exactly this for an intersection member whose own first member is the shell, and
    /// opening the pair as well printed the comment twice
    /// ([`comments.md`](../../../../docs/comments.md) hazard 3). The gates that ask this
    /// question all run BEFORE any claim is set, so the filter is inert for them and
    /// decides only at emission, which is the only place two emitters could collide. The
    /// SHELL arm takes it too, and needs its own statement of why: no *descent* can have
    /// claimed that run ([`Self::leading_edge_shell`] declines outright where the pair
    /// around the shell opens), but an intersection's first-member HOIST claims the shell
    /// directly rather than by descending into it.
    pub(super) fn required_paren_open_run(&self, ty: &TSType) -> Option<RequiredParenRun> {
        // The `let` is implied by the predicate, which is itself keyed on
        // [`outermost_paren`] — it is spelled out to carry the shell here rather than have
        // the emitter re-derive the window the predicate just measured.
        if self.stripped_paren_hang_has_breaking_leading_run(ty)
            && let Some(shell) = outermost_paren(ty)
        {
            let (leading, trailing) = paren_shell_gaps(self.view, shell);
            // The same "no enclosing gap" licence the EDGE arm below takes, and for the
            // same reason: an intersection's first-member HOIST claims exactly this
            // window (it emits the run above the whole intersection and hands the member
            // to the ordinary builder), so opening the pair here printed it a second time
            // ([`comments.md`](../../../../docs/comments.md) hazard 3) —
            // `type T = // c⏎↹( // c⏎↹↹B & C⏎↹) & D`. The arm once needed none, on the
            // reading that [`Self::leading_edge_shell`] declines the descent wherever this
            // pair opens, so no gap could have claimed it; that covers the DESCENT's
            // claims and not the hoist's, which is a claim over the shell itself.
            if !self.shell_leading_run_claimed(shell.span.start, leading.end) {
                return Some(RequiredParenRun::Shell { leading, trailing });
            }
        }
        self.leading_edge_shell_line_comment_claim(ty)
            .filter(|claim| !self.shell_leading_run_claimed(claim.start, claim.end))
            .map(RequiredParenRun::Edge)
    }

    /// Emit a **required** pair OPEN around its operand, with the shell's leading run
    /// rendered inside it: `(⏎↹// c⏎↹T⏎)`.
    ///
    /// The shape [`Self::build_parenthesized_type_unwrap_doc`]'s retain arm produces, and
    /// the one a parenthesized **union** operand already reaches through
    /// [`Self::build_parenthesized_union_doc`] — offered here so the operands that are
    /// not unions can reach it too. Glued instead (`(// c⏎↹T)?`), the `(` sits on the
    /// comment's line and the `)` on the type's, which is a third form neither the union
    /// spelling of the same position nor prettier produces.
    ///
    /// `run` names which shell the comments come from ([`Self::required_paren_open_run`]):
    ///
    /// - [`RequiredParenRun::Shell`] — the operand IS the shell, so the required pair
    ///   collapses onto it and the **deep** gaps are rendered (outermost `(` to
    ///   fully-unwrapped inner, and back), which is what keeps a doubly-nested shell
    ///   (`((// c⏎T))`) at one pair with its comment — sitting between the two `(`s —
    ///   still found;
    /// - [`RequiredParenRun::Edge`] — the shell is one link inside, so the pair opens over
    ///   its claim and the operand prints WHOLE inside, with that run claimed
    ///   ([`Self::with_claimed_shell_leading_run`]) so the shell declines its own copy.
    ///   There is no trailing gap: the `)` is synthesized directly after the operand.
    pub(super) fn build_open_required_paren_doc(
        &self,
        ty: &TSType,
        run: RequiredParenRun,
    ) -> DocId {
        match run {
            RequiredParenRun::Shell { leading, trailing } => self.build_open_paren_shell_doc(
                leading.start,
                leading.end,
                self.build_type_doc(unwrap_parenthesized(self.view, ty)),
                trailing.start,
                trailing.end,
            ),
            RequiredParenRun::Edge(claim) => {
                let end = ty.span().end;
                self.build_open_paren_shell_doc(
                    claim.start + 1,
                    claim.end,
                    self.with_claimed_shell_leading_run(Some(claim), || self.build_type_doc(ty)),
                    end,
                    end,
                )
            }
        }
    }

    /// The retained-shell OPEN shape, in one place: `(` + the author's glued `//` if any +
    /// the rest of the leading run, the type and the trailing run one level in, then the
    /// `)` on its own line. Both sites that produce it share this — the **required**-pair
    /// opener above and [`Self::build_parenthesized_type_unwrap_doc`]'s **retain** arm,
    /// which is where the shape came from — because they are one emitter answering one
    /// question, and a four-node doc skeleton hand-rolled twice is exactly the pair that
    /// drifts: when the opening-delimiter glue rule arrived it had to be added to both, and
    /// a shell reached through the arm that missed it would render a third form neither
    /// authoring produces. The two windows differ and that is the callers' business — the
    /// opener passes the DEEP one (outermost `(` to fully-unwrapped inner, so a nested
    /// `((// c⏎T))` collapses to the single pair), the retain arm its own shallow gaps.
    pub(super) fn build_open_paren_shell_doc(
        &self,
        paren_open: u32,
        inner_start: u32,
        inner_doc: DocId,
        inner_end: u32,
        paren_close: u32,
    ) -> DocId {
        let d = self.d();
        // A `//` the author glued to the `(` keeps that line, as at every other opening
        // delimiter (`split_open_delimiter_glued_run`); the rest of the run resumes
        // below it, inside the shell.
        let (glued, resume) = self.split_open_delimiter_glued_run(paren_open, inner_start);
        let mut body: DocBuf = DocBuf::new();
        self.push_paren_shell_leading_run(
            &mut body,
            resume,
            inner_start,
            ShellLeadingRun::Here,
            ShellPair::Kept,
        );
        body.push(inner_doc);
        // The author BLANK above an own-line comment SURVIVES here, unlike at the hang
        // seams the plain spelling serves ([`TrailingBlank`]): this run's destination is
        // the gap it was written in — the shell is RETAINED, so the run stays between the
        // author's own parens, on the author's own lines — and a stationary run is exactly
        // what `isPreviousLineEmpty` still reads a blank above. Prettier offers no oracle
        // (it strips the shell and carries the whole run out past the `;`), so this is
        // tsv's own rule, the same one every non-deferred trailing run already follows
        // ([`Self::push_adjacent_blank_hardline`]).
        self.push_trailing_comments_in_range_blank(
            &mut body,
            inner_end,
            paren_close,
            TrailingBlank::Keep,
        );
        let mut parts: DocBuf = smallvec![d.text("(")];
        parts.extend(glued);
        parts.push(d.indent_hardline(d.concat(&body)));
        parts.push(d.hardline());
        parts.push(d.text(")"));
        d.concat(&parts)
    }

    /// The [`Self::paren_retains_for_trailing_run`] answer for an already-matched shell.
    pub(super) fn paren_shell_retains_for_trailing_run(&self, p: &TSParenthesizedType) -> bool {
        // A **line** comment retains the shell wherever it sits (one carve-out below): a
        // trailing run of single-line blocks stays inline and the shell still strips. The
        // question is asked as the line-comment one directly, not as a
        // [`Self::paren_inner_comment_flags`] tuple — a line comment is never owned, so
        // "has a trailing line comment" already implies "has a trailing comment to emit".
        // The leading gap is deliberately NOT consulted: a leading comment takes its own
        // real `hardline` either way, so it neither adds to nor cancels the retention.
        //
        // The window is [`paren_shell_gaps`]'s DEEP trailing half, which is why that pair
        // is one function: asking only the outer layer's own trailing gap (empty, a `// t`
        // sitting one layer in) called `((⏎// c⏎A // t⏎))` stripped while the inner pair
        // retained and printed the leading run itself, beside the enclosing gap's copy —
        // a DOUBLE-PRINT.
        if self.tail_shell_of(p).is_some() {
            return true;
        }
        let (_, trailing) = paren_shell_gaps(self.view, p);
        if self.type_trailing_gap_claimed(trailing.start, p.span.end) {
            return false;
        }
        if self.has_line_comments_between(trailing.start, trailing.end) {
            return !self.type_member_separator_follows(p.span.end);
        }
        // A **multi-line** block retains it only where the token after the shell may not
        // follow a line break ([`Self::restricted_type_token_follows`]): inlined there,
        // the comment's own interior newline is the line terminator the grammar forbids,
        // so the stripped form is dead (`(A /* a⏎b */) extends B ? C : D` →
        // `A /* a⏎b */ extends …`, which no parser reads as a conditional — prettier
        // emits exactly that, cataloged) or means something else (`(A /* a⏎b */)[]` at
        // the top of a type alias reads as `type X = A;` plus an array expression
        // statement). Everywhere else the block inlines and the shell strips, matching
        // prettier: a `;`, a `|`, a `>` all follow it across a line. The multi-line term is
        // asked LAST — the scan is a short source walk, and the block is rare. It is asked
        // ON PAGE, the layout-gate axis, where the expression-side sites ask the emit one
        // ([`Self::has_line_spanning_comments_to_emit_between`]); the two agree here by
        // construction, since a comment in the trailing gap precedes only the `)` and
        // ownership binds a glued block to a NODE's first token, so none of them is owned.
        self.has_multiline_block_comments_on_page_between(trailing.start, trailing.end)
            && self.restricted_type_token_follows(p.span.end)
    }

    /// Whether a token a type may not precede across a line break follows `pos` — past
    /// trivia and past any `)` closers ([`Self::after_closers`]): the postfix `[` of an
    /// array or indexed-access type, an optional tuple element's `?`, or a conditional type's
    /// `extends` — `[no LineTerminator here]` positions, where TypeScript's
    /// `parsePostfixTypeOrHigher` and `parseType` stop at `scanner.hasPrecedingLineBreak()`
    /// (acorn and tsv likewise). The other such token, an arrow's `=>`, is not read off the
    /// source: the arrow's return type names the pair it keeps
    /// ([`Printer::arrow_tail_shell`]). A tuple's `?` is told from a conditional's by what follows
    /// it: only the element's is followed by `,` or `]`, and the conditional's `?` binds a
    /// whole type ahead of it that may break.
    ///
    /// A crossed `)` is an enclosing layer that strips along with this one — the shell's
    /// own outer layers, or the pair around a one-member composite whose sole member this
    /// shell is (`(& (K /* a⏎b */)) extends L`), where the comment sits in the INNER shell
    /// and the restricted token follows the OUTER closer.
    ///
    /// ⚠️ A line terminator between the last closer and the token says the token is NOT
    /// the shell's follower — that is the restriction itself. `type Q = (A /* c⏎d */)⏎⏎[]`
    /// is an alias and then an array expression statement, and reading its `[` here
    /// retained a shell whose real follower is `;`; the reparse, seeing the `;` the
    /// printer put there, then stripped it — two passes, two forms. A newline BEFORE a
    /// crossed `)` is inside the enclosing pair and restricts nothing (`((A /* c⏎d */)⏎)
    /// extends B` is a conditional); one inside a comment counts like any other.
    fn restricted_type_token_follows(&self, pos: u32) -> bool {
        let bytes = self.source.as_bytes();
        let Some(after) = self.after_closers(pos) else {
            return false;
        };
        if after.newline_since_closer {
            return false;
        }
        let i = after.index;
        match bytes[i] {
            b'[' => true,
            // Only trivia can sit between a tuple element's `?` and its `,` / `]`, so the
            // closer-crossing walk is reused here purely as the trivia skip.
            b'?' => self
                .byte_after_closers(i as u32 + 1)
                .is_some_and(|b| matches!(b, b',' | b']')),
            b'e' => whole_word_at(bytes, i, b"extends"),
            _ => false,
        }
    }

    /// The first significant source byte after `pos`, looking through trivia and through
    /// any `)` closers — the shared scanner behind
    /// [`Self::type_member_separator_follows`],
    /// [`Self::conditional_branch_colon_follows`] and
    /// [`Self::restricted_type_token_follows`]. A crossed `)` is an enclosing layer,
    /// redundant or retained, and either way cannot separate this construct from the
    /// break that follows it. `None` at end of source.
    fn byte_after_closers(&self, pos: u32) -> Option<u8> {
        self.after_closers(pos)
            .map(|after| self.source.as_bytes()[after.index])
    }

    /// The walk behind [`Self::byte_after_closers`], with the fact the restricted-token
    /// reading also needs: whether a line terminator sits between the last crossed `)` (or
    /// `pos`) and the byte found.
    fn after_closers(&self, pos: u32) -> Option<AfterClosers> {
        let bytes = self.source.as_bytes();
        // Just past the last crossed `)`, or `pos`.
        let mut from = pos;
        loop {
            let index = self.next_significant_byte(from, bytes.len() as u32)?;
            if bytes[index] != b')' {
                return Some(AfterClosers {
                    index,
                    newline_since_closer: has_newline_between(self.source, from, index as u32),
                });
            }
            from = index as u32 + 1;
        }
    }

    /// Whether a union / intersection member separator (`|` / `&`) immediately follows
    /// `pos` in source — looking through trivia and through any `)` closers. A crossed
    /// `)` is usually an enclosing redundant layer, which strips along with the shell
    /// and so cannot separate it from the member break; it can also be a RETAINED
    /// closer (a parenthesized union inside an intersection, `B & (A | (C // c)) & D`),
    /// and the licence is deliberately granted there too: the stripped comment then
    /// flushes inside that retained construct, before its `)`, converging onto the
    /// sanctioned union-fit form (`union_intersection_retained_paren_line_comment`) —
    /// still lossless, still one pass.
    ///
    /// This is the one carve-out from the retain rule above, scoped to exactly its
    /// argument: a separator means a per-member break ends the output line right after
    /// this construct, so a deferred trailing comment flushes where it was written —
    /// lossless, the position carrying no signal (the `union_intersection_parens_line_comment`
    /// form, matching prettier). Where nothing but the statement's own tail follows, the
    /// deferred run would escape past the `;` onto a line the reparse cannot re-break —
    /// non-idempotent — so the shell is retained instead
    /// (`type_suffix_trailing_comment_union_member`). A `|`/`&` after a type occurs only
    /// as a member separator, so the byte answers the structural question directly. The
    /// forced break the strip pairs with is flush-scoped (`DocArena::flush_break`), so
    /// the licence never breaks a group the flush doesn't land in — see
    /// [`Self::build_parenthesized_type_unwrap_doc`]'s trailing arm.
    fn type_member_separator_follows(&self, pos: u32) -> bool {
        matches!(self.byte_after_closers(pos), Some(b'|' | b'&'))
    }

    /// Whether a conditional type's `:` still follows `pos` — the branch-position reading
    /// of the same carve-out [`Self::type_member_separator_follows`] states for members.
    ///
    /// A nested-conditional branch's redundant shell is stripped (the branch prints the
    /// clarity pair it decides on, not the one the author typed), so a trailing line
    /// comment in that shell is deferred. That is lossless exactly while the enclosing
    /// conditional still has its `:` to come: the arm break ends the output line right
    /// after this branch and the run flushes on the branch it was written on. In the
    /// FALSE position nothing but the statement's own tail follows, so the same deferral
    /// carries the `//` past the `;` — onto a line the reparse cannot re-break, which is
    /// non-idempotent — and the shell is retained instead.
    ///
    /// Asked of the SOURCE rather than of a true/false flag because the answer is about
    /// what follows the whole nest: an inner false branch inside an outer TRUE branch
    /// (`A extends B ? (C extends D ? E : (F ? G : H // c)) : I`) still has the outer
    /// `:` to flush against, and the `)`-crossing walk finds it.
    pub(super) fn conditional_branch_colon_follows(&self, pos: u32) -> bool {
        matches!(self.byte_after_closers(pos), Some(b':'))
    }

    /// The pair an arrow's return type keeps ([`Printer::arrow_tail_shell`]), open around the
    /// fully unwrapped type and every comment of the shells between them. The leading window
    /// is the deep one, so a `//` glued to a stripped inner `(` keeps the outer `(` line.
    fn build_arrow_tail_shell_doc(&self, p: &TSParenthesizedType, tail: ArrowTailShell) -> DocId {
        let d = self.d();
        let core = self.printed_operand(self.view.ty(p.type_annotation));
        if tail.tight {
            // No inner shell is built, so nothing else prints its comments.
            let tight = d.parens(self.build_type_doc(core));
            return self.build_open_paren_shell_doc(
                p.span.start,
                core.span().start,
                tight,
                tail.run_start,
                p.span.end,
            );
        }
        let claim = Span::new(tail.run_start, p.span.end);
        let outer = self.claimed_type_trailing_run.replace(Some(claim));
        let (edge_claim, start) = self.leading_edge_claim_and_start(false, core);
        let inner = self.with_claimed_shell_leading_run(edge_claim, || self.build_type_doc(core));
        self.claimed_type_trailing_run.set(outer);
        self.build_open_paren_shell_doc(p.span.start, start, inner, tail.run_start, p.span.end)
    }

    /// Unwrap a parenthesized type, preserving any comments inside the parens.
    ///
    /// Block comments are emitted inline: `(/* c */ a)` → `/* c */ a`
    /// Line comments use `line_suffix` to defer to end of the rendered line, plus
    /// `flush_break` to break exactly the group the deferred run flushes in:
    /// `(a // comment\n) | b` → `| a // comment\n| b`
    /// `(a // comment\n) & b` → `a & // comment\nb`
    pub(super) fn build_parenthesized_type_unwrap_doc(&self, p: &TSParenthesizedType) -> DocId {
        let d = self.d();
        let paren_open = p.span.start;
        let inner_type = self.view.ty(p.type_annotation);
        let inner_start = inner_type.span().start;
        let inner_end = inner_type.span().end;
        let paren_close = p.span.end;
        if let Some(tail) = self.tail_shell_of(p) {
            return self.build_arrow_tail_shell_doc(p, tail);
        }
        let (mut has_leading, has_trailing) = self.paren_inner_comment_flags(p);
        // The enclosing keyword→value gap already claims this shell's leading run: the
        // shell sits at the value's leading EDGE, so the run belongs to that gap's
        // emitter — which is also where the reparse finds it. Emitting it here as well
        // would print it twice; emitting it here INSTEAD gave it a bare `hardline` at this
        // shell's own indent, never the gap's continuation indent, so the two passes
        // disagreed (`Printer::with_claimed_shell_leading_run`).
        // A claimed run that holds an alone-on-line format-ignore directive carries a
        // second fact with it: the claim is what puts the directive in the enclosing gap,
        // which is the only placement that survives tsv's own floor, and the stripped
        // inner is what the directive then freezes. Read HERE rather than at the claiming
        // gap because this is the one emitter that knows the run was claimed at all —
        // every gap that can claim a leading-edge shell would otherwise have to repeat it.
        // The scope is the whole inner, composite and all — a first-member-only freeze would
        // normalize operands the paren-free authoring of the same directive keeps, and
        // prettier freezes the whole inner here too. That is `RoutedScope::Whole`'s rule,
        // spelled as the bare [`Printer::build_frozen_single_child_doc`] rather than through
        // [`Printer::build_routed_inner_doc`]: this arm is reached only with BOTH shell gaps
        // comment-free, so the trailing lift that seam adds has nothing to carry.
        let mut routed_under_claim = None;
        if has_leading && self.shell_leading_run_claimed(paren_open, inner_start) {
            has_leading = false;
            routed_under_claim = self.paren_shell_routed_inner(p);
        }
        if !has_leading && !has_trailing {
            return match routed_under_claim {
                Some(inner) => self.build_frozen_single_child_doc(inner),
                None => self.build_type_doc(inner_type),
            };
        }

        // A **line** comment in the trailing gap keeps its place INSIDE the parens, so
        // the shell is retained and opens rather than being stripped: the comment runs
        // to end of line, so `)` cannot follow it. This is the treatment every other
        // bracketed type region gives its own trailing gap, the value-position paren
        // already gives its own (`const e = (⏎x // c⏎);`), and the already-retained
        // union / intersection shells give theirs — so the question is answered one way.
        // Stripping instead carried the comment out to end-of-line, re-binding it from
        // the parenthesized type to the whole statement and landing it on a line that
        // may already hold one, where the two weld irreversibly; it also emitted a
        // `break_parent` for a break the reparse could not reproduce, the parens being
        // gone (F1). See
        // [conformance_prettier_ts_comments.md](../../../../../docs/conformance_prettier_ts_comments.md)
        // §Comment relocation.
        // The one exception, folded into the predicate: a member a `|`/`&` separator
        // immediately follows, whose per-member break ends the line right after it — the
        // stripped comment still trails the member it was written on, lossless, the
        // carve-out §Comment Position Philosophy names
        // (`union_intersection_parens_line_comment`; the last member has no separator
        // and retains — `type_suffix_trailing_comment_union_member`).
        if self.paren_shell_retains_for_trailing_run(p) {
            // ⚠️ **The retained shell's leading region reaches past its own gap.** A
            // redundant shell at the inner's leading printed EDGE (`(⏎(// c⏎A) & B // t⏎)`)
            // strips, so its run lands just inside THIS `(` — physically in this shell's
            // leading region, and exactly where the reparse reads it back. Left to the
            // inner's own emitter it printed from wherever that type built it: inside the
            // groups the inner had opened (a conditional inner BROKE on the pass that had
            // the edge shell and stayed flat on the pass that did not) and at the indent
            // that type chose (a nested intersection took one level too many). The window
            // widens over the run and the shell stands down under the claim — one emitter
            // for one gap, on both passes ([`Self::leading_edge_claim_and_start`], the
            // pair every such gap takes).
            //
            // No enclosing gap can have claimed it first: a layer the trailing-run rule
            // retains STOPS the leading-edge descent ([`Self::head_layer_peels`]), because
            // this pair prints its `(` ahead of everything inside it — so this is the
            // innermost gap that can own the run, and the only one.
            let (edge_claim, run_start) = self.leading_edge_claim_and_start(false, inner_type);
            return self.build_open_paren_shell_doc(
                paren_open,
                run_start,
                self.with_claimed_shell_leading_run(edge_claim, || self.build_type_doc(inner_type)),
                inner_end,
                paren_close,
            );
        }

        let mut parts: DocBuf = DocBuf::new();
        let mut needs_break = false;

        // Leading comments: between `(` and inner type. A line comment terminates at
        // end-of-line, so it takes a `hardline` rather than `line_suffix` — deferring
        // it would push it past the end of the enclosing construct and can produce
        // invalid output (`[// leading a, b]`).
        // A stripped shell is a seam like any other: a block run glued to a union inner's
        // first member is handed INTO the union ([`Self::union_seam_run_handoff`], the
        // list seams' claim), which prints it after the pipe its broken layout
        // synthesizes — printed here, ahead of the union, it landed AHEAD of that pipe
        // (`(/*1*/ | A // c⏎| B)` → `/*1*/ | A`), a form the reparse — the shell gone —
        // reads as glued to the authored pipe and re-binds (`| /*1*/ A`): a two-pass
        // break, the same one the value seams closed. The run emitter stops at the claim.
        // Asked of the effective inner ([`Self::unwrap_redundant_parens`]): a comment-free
        // layer between this shell and the union (`(/*1*/ (| A // c⏎| B))`) strips too,
        // and the run is glued across it all the same.
        let effective_inner = self.unwrap_redundant_parens(inner_type);
        let handoff = if has_leading {
            self.union_seam_run_handoff(paren_open + 1, effective_inner)
        } else {
            None
        };
        if has_leading {
            needs_break |= self.push_paren_shell_leading_run(
                &mut parts,
                paren_open,
                handoff.unwrap_or(inner_start),
                ShellLeadingRun::Here,
                ShellPair::Stripped,
            );
        }

        // ⚠️ No freeze on this path, even though the run it just printed may be an
        // alone-on-line directive: the gap that prints its own run is the union MEMBER's,
        // whose sanctioned form puts the run after the `| ` it synthesizes
        // (`| // prettier-ignore⏎  {x:  1}`). That is a separator-trailing placement, which
        // tsv's own floor reads as INERT — so a first pass that froze there would lose the
        // freeze on the second and break F1. The freeze belongs to the placements that keep
        // the directive's own line: the claim above, and the heads that emit the gap
        // themselves ([`StrippedParenHang::routed`]).
        parts.push(match (handoff, effective_inner) {
            (Some(_), TSType::Union(u)) => self.build_union_value_doc(paren_open + 1, u).doc,
            _ => self.build_type_doc(inner_type),
        });

        // Trailing comments: between inner type and `)`. A block stays inline; a line
        // comment defers to end of line and forces the break.
        //
        // ⚠️ The break is load-bearing where the stripped shell has a SIBLING after it:
        // `(a // c) | b` must break the enclosing union so the comment stays on `a`
        // (`union_intersection_parens_line_comment`) — flat, the deferred comment flushes
        // past `| b` and ends up documenting the whole statement instead of the member it
        // was written on. Where there is no sibling the break escapes to the
        // enclosing assignment and splits it after the `=` for nothing — and that split is
        // NOT reproducible (the reparse has no parens left to re-break it), so it was
        // non-idempotent. That case is absorbed at the assignment, by
        // `value_owns_its_comment_break`, which is where the "does the value actually
        // break?" question already lives.
        //
        // `flush_break`, not `break_parent`: the unscoped break also forced every
        // INTERMEDIATE group — a shell nested one composite deep (`B & (A // c) | C`,
        // the shell ending an intersection inside a union member) broke that
        // intersection too, a break the reparse cannot reproduce once the comment sits
        // in the union's member gap (a 2-pass convergence,
        // `type_suffix_trailing_comment_nested_composite`). The flush-scoped node
        // forces only the group the deferred run actually flushes in: the union (its
        // member separator is the next line opportunity) breaks, the intersection —
        // with no line after the suffix — prints flat, which is both formatters'
        // fixed point.
        if has_trailing {
            needs_break |= self.push_trailing_comments_in_range(&mut parts, inner_end, paren_close);
        }

        if needs_break {
            parts.push(d.flush_break());
        }
        d.concat(&parts)
    }
}
