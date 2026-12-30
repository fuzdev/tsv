// Type annotation printing for TypeScript
//
// Handles printing of type annotations (`: Type`) with various contexts:
// - Simple type annotations
// - Width-aware wrapping for type arguments
// - Return type annotations

use super::helpers::{
    TypeParenRule, type_args_should_wrap_for_return_type, type_operator_operand_rule,
    unwrap_parenthesized,
};
use super::union_intersection::union_member_parens;
use super::{CommentSpacing, Printer, ShiftRescan, TrailingBlock, UnionValueDoc};
use crate::ast::AstView;
use crate::ast::{self, TSType};
use crate::printer::ignore::RoutedScope;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;

/// The pair an arrow's return type keeps around the comment written last in it
/// ([`Printer::arrow_tail_shell`]).
#[derive(Clone, Copy)]
pub(crate) struct ArrowTailShell {
    /// The author's shell.
    pub(super) span: Span,
    /// Where the run the shell prints before its `)` opens: the end of the type's own text.
    pub(super) run_start: u32,
    /// Whether the type takes a pair of its own inside, which holds no comment.
    pub(super) tight: bool,
}

/// Which pair, if any, an annotation's **position** requires around its type — over and
/// above the parens the author wrote, which the type's own doc already prints.
///
/// The annotation emitters below build their value in three SHAPES, and the pair has to
/// reach all three or it is present at one arm and missing at another:
///
/// - an ordinary **type doc** — [`Printer::build_annotation_value_doc`], which every
///   value-building site asks instead of `build_type_doc` directly (the comment-free fast
///   path, the broke-after leading run, the plain fall-through, the `:`-gap hang);
/// - a **frozen** verbatim slice — [`frozen_annotation_parens`], the slicing rule, since
///   a source paren the freeze would drop as redundant is the very pair required here;
/// - a shell-**stripped** inner — [`Printer::wrap_annotation_required_pair`], the one
///   shape neither of the above covers, because the shell it would have kept is what was
///   stripped.
///
/// The hand-rolled `": (" + build_type_doc(inner) + ")"` the arrow callsite used instead
/// was none of them: an alternate-layout builder that reassembled the annotation from
/// parts and therefore ran no gap lookup at all, dropping every comment in the `:`→type
/// gap and in the authored shell ([`comments.md`](../../../../docs/comments.md)
/// hazard 4).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum AnnotationParens {
    /// The type prints exactly the parens the author wrote — every annotation position
    /// but the one below.
    AsWritten,
    /// An **arrow's return type**, where a function type needs the disambiguating pair:
    /// `(x: T): ((y: T) => T) =>`, never `(x: T): (y: T) => T =>`, whose second `=>`
    /// would read as the arrow's own.
    ArrowReturn,
}

/// The [`AnnotationParens::ArrowReturn`] predicate, in the `fn` shape
/// [`Printer::build_required_paren_pair_operand_doc`] takes. Reads through the author's
/// shell: `(x: T): ((y: T) => T) =>` needs the pair just as the shell-less spelling does,
/// and the shell is redundant *as a type* — only this position requires it.
fn arrow_return_needs_parens(printer: &Printer<'_>, ty: &TSType) -> bool {
    matches!(unwrap_parenthesized(printer.view, ty), TSType::Function(..))
}

/// Never — the annotation `:` gap's ordinary answer to "does this frozen child need a
/// pair of its own?", the `member_parens` predicate [`Printer::build_frozen_head_doc`]
/// takes. A source paren after `:` is redundant *as a type* and drops under the freeze;
/// this is exactly what [`Printer::build_frozen_single_child_doc`] hardcodes, named here
/// so the position can select it beside the arrow-return rule.
fn no_frozen_parens(_: &Printer<'_>, _ty: &TSType) -> bool {
    false
}

/// The freeze's paren rule for an annotation position — the `member_parens` predicate
/// [`Printer::build_frozen_head_doc`] slices by, so a frozen arrow return type keeps (or
/// re-synthesizes) the pair the grammar requires instead of dropping it as redundant.
///
/// A freeze must not unmake a pair the grammar requires: with the ordinary rule,
/// `: // prettier-ignore⏎((y: T) => T)` froze to `(y: T) => T` and the arrow's own `=>`
/// bound the reparse the other way.
fn frozen_annotation_parens(parens: AnnotationParens) -> TypeParenRule {
    match parens {
        AnnotationParens::AsWritten => no_frozen_parens,
        AnnotationParens::ArrowReturn => arrow_return_needs_parens,
    }
}

impl<'a> Printer<'a> {
    /// Build an annotation's value doc, adding the pair the POSITION requires around it.
    ///
    /// The required pair routes through [`Self::build_required_paren_pair_operand_doc`],
    /// so an authored shell that prints its own pair — one retained for a trailing `//`,
    /// or opened over a leading one — is not double-wrapped, and the shell's leading and
    /// trailing gaps keep their own emitter. `build_type_doc` alone would strip the
    /// redundant shell and print no pair at all, which is why the arrow callsite had to
    /// synthesize one.
    pub(in crate::printer) fn build_annotation_value_doc(
        &self,
        ty: &TSType,
        parens: AnnotationParens,
    ) -> DocId {
        match parens {
            AnnotationParens::AsWritten => self.build_type_doc(ty),
            AnnotationParens::ArrowReturn => {
                self.build_required_paren_pair_operand_doc(ty, arrow_return_needs_parens)
            }
        }
    }

    /// Add the position's required pair around a **shell-stripped** value.
    ///
    /// The strip's counterpart to [`Self::build_annotation_value_doc`]: an in-shell
    /// directive routes its inner out of the shell that held it, and the resulting doc
    /// is not a type doc, so the shell-aware routing inside
    /// `build_required_paren_pair_operand_doc` has nothing to read. The *freeze* answers
    /// the same question through its slice instead ([`frozen_annotation_parens`]); this
    /// is the one arm no slice covers, because the shell it would have kept is exactly
    /// what was stripped.
    fn wrap_annotation_required_pair(&self, value: DocId, parens: AnnotationParens) -> DocId {
        let d = self.d();
        match parens {
            AnnotationParens::AsWritten => value,
            AnnotationParens::ArrowReturn => d.concat(&[d.text("("), value, d.text(")")]),
        }
    }

