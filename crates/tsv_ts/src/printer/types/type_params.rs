// Type parameter printing for TypeScript
//
// Handles:
// - Type parameter declarations: `<T, U extends V = W>`
// - Type parameter instantiation (type arguments): `<T, U>`

use super::helpers::{TypeParenRule, is_simple_type_arg, unwrap_parenthesized};
use super::{
    BlankRule, CommentFilter, CommentSpacing, KeywordValueHead, Printer, ShiftRescan, TrailingBlock,
};
use crate::ast::AstView;
use crate::ast::{
    self, TSType, TSTypeParameter, TSTypeParameterDeclaration, TSTypeParameterModifier,
};
use crate::printer::AssumedBreak;
use crate::printer::ignore::RoutedScope;
use crate::printer::layout::bracketed_list_body;
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::{after_operator_head_gated, fluid_after_operator};
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::find_char_skipping_comments;

/// Which keyword→value slot of a type parameter a value fills: the `extends` constraint or
/// the `=` default. The two share one builder and differ in one rule — a conditional
/// constraint keeps its clarity parens, a conditional default does not.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeParamSlot {
    Constraint,
    Default,
}

impl TypeParamSlot {
    /// The slot's keyword, bare and with its leading space — one literal each way, so the
    /// inline arm keeps a single text node.
    const fn keywords(self) -> (&'static str, &'static str) {
        match self {
            Self::Constraint => ("extends", " extends"),
            Self::Default => ("=", " ="),
        }
    }
}

impl<'a> Printer<'a> {
    //
    // Type Parameter Declarations
    //

    /// Build doc for type parameter declaration: `<T, U extends V = W>`
    /// Non-wrapping version - always inline, unless expanding comments (or a
    /// multi-line frozen parameter) force multiline
    fn build_type_parameter_declaration_doc(&self, decl: &TSTypeParameterDeclaration) -> DocId {
        if self.has_expanding_comments_in_type_param_declaration(decl)
            || self.has_frozen_multiline_type_param(decl)
        {
            return self.build_type_parameter_declaration_doc_with_line_comments(decl);
        }

        let d = self.d();
        let param_docs = self.build_type_parameter_docs_with_comments(decl);
        d.concat(&[d.text("<"), d.join(param_docs, ", "), d.text(">")])
    }

    /// Whether any parameter is Rule-A-frozen with a multi-line slice — the
    /// always-inline path's analog of `build_angle_list_doc`'s
    /// `frozen_forces_break`: `has_expanding_comments_in_type_param_declaration`
    /// keys on comment SHAPE, which a MULTILINE-spelled alone-on-line directive
    /// doesn't trip (`has_own_line_block_comments_in_bracket_list` skips multiline
    /// blocks), yet the frozen member's own span can still cross lines — the `<…>`
    /// must expand (a `verbatim_source_span` is `will_break`-opaque, so the forcing
    /// is explicit).
    fn has_frozen_multiline_type_param(&self, decl: &TSTypeParameterDeclaration) -> bool {
        self.has_format_ignore
            && (0..decl.params.len()).any(|i| {
                self.list_item_frozen(
                    decl.span.start + 1,
                    &|j| self.view.type_params(decl.params)[j].span,
                    i,
                ) && !self.is_same_line(
                    self.view.type_params(decl.params)[i].span.start,
                    self.view.type_params(decl.params)[i].span.end,
                )
            })
    }

    /// Build doc for type parameter declaration with wrapping support
    /// When the group breaks, each param goes on its own line with trailing comma
    pub(crate) fn build_type_parameter_declaration_doc_wrapping(
        &self,
        decl: &TSTypeParameterDeclaration,
    ) -> DocId {
        // A test call's callback inlines its type parameters at any width — the one peek
        // for both function-expression and arrow callbacks, which share this builder
        // (prettier's `isParameterInTestCall` asks `isTestCall` of the function's
        // parent for both kinds). PEEKED, not consumed: the value parameters are the
        // ones that spend the flag. Delegating to the always-inline builder keeps its
        // gates, so an expanding comment (or a frozen multi-line param) still opens
        // the list. See the field doc on `Printer::test_call_flat_params`.
        if self.test_call_flat_params.get() {
            return self.build_type_parameter_declaration_doc(decl);
        }
        self.d()
            .group(self.build_type_parameter_declaration_doc_inner(decl))
    }

    /// Build doc for type parameter declaration - inner version without group wrapper
    /// Used when caller wants to control the group (e.g., interface header)
    fn build_type_parameter_declaration_doc_inner(
        &self,
        decl: &TSTypeParameterDeclaration,
    ) -> DocId {
        let d = self.d();
        if decl.params.is_empty() {
            return d.text("<>");
        }

        if self.has_expanding_comments_in_type_param_declaration(decl) {
            return self.build_type_parameter_declaration_doc_with_line_comments(decl);
        }

        // On-page: a layout builder's zero-comment fast gate (same axis note as
        // `build_type_arguments_doc`).
        let has_comments = self.has_comments_on_page_between(decl.span.start, decl.span.end);
        self.build_angle_list_doc(
            decl.span,
            decl.params.len(),
            |i| self.view.type_params(decl.params)[i].span,
            |i, frozen, _| {
                self.build_type_parameter_item_doc(&self.view.type_params(decl.params)[i], frozen)
            },
            |_, _| None,
            |i| {
                !self.is_same_line(
                    self.view.type_params(decl.params)[i].span.start,
                    self.view.type_params(decl.params)[i].span.end,
                )
            },
            has_comments,
            false, // a type parameter never opens with `<`
        )
    }

    /// A type-parameter list item: the frozen verbatim slice under a Rule A
    /// format-ignore freeze (a `TSTypeParameter` has no paren shell, so the slice is
    /// its whole span), the ordinary parameter doc otherwise.
    fn build_type_parameter_item_doc(&self, param: &TSTypeParameter, frozen: bool) -> DocId {
        if frozen {
            self.raw_source_range(param.span.start, param.span.end)
        } else {
            self.build_type_parameter_doc(param)
        }
    }

    /// Build doc for type parameter declaration with expanding comments.
    ///
    fn build_type_parameter_declaration_doc_with_line_comments(
        &self,
        decl: &TSTypeParameterDeclaration,
    ) -> DocId {
        // Type parameters are declarations, never types, so no leading-edge paren shell
        // can widen an item span here — Rule A reads the params' own spans directly.
        let item_span = |i: usize| self.view.type_params(decl.params)[i].span;
        self.build_angle_list_with_line_comments(
            decl.span,
            decl.params.len(),
            |i| self.list_item_frozen(decl.span.start + 1, &item_span, i),
            item_span,
            |i, frozen| {
                self.build_type_parameter_item_doc(&self.view.type_params(decl.params)[i], frozen)
            },
        )
    }

    /// Check for expanding comments in type param declarations: line comments,
    /// own-line block comments, or line comments inside param spans (e.g.,
    /// `T extends // comment\n  A`). Used by both wrapping and non-wrapping paths.
    fn has_expanding_comments_in_type_param_declaration(
        &self,
        decl: &TSTypeParameterDeclaration,
    ) -> bool {
        // Zero-comment window gate: one binary search over the whole `<…>` span. The
        // shared clauses and the per-param one below are all bounded within
        // `[decl.span.start, decl.span.end]`, so with nothing on the page all are
        // provably false. Skips them on the common comment-free `<T, U>`.
        if !self.has_comments_on_page_between(decl.span.start, decl.span.end) {
            return false;
        }
        self.has_expanding_comments_in_bracket_list(
            decl.span,
            self.view.type_params(decl.params),
            |p| p.span,
        ) || self
            .view
            .type_params(decl.params)
            .iter()
            // A line comment or multiline block in a param's constraint/default gap
            // (`<T extends⏎// c⏎U>`) forces the whole `<…>` to expand, so the hang
            // renders inside the broken list; a single-line block comment collapses
            // inline and keeps `<…>` collapsed. The type parameter's own question,
            // which the shared list clauses don't ask.
            .any(|p| self.comments_force_own_line_between(p.span.start, p.span.end))
    }