    /// Build a Doc for a type annotation (e.g., `: number`)
    ///
    /// Handles comments between the colon and the type. For a line comment
    /// between `:` and the type, the comment stays inline after `:` with a
    /// hardline before the type (`: // c\n T`) so the line comment doesn't
    /// swallow what follows. Union types additionally INDENT the type; other
    /// types are not indented.
    /// The crate-public seam for [`build_type_annotation_doc`]: `tsv_svelte` needs
    /// it for a **destructuring** block binding pattern, whose braces it builds on
    /// its own comment-preserving path and which therefore has to append the `: T`
    /// tail explicitly.
    ///
    /// [`build_type_annotation_doc`]: Self::build_type_annotation_doc
    pub(crate) fn build_type_annotation_doc_public(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_type_annotation_doc(annotation)
    }

    /// The `: Type` doc for every annotation position but an arrow's return type — the
    /// [`AnnotationParens::AsWritten`] entry to [`Self::build_type_annotation_doc_parens`].
    pub(in crate::printer) fn build_type_annotation_doc(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_type_annotation_doc_parens(annotation, AnnotationParens::AsWritten)
    }

    /// [`Self::build_type_annotation_doc`] with the position's required pair
    /// ([`AnnotationParens`]) — the arrow return type's entry, and the only caller that
    /// passes anything but [`AnnotationParens::AsWritten`].
    fn build_type_annotation_doc_parens(
        &self,
        annotation: &ast::TSTypeAnnotation,
        parens: AnnotationParens,
    ) -> DocId {
        let annotation_type = self.view.ty(annotation.type_annotation);
        // Check for comments between `:` and the type
        let colon_end = annotation.span.start + 1; // After the `:`
        // A redundant paren shell with a leading line-comment run (`: (// c\n T)`) strips
        // to the same continuation-indent hang as bare `: // c\n T`; substitute the
        // unwrapped inner (`ty`) and widen the gap window (`type_start`) to its start so
        // the line-comment branch below fires — the outer paren would otherwise hide the
        // comment and the inline path would relocate it at a differing indent (a
        // non-idempotency). A mixed (leading block) or trailing shell hoists losslessly
        // too — the leading run via the continuation indent, the trailing comment via
        // `with_stripped_paren_trailing`. A shell with no leading line comment is returned
        // unchanged, so the block-comment / no-comment paths below preserve it in place.
        // A shell one SUFFIX down (`: (⏎// c⏎A)[]`) widens the window too, but hands the
        // value back whole — there is nothing to substitute — and names its own leading
        // run as this gap's to emit (`hang.claimed_shell`).
        let hang = self.keyword_value_stripped_paren_hang(annotation_type);
        let (type_start, ty) = (hang.value_start, hang.value_type);

        // Zero-comment gate over the `:`→type gap, computed once and reused by every
        // arm below (the union arm and the simple fall-through ask for this exact
        // range; a type annotation is among the most frequent TS constructs and a
        // comment inside one is rare). It also subsumes the line-comment check that
        // follows: ownership only ever binds a *block* comment (`owned ⇒ is_block`),
        // so a line comment is always in the to-emit set and no gap without to-emit
        // comments can hold one. The wrapping sibling
        // (`build_type_annotation_doc_with_wrapping`) already hoists this way.
        let gap_has_comments = self.has_comments_to_emit_between(colon_end, type_start);

        // Check if there's a line comment between : and the type
        if gap_has_comments && self.has_line_comments_between(colon_end, type_start) {
            // An own-line format-ignore directive in the gap takes the directive builder,
            // which freezes the value. Its placement is the one the emitter below gives any
            // own-line comment: both keep the directive's line, since a head-trailing
            // directive is inert under the placement classification and the relocated form
            // would lose the freeze on the second pass. Routed for
            // composite children too: a union child freezes via its own leading-run
            // walk, but the annotation owns the directive's emission either way. An
            // in-shell directive (`: (⏎// prettier-ignore⏎ T)`) routes the same way —
            // the shell strips and the paren-stripped inner freezes
            // (`paren_interior_routed_inner`).
            if self.member_gap_frozen(colon_end, annotation_type.span().start)
                || self.paren_interior_routed_inner(annotation_type).is_some()
            {
                return self.build_annotation_own_line_directive_doc(annotation, parens);
            }
            // The `:`→type gap is a value gap, so a line comment hangs the type through the
            // keyword→value emitter (`append_keyword_value_line_comments`): a comment on the
            // `:` line trails it, an own-line comment keeps its own line — it LEADS the type,
            // so own-line-ness is authorship — and the type drops one indent level, as at
            // `keyof` and the function type's `=>`. Each line comment terminates at
            // end-of-line — otherwise a following comment (or the type) is swallowed into its
            // text (`// a // b` reparses as one comment: a content loss). Uniform across
            // union, intersection, and simple types — see conformance_prettier.md §Uniform
            // forced-continuation indent. (Prettier pulls an own-line comment up and leaves
            // an intersection or simple type flush, so this diverges for those.)
            //
            // A *block* comment in this gap is handled by the else branch below, NOT
            // here: a newline-broken block compacts to the inline value-side position
            // (`a: /* c */ X`) rather than hanging — a deliberate, cataloged choice
            // (annotation_leading_block_prettier_divergence).
            // Type position: a trailing block lifted from the shell trails the type
            // inline before the terminator.
            let type_doc = self.with_stripped_shell_value(
                hang.claimed_shell,
                annotation_type,
                ty,
                TrailingBlock::Inline,
                || self.build_annotation_value_doc(ty, parens),
            );
            self.build_keyword_hang_doc(":", colon_end, type_start, type_doc)
        } else {
            // Handle unions/intersections with width-based breaking
            // Short: `param: Type1 | Type2`
            // Long: `param:\n\t| Type1\n\t| Type2`
            // Hugged: `param: {\n\t…\n} | null` (the union seam decides; see below)
            //
            // This pattern matches index signature type annotation handling.
            // For a non-hugging union and for intersections, wrap in group + indent + line
            // so they break after `:` and inherit breaking from this context's group.
            // Redundant comment-free parens are stripped first so `(A | B)` / `(A & B)`
            // get the bare layout (prettier strips them too); other parens keep the `_`
            // fall-through.
            let value_type = self.unwrap_redundant_parens(ty);
            // The stripped shell's pair ([`Printer::with_stripped_shell_value`]), on the
            // arms reached through a BLOCK run: an isolated own-line block strips a shell
            // here exactly as a `//` does on the branch above, so this gap emits the run
            // and the shell's trailing gap rides out past the value. No-ops on every
            // annotation that stripped nothing.
            self.with_stripped_shell_value(
                hang.claimed_shell,
                annotation_type,
                ty,
                TrailingBlock::Inline,
                || match value_type {
                    TSType::Union(u) => {
                        // The one union seam for every annotation position: a hugging
                        // union (`{ … } | null`) keeps `: ` glued — a parameter's annotation
                        // hugs exactly as a variable's or a property's does — and any other
                        // union hangs after the `:`.
                        self.build_annotation_union_doc(colon_end, type_start, u, gap_has_comments)
                    }
                    TSType::Intersection(i) => {
                        // Build intersection with proper indentation for type annotation context:
                        // `: FirstType &` stays on the same line, continuation types are indented
                        // Extract comments between `:` and the intersection first
                        self.build_intersection_type_annotation_doc(i, colon_end, type_start)
                    }
                    _ => self.build_simple_type_annotation_doc(
                        colon_end,
                        type_start,
                        ty,
                        gap_has_comments,
                        parens,
                    ),
                },
            )
        }
    }

    /// Emit `: <comments> <value>` for an annotation whose head→type gap holds an
    /// own-line format-ignore directive. The whole run keeps its own-line placement
    /// (`append_keyword_value_line_comments` — same-line comments trail `:`, own-line
    /// comments and the value drop into the indent), and a non-composite type is
    /// frozen verbatim (`single_child_frozen`); a union/intersection child builds
    /// normally and freezes via its own leading-run walk (Rule A). An IN-SHELL
    /// directive (`paren_interior_routed_inner`) strips the shell — the window widens to the
    /// paren-stripped inner's start, handing the whole leading run to the emitter —
    /// and freezes the inner, converging in one pass to the fixed point the bare
    /// authoring holds; trailing shell-gap comments are lifted after the value
    /// (lossless strip).
    ///
    /// Neither frozen arm is a type doc — one is a verbatim source slice, the other a
    /// shell-STRIPPED inner — so `build_annotation_value_doc`'s shell-aware routing has
    /// nothing to read and the position's required pair has to reach them another way:
    /// the freeze slices by [`frozen_annotation_parens`], and the strip re-adds the pair
    /// through [`Self::wrap_annotation_required_pair`]. Without both, an arrow return
    /// type printed `: // prettier-ignore⏎(y: T) => T =>`, whose second `=>` the reparse
    /// reads as the arrow's own — a freeze that unmakes the disambiguation it froze.
    fn build_annotation_own_line_directive_doc(
        &self,
        annotation: &ast::TSTypeAnnotation,
        parens: AnnotationParens,
    ) -> DocId {
        let colon_end = annotation.span.start + 1;
        let child = self.view.ty(annotation.type_annotation);
        let (gap_end, value_doc) = if self.single_child_frozen(colon_end, child) {
            (
                child.span().start,
                self.build_frozen_head_doc(child, frozen_annotation_parens(parens)),
            )
        } else if let Some(inner) = self.paren_interior_routed_inner(child) {
            let stripped = self.build_routed_inner_doc(child, inner, RoutedScope::Transparent);
            (
                inner.span().start,
                self.wrap_annotation_required_pair(stripped, parens),
            )
        } else {
            (
                child.span().start,
                self.build_annotation_value_doc(child, parens),
            )
        };
        self.build_keyword_hang_doc(":", colon_end, gap_end, value_doc)
    }

    /// Emit `: <block-comments> <type>` for a simple annotation — the fall-through
    /// shared by `build_type_annotation_doc`'s `_` match arm and
    /// `build_type_annotation_doc_with_wrapping` (once its wrapping-TypeReference /
    /// Union / Intersection branches are ruled out). Block comments in the `:`→type
    /// gap stay inline (`: /* c */ Type`). Takes the caller's already-computed
    /// `colon_end` / `type_start` so neither re-derives them, and the raw `ty` (not an
    /// unwrapped form) so redundant parens like `: (string)` are preserved.
    ///
    /// `gap_has_comments` is the caller's answer for the `:`→type gap, so a caller that
    /// already knows the whole annotation is comment-free spends no search here at all.
    fn build_simple_type_annotation_doc(
        &self,
        colon_end: u32,
        type_start: u32,
        ty: &TSType,
        gap_has_comments: bool,
        parens: AnnotationParens,
    ) -> DocId {
        let d = self.d();
        // Skip the `empty()` comment child on the comment-free `: Type` gap — type
        // annotations are one of the most frequent TS constructs, so a wasted child here
        // (walked by render + every fits pass) is ubiquitous. Byte-identical: the gap is
        // comment-free, so the comment doc would be `empty()`. A pair, not a buffer.
        if !gap_has_comments {
            return d.concat(&[d.text(": "), self.build_annotation_value_doc(ty, parens)]);
        }
        let mut parts: DocBuf = smallvec![d.text(": ")];
        // A glued format-ignore directive in the gap freezes a non-composite type
        // verbatim (`let v: /* format-ignore */ {x:   1}` — the directive itself is
        // emitted inline; own-line directives took the own-line branch). The slice
        // keeps the position's required pair (`frozen_annotation_parens`), as at the
        // own-line arm.
        if self.single_child_frozen(colon_end, ty) {
            parts.push(self.build_comments_between(
                colon_end,
                type_start,
                CommentSpacing::Trailing,
            ));
            parts.push(self.build_frozen_head_doc(ty, frozen_annotation_parens(parens)));
            return d.concat(&parts);
        }
        // A block run the author broke AFTER, before a type that actually breaks
        // (`let x: /* c */⏎{ …multiline… }`) or holding a multi-line comment
        // (`let x: /* c⏎d */⏎B`): the run keeps the head line and the
        // type opens on the next, un-indented — prettier's `printLeadingComment`
        // newline-after `line`, materialized by that forced break (the
        // annotation adds no indent group, so the type lands at the statement's
        // level). A type that FITS behind single-line comments collapses that `line` to a
        // space in both formatters — the glued path below. The gate is the shared
        // [`Printer::breaking_value_leading_run`] — including its physical-next
        // decline, so an OWNED comment glued to the type keeps the glued path here
        // exactly as it does at the `=` seams.
        if let Some((run, type_doc)) =
            self.breaking_value_leading_run(colon_end, type_start, || {
                self.build_annotation_value_doc(ty, parens)
            })
        {
            self.push_leading_run_before_breaking_value(&mut parts, &run, type_start);
            parts.push(type_doc);
            return d.concat(&parts);
        }
        parts.push(self.build_comments_between(colon_end, type_start, CommentSpacing::Trailing));
        parts.push(self.build_annotation_value_doc(ty, parens));
        d.concat(&parts)
    }