    /// Build enriched param docs with surrounding block comments from the declaration.
    /// Comments outside param spans (e.g., `</* c */ T /* c */>`) are captured here.
    /// Only inline block comments can reach this path (the caller routes line and
    /// own-line comments to the expansion builder first), so the last param's
    /// trailing gap is one Leading-spaced range up to `>` — a comment past a source
    /// comma stays after where the comma was (no trailing comma emitted;
    /// trailingComma: 'none'), the same shape as `build_angle_list_doc`'s last-item
    /// arm.
    fn build_type_parameter_docs_with_comments(&self, decl: &TSTypeParameterDeclaration) -> DocBuf {
        let d = self.d();
        let mut prev_end = decl.span.start + 1; // After `<`
        self.view
            .type_params(decl.params)
            .iter()
            .enumerate()
            .map(|(i, param)| {
                let mut parts = DocBuf::new();
                // Leading block comments (after previous comma or `<`)
                parts.push(self.build_comments_between_filtered(
                    prev_end,
                    param.span.start,
                    CommentSpacing::Trailing,
                    CommentFilter::BlockOnly,
                ));
                // Rule A: an alone-on-line directive in the gap freezes this
                // parameter (the always-inline path; most such spellings route to
                // the expansion builder via
                // `has_expanding_comments_in_type_param_declaration` first).
                let frozen = self.list_item_frozen(
                    decl.span.start + 1,
                    &|j| self.view.type_params(decl.params)[j].span,
                    i,
                );
                parts.push(self.build_type_parameter_item_doc(param, frozen));

                if i + 1 < decl.params.len() {
                    // Find comma between this param and next
                    let next_start = self.view.type_params(decl.params)[i + 1].span.start;
                    let comma_pos = self.find_list_comma(param.span.end, next_start);
                    // Trailing block comments: only the run that follows content on its
                    // line: the rest leads the next param, so the leading scan resumes at
                    // the run's end rather than past the comma
                    // (`Printer::inline_trailing_run_end`).
                    let run_end = self.inline_trailing_run_end(param.span.end, comma_pos);
                    parts.push(self.build_comments_between_filtered(
                        param.span.end,
                        run_end,
                        CommentSpacing::Leading,
                        CommentFilter::BlockOnly,
                    ));
                    prev_end = run_end;
                } else {
                    // Last param: trailing comments before `>`
                    parts.push(self.build_comments_between_filtered(
                        param.span.end,
                        decl.span.end - 1,
                        CommentSpacing::Leading,
                        CommentFilter::BlockOnly,
                    ));
                }
                d.concat(&parts)
            })
            .collect()
    }

    /// Build doc for a single type parameter
    /// With optional modifiers: `const T`, `in T`, `out T`, `in out T`
    ///
    /// A *conditional* type in `extends` constraint position keeps its parens
    /// (`<T extends (A extends B ? C : D)>`) — prettier keeps them for clarity,
    /// and for an `infer`'s conditional constraint they're required (without them
    /// the enclosing `? :` rebinds and the result fails to parse). The `=` default
    /// position strips redundant parens. See [`Self::append_keyword_value`].
    pub(in crate::printer) fn build_type_parameter_doc(&self, param: &TSTypeParameter) -> DocId {
        let d = self.d();
        let mut parts = d.pooled_docbuf();

        // One window search over the parameter gates every comment query below. All of
        // them — the `<`→name gap, the name→`extends` gap, the pre-`=` gap, the trailing
        // gap, and the keyword→value gaps `append_keyword_value` inspects — are bounded
        // inside `param.span`, and a comment only counts when it lies fully inside the
        // queried range. So a comment-free parameter provably has none in any of them:
        // the searches are skipped, no `empty()` child is pushed, and the `extends` /
        // `=` byte scans never run. Those scans exist only to bound the comment ranges —
        // both keywords are re-emitted as static text — which is why a comment-free
        // parameter can pass `None` for the range. Byte-identical; `<T>` is on every
        // generic function, class, interface and alias.
        let has_comments = self.has_comments_on_page_between(param.span.start, param.span.end);

        // Modifiers print in the CANONICAL order — `const in out` — however the source
        // spells them, matching prettier (`<in const T>` → `<const in T>`). The source
        // order survives on the wire only; see `write_type_parameter`.
        if param.modifiers.contains(TSTypeParameterModifier::Const) {
            parts.push(d.text("const "));
        }
        if param.modifiers.contains(TSTypeParameterModifier::In) {
            parts.push(d.text("in "));
        }
        if param.modifiers.contains(TSTypeParameterModifier::Out) {
            parts.push(d.text("out "));
        }

        // Comments before name: </* c */ T>
        if has_comments
            && let Some(leading) = self.build_inline_comments_between_doc_trailing_space_opt(
                param.span.start,
                param.name.span.start,
            )
        {
            parts.push(leading);
        }

        parts.push(self.identifier_name_doc(&param.name));

        // Track where we are for finding comments after the name
        let mut prev_end = param.name.span.end;

        if let Some(constraint) = self.view.opt_ty(param.constraint) {
            // The shared keyword→value head. Resolving it needs the keyword's position,
            // so the `extends` byte scan comes first — and only on the comment-bearing
            // path: a comment-free parameter takes the scan-free head, which is why the
            // keyword position is looked up here rather than unconditionally.
            //
            // A `TSTypeParameter` constraint is always spelled `extends` — mapped-type
            // `[K in T]` keys use `in`, but those take a separate
            // `TSMappedTypeParameter`/`build_mapped_type_doc` path and never reach here,
            // so the keyword is guaranteed present. The head's paren-strip arm treats a
            // leading line comment inside `(// leading⏎ T)` — and the double-nested
            // `((// leading⏎ T))` — as if it sat between `extends` and the constraint,
            // so it forces the indent-and-break layout (matching prettier's paren
            // stripping).
            let mut line_gap = None;
            let head = if has_comments {
                #[expect(clippy::expect_used)] // extends always present for a constraint
                let extends_pos = self
                    .find_keyword_in_range(prev_end, constraint.span().start, "extends")
                    .expect("extends keyword must exist when constraint is present");

                line_gap = self.route_pre_keyword_gap(&mut parts, prev_end, extends_pos);
                self.keyword_value_head(extends_pos + "extends".len() as u32, constraint)
            } else {
                KeywordValueHead::without_gap(constraint)
            };

            self.push_keyword_value_or_continuation(
                &mut parts,
                line_gap,
                &head,
                TypeParamSlot::Constraint,
            );
            prev_end = constraint.span().end;
        }

        if let Some(default) = self.view.opt_ty(param.default) {
            // The `=` mirror of the constraint above, same head and same scan gate:
            // `<T = (// c⏎ U)>` (and the double-nested form) strips to the same hang as
            // bare `<T = // c⏎ U>`. A mixed / trailing shell hoists losslessly too — the
            // trailing comment is reattached in `append_keyword_value` via
            // `build_hang_value_doc`.
            let mut line_gap = None;
            let head = if has_comments {
                #[expect(clippy::expect_used)] // = must exist when a default is present
                let eq_pos = find_char_skipping_comments(
                    self.source.as_bytes(),
                    prev_end as usize,
                    default.span().start as usize,
                    b'=',
                )
                .expect("= must exist when default is present");

                line_gap = self.route_pre_keyword_gap(&mut parts, prev_end, eq_pos as u32);
                self.keyword_value_head((eq_pos + 1) as u32, default)
            } else {
                KeywordValueHead::without_gap(default)
            };

            self.push_keyword_value_or_continuation(
                &mut parts,
                line_gap,
                &head,
                TypeParamSlot::Default,
            );
            prev_end = default.span().end;
        }

        // Trailing comments after last part: <T /* c */> or <T extends A /* c */>
        if has_comments
            && let Some(trailing) = self.build_comments_between_filtered_opt(
                prev_end,
                param.span.end,
                CommentSpacing::Leading,
                CommentFilter::All,
            )
        {
            parts.push(trailing);
        }

        d.concat(&parts)
    }

    /// Push ` <keyword>` and its value ([`Self::append_keyword_value`]) — or, when
    /// [`Self::route_pre_keyword_gap`] deferred a line-comment gap, the gap's comment
    /// run with the whole `<keyword> <value>` tail dropped to a continuation line one
    /// indent level in (the uniform forced-continuation indent,
    /// `build_continuation_indent`); the keyword is the slot's ([`TypeParamSlot::keywords`]).
    fn push_keyword_value_or_continuation(
        &self,
        parts: &mut DocBuf,
        line_gap: Option<(u32, u32)>,
        head: &KeywordValueHead<'_>,
        slot: TypeParamSlot,
    ) {
        let d = self.d();
        let (keyword, spaced_keyword) = slot.keywords();
        if let Some((gap_start, keyword_pos)) = line_gap {
            let mut tail: DocBuf = smallvec![d.text(keyword)];
            self.append_keyword_value(&mut tail, head, slot);
            parts.push(self.build_continuation_indent(gap_start, keyword_pos, d.concat(&tail)));
        } else {
            parts.push(d.text(spaced_keyword));
            self.append_keyword_value(parts, head, slot);
        }
    }

    /// Emit the keyword→value gap and the value doc — the shared routing of the
    /// frozen and clarity-paren arms in [`Self::append_keyword_value`]: an
    /// own-line-forcing comment (line, or own-line multiline block) hangs
    /// `value_doc` on its own indented line
    /// ([`Self::append_keyword_value_line_comments`]); otherwise inline block
    /// comments trail the keyword and the value follows on the line.
    fn push_hang_or_inline_value(
        &self,
        parts: &mut DocBuf,
        keyword_end: u32,
        value_start: u32,
        value_doc: DocId,
    ) {
        let d = self.d();
        // The gate is the keyword→value pair: a comment that forces its own line, OR a
        // block run the author BROKE AFTER holding a multi-line block
        // ([`Printer::broke_after_run_holds_multiline_block`] — the half
        // `comments_force_own_line_between`, reading each comment against its own
        // neighbour, answers no for `extends /* a⏎b */ /* c */⏎Y`). The multi-line body
        // cannot print flat, so the run's break is forced whichever comment carries it,
        // and the value hangs exactly as it does behind the `//` twin.
        if self.comments_force_own_line_between(keyword_end, value_start)
            || self.broke_after_run_holds_multiline_block(keyword_end, value_start)
        {
            self.append_keyword_value_line_comments(parts, keyword_end, value_start, value_doc);
            return;
        }
        if let Some(comments) = self.build_comments_between_filtered_opt(
            keyword_end,
            value_start,
            CommentSpacing::Leading,
            CommentFilter::All,
        ) {
            parts.push(comments);
        }
        parts.push(d.text(" "));
        parts.push(value_doc);
    }