    /// The `: <union>` doc for every annotation position — the one place the hug
    /// question is asked at the `:` seam, shared by the plain entry
    /// ([`Self::build_type_annotation_doc_parens`] — parameters, destructured and rest
    /// bindings, index-signature values), the wrapping entry
    /// ([`Self::build_type_annotation_doc_with_wrapping`] — variables, class properties,
    /// property signatures, return types) and the **mapped type**'s own `:`
    /// ([`Self::build_mapped_value_tail_doc`], whose node is not a `TSTypeAnnotation` but
    /// whose seam is this one). They share it so the positions cannot
    /// disagree: prettier's union printer decides the hug on the union alone, and an
    /// entry that hangs every union after the `:` breaks a parameter's `{ … } | null`
    /// after `a:` while the same annotation on a variable hugs.
    ///
    /// ⚠️ The mapped type reached this seam through a hand-rolled copy that pushed the
    /// gap run OUTSIDE the hang. Two fixed points one pass apart followed: with the run
    /// outside, the hang measures the union alone, fits, and collapses onto the `:` line
    /// — destroying the author's break; the collapsed output then GLUES the run to the
    /// union's head, so the next pass hands it in ([`Self::build_union_value_doc`]), its
    /// multi-line text defeats `arena_fits`, and the hang opens. The run belongs inside
    /// the group whose break it is meant to force.
    ///
    /// `type_start` is the gap's far end — the caller's own window, so the hang path is
    /// each entry's own. `gap_may_have_comments` is the caller's zero-comment gate over
    /// (at least) the `:`→type gap; a `true` only turns on the gap-run lookups below.
    ///
    /// The hug is [`Self::build_hugged_union_after_operator_doc`]'s; every other union
    /// **hangs** ([`Self::hang_annotation_union_doc`]) — it breaks after the `:` with the
    /// members indented, the gap run riding inside the hang group.
    pub(in crate::printer) fn build_annotation_union_doc(
        &self,
        colon_end: u32,
        type_start: u32,
        u: &ast::TSUnionType,
        gap_may_have_comments: bool,
    ) -> DocId {
        // A glued block run between `:` and a union with no authored leading `|` is
        // handed INTO the union — the same value seam as the alias RHS
        // (`build_union_value_doc`); the caller-side `comments_doc` then stays `None`
        // so exactly one of the two prints the run (docs/comments.md hazard 3). A
        // handed run also declines the hug (`hugged` is read off the same call, never
        // re-derived from the bare predicate): prettier binds that comment to the first
        // member, and a union with a commented member breaks after the `:`.
        let UnionValueDoc {
            doc: type_doc,
            run_handed,
            hugged,
        } = self.build_union_value_doc(colon_end, u);
        let gap_run = gap_may_have_comments && !run_handed;

        // Glued comments between `:` and the union (`: /* c */ A | B`), for the hug
        // arm; the hang path routes the run through `hang_annotation_union_doc` instead.
        let comments_doc = || {
            gap_run
                .then(|| {
                    self.build_inline_comments_between_doc_trailing_space_opt(colon_end, type_start)
                })
                .flatten()
        };

        if let Some(hugged) =
            self.build_hugged_union_after_operator_doc(": ", hugged, comments_doc, type_doc)
        {
            return hugged;
        }

        self.hang_annotation_union_doc(colon_end, type_start, type_doc, gap_run)
    }

    /// The `<op> <union>` doc for an operator→union seam whose union HUGS — `: { … } | null`,
    /// `: Map<…> | null`, `is { … } | null` — or `None` when the union hangs after the
    /// operator, which each caller emits itself (the annotation's
    /// [`Self::hang_annotation_union_doc`] carries the gap run inside the hang group; the
    /// predicate's plain `hang_after_operator` does not). Shared by
    /// [`Self::build_annotation_union_doc`] and the type predicate's `is` seam, and spelled
    /// through the function type's own `joined` at its `=>`, so the hug is one rule: a
    /// hugging union keeps `<op> ` glued with no break-after-operator fallback. A brace
    /// member (`{ … } | null` / `| void`) owns its own expansion and the void member trails
    /// the `}`; a reference member (`Map<…> | null`) lets its type arguments own the break
    /// (`: Map<⏎string,⏎number⏎> | null`, `union_hug_reference_long`). Prettier's union
    /// printer prints a hugging union with no group of its own, so nothing above the member
    /// can break — a break after the operator for a union that DOES hug was a tsv-only
    /// second state, pinned by no fixture and matching prettier nowhere.
    /// ⚠️ Not the nullable union type ARGUMENT (`Promise<A | null>`), where prettier keeps
    /// the `<…>` unbreakable past the print width: that one is the type-argument builders'
    /// ([`Self::build_nullable_union_type_args_doc`]), not any operator seam's.
    ///
    /// `hugged` is whether the union's doc prints hugged — the value seams read it off
    /// [`UnionValueDoc`] (a glued block run handed into the union declines the hug: prettier
    /// binds that comment to the first member, and the union then breaks after the operator,
    /// `union_hug_gap_block_comment`); the predicate's `is` seam, where prettier binds the
    /// same comment to the predicate's annotation and keeps hugging, asks the bare
    /// [`Self::union_prints_hugged`]. The caller passes the answer of the doc it built, never
    /// a re-derivation, so the seam and the union cannot disagree.
    ///
    /// `operator` is the seam's spaced text (`": "`) and `comments_doc` the gap's inline
    /// comment run, built lazily: only the hug emits it here — its layout never synthesizes
    /// the break the hang emission's soft separators key on — and the comment-free common
    /// path carries no empty child.
    pub(in crate::printer) fn build_hugged_union_after_operator_doc(
        &self,
        operator: &'static str,
        hugged: bool,
        comments_doc: impl FnOnce() -> Option<DocId>,
        type_doc: DocId,
    ) -> Option<DocId> {
        let d = self.d();
        hugged.then(|| match comments_doc() {
            Some(c) => d.concat(&[d.text(operator), c, type_doc]),
            None => d.concat(&[d.text(operator), type_doc]),
        })
    }