    /// Append a constraint/default value after its keyword (`extends` / `=`),
    /// handling comments in between.
    /// Block comments are inlined: `extends /* c */ A`
    /// Line comments force break+indent: `extends // c\n  A`
    /// No comments, non-hugging union: hanging indent (`extends\n  | A\n  | B`)
    /// No comments, otherwise: break after the keyword and indent when the value
    /// overflows (`extends\n  Long`), hugging object-like types (`extends {`).
    ///
    /// `slot` says which of the two it is: a conditional CONSTRAINT keeps its clarity
    /// parens, a default does not. The after-keyword break ties to the value's
    /// `indent_if_break` ([`fluid_after_operator`]) so the value is indented exactly when
    /// that break fires — Prettier's `printTypeParameter` pattern.
    ///
    /// `head` is the shared keyword→value resolution ([`Printer::keyword_value_head`]):
    /// the gap window both the gates and the emitters use, the freeze verdict, and the
    /// (possibly paren-stripped) value plus its pre-strip shell — so this builder can't
    /// gate on one window while claiming another. Its `gap_start` is `None` when the
    /// caller proved the parameter comment-free and never located the keyword: no gap,
    /// no comment arms, no freeze — straight to the width-decided tail.
    ///
    /// This site is the head protocol PLUS two rules of its own, which is why it keeps
    /// its own builder rather than calling `build_keyword_value_doc`: it strips a
    /// redundant comment-free paren off the value (the cast / annotation heads do not),
    /// and a conditional constraint keeps clarity parens.
    fn append_keyword_value(
        &self,
        parts: &mut DocBuf,
        head: &KeywordValueHead<'_>,
        slot: TypeParamSlot,
    ) {
        let d = self.d();
        // The clarity-paren rule this site adds to the head protocol, read by both
        // directive arms below and spelled again on the ordinary path: a *conditional*
        // CONSTRAINT keeps the parens it requires (the `=` default position strips them —
        // see the ordinary path's own note for why the grammar, not taste, decides it).
        let member_parens: TypeParenRule = if slot == TypeParamSlot::Constraint {
            |_, t| matches!(t, TSType::Conditional(_))
        } else {
            |_, _| false
        };
        // An alone-on-line format-ignore directive in the keyword→value gap freezes a
        // non-composite value verbatim (the head's `frozen`; a union/intersection value
        // declines and freezes via its own leading-run walk). The head checked the
        // UNWIDENED gap — its window ends at the shell's own span start under a freeze,
        // so an in-shell directive stays on the ordinary paths below. The directive
        // keeps its own line (`append_keyword_value_line_comments` already preserves
        // own-line comments). A conditional constraint keeps its required parens
        // under the freeze (the same clarity/`infer` rule as the unfrozen arm below).
        if let Some(keyword_end) = head.gap_start
            && head.frozen
        {
            let frozen_doc = self.build_frozen_head_doc(head.child, member_parens);
            // Under a freeze the head's window already ends at the child's own start.
            self.push_hang_or_inline_value(parts, keyword_end, head.value_start, frozen_doc);
            return;
        }
        // The same directive written INSIDE the value's redundant paren shell
        // (`extends (⏎// prettier-ignore⏎{x:  1})`): the head strips the shell and widened
        // its window to the paren-stripped inner, so the run lands in the very emitter the
        // bare authoring takes above and the inner is the freeze target — the two
        // authorings of one claim reaching one form. Same clarity-paren rule as the frozen
        // arm, so a conditional constraint keeps the pair it requires.
        if let Some(keyword_end) = head.gap_start
            && head.routed
        {
            let value_doc = self.build_routed_inner_doc(
                head.child,
                head.value_type,
                RoutedScope::TransparentParens(member_parens),
            );
            self.push_hang_or_inline_value(parts, keyword_end, head.value_start, value_doc);
            return;
        }
        // Strip redundant comment-free parens so `(A | B)` / `(A & B)` constraints
        // and defaults get the bare hanging layout (prettier strips them too).
        let value_type = self.unwrap_redundant_parens(head.value_type);
        // A *conditional* type used as a constraint keeps its parens: prettier keeps
        // them for clarity, and for an `infer`'s conditional constraint they're
        // outright required (the enclosing conditional's `? :` rebinds without them —
        // prettier drops them there, producing unparseable output, a documented
        // divergence). The `=` default position strips them.
        //
        // Asked through the comment-BLIND [`unwrap_parenthesized`], because whether this
        // constraint needs its parens is a fact about the GRAMMAR — a comment the author
        // wrote in a shell around it decides nothing. `unwrap_redundant_parens` stops at
        // a commented shell, so a comment dropped the constraint out of this arm and
        // printed it bare, losing the very parens the `infer` case requires.
        //
        // A shell the trailing-run rule RETAINS is left to its own emitter
        // (`build_parenthesized_type_unwrap_doc`), which owns the retain-vs-strip question
        // for a trailing line comment: stripping here and lifting the `//` out would give
        // that one gap a third answer, neither prettier's nor tsv's own.
        //
        // ⚠️ And the shell always DOES reach it here, because the paren-strip hang seam
        // ([`Printer::keyword_value_stripped_paren_hang`]) declines exactly the shells this
        // rule retains. Asking without that guarantee was a trap: the hang strips a shell
        // whose leading gap holds a line comment, so one carrying BOTH
        // (`(// c⏎ A extends B ? C : D // t)`) satisfied the retain rule while already
        // being gone, and deferring to an emitter that never runs printed the constraint
        // bare — for the `infer` case not a layout difference but output the canonical
        // parser REJECTS (the `?` rebinds).
        let conditional_constraint = matches!(
            unwrap_parenthesized(self.view, head.value_type),
            TSType::Conditional(_)
        ) && slot == TypeParamSlot::Constraint
            && !self.paren_retains_for_trailing_run(head.child);
        if conditional_constraint {
            // The author's own shell (if any) is stripped, so this arm owns its three
            // interior regions: the leading gap widens into the emitter's window below
            // (`value_start`), the inner conditional prints between the re-emitted
            // parens, and the trailing gap is lifted onto the end by the shared seam —
            // the same partition `build_hang_value_doc` performs for every other arm.
            // Building the pair by hand without that lift DROPPED the trailing comment
            // ([`comments.md`](../../../../docs/comments.md) hazard 1).
            let inner = unwrap_parenthesized(self.view, head.value_type);
            // The re-emitted pair is a THIRD emitter for a leading-edge shell's run
            // (`K extends (⏎// c⏎L) extends M ? N : O`): the run belongs to the `extends`
            // gap, which the emitter below owns, so the shell declines its copy for the
            // duration of this build and the pair closes around the bare conditional.
            let paren_doc = self.with_claimed_shell_leading_run(head.claimed_shell, || {
                d.concat(&[d.text("("), self.build_type_doc(inner), d.text(")")])
            });
            // The clarity parens are re-emitted around the conditional, so the
            // keyword→value gap follows the same protocol as the unparenthesized
            // arms below: a line comment (or own-line multiline block) hangs the
            // parenthesized value on its own indented line, an inline block trails
            // the keyword before the `(`.
            //
            // The window ends where the conditional's own printed content begins: the
            // inner's start normally — which is what covers a leading BLOCK in the
            // author's own shell, a comment this arm's hand-built pair bypasses the
            // shell's emitter for — or, where the seam claimed a leading-edge shell one
            // link inside the check type, at that claim's end.
            let value_start = head
                .claimed_shell
                .map_or_else(|| inner.span().start, |shell| shell.end);
            let mut hung: DocBuf = smallvec![];
            if let Some(keyword_end) = head.gap_start {
                self.push_hang_or_inline_value(&mut hung, keyword_end, value_start, paren_doc);
            } else {
                hung.push(d.text(" "));
                hung.push(paren_doc);
            }
            // The trailing gap holds only BLOCKS here — a `//` in it retains the shell,
            // which never reaches this arm
            // ([`Printer::keyword_value_stripped_paren_hang`] declines the hang for it)
            // — so the lift is inline and takes no break of its own.
            parts.push(self.with_stripped_paren_trailing(
                d.concat(&hung),
                head.child,
                inner,
                TrailingBlock::Inline,
            ));
            return;
        }
        if let Some(keyword_end) = head.gap_start {
            if self.comments_force_own_line_between(keyword_end, head.value_start)
                || self.broke_after_run_holds_multiline_block(keyword_end, head.value_start)
            {
                // A line comment or multiline block after the keyword hangs the bound type
                // on its own line (and expands the `<…>` via the gate in
                // `has_expanding_comments_in_type_param_declaration`). A
                // single-line block comment (own-line, trailing, or glued) collapses inline
                // and keeps `<…>` collapsed (the fall-through below) — except ahead of a
                // union, which takes the hanging tail with the run inside. Type position: a
                // trailing block lifted from a stripped shell trails the value inline
                // before the `,`/`>`.
                //
                // The second disjunct is the run the author GLUED — a multi-line block
                // ahead of a single-line one — and then BROKE AFTER
                // ([`Printer::broke_after_run_holds_multiline_block`]): the multi-line body
                // cannot print flat, so the break is the RUN's whichever comment carries
                // it, and `comments_force_own_line_between`, which reads each comment
                // against its own neighbour, answers no. Without it the bound welded onto
                // the run's closing line at both authorings, where the `//` twin hangs.
                let value_doc = self.with_stripped_shell_value(
                    head.claimed_shell,
                    head.child,
                    value_type,
                    TrailingBlock::Inline,
                    || self.build_type_doc(value_type),
                );
                self.append_keyword_value_line_comments(
                    parts,
                    keyword_end,
                    head.value_start,
                    value_doc,
                );
                return;
            }
            // A union takes the hanging tail with the gap's block run riding inside it
            // (`build_union_hanging_indent_doc`): a run glued to the first member is
            // handed into the union and declines its hug, so `extends /* c */ { … } |
            // null` breaks after the keyword like any commented union rather than
            // gluing the run and hugging behind it (`union_hug_gap_block_comment_keyword`).
            // Asked ahead of the inline-block arm, whose glue is the wrong answer for
            // exactly that run; a union the seam still hugs falls through to it.
            //
            // Both arms below are reached through a stripped shell too, for a single-line
            // block on its own line (`extends (⏎/* c */⏎A /* t */)`), so both owe it the same
            // two things the hang above does: the shell's trailing comments, and its leading
            // run silenced where this gap claimed it (`extends (⏎/* c */⏎A)[]`).
            if let Some(hanging) = self.build_union_hanging_indent_doc(keyword_end, value_type) {
                parts.push(self.with_stripped_paren_trailing(
                    hanging,
                    head.child,
                    value_type,
                    TrailingBlock::Inline,
                ));
                return;
            }
            if let Some(comments) = self.build_comments_between_filtered_opt(
                keyword_end,
                head.value_start,
                CommentSpacing::Leading,
                CommentFilter::All,
            ) {
                parts.push(comments);
                // Block comment present: keep the value inline after it.
                parts.push(d.text(" "));
                parts.push(self.with_stripped_shell_value(
                    head.claimed_shell,
                    head.child,
                    value_type,
                    TrailingBlock::Inline,
                    || self.build_type_doc(value_type),
                ));
                return;
            }
        }
        // No comments (or no keyword gap on hand): a non-hugging union breaks after the
        // keyword with a hanging indent (Prettier's shouldIndentUnionType — true for
        // type parameter constraints and defaults).
        if let Some(hanging) = self
            .build_union_hanging_indent_doc(head.gap_start.unwrap_or(head.value_start), value_type)
        {
            parts.push(hanging);
            return;
        }
        // Intersection: first member hugs the keyword, continuations indented.
        if let TSType::Intersection(i) = value_type {
            parts.push(d.text(" "));
            parts.push(self.intersection_hanging_with_indent(i));
            return;
        }
        // Other types: break after the keyword and indent when the value would
        // overflow. The group holds only the line, so an object-like type still
        // hugs the keyword (`extends {`) while a plain type wraps and indents.
        parts.push(fluid_after_operator(d, self.build_type_doc(value_type)));
    }

    //
    // Type Parameter Instantiation (Type Arguments)
    //

    /// Build doc for type parameter instantiation (type arguments): `<T, U>`
    ///
    /// Supports breaking to multiple lines when content is too long:
    /// ```typescript
    /// new Map<
    ///     VeryLongKeyType,
    ///     VeryLongValueType,
    /// >();
    /// ```
    ///
    /// Also preserves comments: `</* a */ T /* b */, U>`
    ///
    /// Special case: single object type hugs the opening bracket:
    /// ```typescript
    /// fn<{
    ///     a: number;
    ///     b: string;
    /// }>();
    /// ```
    pub(in crate::printer) fn build_type_parameter_instantiation_doc(
        &self,
        inst: &ast::TSTypeParameterInstantiation,
    ) -> DocId {
        let d = self.d();
        if inst.params.is_empty() {
            return d.text("<>");
        }

        // One window search over the `<…>`, threaded into everything below it.
        let has_comments = self.has_comments_on_page_between(inst.span.start, inst.span.end);

        // Line comments (anywhere, including a leading `foo<// c\n A>(x)` — which
        // would otherwise fall through to the block-comment-only group path below and
        // be dropped) or own-line block comments force the multiline layout. Shared
        // predicate with the type-position builder.
        if self.type_arguments_force_expansion(inst, has_comments) {
            return self.build_type_arguments_doc_with_line_comments(inst);
        }

        // Special case: a single curly-brace type argument hugs the opening
        // bracket. tsv keeps `<{` together for a single object/mapped type even
        // when it carries an interior comment; the type carries its own group so
        // it still breaks block-style when too wide. (This is the same layout the
        // type-reference type-argument path uses. Prettier instead breaks the
        // `<…>` onto its own lines for a comment-bearing mapped/empty type — a
        // deliberate divergence; see docs/conformance_prettier_ts_comments.md.) A run that
        // breaks after its last block declines both hugs for the group below
        // (`single_type_arg_run_breaks_after`), as the type-position builder does.
        //
        // A single *hugged-union* type argument — `{…} | null` / `null | {…}`
        // (`type_arg_union_prints_hugged`) — inlines atomically: no group, no softlines;
        // its object member carries its own group and breaks block-style inside the hugged
        // `<…>` rather than breaking the `<…>` onto its own lines. Both arms are decided by
        // [`Self::sole_type_arg_hug`], which a member chain's convergence state asks too.
        match self.sole_type_arg_hug(inst, has_comments) {
            // The `<`→arg / arg→`>` gaps may hold inline block comments (a glued
            // format-ignore directive included) — the shared single-arg emission
            // preserves them (and applies the freeze) instead of dropping them.
            Some(SoleTypeArgHug::TypeLiteral(literal)) => {
                let type_doc = self.build_type_literal_doc(literal);
                return self.build_single_type_arg_inline_with(inst, has_comments, type_doc);
            }
            Some(SoleTypeArgHug::Mapped(mapped)) => {
                let type_doc = self.build_mapped_type_doc(mapped);
                return self.build_single_type_arg_inline_with(inst, has_comments, type_doc);
            }
            Some(SoleTypeArgHug::Union(_)) => {
                return self.build_single_type_arg_inline(inst, has_comments);
            }
            None => {}
        }

        // A single *simple* type argument inlines atomically too: keyword, literal, `this`,
        // or a bare type reference (`is_simple_type_arg`). Matches Prettier's
        // `shouldInline`/`shouldHugType` and tsv's own type-position builder
        // (`build_type_arguments_doc`), via the shared predicates. Without it the
        // fall-through group below gives the argument a softline break point, so an
        // overflowing call head (`callee<Ref>(`) breaks the `<Ref>` instead of the
        // arguments (and, as an assignment RHS, keeps the RHS on the `=` line rather than
        // breaking after `=`). Comment-bearing single arguments are already routed to the
        // multiline path above, so only inline block comments remain — the shared
        // `build_single_type_arg_inline` preserves them.
        if inst.params.len() == 1
            && is_simple_type_arg(self.view, self.view.ty(self.view.ty_list(inst.params)[0]))
            && !self.single_type_arg_run_breaks_after(inst, has_comments)
        {
            return self.build_single_type_arg_inline(inst, has_comments);
        }

        // A sole nullable reference union (`B | null`, prettier's `shouldHugUnionType`)
        // is unbreakable to every layout around it — the call's arguments break, an
        // assignment breaks after `=` — and breaks inside the `<…>` only past print width
        // (`build_nullable_union_type_args_doc`, shared with the type-position builder).
        if self.sole_nullable_reference_union_routes(inst, has_comments) {
            return self.build_nullable_union_type_args_doc(
                inst,
                has_comments,
                ShiftRescan::Splits,
            );
        }

        // Multi-argument (or non-hugging single) tail: the type-argument families' shared
        // width-decided core (`build_type_arguments_group_doc`), byte-for-byte the body the
        // type-position list runs. The doc printer's look-ahead (fits_with_lookahead)
        // handles whether to break based on what follows the type params.
        //
        // Routing here — rather than rendering items with the generic `build_type_doc` —
        // is also what strips a redundant paren shell whose comments are trailing
        // (`f<(a | b // c)>(y)`): `build_type_doc` retains such a shell, because a
        // deferred run must not escape the construct it was written in, but inside a
        // `<…>` the enclosing list is itself a retained bracketed construct that the run
        // flushes safely inside of (see `build_type_doc_for_type_arg`).
        //
        // [`ShiftRescan::Splits`]: a call, `new`, an instantiation and a tagged template all
        // reach tsc's list through its re-scan, so the pair prints glued here.
        self.build_type_arguments_group_doc(inst, has_comments, ShiftRescan::Splits)
    }

    /// Whether a type-argument list takes [`Self::build_nullable_union_type_args_doc`]
    /// — the routing both builders ask past their comment-forced and hugging arms: a sole
    /// nullable reference union ([`Self::type_arg_is_nullable_reference_union`]) whose
    /// comment run does not break after a block ([`Self::single_type_arg_run_breaks_after`]).
    /// `has_comments` is the caller's whole-`<…>` window answer.
    pub(in crate::printer) fn sole_nullable_reference_union_routes(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
    ) -> bool {
        args.params.len() == 1
            && self.type_arg_is_nullable_reference_union(
                args.span.start + 1,
                self.view.ty(self.view.ty_list(args.params)[0]),
            )
            && !self.single_type_arg_run_breaks_after(args, has_comments)
    }

    /// The after-operator tail for a value whose last-resort break point is a sole
    /// nullable reference union type argument
    /// ([`tsv_lang::doc::after_operator::after_operator_head_gated`]) — `None` unless
    /// `value_doc` holds that list's conditional doc
    /// ([`Self::build_nullable_union_type_args_doc`], found and swapped for its broken
    /// form by [`Self::value_with_nullable_union_broken`]), and the caller keeps its own
    /// layout. Keyed on the doc the builders emitted, not a re-derivation of their
    /// routing, so the two cannot disagree.
    ///
    /// The break after the operator is prettier's: taken while the line up to the value's
    /// first break (a call's `(`) fits after it, the arguments free to break below; the
    /// value stays on the operator's line and breaks inside the outer `<…>` only when that
    /// line is itself over print width, and breaks after the operator AND inside the `<…>`
    /// only when even the line up to the `<` is. A union whose member has a type-argument list that
    /// can break (`Map<K, V> | null`, where prettier breaks inside the member instead)
    /// takes the same test.
    pub(in crate::printer) fn after_operator_nullable_union_doc(
        &self,
        value_doc: DocId,
        args: Option<&ast::TSTypeParameterInstantiation>,
    ) -> Option<DocId> {
        let value_broken = self.value_with_nullable_union_broken(value_doc, args?)?;
        Some(after_operator_head_gated(self.d(), value_doc, value_broken))
    }