    /// Emit `: <run?><union>` with the gap's unclaimed run riding INSIDE the hang
    /// group via the value-gap leading emitter, so each comment's separator (space /
    /// soft `line` / hardline — `push_leading_comment_run`'s three-way rule)
    /// materializes exactly when the `:` seam breaks: a glued run keeps its bytes
    /// and rides down glued, a broke-after run's soft `line` drops the union below
    /// it, and an own-line run's hardline holds its authored line and forces the
    /// hang open. Emitted outside the group (the former `Trailing` glue), the soft
    /// and hard separators were invisible to it — an own-line run got welded back
    /// onto the union's head, which is not a fixed point.
    ///
    /// The one emission for both annotation union arms (simple + wrapping);
    /// `gap_run` is the caller's "unclaimed to-emit run in the gap" answer
    /// (`has_comments && !run_handed` — hazard 3's exactly-one-printer split with
    /// `build_union_value_doc`), so the comment-free common path carries no empty
    /// child.
    ///
    /// Not union-specific: `type_doc` is any value — the mapped type's plain value takes
    /// it for a gap that holds a run ([`Self::build_mapped_value_tail_doc`]), so a block
    /// the author broke after answers the same way at both of that seam's arms.
    pub(super) fn hang_annotation_union_doc(
        &self,
        colon_end: u32,
        type_start: u32,
        type_doc: DocId,
        gap_run: bool,
    ) -> DocId {
        let d = self.d();
        let hung = if !gap_run {
            type_doc
        } else if let Some(run) = self.broke_after_value_leading_run(colon_end, type_start)
            && self.run_holds_multiline_block(&run)
        {
            // A multi-line comment carries its own hard break, so the run's separators are
            // forced and an author blank after it survives — the soft value-gap emitter below
            // would yield it (`: /* x⏎y */⏎⏎| A⏎| B`), as the non-union `:` arm no longer does
            // ([`Printer::breaking_value_leading_run`]).
            self.leading_run_before_breaking_value_doc(&run, type_start, type_doc)
        } else {
            self.prepend_rhs_comments(type_doc, colon_end, type_start)
        };
        d.concat(&[d.text(":"), hang_after_operator(d, hung)])
    }

    /// Build type annotation doc with width-aware type argument wrapping.
    ///
    /// For `TypeReference<Args>`, `build_type_arguments_doc` wraps the type
    /// arguments at the width boundary.
    ///
    /// For a non-hugging union, the break-after-colon layout:
    /// ```text
    /// property:
    ///     | string
    ///     | number;
    /// ```
    /// A hugging union (`{ … } | null`, `Map<…> | null`) keeps `: ` glued instead — the
    /// shared `:` seam, [`Self::build_annotation_union_doc`].
    ///
    /// For other types, delegates to `build_type_annotation_doc`.
    ///
    /// Returns doc starting with `: ` (the annotation prefix).
    pub(in crate::printer) fn build_type_annotation_doc_wrapping(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_type_annotation_doc_with_wrapping(annotation, true, AnnotationParens::AsWritten)
    }

    /// Build type annotation doc for function return types.
    ///
    /// For return types, we only use wrapping when type arguments would benefit from breaking:
    /// - Multiple type args (like `Result<A, B>`) - can break between args
    /// - Unions/intersections (like `Promise<A | B>`) - can break internally
    ///
    /// Simple cases like `Promise<void>` should NOT wrap - we want params to break first.
    pub(in crate::printer) fn build_type_annotation_doc_for_return_type(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_type_annotation_doc_with_wrapping(annotation, false, AnnotationParens::AsWritten)
    }

    /// [`Self::build_type_annotation_doc_for_return_type`] for an **arrow's** return
    /// type, whose function-type case takes the disambiguating pair
    /// ([`AnnotationParens::ArrowReturn`]). Every other return-type position — the
    /// function type's own, `function` declarations, methods — ends its annotation at a
    /// token that cannot be mistaken for a `=>`, so they keep the `AsWritten` entry.
    pub(in crate::printer) fn build_arrow_return_type_annotation_doc(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_type_annotation_doc_with_wrapping(
            annotation,
            false,
            AnnotationParens::ArrowReturn,
        )
    }

    /// The pair an arrow's return type keeps around a comment that spans a line — a `//` or a
    /// multi-line block — written last in the type, or `None` when it owes none.
    ///
    /// The `=>` may not follow a line break (`ArrowParameters [no LineTerminator here] =>`),
    /// and a redundant shell strips, so such a comment needs a pair that closes behind it.
    /// That is the outermost shell on the type's right spine, the one whose `)` the `=>`
    /// follows: around the whole type (`(a): (B | (C /* x⏎ */)) => 1`), or down its edge —
    /// an operator's operand, a last member, a false branch, a constructor type's return, an
    /// `infer`'s constraint, a predicate's type (`(a): a is (B | (C /* x⏎ */)) => 1`). Every
    /// shell inside it strips, so both spellings take the form of the one that holds a single
    /// pair.
    ///
    /// A type a lone `(` would open a parameter list over ([`type_has_paren_form`]) takes a
    /// tight pair of its own inside that one ([`ArrowTailShell::tight`]), except as a type
    /// operator's operand: no parser reads parameters behind `keyof`.
    ///
    /// A format-ignore directive that freezes a node on the way to the shell freezes the
    /// author's pairs with it, so nothing is owed.
    pub(in crate::printer) fn arrow_tail_shell(
        &self,
        annotation: &ast::TSTypeAnnotation,
    ) -> Option<ArrowTailShell> {
        let root = self.view.ty(annotation.type_annotation);
        let mut ty = root;
        let mut parent = None;
        loop {
            let TSType::Parenthesized(shell) = ty else {
                let child = self.right_spine_child(ty)?;
                // a pair the printer adds here closes behind the comment
                // (`A | infer U extends (C // x⏎)` prints `A | (infer U extends …)`)
                if !matches!(child, TSType::Parenthesized(_))
                    && self.right_spine_child_keeps_pair(ty, child)
                {
                    return None;
                }
                parent = Some(ty);
                ty = child;
                continue;
            };
            let end = shell.span.end;
            if !self.has_comments_to_emit_between(shell.span.start, end)
                || self.single_child_frozen(annotation.span.start + 1, root)
            {
                return None;
            }
            let core = self.printed_operand(ty);
            let operand = matches!(parent, Some(TSType::TypeOperator(_)));
            if !operand && !type_has_paren_form(self.view, core) {
                return self.tight_arrow_tail_shell(shell, core);
            }
            let spine = self.type_right_spine_printed_node(core);
            let run_start = spine.span().end;
            let needed =
                parent.is_some_and(|parent| self.right_spine_child_keeps_pair(parent, core));
            // Its parent needs this pair, so the `=>` follows its `)` whatever is inside: a
            // `//` in a shell further in stays in that shell
            // (`A & (B | (C[] // x⏎))`).
            if needed
                && self.has_line_comments_between(run_start, core.span().end)
                && !self.has_line_spanning_comments_to_emit_between(core.span().end, end)
            {
                return None;
            }
            if self.has_line_spanning_comments_to_emit_between(run_start, end) {
                return Some(ArrowTailShell {
                    span: shell.span,
                    run_start,
                    tight: false,
                });
            }
            // The comment sits in a pair further in, which the type needs there. Where this
            // shell strips, the `=>` follows that pair (`((B | (() => D /* x⏎ */))) => 1`);
            // where its parent needs it, nothing is owed (`A & (B | (() => D /* x⏎ */))`).
            if needed || !matches!(spine, TSType::Parenthesized(_)) {
                return None;
            }
            parent = None;
            ty = core;
        }
    }