    /// [`Self::after_operator_nullable_union_doc`] for an expression `value`, its list found
    /// by [`Self::value_type_arguments`] — the form the assignment and declarator seams ask
    /// of every value they lay out fluid.
    ///
    /// With no nullable-union `<…>` built yet in the document, the answer is `None` without
    /// the walk down the value: `value_doc` is already built, so any such list inside it was
    /// recorded, and [`Self::value_with_nullable_union_broken`] finds nothing to swap in an
    /// empty record.
    pub(in crate::printer) fn after_operator_value_nullable_union_doc(
        &self,
        value_doc: DocId,
        value: &ast::Expression,
    ) -> Option<DocId> {
        if self.nullable_union_type_args.borrow().is_empty() {
            return None;
        }
        self.after_operator_nullable_union_doc(
            value_doc,
            Self::value_type_arguments(self.view, value),
        )
    }

    /// The type arguments of a value whose `<…>` an assignment's `=` meets as the value's
    /// break point: a call's or a `new` expression's, seen through the wrappers that print
    /// ahead of nothing but the value's head — `await`, `as` / `satisfies`, a non-null `!`,
    /// and a member chain's head (the `<…>` of `fn<…>(a).then(b)` is the chain's first
    /// break point, so it is the leftmost call's) — and an arrow function's return type
    /// (`(): Promise<B | null> => …`; a parameter list that can break still breaks
    /// first, its `(` being the value's first break point). A list found here is not
    /// always swapped: a value laid out by a conditional group (a member chain of more
    /// than two calls) keeps its caller's layout
    /// ([`Self::value_with_nullable_union_broken`]).
    fn value_type_arguments<'v>(
        view: AstView<'v>,
        value: &'v ast::Expression,
    ) -> Option<&'v ast::TSTypeParameterInstantiation> {
        use ast::ExpressionKind as Kind;
        // A loop down the chain, not a recursion: a chain is as long as the spine limit lets
        // it be, and a frame per link is what the stack contract prices. The innermost list
        // wins — the head's own, else the innermost call's on the way down — so `found`
        // keeps the innermost call list seen, and the head's answer is taken over it.
        let mut found = None;
        // Whether `value` is a member chain's object or a call's callee, where only the
        // chain's own kinds go on (`chain_head`)
        let mut chain_head = false;
        let mut value = value;
        loop {
            let head = match &value.kind {
                Kind::CallExpression(call) => {
                    found = call.type_arguments(view).or(found);
                    value = view.expr(call.callee);
                    chain_head = true;
                    continue;
                }
                Kind::MemberExpression(member) => {
                    value = view.expr(member.object);
                    chain_head = true;
                    continue;
                }
                Kind::TSNonNullExpression(non_null) => {
                    value = view.expr(non_null.expression);
                    chain_head = false;
                    continue;
                }
                Kind::NewExpression(new) => new.type_arguments(view),
                _ if chain_head => None,
                Kind::AwaitExpression(await_expr) => {
                    value = view.expr(await_expr.argument);
                    continue;
                }
                Kind::TSAsExpression(cast) => {
                    value = view.expr(cast.expression);
                    continue;
                }
                Kind::TSSatisfiesExpression(cast) => {
                    value = view.expr(cast.expression);
                    continue;
                }
                &Kind::ArrowFunctionExpression(arrow) => {
                    match view.arrow_fn(arrow).return_type.as_ref() {
                        Some(return_type) => match view.ty(return_type.type_annotation) {
                            TSType::TypeReference(reference) => reference.type_arguments.as_ref(),
                            _ => None,
                        },
                        None => None,
                    }
                }
                _ => None,
            };
            return head.or(found);
        }
    }

    /// The shared width-decided angle-list body: `<` + softline-indented,
    /// comma-separated items with their inline block comments + `>` — the one core
    /// behind all three `<…>` families (type-parameter declarations, call/`new`
    /// instantiations, and type-position type arguments), so none hand-rolls
    /// this layout independently. Returns the UNGROUPED concat: the
    /// declaration's callers control the group themselves (e.g. the interface
    /// header); the type-argument callers wrap it in a group.
    ///
    /// `item_span`/`item_doc` select the family's item type and per-item printer;
    /// `item_doc` receives the item's Rule A `frozen` flag (an alone-on-line
    /// format-ignore directive in the item's gap — most spellings route to the
    /// expansion builder below before this runs) and emits the frozen verbatim
    /// slice when set.
    /// `frozen_forces_break` is asked only for frozen items: `true` (a multi-line
    /// frozen slice) forces the broken layout — a `verbatim_source_span` is
    /// `will_break`-opaque, so the forcing is explicit, and the emitted hardlines
    /// propagate the break to the caller's group.
    /// `has_comments` is the caller's whole-`<…>` window answer (on-page — a layout
    /// builder's zero-comment fast gate): `false` proves every gap below is
    /// comment-free, so neither the comment searches nor the `find_list_comma` byte
    /// scans that bound them run — a comment-free `<T, U>` builds with no source
    /// scanning at all (the printed `,` is static text). Line comments and blocks the
    /// author ISOLATED on a line never reach here (each family's expansion predicate
    /// routes them to [`Self::build_angle_list_with_line_comments`] first) — but a block
    /// merely written *below* the previous item does, and takes the soft `line` this
    /// list's own group then decides. That is why the leading run goes through the shared
    /// emitter rather than a spacing enum: the separator is not a property of the layout.
    #[expect(clippy::too_many_arguments)] // the item family's three callbacks + the list's own facts; a bundle would re-thread them
    pub(in crate::printer) fn build_angle_list_doc(
        &self,
        span: Span,
        count: usize,
        item_span: impl Fn(usize) -> Span,
        item_doc: impl Fn(usize, bool, u32) -> DocId,
        item_run_claim: impl Fn(usize, u32) -> Option<u32>,
        frozen_forces_break: impl Fn(usize) -> bool,
        has_comments: bool,
        open_separated: bool,
    ) -> DocId {
        let d = self.d();
        let mut inner_parts = DocBuf::new();
        let mut prev_end = span.start + 1; // After the opening `<`
        let mut force_break = false;

        for i in 0..count {
            if i > 0 {
                inner_parts.push(d.line());
            }

            // Leading comments (after the previous comma or `<`), through the shared
            // emitter so each separator is prettier's `printLeadingComment`. The soft
            // `line` is the one that matters here: a glued run the author gave its own
            // line (`<A,⏎/* c1 */ /* c2 */⏎B>`) collapses onto the item when this list
            // fits and breaks above it when it doesn't — one fixed point for both
            // authorings. A hardcoded space would reach the second, and an expansion gate
            // ([`Printer::block_comment_owns_its_line`]) routing every own-line run to
            // the all-hardline builder would hide that.
            //
            // The item may CLAIM the glued run at the end of its gap (`item_run_claim`
            // — a union argument hands it into its own doc, where it binds to the
            // first member: `Foo<⏎| /* c */ {…}⏎| null⏎>`); this emitter then stops at
            // the claim so exactly one of the two prints it (docs/comments.md hazard 3).
            let gap_start = prev_end;
            if has_comments {
                let leading_end =
                    item_run_claim(i, gap_start).unwrap_or_else(|| item_span(i).start);
                inner_parts.extend(self.build_leading_comments_multiline(
                    prev_end,
                    leading_end,
                    None,
                ));
            }

            // Rule A: an alone-on-line directive in this item's gap freezes the item
            // (the directive itself was just emitted by the gap emitter above).
            let frozen = has_comments && self.list_item_frozen(span.start + 1, &item_span, i);
            if frozen && frozen_forces_break(i) {
                force_break = true;
            }

            let item = item_doc(i, frozen, gap_start);
            inner_parts.push(item);

            if has_comments {
                let item_end = item_span(i).end;
                if i + 1 < count {
                    // Find comma between this item and the next
                    let next_start = item_span(i + 1).start;
                    let comma_pos = self.find_list_comma(item_end, next_start);
                    // Trailing block comments: only the run that follows content on its
                    // line: the rest leads the next item, so the leading scan resumes at
                    // the run's end rather than past the comma
                    // (`Printer::inline_trailing_run_end`).
                    let run_end = self.inline_trailing_run_end(item_end, comma_pos);
                    if let Some(trailing) = self.build_comments_between_filtered_opt(
                        item_end,
                        run_end,
                        CommentSpacing::Leading,
                        CommentFilter::BlockOnly,
                    ) {
                        inner_parts.push(trailing);
                    }
                    prev_end = self
                        .push_comma_and_line_run(&mut inner_parts, Some(item), run_end, next_start)
                        .unwrap_or(run_end);
                } else if let Some(trailing) = self.build_comments_between_filtered_opt(
                    // Last item: trailing comments before `>` (including past a source
                    // comma — trailingComma 'none' emits none, so the comment stays
                    // after where it was rather than relocating before it).
                    item_end,
                    span.end - 1,
                    CommentSpacing::Leading,
                    CommentFilter::BlockOnly,
                ) {
                    inner_parts.push(trailing);
                }
            } else if i + 1 < count {
                inner_parts.push(d.text(","));
            }
        }

        let inner = d.concat(&inner_parts);
        if open_separated && !force_break {
            // The `<`→first-item break point prints a SPACE while the list is flat: the
            // item opens with a `<` of its own at a position tsc never splits a `<<` in
            // ([`Self::angle_open_meets_angle`]). Broken, it is the same line break.
            return d.concat(&[d.text("<"), d.indent_line(inner), d.softline(), d.text(">")]);
        }
        bracketed_list_body(d, d.text("<"), d.text(">"), inner, force_break)
    }

    /// Render a type-argument list `<…>` that breaks onto multiple lines because it
    /// carries comments — the shared body behind the angle-list families: type arguments
    /// in both type and call/`new`-expression position (which share one caller,
    /// [`Self::build_type_arguments_doc_with_line_comments`]) and type-parameter
    /// declarations ([`Self::build_type_parameter_declaration_doc_with_line_comments`]).
    /// `item_span`/`item_doc` select the family's item type and per-item printer.
    ///
    /// **Argument count changes nothing here.** A single argument is the N=1 form of
    /// the list and takes the list's layout — delimiter-line comment on the `<` line,
    /// body indented, `>` dangling — exactly as a multi-argument list does. A
    /// single-argument leading *line* comment does NOT hug `<`/`>`
    /// (`foo<// c⏎A>`); that hug would be the one shape in the family answering the
    /// layout question by count. The divergence is the
    /// delimiter-line placement itself, which is the multi-argument entry's
    /// (`type_args_open_angle_comment`) — prettier drops the comment to its own line
    /// at every count. See `type_position_parens_leading_line_comment`.
    pub(in crate::printer) fn build_angle_list_with_line_comments(
        &self,
        span: Span,
        count: usize,
        item_frozen: impl Fn(usize) -> bool,
        item_span: impl Fn(usize) -> Span,
        item_doc: impl Fn(usize, bool) -> DocId,
    ) -> DocId {
        let d = self.d();

        // Full multiline expansion (every count). A
        // comment trailing `<` on its own line is kept on the `<` line (divergence —
        // prettier relocates it to lead the first argument).
        let first_param_start = item_span(0).start;
        let (angle_line_prefix, delimiter_pull_pos) =
            self.delimiter_line_comment_prefix(span.start, first_param_start);

        let mut inner_parts = DocBuf::new();
        let mut prev_end = span.start + 1; // After the opening `<`

        for i in 0..count {
            let param_start = item_span(i).start;
            let param_end = item_span(i).end;
            let is_last = i == count - 1;

            // Leading comments (after previous comma or `<`). For the first arg,
            // drop comments pulled onto the `<` line (emitted as the angle-line
            // prefix below).
            let skip_delim = if i == 0 { delimiter_pull_pos } else { None };
            inner_parts.extend(self.build_leading_comments_multiline(
                prev_end,
                param_start,
                skip_delim,
            ));

            // Rule A: an alone-on-line directive in this item's gap freezes the
            // item; the directive itself was just emitted by the leading run above.
            // No must-break question here — this layout is already all-hardline.
            // The verdict is the CALLER's because `item_span` may already have widened
            // over a leading-edge paren shell, and the window a freeze is read on is the
            // item's own ([`Printer::leading_edge_claim_and_start`]).
            inner_parts.push(item_doc(i, item_frozen(i)));

            if !is_last {
                let next_start = item_span(i + 1).start;
                prev_end = self.emit_multiline_comma_with_comments(
                    &mut inner_parts,
                    param_end,
                    next_start,
                    BlankRule::None,
                );
            } else {
                // Last param: trailing comments before `>`
                let before_close = span.end - 1;
                inner_parts.extend(self.build_trailing_gap_comments(param_end, before_close));
                prev_end = before_close;
            }
        }

        self.build_delimited_doc(
            d.text("<"),
            angle_line_prefix,
            d.indent_hardline(d.concat(&inner_parts)),
            d.hardline(),
            d.text(">"),
        )
    }

    /// How an instantiation's sole type argument hugs its `<…>`, or `None` when the list
    /// takes another layout — [`Self::build_type_parameter_instantiation_doc`]'s two hug
    /// arms, decided here once so the builder and the member chain's convergence state
    /// ([`Self::sole_type_arg_hug_break`]) cannot disagree. `has_comments` is the caller's
    /// whole-`<…>` window answer; the comment-forced multiline arm is the caller's, asked
    /// first.
    fn sole_type_arg_hug<'t>(
        &self,
        inst: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
    ) -> Option<SoleTypeArgHug<'t>>
    where
        'a: 't,
    {
        let &[ty] = self.view.ty_list(inst.params) else {
            return None;
        };
        let ty = self.view.ty(ty);
        if self.single_type_arg_run_breaks_after(inst, has_comments) {
            return None;
        }
        match ty {
            // An object type literal hugs with members or comments inside — an empty,
            // comment-free `{}` does not. It carries its own width-aware group, so an inline
            // `<{ … }>` that overflows breaks block-style (members on their own lines) rather
            // than spilling an inner union/intersection — matching the type-reference
            // type-argument path (`build_type_arguments_doc`).
            TSType::TypeLiteral(literal)
                if !literal.members.is_empty()
                    || self.has_comments_to_emit_between(literal.span.start, literal.span.end) =>
            {
                Some(SoleTypeArgHug::TypeLiteral(literal))
            }
            TSType::Mapped(mapped) => Some(SoleTypeArgHug::Mapped(mapped)),
            _ if self.type_arg_union_prints_hugged(inst.span.start + 1, ty) => {
                Some(SoleTypeArgHug::Union(ty))
            }
            _ => None,
        }
    }

    /// The break that prints an instantiation's hugged sole type argument expanded — its
    /// `{` read as authored-broken ([`AssumedBreak`]) — or `None` when the list does not
    /// hug a brace type at its `<` ([`Self::sole_type_arg_hug`]).
    ///
    /// The type literal or mapped type itself, or the type-literal member of a hugged
    /// union written bare (`{…} | null`): a union's mapped member is not one prettier hugs
    /// (`isObjectLikeType`), and a redundant paren shell around the union prints its `<…>`
    /// by other rules. A literal with no members (`{} | null`, `{ /* c */ }`) has nothing to
    /// break.
    pub(in crate::printer) fn sole_type_arg_hug_break(
        &self,
        inst: &ast::TSTypeParameterInstantiation,
    ) -> Option<AssumedBreak> {
        let has_comments = self.has_comments_on_page_between(inst.span.start, inst.span.end);
        if self.type_arguments_force_expansion(inst, has_comments) {
            return None;
        }
        match self.sole_type_arg_hug(inst, has_comments)? {
            SoleTypeArgHug::TypeLiteral(literal) if !literal.members.is_empty() => {
                Some(AssumedBreak::TypeLiteral(literal.span.start))
            }
            SoleTypeArgHug::TypeLiteral(_) => None,
            SoleTypeArgHug::Mapped(mapped) => Some(AssumedBreak::MappedType(mapped.span.start)),
            SoleTypeArgHug::Union(TSType::Union(union)) => {
                self.view.ty_list(union.types).iter().find_map(|&member| {
                    match self.view.ty(member) {
                        TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
                            Some(AssumedBreak::TypeLiteral(literal.span.start))
                        }
                        _ => None,
                    }
                })
            }
            SoleTypeArgHug::Union(_) => None,
        }
    }

    /// The break that prints a brace type standing in a type-argument list prettier does NOT
    /// hug expanded ([`AssumedBreak`]), with the index of the argument holding it — or `None`
    /// unless exactly one argument has the shape and every other one is simple.
    ///
    /// The shape is a brace type whose own line, once the `<…>` breaks, is the argument's
    /// line, ending where the argument does (or at its comma): the brace type itself (an
    /// argument of a non-hugging list beside simple ones), an array of it (`{…}[]`, `{…}[][]`),
    /// a type operator over that (`readonly {…}[]`, `keyof {…}`), a one-element tuple
    /// (`[{…}]`, whose broken brackets put the brace type one level deeper — the same columns
    /// its two bracket characters take flat), a reference hugging it as its sole argument
    /// (`Partial<{…}>`), or an intersection led by it whose other members are simple
    /// (`{…} & Base`, `{…} & A & B`), where the line ends at the intersection's end, or past
    /// a second member at the `&` that follows it ([`Self::nonhug_type_arg_line_doc`]). Each
    /// other argument is simple (`is_simple_type_arg`), so nothing else in the list can
    /// break. A brace type one list deeper (`Record<K, {…}>`), behind a union member's `| `,
    /// or inside a type that breaks around it (`Promise<{…}[]>`, `readonly [{…}]`) has a
    /// line of another width, and a comment in the `<…>` its own layout: neither is read. A
    /// list that hugs is [`Self::sole_type_arg_hug_break`]'s.
    pub(in crate::printer) fn nonhug_type_arg_break(
        &self,
        inst: &ast::TSTypeParameterInstantiation,
    ) -> Option<(AssumedBreak, usize)> {
        if self.has_comments_on_page_between(inst.span.start, inst.span.end)
            || self.sole_type_arg_hug(inst, false).is_some()
        {
            return None;
        }
        let mut found = None;
        for (i, &param) in self.view.ty_list(inst.params).iter().enumerate() {
            let ty = self.view.ty(param);
            if let Some(assumed) = self.nonhug_type_arg_brace(ty) {
                if found.is_some() {
                    return None;
                }
                found = Some((assumed, i));
            } else if !is_simple_type_arg(self.view, ty) {
                return None;
            }
        }
        found
    }

    /// The line [`Self::nonhug_type_arg_break`]'s argument at `index` takes once the `<…>`
    /// breaks, flat: the argument, and its comma when another follows. An intersection of
    /// three or more members breaks after its second (prettier's `indent([" &", line, …])`
    /// between two members that are not object types), so its line is the brace type, the
    /// second member and the ` &` after it, with no comma.
    pub(in crate::printer) fn nonhug_type_arg_line_doc(
        &self,
        inst: &ast::TSTypeParameterInstantiation,
        index: usize,
    ) -> DocId {
        let d = self.d();
        let params = self.view.ty_list(inst.params);
        let arg = self.view.ty(params[index]);
        if let TSType::Intersection(intersection) = self.unwrap_redundant_parens(arg)
            && let &[first, second, _, ..] = self.view.ty_list(intersection.types)
        {
            return d.concat(&[
                self.build_type_arg_doc(self.view.ty(first), true),
                d.text(" & "),
                self.build_type_arg_doc(self.view.ty(second), true),
                d.text(" &"),
            ]);
        }
        let arg = self.build_type_arg_doc(arg, true);
        if index + 1 < params.len() {
            d.concat(&[arg, d.text(",")])
        } else {
            arg
        }
    }

    /// [`Self::nonhug_type_arg_break`]'s per-argument shape.
    fn nonhug_type_arg_brace(&self, ty: &TSType) -> Option<AssumedBreak> {
        let ty = self.unwrap_redundant_parens(ty);
        match ty {
            TSType::Array(_) | TSType::TypeOperator(_) => self.nonhug_array_brace(ty),
            TSType::Tuple(tuple) => match self.view.ty_list(tuple.element_types) {
                &[element] => self.brace_type_break(self.view.ty(element)),
                _ => None,
            },
            // The enclosing `<…>` is comment-free, so this one is too.
            TSType::TypeReference(reference) => {
                match self.view.ty_list(reference.type_arguments.as_ref()?.params) {
                    &[arg] => self.brace_type_break(self.view.ty(arg)),
                    _ => None,
                }
            }
            // Simple members after the brace type only. Prettier puts a `line` between two
            // consecutive members that are not object types, so past a second member the
            // intersection breaks there and the brace type's line ends at that `&`
            // ([`Printer::nonhug_type_arg_line_doc`]).
            TSType::Intersection(intersection) => {
                let (&first, rest) = self.view.ty_list(intersection.types).split_first()?;
                if rest
                    .iter()
                    .all(|&member| is_simple_type_arg(self.view, self.view.ty(member)))
                {
                    self.brace_type_break(self.view.ty(first))
                } else {
                    None
                }
            }
            _ => self.brace_type_break(ty),
        }
    }

    /// A brace type under any run of array suffixes and type operators (`readonly {…}[]`,
    /// `keyof {…}`, `{…}[][]`) — [`Self::nonhug_type_arg_brace`]'s array arm.
    fn nonhug_array_brace<'t>(&self, mut ty: &'t TSType) -> Option<AssumedBreak>
    where
        'a: 't,
    {
        loop {
            ty = match self.unwrap_redundant_parens(ty) {
                TSType::Array(array) => self.view.ty(array.element_type),
                TSType::TypeOperator(operator) => self.view.ty(operator.type_annotation),
                other => return self.brace_type_break(other),
            };
        }
    }

    /// The break of a non-empty object type literal or a mapped type, read through redundant
    /// parens.
    fn brace_type_break(&self, ty: &TSType) -> Option<AssumedBreak> {
        match self.unwrap_redundant_parens(ty) {
            TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
                Some(AssumedBreak::TypeLiteral(literal.span.start))
            }
            TSType::Mapped(mapped) => Some(AssumedBreak::MappedType(mapped.span.start)),
            _ => None,
        }
    }
}

/// How a sole type argument hugs its `<…>` ([`Printer::sole_type_arg_hug`]).
enum SoleTypeArgHug<'t> {
    /// An object type literal, hugging `<{` with its own width-aware group.
    TypeLiteral(&'t ast::TSTypeLiteral),
    /// A mapped type, hugging `<{` the same way.
    Mapped(&'t ast::TSMappedType),
    /// A hugged union (`{…} | null`), inlined atomically.
    Union(&'t TSType),
}