    /// Whether `core`, the type `parent` prints last ([`Self::right_spine_child`]), keeps a
    /// pair there.
    fn right_spine_child_keeps_pair(&self, parent: &TSType, core: &TSType) -> bool {
        match parent {
            TSType::Union(ast::TSUnionType { types, .. })
            | TSType::Intersection(ast::TSIntersectionType { types, .. }) => {
                union_member_parens(types.len())(self, core)
            }
            TSType::TypeOperator(o) => type_operator_operand_rule(o.operator)(self, core),
            TSType::Infer(..) => matches!(core, TSType::Conditional(_)),
            _ => false,
        }
    }

    /// [`Self::arrow_tail_shell`] for a type that takes a tight pair of its own.
    fn tight_arrow_tail_shell(
        &self,
        shell: &ast::TSParenthesizedType,
        core: &TSType,
    ) -> Option<ArrowTailShell> {
        let end = shell.span.end;
        if !self.has_line_spanning_comments_to_emit_between(core.span().end, end) {
            return None;
        }
        // The tight `)` stands where the author's inner `)` did when nothing was written
        // inside the inner shells, so the run's first line is read from there: `((C⏎) // x⏎)`
        // keeps `// x` trailing the `)`, as `((C) // x⏎)` does. With a comment inside them,
        // the run is read from the type's end, which keeps a comment after that `)` off the
        // inner comment's line.
        let inner_end = self.view.ty(shell.type_annotation).span().end;
        let run_start = if self.has_comments_to_emit_between(core.span().end, inner_end) {
            core.span().end
        } else {
            inner_end
        };
        Some(ArrowTailShell {
            span: shell.span,
            run_start,
            tight: true,
        })
    }

    /// The child a type prints last, bare, with no token of its own behind it: a union's or
    /// intersection's last member, a conditional's false branch, a type operator's operand, a
    /// constructor type's return type, an `infer`'s constraint, a predicate's type
    /// ([`type_right_spine_child`]). `None` for any other type, and ahead of a child a format-ignore directive in the gap before it freezes: that child's
    /// verbatim slice prints the comments inside it itself.
    fn right_spine_child<'t>(&'t self, ty: &'t TSType) -> Option<&'t TSType> {
        let (child, gap) = type_right_spine_child(self.view, ty)?;
        gap.is_none_or(|gap| !self.member_gap_frozen(gap, child.span().start))
            .then_some(child)
    }

    /// The node a type's printed content ends with, ahead of the stripped shells on its right
    /// spine ([`Self::right_spine_child`]): through a shell around a type that never needs one or
    /// around a type operator, a pair every parent the walk descends from strips.
    fn type_right_spine_printed_node<'t>(&'t self, ty: &'t TSType) -> &'t TSType {
        let mut ty = ty;
        loop {
            let next = match ty {
                TSType::Parenthesized(p) => {
                    let core = self.printed_operand(ty);
                    (type_never_needs_parens(core) || matches!(core, TSType::TypeOperator(_)))
                        .then(|| self.view.ty(p.type_annotation))
                }
                _ => self.right_spine_child(ty),
            };
            match next {
                Some(next) => ty = next,
                None => return ty,
            }
        }
    }

    /// Inner implementation for type annotation with wrapping support.
    ///
    /// When `always_wrap` is true, wraps any TypeReference with type args.
    /// When false, only wraps if type args would benefit from breaking.
    fn build_type_annotation_doc_with_wrapping(
        &self,
        annotation: &ast::TSTypeAnnotation,
        always_wrap: bool,
        parens: AnnotationParens,
    ) -> DocId {
        let d = self.d();
        let colon_end = annotation.span.start + 1; // After the `:`
        // A transparent one-member composite is its member here, the `|` dropped and its
        // head gap folded into the `:`→type gap ([`Printer::transparent_value`]); every
        // read below is of the member.
        let value = self.transparent_value(self.view.ty(annotation.type_annotation));
        let type_start = value.span().start;

        // One window search over the whole annotation gates every comment query below.
        // Each of them — the `:`→type gap, the type-name→type-args gap, and the member
        // gaps `union_prints_hugged` inspects — is bounded inside `annotation.span`
        // (`: Type`), and a comment only counts when it lies fully inside the queried
        // range. So a comment-free annotation provably has none in any of them: the
        // per-gap searches are skipped and the `empty()` children they would feed into
        // the concats below are never pushed. Byte-identical, and the false path is the
        // overwhelmingly common one — annotations are among the most frequent TS
        // constructs, and comments inside one are rare.
        let has_comments =
            self.has_comments_to_emit_between(annotation.span.start, annotation.span.end);

        // First check for a comment run that ENDS ITS LINE between `:` and the type.
        // If there is one, fall back to build_type_annotation_doc which handles it
        // properly. A redundant paren shell whose leading run ends a line — a `//` in the
        // return type (`(): (// c\n T)`), or a block the author isolated on its own line
        // (`: (⏎/* c */⏎A | B)`) — must delegate just like the bare authoring does: the
        // probe widens to the unwrapped inner's start so the outer paren cannot hide a
        // `//`, and the shell's own gap is asked for the second kind through the hang
        // seam's own predicate, so the delegation and the strip answer one question.
        // Left to the arms below, the shell stays whole — `unwrap_redundant_parens`
        // declines one holding comments — and the simple fall-through prints the shell's
        // own hardline at THIS level, never the gap's hang indent, which is the
        // annotation's fact and not the shell's; the reparse, finding the comment in that
        // gap, lays it out the other way.
        //
        // ⚠️ Asked of the SHELL, never as "the hang seam moved its window": that window
        // also moves for a transparent one-member composite's head gap (`: (|/* c */A)`),
        // which these arms print correctly themselves, and delegating there DOUBLE-PRINTED
        // the run.
        let probe_end = self.keyword_value_stripped_paren_hang(value).value_start;
        if has_comments
            && (self.has_line_comments_between(colon_end, probe_end)
                || self.stripped_paren_hang_has_breaking_leading_run(value))
        {
            return self.build_type_annotation_doc_parens(annotation, parens);
        }

        // A glued format-ignore directive freezes a non-composite type verbatim —
        // checked before the TypeReference-with-args branch below would rebuild a
        // frozen `Foo<...>` from parts (own-line directives are line comments, already
        // delegated above; composites decline and freeze via their own walk).
        if has_comments && self.single_child_frozen(colon_end, value) {
            return self
                .build_simple_type_annotation_doc(colon_end, type_start, value, true, parens);
        }

        // Handle TypeReference with type arguments - use wrapping version when appropriate
        if let TSType::TypeReference(r) = value
            && let Some(type_args) = &r.type_arguments
            && (always_wrap || type_args_should_wrap_for_return_type(self.view, type_args))
        {
            let mut parts: DocBuf = smallvec![d.text(": ")];
            // Comments between `:` and the type (e.g., `: /* c */ Promise<string>`)
            if has_comments
                && let Some(comments_doc) =
                    self.build_inline_comments_between_doc_trailing_space_opt(colon_end, type_start)
            {
                parts.push(comments_doc);
            }
            parts.push(self.build_entity_name_doc(&r.type_name));
            // Preserve comments between type name and type args: `Promise/* c */ <string>`
            if has_comments
                && let Some(name_ta_comments) = self.build_name_to_type_params_comments_opt(
                    r.type_name.span().end,
                    type_args.span.start,
                    CommentSpacing::Trailing,
                )
            {
                parts.push(name_ta_comments);
            }
            parts.push(self.build_type_arguments_doc(type_args, ShiftRescan::Splits));
            return d.concat(&parts);
        }

        // Strip redundant comment-free parens around a union / intersection so a
        // `(A | B)` / `(A & B)` return type or member type gets the same break
        // layout as the bare form (prettier strips them too). Other parenthesized
        // types keep the existing fall-through below.
        let value_type = self.unwrap_redundant_parens(value);
        let value_type_start = value_type.span().start;

        // Union types: hug the `:` when the union prints hugged, else hang after it.
        if let TSType::Union(u) = value_type {
            return self.build_annotation_union_doc(colon_end, value_type_start, u, has_comments);
        }

        // Handle Intersection types - first member hugs `:`, continuations indented.
        if let TSType::Intersection(i) = value_type {
            return self.build_intersection_type_annotation_doc(i, colon_end, value_type_start);
        }

        // Fall-through: reached on every simple annotation (`: string`, `: Foo`,
        // `: Foo[]`, …), the common case. Emit the shared `: <comments> <type>` path
        // directly instead of delegating to `build_type_annotation_doc`, which would
        // re-derive what we already know here: no line comments (proven false above),
        // and `unwrap_redundant_parens` + the Union/Intersection match (ruled out above).
        // A comment-free annotation also already answers the gap query, so it costs no
        // search of its own.
        self.build_simple_type_annotation_doc(
            colon_end,
            type_start,
            value,
            has_comments && self.has_comments_to_emit_between(colon_end, type_start),
            parens,
        )
    }

    /// Build intersection type annotation with proper indentation.
    ///
    /// Structure for class properties:
    /// ```text
    /// property: FirstType &
    ///     SecondType &
    ///     ThirdType;
    /// ```
    ///
    /// The first type stays on the same line as `:`, continuation types are indented.
    /// This differs from `build_intersection_type_doc` (in union_intersection/) which
    /// doesn't add internal indentation (expecting the parent context to provide it).
    /// Both functions share the same grouping rule: 2-type with a huggable/expanding
    /// boundary (TypeLiteral/MappedType at first or last position) skips the group;
    /// all other cases need one.
    ///
    /// Line comments between members are delegated to `build_intersection_type_doc`
    /// (which owns the multiline-with-comments layout) — the continuation loop here
    /// has no line-comment handling and would otherwise drop them.
    ///
    /// `type_start` is the far end of the `:`→type gap, the caller's own window. It is past the
    /// intersection's start where the caller claimed the run in the first member's stripped
    /// shell (`: (⏎/* c */⏎A) & B`), which that shell then leaves to this gap.
    fn build_intersection_type_annotation_doc(
        &self,
        intersection: &ast::TSIntersectionType,
        colon_end: u32,
        type_start: u32,
    ) -> DocId {
        let d = self.d();
        if intersection.types.is_empty() {
            return d.text(": ");
        }

        // Single type - just use the normal intersection doc
        // Extract comments between `:` and the type (e.g., `: & /* c */ A`)
        if intersection.types.len() == 1 {
            let first_type_start = self
                .view
                .ty(self.view.ty_list(intersection.types)[0])
                .span()
                .start;
            // A LINE comment in the `:`→member window (it sits in the intersection's
            // leading-`&` gap — a comment before the span would have routed to
            // `build_type_annotation_doc`'s line-comment branch instead): emit the
            // one-pass fixed point of the reparsed, `&`-less authoring through the same
            // keyword→value emitter — a comment on the `:` line trails it, an own-line one
            // keeps its line. An own-line directive also freezes a non-composite member
            // (Rule A — a head-trailing relocation is inert, losing the freeze on pass 2),
            // mirroring `build_annotation_own_line_directive_doc`; a union/intersection
            // sole member builds normally and freezes via its own leading-run walk. The
            // inline path below would relocate the comment to trail `:` with the member at
            // column 0 — a 2-pass transient, and a lost freeze for a directive.
            // TODO: believed unreachable — both callers' line-comment gates see through a
            // one-member composite before this arm is asked; delete once a planted panic
            // here also survives `ignore:audit` and `gaps:audit`.
            if self.has_line_comments_between(colon_end, first_type_start) {
                let child = self.view.ty(self.view.ty_list(intersection.types)[0]);
                let value_doc = if self.single_child_frozen(colon_end, child) {
                    self.build_frozen_single_child_doc(child)
                } else {
                    self.build_type_doc(child)
                };
                return self.build_keyword_hang_doc(":", colon_end, first_type_start, value_doc);
            }
            let mut parts: DocBuf = smallvec![d.text(": ")];
            if let Some(comments_doc) = self
                .build_inline_comments_between_doc_trailing_space_opt(colon_end, first_type_start)
            {
                parts.push(comments_doc);
            }
            parts.push(self.build_type_doc(self.view.ty(self.view.ty_list(intersection.types)[0])));
            return d.concat(&parts);
        }

        // Multi-member: `: ` + any colon→first-member comment, then delegate the whole
        // intersection body to the shared bare-intersection printer
        // (`intersection_hanging_with_indent`). The first member hugs `:` and
        // continuations indent, exactly like the type-alias RHS — huggable boundaries,
        // the expanding-first hug, and block + line comments are all handled uniformly
        // there (a single source of truth; the bare and annotation contexts can't drift).
        // Emit only the comment in the caller's own gap. A leading block comment INSIDE the
        // intersection (`: & /* c */ A`, where the span starts at the leading `&`) is
        // emitted by the bare printer, so bounding at `types[0]` here would double-emit it.
        let mut parts: DocBuf = smallvec![d.text(": ")];
        if let Some(comments_doc) =
            self.build_inline_comments_between_doc_trailing_space_opt(colon_end, type_start)
        {
            parts.push(comments_doc);
        }
        parts.push(self.intersection_hanging_with_indent(intersection));
        d.concat(&parts)
    }
}

/// Whether a lone `(` around `ty` reads as a parenthesized type ahead of an arrow's `=>`
/// rather than as a function type's parameter list (`(C) => 1`, `({ a: C }) => 1`): what
/// follows the `(` must not start a parameter (tsc's `skipParameterStart`, which skips a
/// `readonly` modifier first) — a name, a keyword type, `this`, a `{` or a `[`, after any
/// `readonly` and the pairs around its operand. Every keyword type answers `false`,
/// `void` / `null` / `true` included: tsc reads those as a parenthesized type, but tsv's
/// own parser does not, so they take the two pairs it can reread.
/// A one-member union or intersection prints as its member, so it answers as that does.
fn type_has_paren_form(view: AstView<'_>, ty: &TSType) -> bool {
    match ty {
        &TSType::Union(ast::TSUnionType { types, .. })
        | &TSType::Intersection(ast::TSIntersectionType { types, .. }) => {
            match view.ty_list(types) {
                &[only] => type_has_paren_form(view, unwrap_parenthesized(view, view.ty(only))),
                _ => true,
            }
        }
        TSType::TypeReference(r) => {
            r.type_arguments.is_some() || !matches!(r.type_name, ast::TSEntityName::Identifier(_))
        }
        TSType::TypeOperator(o) if o.operator == ast::TSTypeOperatorKind::Readonly => {
            type_has_paren_form(view, unwrap_parenthesized(view, view.ty(o.type_annotation)))
        }
        TSType::Keyword(_)
        | TSType::ThisType(_)
        | TSType::TypeLiteral(_)
        | TSType::Mapped(_)
        | TSType::Tuple(_) => false,
        _ => true,
    }
}

/// The child `ty` prints last, bare, with no token of its own behind it, and where the gap
/// ahead of it opens — `None` for a constructor type's return type, where a format-ignore
/// directive in that gap freezes the type inside its shell and leaves the shell's comments to
/// the claimer. See [`Printer::right_spine_child`].
fn type_right_spine_child<'t>(view: AstView<'t>, ty: &TSType) -> Option<(&'t TSType, Option<u32>)> {
    let (child, gap) = match ty {
        &TSType::Union(ast::TSUnionType { types, .. })
        | &TSType::Intersection(ast::TSIntersectionType { types, .. }) => {
            match view.ty_list(types) {
                &[.., prev, last] => (view.ty(last), view.ty(prev).span().end),
                &[last] => (view.ty(last), ty.span().start),
                [] => return None,
            }
        }
        TSType::Conditional(c) => (view.ty(c.false_type), view.ty(c.true_type).span().end),
        TSType::TypeOperator(o) => (view.ty(o.type_annotation), o.span.start),
        TSType::TypePredicate(p) => (view.opt_ty(p.type_annotation)?, p.parameter_name.span.end),
        // The gap ahead of the name counts too: a directive there freezes the whole clause.
        &TSType::Infer(span, i) => {
            let constraint = view.infer_type(i).type_parameter.constraint;
            (view.opt_ty(constraint)?, span.start)
        }
        &TSType::Constructor(_, c) => {
            let return_type = &view.ctor_type(c).return_type;
            return Some((view.ty(return_type.type_annotation), None));
        }
        _ => return None,
    };
    Some((child, Some(gap)))
}

/// Whether an arrow's return type may print a tight pair the author did not write, around the
/// type a lone pair holds at its right edge (`(a): (C // x⏎) => 1` prints `((C) // x⏎)`) — the
/// parser's reading of [`ArrowTailShell::tight`]. It asks nothing of comments, so it may
/// answer for a pair the output lacks, never miss one it holds.
pub(crate) fn arrow_return_may_take_tight_pair(
    view: AstView<'_>,
    return_type: &ast::TSTypeAnnotation,
) -> bool {
    let mut ty = view.ty(return_type.type_annotation);
    let mut operand = false;
    loop {
        if let TSType::Parenthesized(shell) = ty {
            let inner = view.ty(shell.type_annotation);
            let core = unwrap_parenthesized(view, inner);
            if !operand && !type_has_paren_form(view, core) {
                return !matches!(inner, TSType::Parenthesized(_));
            }
            ty = core;
        }
        operand = matches!(ty, TSType::TypeOperator(_));
        let Some((child, _)) = type_right_spine_child(view, ty) else {
            return false;
        };
        ty = child;
    }
}

/// Whether `ty` is a primary type, which no position needs a pair around.
fn type_never_needs_parens(ty: &TSType) -> bool {
    matches!(
        ty,
        TSType::TypeReference(_)
            | TSType::Keyword(_)
            | TSType::Literal(_)
            | TSType::ThisType(_)
            | TSType::TypeLiteral(_)
            | TSType::Mapped(_)
            | TSType::Tuple(_)
            | TSType::Array(_)
            | TSType::IndexedAccess(_)
            | TSType::TypeQuery(_)
    )
}
