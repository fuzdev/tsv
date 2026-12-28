// Function type printing for TypeScript
//
// Handles:
// - Function types: `(a: T) => U`
// - Constructor types: `new () => T`
// - Signature parameters (shared with type members)
// - Return type annotations

use super::helpers::{
    is_huggable_type, type_args_should_wrap_for_return_type, unwrap_parenthesized,
};
use super::{BlankRule, CommentSpacing, Printer, UnionValueDoc};
use crate::ast::AstView;
use crate::ast::{self, TSConstructorType, TSFunctionType, TSType};
use crate::printer::comments::LeadingGlue;
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::{DocArena, DocId};
use tsv_lang::source_scan::find_char_skipping_comments;

/// The `(identifier, annotation, literal)` triple of a parameter whose annotation is an
/// object-type LITERAL — the one sole-parameter shape whose hug prints the literal
/// group-less ([`Printer::build_hugged_literal_param_doc`]). `None` for every other
/// parameter, hugged or not: a destructuring pattern, a mapped-type annotation, a
/// parameter with a default — those hug through their ordinary doc.
///
/// The annotation is read through `unwrap_parenthesized`: prettier's TS AST carries no
/// `TSParenthesizedType`, so its `isObjectType` sees a redundant paren's inner node and
/// matching it means unwrapping. tsv KEEPS the paren node (it decides the output parens),
/// so a raw read would print `(a: ({ … }))` with its group where prettier strips both.
fn get_type_literal_from_identifier<'a>(
    view: AstView<'a>,
    expr: &'a ast::Expression,
) -> Option<(
    &'a ast::Identifier,
    &'a ast::TSTypeAnnotation,
    &'a ast::TSTypeLiteral,
)> {
    match &expr.kind {
        ast::ExpressionKind::Identifier(id) => id.type_annotation(view).and_then(|ann| {
            match unwrap_parenthesized(view, view.ty(ann.type_annotation)) {
                TSType::TypeLiteral(t) => Some((id, ann, t)),
                _ => None,
            }
        }),
        _ => None,
    }
}

/// Check if type parameters allow function parameter grouping.
///
/// Returns true when there are 0 type params, or exactly 1 without constraints/defaults.
/// Shared between function declarations and function/constructor types.
pub(in crate::printer) fn type_params_allow_grouping(
    view: AstView<'_>,
    type_parameters: Option<&ast::TSTypeParameterDeclaration>,
) -> bool {
    let Some(tp) = type_parameters else {
        return true;
    };
    if tp.params.len() > 1 {
        return false;
    }
    view.type_params(tp.params)
        .first()
        .is_none_or(|p| p.constraint.is_none() && p.default.is_none())
}

/// Check if a return type qualifies for function parameter grouping.
///
/// Returns true when the return type is an object type (TypeLiteral/Mapped)
/// or the return type doc will break across lines.
fn return_type_triggers_grouping(
    view: AstView<'_>,
    return_type: &ast::TSTypeAnnotation,
    return_type_doc: DocId,
    d: &DocArena,
) -> bool {
    is_huggable_type(view, view.ty(return_type.type_annotation)) || d.will_break(return_type_doc)
}

/// Prettier's `shouldGroupFunctionParameters`: wrap params in their own group
/// when there's 1 param and the return type is an object type or will break, so
/// the params stay flat even when the outer signature group breaks.
///
/// Takes decomposed fields (return type + its already-built doc, both `Option`)
/// so it serves every signature shape: `FunctionDeclaration` / `FunctionExpression`
/// (function declarations, class methods), function/constructor TYPES, and the
/// type-member / bodyless (`declare`, overload) signatures.
pub(in crate::printer) fn should_group_function_parameters(
    view: AstView<'_>,
    params: &[ast::Expression],
    type_parameters: Option<&ast::TSTypeParameterDeclaration>,
    return_type: Option<&ast::TSTypeAnnotation>,
    return_type_doc: Option<DocId>,
    d: &DocArena,
) -> bool {
    if params.len() != 1 {
        return false;
    }
    let Some(rt_doc) = return_type_doc else {
        return false;
    };
    if !type_params_allow_grouping(view, type_parameters) {
        return false;
    }
    return_type.is_some_and(|rt| return_type_triggers_grouping(view, rt, rt_doc, d))
}

/// Wrap `params_doc` in its own group when `should_group_function_parameters` holds,
/// else return it unchanged. The four signature builders (function declarations /
/// class methods, function expressions / object methods, type-member / bodyless
/// signatures, and function/constructor types) share this guard so a single param
/// hugs (stays flat) while a will-break return type breaks.
pub(in crate::printer) fn group_params_if_should(
    view: AstView<'_>,
    params_doc: DocId,
    params: &[ast::Expression],
    type_parameters: Option<&ast::TSTypeParameterDeclaration>,
    return_type: Option<&ast::TSTypeAnnotation>,
    return_type_doc: Option<DocId>,
    d: &DocArena,
) -> DocId {
    if should_group_function_parameters(
        view,
        params,
        type_parameters,
        return_type,
        return_type_doc,
        d,
    ) {
        d.group(params_doc)
    } else {
        params_doc
    }
}

impl<'a> Printer<'a> {
    /// Whether a huggable annotation's redundant paren shell holds no comment to emit
    /// AFTER the type it wraps — `(a: ({ … } /* c */))` answers `false`, an
    /// unparenthesized annotation trivially `true` (the range collapses).
    ///
    /// The hug arm builds the UNWRAPPED type literal, so the shell's own gaps get no
    /// emitter of their own (`docs/comments.md` hazard 1 — a builder that reassembles a
    /// node must claim on its own seam). The LEADING gap has a home: it merges into the
    /// `:`→literal run the arm already emits, which is why that window ends at the literal.
    /// The trailing gap has none — the arm's last push is the literal's doc — so, like the
    /// two delimiter gaps beside it, a comment there declines the hug and the breakable
    /// path places it. That is also what the paren-free spelling does with a comment in the
    /// same position, so declining keeps the two authorings agreeing.
    fn paren_shell_trailing_gap_empty(
        &self,
        annotation: &ast::TSTypeAnnotation,
        inner: tsv_lang::Span,
    ) -> bool {
        !self.has_comments_to_emit_between(
            inner.end,
            self.view.ty(annotation.type_annotation).span().end,
        )
    }

    /// The hugged sole parameter's doc — WITHOUT its parens — for an identifier whose
    /// annotation is an object-type literal: the head (name, `?`, the gaps behind them) and
    /// a `: { … }` whose literal prints with **no group of its own**. Prettier's
    /// `printObject` returns bare content for exactly this node (`isObjectType` under a
    /// `typeAnnotation → typeAnnotation → shouldHugTheOnlyParameter` path match — "so that
    /// the object breaks before the return type"): with the group gone the literal's
    /// softlines belong to the enclosing signature group, so once the signature overflows
    /// the object's members expand and a breakable return type (`Promise<Result<…>>`) stays
    /// inline. With its own group the literal fit flat and the return type's arguments
    /// broke instead (`sole_param_object_return_break_long`, `arrow_object_param_long`).
    /// One arm for all three parameter builders — value, signature and function/constructor
    /// type — so the layout cannot drift between them.
    ///
    /// `None` when the parameter is any other shape (the caller hugs its ordinary doc): a
    /// pattern, a mapped-type annotation (prettier's mapped-type printer always keeps its
    /// group), a default, a `this` parameter. Also `None` when the annotation's
    /// redundant paren shell holds a comment AFTER the literal
    /// ([`Self::paren_shell_trailing_gap_empty`]): this arm prints the UNWRAPPED literal
    /// and has no emitter for that gap, so the ordinary doc, which prints the shell and its
    /// comments, takes it.
    ///
    /// The two delimiter gaps around the parameter are the caller's precondition
    /// ([`Self::param_delimiter_gaps_empty`], inside [`Self::hugs_sole_parameter`]) — this
    /// arm emits neither gap and must not grow an emitter for one.
    fn build_hugged_literal_param_doc(
        &self,
        param: &ast::Expression,
        window_has_comments: bool,
    ) -> Option<DocId> {
        let d = self.d();
        let (id, type_ann, type_literal) = get_type_literal_from_identifier(self.view, param)?;
        // A decorated parameter never reaches here — the shared gate declines the hug for
        // one outright — but this arm has no emitter for a decorator, so a caller that ever
        // did reach it would DROP one rather than lay it out differently. Asked through
        // that same gate, so the two cannot drift: assert the invariant in tests, fall back
        // to the ordinary builder, which prints them, in release.
        let decorated = self.param_has_decorators(param);
        debug_assert!(
            !decorated,
            "a decorated parameter must not reach the group-less hug arm"
        );
        if decorated || !self.paren_shell_trailing_gap_empty(type_ann, type_literal.span) {
            return None;
        }
        let mut parts = DocBuf::new();
        // The head and the gaps behind it — name→`?` and marker→`:` — take the same
        // landings the value-side identifier does, from the same two seams
        // (`build_identifier_doc_inner` is the other caller). Respelling the head inline
        // instead left both gaps without an emitter, so a comment in either was dropped
        // (`docs/comments.md` hazard 4, the head variant); only the annotation's BODY is
        // this arm's own, and that is what `_with` varies.
        let after_modifier = self.push_identifier_head_doc(&mut parts, id);
        parts.push(
            self.build_binding_type_annotation_doc_with(after_modifier, type_ann, || {
                self.build_hugged_literal_annotation_doc(
                    type_ann,
                    type_literal,
                    window_has_comments,
                )
            }),
        );
        Some(d.concat(&parts))
    }

    /// The object-type literal a hugged sole parameter's annotation prints group-less
    /// ([`Self::build_hugged_literal_annotation_doc`]): the annotation's type with any
    /// redundant paren shell stripped, when it is a literal and the shell holds no comment
    /// after it ([`Self::paren_shell_trailing_gap_empty`]). Asked for a hugged object
    /// pattern's annotation; the identifier arm reads the same two facts itself.
    pub(in crate::printer) fn hugged_param_annotation_literal<'t>(
        &self,
        type_ann: &'t ast::TSTypeAnnotation,
    ) -> Option<&'t ast::TSTypeLiteral>
    where
        'a: 't,
    {
        match unwrap_parenthesized(self.view, self.view.ty(type_ann.type_annotation)) {
            TSType::TypeLiteral(t) if self.paren_shell_trailing_gap_empty(type_ann, t.span) => {
                Some(t)
            }
            _ => None,
        }
    }

    /// A hugged sole parameter's `: { … }` annotation — the literal with no group of its
    /// own, behind the `:`→literal comment run.
    pub(in crate::printer) fn build_hugged_literal_annotation_doc(
        &self,
        type_ann: &ast::TSTypeAnnotation,
        type_literal: &ast::TSTypeLiteral,
        window_has_comments: bool,
    ) -> DocId {
        let d = self.d();
        // The `:`→literal comment window ends at the LITERAL, not at the
        // annotation's own type: this arm prints the literal, so a redundant paren
        // shell around it is dropped and its leading gap is part of this one
        // (`x: (/* c */ { a: T })`). Ending at the shell's `(` instead left that
        // gap with no emitter and dropped the comment. The shell's TRAILING gap
        // has no such home: a comment there declines the arm before it gets here
        // (`paren_shell_trailing_gap_empty`, asked by both callers).
        let colon_end = type_ann.span.start + 1;
        let type_start = type_literal.span.start;
        let mut annotation: DocBuf = smallvec![d.text(": ")];
        if window_has_comments {
            // The shared leading emitter, not a kind-keyed space: a block the
            // author broke after takes prettier's soft `line`, which the signature
            // group — the literal has no group of its own here — collapses while
            // it fits and opens for a multi-line block, a forced break, so the
            // literal drops below the `*/` exactly as it does at every other
            // annotation (`param_annotation_object_broke_after_multiline_block_comment`).
            // `AdjacentAnchorLine`: the run's first comment is on the `:` line by
            // construction here, so its authored own-line-ness is not read (the
            // hardline it would force collapses on the next pass), while an author
            // blank after a comment survives as prettier keeps it.
            self.push_leading_comment_run(
                &mut annotation,
                self.comments_to_emit_between(colon_end, type_start),
                type_start,
                LeadingGlue::AdjacentAnchorLine,
            );
        }
        annotation.push(self.build_type_literal_doc_for_function_param(type_literal));
        d.concat(&annotation)
    }

    /// The hugged sole parameter's GROUP-LESS doc — without its parens — for the two
    /// shapes prettier's `printObject` prints without a group of their own under a hugging
    /// function: an identifier annotated with an object-type literal
    /// ([`Self::build_hugged_literal_param_doc`]) and an undecorated object pattern
    /// ([`Printer::build_hugged_object_pattern_doc`]). Either way the object breaks before
    /// a breakable return type. `None` for every other huggable shape (an array pattern, a
    /// defaulted pattern, a mapped-type annotation), which hugs its ordinary doc. One arm
    /// for all three parameter builders — value, signature and function/constructor type.
    pub(in crate::printer) fn build_group_less_hugged_param_doc(
        &self,
        param: &ast::Expression,
        window_has_comments: bool,
    ) -> Option<DocId> {
        if let ast::ExpressionKind::ObjectPattern(obj) = &param.kind {
            // The shared gate declines a decorated parameter before any hug; this arm has
            // no decorator emitter, so the ordinary builder takes one if it ever arrives.
            debug_assert!(
                obj.decorators(self.view).is_none(),
                "a decorated parameter must not reach the group-less hug arm"
            );
            return obj
                .decorators(self.view)
                .is_none()
                .then(|| self.build_hugged_object_pattern_doc(obj, param.span));
        }
        self.build_hugged_literal_param_doc(param, window_has_comments)
    }

    //
    // Function Type Return Types
    //

    /// Build ` => ReturnType` doc for function/constructor types.
    ///
    /// For union return types, uses break-after-arrow layout:
    /// ```text
    /// =>
    ///     | Type1
    ///     | Type2
    /// ```
    ///
    /// For intersection return types, uses trailing `&` with indented continuations:
    /// ```text
    /// => Type1 &
    ///     Type2
    /// ```
    /// Build the ` => ReturnType` tail. `leading_space` controls the space before
    /// `=>`: normally `true` (` => T`), but `false` when a line comment in the
    /// `)`→`=>` gap has forced a hardline before `=>` (the caller emits the comment
    /// + hardline, so `=>` starts the next line flush — `() // c\n=> void`).
    fn build_function_type_return_doc(
        &self,
        return_type: &ast::TSTypeAnnotation,
        leading_space: bool,
    ) -> DocId {
        // The **effective** return type: a redundant paren shell holding only leading
        // comments is stripped here, so those comments belong to the `=>` gap below and
        // are emitted by it (see `leading_paren_unwrapped`) — that is what makes
        // `() => // c⏎T` and `() => (// c⏎T)` reach the same fixed point instead of the
        // shell's own flush hang.
        let return_ty = self.leading_paren_unwrapped(self.view.ty(return_type.type_annotation));
        // The `=>`→return freeze verdict, read on the return type's OWN start — it
        // decides the widening below, so it can never be read from the widened window it
        // decides ([`Printer::leading_edge_claim_and_start`]).
        let frozen = self.member_gap_frozen(
            return_type.span.start + "=>".len() as u32,
            return_ty.span().start,
        );
        // A redundant shell at the return type's leading printed EDGE — an array suffix
        // over it, an indexed access, a conditional's check type — strips too, so its `//`
        // lands in THIS gap and the reparse finds it here; the widened window end is what
        // makes this gap's emitter print it. Claim it once, around the whole tail, so
        // every layout below builds with the shell's own copy suppressed; left to itself
        // the shell emitted a bare `hardline` at its own indent (flush, where this gap
        // hangs one level) and a `flush_break` that opened a conditional the reparse then
        // printed flat.
        let (claim, type_start) = self.leading_edge_claim_and_start(frozen, return_ty);
        self.with_claimed_shell_leading_run(claim, || {
            self.build_function_type_return_doc_claimed(
                return_type,
                leading_space,
                return_ty,
                type_start,
                frozen,
            )
        })
    }

    /// [`Self::build_function_type_return_doc`]'s body, built under its claim. `return_ty`
    /// (the effective return type), `frozen` (the `=>` gap's freeze verdict) and
    /// `type_start` (that gap's window end) are all derived there, beside the claim they
    /// pair with, so the verdict, the window and the suppression cannot drift apart.
    fn build_function_type_return_doc_claimed(
        &self,
        return_type: &ast::TSTypeAnnotation,
        leading_space: bool,
        return_ty: &TSType,
        type_start: u32,
        frozen: bool,
    ) -> DocId {
        let d = self.d();
        // `=>` with the optional leading space, as static text — the leading-space
        // flag selects among four fixed strings, so no per-call String alloc.
        let arrow = if leading_space { " =>" } else { "=>" };
        let arrow_sp = if leading_space { " => " } else { "=> " };
        // Comments between `=>` and the return type (e.g., `() => /* c */ string`)
        // For function types, the annotation span starts at `=` in `=>`
        let arrow_end = return_type.span.start + "=>".len() as u32;
        // The `=>`→return gap is a keyword→value gap: when it HANGS the return type, the type
        // hangs one level in below the run and each comment keeps the line the author gave it
        // — a same-line comment trails `=>`, an own-line one keeps its line, as at `keyof` /
        // `await` / `new` / `case` (§Uniform Forced-Continuation Indent).
        let hang =
            |value_doc: DocId| self.build_keyword_hang_doc(arrow, arrow_end, type_start, value_doc);
        // An alone-on-line format-ignore directive in the `=>`→return gap hangs the same way
        // and freezes a non-composite return type verbatim (`single_child_frozen`; a
        // composite return declines and freezes via its own leading-run walk, which reaches
        // the directive across the gap's whitespace). Covers function, constructor, and
        // abstract-constructor types (all route here).
        if frozen {
            return hang(self.build_routed_child_doc(return_ty));
        }
        // `false` on the comment-free path, so none of the layouts below carries an empty
        // child — every function type (`() => void`, every callback parameter) reaches one
        // of them.
        let has_comments = self.has_comments_to_emit_between(arrow_end, type_start);
        // A comment that forces its own line, or a block run the author broke after whose
        // break is forced ([`Printer::keyword_value_hang_doc`]), hangs the type; otherwise
        // the run trails `=>` inline.
        let hang_or_join = |ty: DocId| {
            if !has_comments {
                return d.concat(&[d.text(arrow_sp), ty]);
            }
            if let Some(value_doc) = self.keyword_value_hang_doc(arrow_end, type_start, || ty) {
                return hang(value_doc);
            }
            let comments = self.build_trailing_comments_hang_next(arrow_end, type_start);
            d.concat(&[d.text(arrow_sp), comments, ty])
        };
        // Strip redundant comment-free parens so `($A | $B)` / `($A & $B)` return
        // types get the same hanging layout as the bare form (prettier strips them
        // too). Only union/intersection are unwrapped; other parenthesized types
        // keep the match-on-original fall-through below.
        let value_type = self.unwrap_redundant_parens(return_ty);
        if let TSType::Union(u) = value_type {
            // The same value seam as the annotation `:` and the alias `=`
            // (`build_union_value_doc`): a glued block run in the `=>`→union gap is
            // handed INTO the union, which binds it to the first member after the pipe
            // its broken layout synthesizes and declines the hug for it — prettier
            // binds that comment to the member, so `() => /* c */ { … } | null` breaks
            // after the `=>` where the comment-free form hugs. The gap's own emitter
            // then stays out of the hang: exactly one of the two prints the run
            // (docs/comments.md hazard 3). A LINE comment is never handed (it cannot
            // be glued to the member), so a hugging union takes the gap's keyword→value
            // hang (`hang_or_join`), as a simple type does,
            // `function_type_return_hug_union_line_comment_prettier_divergence`.
            let UnionValueDoc {
                doc: type_doc,
                run_handed,
                hugged,
            } = self.build_union_value_doc(arrow_end, u);
            // A hugging union return hugs `=>` — the same rule as the annotation `:`
            // and predicate `is` seams (`build_hugged_union_after_operator_doc`),
            // spelled through `hang_or_join` because this gap's comment run can hang. A
            // brace member (`{ … } | null` / `| void`) owns its own expansion and the
            // void member trails the `}`, the layout the type-alias RHS / `as` cast
            // use; a reference member (`Map<…> | null`) lets its type arguments own
            // the break (`=> Map<⏎…⏎> | null`, `union_hug_reference_long`). Prettier's
            // union printer gives a hugging union no group of its own, so nothing
            // above the member can break — the hang below is for the non-hugging
            // unions only, where a member/gap comment has made the printer decline.
            // A handed run that leaves the hug standing — a multi-line block, the sole
            // member's leading comment — is already inside `type_doc`: the gap's emitter
            // would print it a second time (docs/comments.md hazard 3).
            if hugged {
                return if run_handed {
                    d.concat(&[d.text(arrow_sp), type_doc])
                } else {
                    hang_or_join(type_doc)
                };
            }
            // The gap's unclaimed run rides INSIDE the hang through the value-gap
            // leading emitter, as the annotation's hang does
            // (`hang_annotation_union_doc`): each comment's own separator — a glued
            // block's space, a broke-after block's soft `line`, a `//`'s hardline —
            // materializes as the seam breaks, so a block the author broke after
            // keeps its line above the union instead of welding onto the pipe the
            // broken layout synthesizes (`/* c */ | {`).
            let hung = if has_comments && !run_handed {
                self.prepend_rhs_comments(type_doc, arrow_end, type_start)
            } else {
                type_doc
            };
            return d.concat(&[d.text(arrow), hang_after_operator(d, hung)]);
        }
        if let TSType::Intersection(i) = value_type {
            // Delegate to the shared bare hanging printer (same layout the type-alias
            // RHS / `as` cast use): a huggable/expanding boundary returns bare
            // `type_doc` (the object owns its own expansion — no extra indent), and a
            // pure-non-object intersection gets `group(type_doc)` with the bare printer
            // owning its continuation indent (a first member that breaks internally
            // isn't double-indented). The old inline `group(indent(type_doc))` for the
            // huggable branch double-indented the object body.
            let wrapped = self.intersection_hanging_with_indent(i);
            return hang_or_join(wrapped);
        }
        match return_ty {
            // TypeReference with complex type args (like Promise<Result<...>>):
            // Build with wrapping type args so it can break inside the <...>
            TSType::TypeReference(r)
                if r.type_arguments
                    .as_ref()
                    .is_some_and(|args| type_args_should_wrap_for_return_type(self.view, args)) =>
            {
                // The type reference's own type arguments wrap internally when too wide.
                let type_doc = self.build_type_doc(return_ty);
                hang_or_join(type_doc)
            }
            _ => hang_or_join(self.build_type_doc(return_ty)),
        }
    }

    //
    // Function and Constructor Types
    //

    /// Build a Doc for a function type: `(a: T) => U`
    ///
    /// Uses width-aware wrapping similar to arrow functions.
    /// Applies `shouldGroupFunctionParameters` when there's 1 param and the
    /// return type is an object type or will break — params are wrapped in
    /// their own group so they stay flat when the outer group breaks.
    pub(super) fn build_function_type_doc(&self, f: &TSFunctionType) -> DocId {
        let d = self.d();
        let mut parts = DocBuf::new();
        self.append_type_params_and_signature(
            &mut parts,
            f.type_parameters.as_ref(),
            self.view.exprs(f.params),
            &f.return_type,
            f.span.start,
        );
        d.group(d.concat(&parts))
    }

    /// Append the shared tail of a function/constructor type to `parts`: the type
    /// parameters, any comments between them and `(`, the parameter list, and the
    /// ` => ReturnType`. `span_start` locates the `(` when there are no type params.
    fn append_type_params_and_signature(
        &self,
        parts: &mut DocBuf,
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        params: &[ast::Expression],
        return_type: &ast::TSTypeAnnotation,
        span_start: u32,
    ) {
        if let Some(type_params) = type_parameters {
            parts.push(self.build_type_parameter_declaration_doc_wrapping(type_params));
        }

        let paren_search_start = type_parameters.map_or(span_start, |tp| tp.span.end);

        let d = self.d();
        let sig_parts = self.build_grouped_params_and_return_type(
            params,
            paren_search_start,
            return_type,
            type_parameters,
        );
        // Comments between type_params and `(` go after type_params
        self.append_signature_head_gap_comments(
            parts,
            self.type_params_paren_gap(type_parameters),
            None,
            d.concat(&sig_parts),
        );
    }

    /// Build a Doc for a constructor type: `new () => T` or `abstract new <T>() => T`
    pub(super) fn build_constructor_type_doc(&self, c: &TSConstructorType) -> DocId {
        let d = self.d();

        // Built inside-out: each keyword gap OWNS everything after it, because a `//` in
        // the gap drops that whole remainder to a continuation line.
        let mut sig_parts = DocBuf::new();
        self.append_type_params_and_signature(
            &mut sig_parts,
            c.type_parameters.as_ref(),
            self.view.exprs(c.params),
            &c.return_type,
            c.span.start,
        );

        // Comments between `new` and the type params / `(` (e.g. `new /* c */ ()`).
        // Prettier relocates these (after `)`, before the first param, or — with
        // type params — keeps them in place); per Comment Position Philosophy we
        // preserve the user's position after `new`. Without this they were dropped.
        let new_end = self
            .find_keyword_in_range(c.span.start, c.return_type.span.start, "new")
            .map_or(c.span.start, |p| p + "new".len() as u32);
        let next_token_start = c
            .type_parameters
            .as_ref()
            .map(|tp| tp.span.start)
            .or_else(|| {
                find_char_skipping_comments(
                    self.source.as_bytes(),
                    new_end as usize,
                    self.source.len(),
                    b'(',
                )
                .map(|p| p as u32)
            });
        let mut new_parts: DocBuf = smallvec![d.text("new")];
        self.append_signature_head_gap_comments(
            &mut new_parts,
            next_token_start.map(|next_start| (new_end, next_start)),
            Some(d.text(" ")),
            d.concat(&sig_parts),
        );
        let new_doc = d.concat(&new_parts);

        if !c.abstract_ {
            return d.group(new_doc);
        }

        // Preserve a comment in the `abstract`→`new` keyword gap (`abstract /* c */ new`).
        // Prettier relocates it after `new`; per Comment Position Philosophy we keep it in
        // place, and the whole `new …` tail above is what a `//` here drops to its
        // continuation line.
        let abstract_end = self
            .find_keyword_in_range(c.span.start, c.return_type.span.start, "abstract")
            .map_or(c.span.start, |p| p + "abstract".len() as u32);
        let new_start = self
            .find_keyword_in_range(abstract_end, c.return_type.span.start, "new")
            .unwrap_or(abstract_end);
        let mut parts: DocBuf = smallvec![d.text("abstract")];
        self.append_signature_head_gap_comments(
            &mut parts,
            Some((abstract_end, new_start)),
            Some(d.text(" ")),
            new_doc,
        );
        d.group(d.concat(&parts))
    }

    /// Build params + return type docs with optional parameter grouping.
    ///
    /// Implements Prettier's `shouldGroupFunctionParameters` for function/constructor
    /// types: when there's 1 param and the return type is an object type or will break,
    /// wraps params in their own group so they stay flat when the outer group breaks.
    fn build_grouped_params_and_return_type(
        &self,
        params: &[ast::Expression],
        paren_search_start: u32,
        return_type: &ast::TSTypeAnnotation,
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
    ) -> [DocId; 2] {
        let d = self.d();

        // Comments between the close paren and `=>` (e.g. `() /* c */ => void`).
        // Without this they are dropped — the params doc ends at `)` and the
        // return doc begins at `=>`, so nothing else covers the gap.
        //
        // The two source scans below serve only that gap, and the `(` scan runs to the
        // end of the source in the worst case — so ask the cheap question first. Any
        // `after_close` they could find lies at or past `paren_search_start`, so a
        // comment-free `[paren_search_start, arrow_start]` window means the `filter`
        // would reject whatever they returned. Skipping them is byte-identical.
        let arrow_start = return_type.span.start;
        let after_close = self
            .has_comments_to_emit_between(paren_search_start, arrow_start)
            .then(|| {
                find_char_skipping_comments(
                    self.source.as_bytes(),
                    paren_search_start as usize,
                    self.source.len(),
                    b'(',
                )
                .and_then(|open| self.find_closing_paren(open as u32, arrow_start))
                .filter(|&after_close| self.has_comments_to_emit_between(after_close, arrow_start))
            })
            .flatten();

        // A line comment in the `)`→`=>` gap can't stay inline — it would swallow
        // `=> void` (`() // c => void`). Keep it trailing `)` and force `=>` onto
        // the next line flush (`() // c\n=> void`). With no params (as here) prettier
        // agrees — there is no param to move it onto; with params it relocates the
        // comment onto the last param and breaks the list (a divergence — see
        // pre_arrow_param_line_comment_prettier_divergence, mirrored by the `)`→`:`
        // return-type gap). A block comment stays inline (`() /* c */ => void`).
        let pre_arrow_line_close =
            after_close.filter(|&ac| self.has_line_comments_between(ac, arrow_start));
        // An alone-on-line format-ignore directive in the `)`→`=>` gap freezes the
        // WHOLE return annotation verbatim — `=> T` is the node the directive
        // precedes (`build_frozen_span_doc`, the span analog of the single-child
        // freeze; comments inside the slice ride out verbatim). Emission preserves
        // each gap comment's own-line-ness: a `)`-trailing comment keeps trailing,
        // and the directive keeps its own line — the pull-to-trailing hang below
        // would leave it trailing `)`, an inert placement that loses the freeze on
        // the second pass.
        //
        // Asked of `after_close`, NOT the line-comment-filtered `pre_arrow_line_close`:
        // PLACEMENT, not spelling, keys honoring, so a BLOCK-spelled directive alone on
        // its line freezes identically. The line-comment filter answers a LAYOUT
        // question (must `=>` start a fresh line?), and routing the honoring question
        // through it silently dropped the block spelling onto the inline path. The
        // sibling gaps route the same way — the `=>`→return gap above, the `as` /
        // `satisfies` keyword gap, and the type-predicate `is` gap all OR the freeze
        // verdict into their routing rather than gating it on the spelling.
        let frozen_pre_arrow = after_close.filter(|&ac| self.member_gap_frozen(ac, arrow_start));
        let return_type_doc = if let Some(ac) = frozen_pre_arrow {
            // Own-line-preserving, the same emitter the routed conditional branches
            // use: a `)`-trailing comment keeps trailing and the directive keeps its
            // own line, in source order (the trailing run is the gap's prefix).
            let (trailing, own_line) = self.build_own_line_preserving_run(ac, arrow_start);
            let mut pre_parts: DocBuf = smallvec![trailing];
            pre_parts.extend(own_line);
            pre_parts.push(d.hardline());
            pre_parts.push(self.build_frozen_span_doc(return_type.span));
            d.concat(&pre_parts)
        } else {
            let return_type_doc =
                self.build_function_type_return_doc(return_type, pre_arrow_line_close.is_none());
            if let Some(ac) = pre_arrow_line_close {
                let pre = self.build_trailing_comments_hang_next(ac, arrow_start);
                d.concat(&[d.text(" "), pre, return_type_doc])
            } else {
                match after_close {
                    Some(ac) => d.concat(&[
                        self.build_comments_between(ac, arrow_start, CommentSpacing::Leading),
                        return_type_doc,
                    ]),
                    None => return_type_doc,
                }
            }
        };

        let params_doc = d.concat(&self.build_function_params_doc(params, paren_search_start));
        let params_doc = group_params_if_should(
            self.view,
            params_doc,
            params,
            type_parameters,
            Some(return_type),
            Some(return_type_doc),
            d,
        );

        [params_doc, return_type_doc]
    }

    //
    // Signature Helpers (shared with type members)
    //

    /// The params' close paren (the position just past the `)`) bounding a `)`→return-type
    /// gap, resolved ONCE for the two consumers keyed on it — the frozen route
    /// ([`Self::build_frozen_return_type_doc`]) and the gap's comment prefix
    /// ([`Self::build_close_paren_to_return_type_comments`]) — so neither walks the
    /// parameter list the other just walked. A caller that already located its close paren
    /// for other boundaries (a function declaration, whose scan also bounds the params'
    /// trailing comments) passes it to those two directly and skips this.
    ///
    /// Depth-tracked (skips nested parens / comments) — the naive first-`)` scan mis-fires
    /// on complex params and pulls real param-trailing comments into the gap
    /// (duplication).
    ///
    /// That scan walks the whole parameter list byte by byte, and it exists ONLY to bound
    /// the two comment-keyed questions above, so it is skipped when the WIDER
    /// `(`→return-type window holds no comment TO EMIT: the `)`→`:` window is contained in
    /// it, so the emitter's loop could not have run, and no *honorable* directive can sit
    /// in the gap either — the freeze needs the directive alone on its line, so a newline
    /// follows it, so it is not glued, so it is never `owned_by_node` and always in the
    /// to-emit set (`member_gap_frozen`'s in-source axis and this to-emit gate agree for
    /// exactly that reason). Either way a `None` close paren yields the same empty doc and
    /// the same declined freeze. One binary search replaces a per-signature byte walk on
    /// the common (comment-free) path.
    pub(in crate::printer) fn return_type_close_paren(
        &self,
        paren_pos: Option<u32>,
        return_type_start: u32,
    ) -> Option<u32> {
        paren_pos
            .filter(|&p| self.has_comments_to_emit_between(p, return_type_start))
            .and_then(|p| self.find_closing_paren(p, return_type_start))
    }

    /// The frozen return-type route for a `)`→`:` gap: an alone-on-line format-ignore
    /// directive there freezes the whole `: type` annotation and keeps its own line
    /// ([`Self::build_frozen_annotation_head_doc`]), replacing the ordinary
    /// prefix-plus-annotation emission of all three hosts — a function/method
    /// declaration, an arrow, and a type-member signature. Without it the gap's first
    /// comment trails `)` (`build_close_paren_to_return_type_comments`), which is inert
    /// under the placement classification and would lose the freeze on the second pass.
    ///
    /// Takes the already-located `close_paren_after` (via
    /// [`Self::return_type_close_paren`] where the caller doesn't have one), so it shares
    /// that scan with the comment emitter below rather than running a second one.
    pub(in crate::printer) fn build_frozen_return_type_doc(
        &self,
        close_paren_after: Option<u32>,
        return_type: &ast::TSTypeAnnotation,
    ) -> Option<DocId> {
        self.build_frozen_annotation_head_doc(close_paren_after?, return_type)
    }

    /// Emit any comments in the `)`→return-type gap, so the caller can append the
    /// `: type` after this prefix (`close_paren_after` = the position just past the `)`).
    ///
    /// A **block** comment stays inline with a trailing space, and prettier adds a
    /// space before `:` when one precedes it (`m(a) /* c */ : void`). A **line**
    /// comment forces the return-type `:` onto the next line (`m(a) // c⏎: void`)
    /// so it isn't swallowed. Returns `None` when there is no such comment, so the caller
    /// prepends nothing (`prepend_opt`) rather than an `empty()` every later walk would visit.
    pub(in crate::printer) fn build_close_paren_to_return_type_comments(
        &self,
        close_paren_after: Option<u32>,
        return_type_start: u32,
    ) -> Option<DocId> {
        let d = self.d();
        let mut parts: DocBuf = smallvec![];
        let mut last_is_line = false;
        if let Some(close_after) = close_paren_after {
            for comment in self.comments_to_emit_between(close_after, return_type_start) {
                parts.push(d.text(" "));
                parts.push(self.build_comment_doc(comment));
                // A `//` line comment can't stay inline — it would swallow the
                // return type (`) // c : T`). Force the following `:` onto the next
                // line, keeping the comment trailing `)` (preserve-position;
                // prettier relocates it onto the last param). Mirrors the
                // function-type `)`→`=>` gap's line-comment handling.
                if !comment.is_block {
                    parts.push(d.hardline());
                }
                last_is_line = !comment.is_block;
            }
        }
        // Prettier adds a space before `:` when a block comment precedes it; after a
        // line comment the hardline already placed `:` flush on the next line.
        if !parts.is_empty() && !last_is_line {
            parts.push(d.text(" "));
        }
        (!parts.is_empty()).then(|| d.concat(&parts))
    }

    /// [`Self::build_function_return_type_doc`] for a caller that has only the params'
    /// `(` — it locates the close paren once ([`Self::return_type_close_paren`]) and
    /// hands it on. Used by MethodSignature, CallSignature, ConstructSignature
    /// (type-literal and interface members) and the declare-function signature.
    fn build_signature_return_type_doc(
        &self,
        paren_pos: Option<u32>,
        return_type: &ast::TSTypeAnnotation,
    ) -> DocId {
        self.build_function_return_type_doc(
            self.return_type_close_paren(paren_pos, return_type.span.start),
            return_type,
        )
    }

    /// Wrap the parameter list and return-type annotation of a type-member
    /// signature (`MethodSignature` / `CallSignature` / `ConstructSignature`) or a
    /// bodyless function signature (overload / `declare`) in one **signature
    /// group**, so a too-long signature breaks the PARAMS before the return-type
    /// generic breaks — params-break-priority, matching `build_callable_signature_doc`
    /// for class/function signatures and prettier.
    ///
    /// Three pieces cooperate: `build_signature_params_doc` leaves the params
    /// **ungrouped** (softlines this group controls); `build_signature_return_type_doc`
    /// uses the return-type type variant (which keeps a union / multi-arg generic
    /// inline until the params have broken); and prettier's
    /// `shouldGroupFunctionParameters` (1 param + `type_params_allow_grouping` +
    /// `return_type_triggers_grouping` — an object/mapped return, or one whose doc
    /// will-breaks) re-wraps the params in their OWN group so they HUG (stay flat)
    /// while the return type breaks — e.g. `create_context<T>(fallback: () => T): {⏎…⏎}`.
    /// The signature group is scoped to just params+return — NOT the member key or
    /// its comments — so a comment-forced hardline elsewhere in the member (e.g.
    /// `new // c⏎(a): A`) doesn't drag the params open.
    pub(in crate::printer) fn build_signature_params_return_group(
        &self,
        params: &[ast::Expression],
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        return_type: Option<&ast::TSTypeAnnotation>,
        paren_pos: Option<u32>,
    ) -> DocId {
        self.d().group(self.build_signature_params_return_doc(
            params,
            type_parameters,
            return_type,
            paren_pos,
        ))
    }

    /// [`Self::build_signature_params_return_group`]'s content WITHOUT the signature
    /// group: for a type-member signature with type parameters, whose parameters share
    /// one group with the `<…>` list ([`Printer::push_member_type_params_and_signature`]).
    pub(in crate::printer) fn build_signature_params_return_doc(
        &self,
        params: &[ast::Expression],
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        return_type: Option<&ast::TSTypeAnnotation>,
        paren_pos: Option<u32>,
    ) -> DocId {
        let d = self.d();
        let params_doc = self.build_signature_params_doc(params, paren_pos);
        let return_type_doc =
            return_type.map(|rt| self.build_signature_return_type_doc(paren_pos, rt));

        // shouldGroupFunctionParameters: a single param whose return type is an
        // object/mapped type (or otherwise will-breaks) hugs — the params stay flat
        // and the return type breaks, instead of the params breaking.
        let params_doc = group_params_if_should(
            self.view,
            params_doc,
            params,
            type_parameters,
            return_type,
            return_type_doc,
            d,
        );

        match return_type_doc {
            Some(rt_doc) => d.concat(&[params_doc, rt_doc]),
            None => params_doc,
        }
    }

    /// Build a return type (`: T`) with `)`→`:` comment handling, using the return-type
    /// type variant (wraps unions/intersections so params break first). The caller
    /// supplies the already-located close paren (position just past the `)`); the
    /// `(`-only twin is [`Self::build_signature_return_type_doc`].
    pub(in crate::printer) fn build_function_return_type_doc(
        &self,
        close_paren_after: Option<u32>,
        return_type: &ast::TSTypeAnnotation,
    ) -> DocId {
        // The frozen `)`→`:` route, on the close paren this caller already located.
        if let Some(frozen) = self.build_frozen_return_type_doc(close_paren_after, return_type) {
            return frozen;
        }
        let prefix = self
            .build_close_paren_to_return_type_comments(close_paren_after, return_type.span.start);
        self.prepend_opt(
            prefix,
            self.build_type_annotation_doc_for_return_type(return_type),
        )
    }

    /// Build signature params doc with width-based breaking.
    ///
    /// Inline: `(param1: Type1, param2: Type2)`
    /// Broken: `(\n\tparam1: Type1,\n\tparam2: Type2,\n)`
    ///
    /// Used by MethodSignature, CallSignature, ConstructSignature in both
    /// TypeLiteral and interface contexts.
    pub(in crate::printer) fn build_signature_params_doc(
        &self,
        params: &[ast::Expression],
        paren_pos: Option<u32>,
    ) -> DocId {
        let d = self.d();
        if params.is_empty() {
            // Handle comments inside empty params (e.g., `a(/* comment */): void`)
            return self.build_empty_params_with_comments_doc(paren_pos, self.source.len() as u32);
        }

        // Check for line comments or own-line block comments that force multiline
        let close_paren_pos =
            paren_pos.and_then(|p| self.matching_close_paren_of_params(p, params));

        // The sole-parameter hug, shared with the value-param path
        // ([`Printer::hugs_sole_parameter`]); this is the signature-context caller
        // (bodyless declare/overload functions, method/call/construct signatures). The
        // window gate below is computed after this point, so the hug searches its two
        // delimiter gaps unconditionally.
        if self.hugs_sole_parameter(params, paren_pos.map(|p| p + 1), close_paren_pos, true) {
            return d.parens(self.build_hugged_type_param_doc(&params[0], true));
        }
        let end_boundary =
            close_paren_pos.unwrap_or_else(|| params.last().map_or(0, |p| p.span().end));
        // Zero-comment window gate: one binary search over the whole params window.
        // Every comment sub-query here (leading-gap / delimited-list / last-param) and
        // in the fast-path build loop below is bounded within `[window_start,
        // end_boundary]`, so with no comment inside the window all are provably
        // empty/false — skip them on the common comment-free signature. The blank-line
        // check is a source blank-line test independent of comments and stays outside
        // the gate. Mirrors `build_params_doc_with_comments`'s fast gate.
        let window_start =
            paren_pos.map_or_else(|| self.param_start_with_decorators(&params[0]), |p| p + 1);
        let comments_present = self.has_comments_on_page_between(window_start, end_boundary);
        // A line comment trailing `(` (`(// c\n p`), or an own-line block comment in
        // the `(`→first-param gap, forces multiline (else the inline path below lets a
        // line comment swallow the following tokens, `(// c p: T)`; mirrors
        // `build_function_params_doc`'s leading-gap check). A blank line the author
        // left between two params also forces multiline (preserved by the separator
        // emission below) — same as regular function params; prettier keeps the blank
        // in every parameter-list position.
        let force_multiline =
            self.type_params_force_multiline(params, paren_pos, end_boundary, comments_present);

        if force_multiline {
            // Hardline params layout, shared with the function/constructor-type path.
            // Wrapped in this signature's own group (a method signature keeps a
            // trailing-`(` line comment in place, a call/construct signature relocates
            // it — that divergence lives in `delimiter_line_comment_prefix`, inside the
            // shared helper).
            return d.group(d.concat(&self.build_type_params_multiline_parts(params, paren_pos)));
        }

        // Build params with width-based breaking.
        //
        // Each inter-param gap is PARTITIONED at the element-comma seam
        // (`docs/comments.md` §The element-comma seam), exactly as the
        // function/constructor-type twin below does: the previous param's claimed trailing
        // run ([`Printer::push_item_trailing_run`]) stays before the comma, and whatever
        // the run leaves behind leads the next param after it
        // ([`Printer::build_leading_comments_multiline`]).
        //
        // ⚠️ **Emitting the whole gap as the previous param's trailing run — the shape this
        // loop had — moves an after-comma comment BACKWARD across the comma**
        // (`m(a: string, /* c */ b: number)` → `m(a: string /* c */, b)`), flipping which
        // param it binds to. It is the relocation tsv declines to make when prettier makes
        // it, made by tsv at the one list in the family that wasn't on the shared seam; the
        // value-params and function-type paths were both already correct.
        let mut param_parts = DocBuf::new();
        let mut prev_end =
            paren_pos.map_or_else(|| self.param_start_with_decorators(&params[0]), |p| p + 1);

        for (i, param) in params.iter().enumerate() {
            // Every comment boundary below is the param's RENDERED start — its first
            // decorator, not its binding ([`Printer::param_start_with_decorators`]). This
            // builder serves two hosts: the type-side signatures, whose params carry no
            // decorators and for which the anchor is the span start anyway, and a bodyless
            // FUNCTION signature (`TSDeclareFunction` — an ambient `declare function` or an
            // overload), whose params can. Anchoring on the binding there put the
            // decorators inside this gap while the param's own doc printed them too, and
            // the comment between them came out TWICE (`docs/comments.md` §The five
            // hazards, hazard 3).
            let param_start = self.param_start_with_decorators(param);
            // Where this param's leading run opens: past the previous param's claimed
            // trailing run, and past the blocks its comma keeps.
            let mut leading_start = prev_end;
            if i > 0 {
                if comments_present {
                    leading_start =
                        self.push_type_param_comma(&mut param_parts, prev_end, param_start);
                } else {
                    param_parts.push(d.text(","));
                }
                param_parts.push(d.line());
            }

            // Comments leading this param (`(/* comment */ a: T)`, and the after-comma
            // share of the previous gap) — gated by the zero-comment window check above
            // (the range is inside the window). Through the shared emitter, so a run the
            // author gave its own line takes the soft `line` that breaks with this list
            // instead of a space that glues it to the param.
            if comments_present {
                param_parts.extend(self.build_leading_comments_multiline(
                    leading_start,
                    param_start,
                    None,
                ));
            }

            param_parts.push(self.build_function_type_param_item_doc(paren_pos, params, i));

            if comments_present {
                let param_end = param.span().end;
                if i + 1 < params.len() {
                    prev_end = self.push_item_trailing_run(
                        &mut param_parts,
                        param_end,
                        self.param_start_with_decorators(&params[i + 1]),
                    );
                } else {
                    // Last param → `)`: no comma is emitted (trailingComma 'none'), so the
                    // whole gap trails the param in source order.
                    for comment in self
                        .comments_to_emit_between(param_end, close_paren_pos.unwrap_or(param_end))
                    {
                        param_parts.push(d.text(" "));
                        param_parts.push(self.build_comment_doc(comment));
                    }
                }
            }
        }

        let mut parts: DocBuf = smallvec![d.text("(")];
        parts.push(d.indent(d.concat(&[d.softline(), d.concat(&param_parts)])));
        // No trailing comma on the last param (trailingComma: 'none').
        parts.push(d.softline());
        parts.push(d.text(")"));

        // No group — the outer signature group (build_method_signature_member_doc /
        // build_call_or_construct_signature_doc) controls these softlines, so a too-long
        // signature breaks the PARAMS before the return-type generic breaks (matching
        // build_params_doc_with_comments for class/function signatures, and prettier).
        d.concat(&parts)
    }

    /// Whether a type-side parameter list must take the hardline layout
    /// ([`Self::build_type_params_multiline_parts`]) rather than a width-decided one.
    /// The single statement of that decision for both type-side hosts — the type-member
    /// signature path ([`Self::build_signature_params_doc`]) and the
    /// function/constructor-type path ([`Self::build_function_params_doc`]) — which
    /// share the layout emitter and so must share the question that routes to it.
    ///
    /// The legs, in the order they can fire: an author blank line between two params
    /// (comment-independent, so it is asked first and outside the gate); then, only in a
    /// comment-bearing window, an own-line comment leading any param — the `(`→first-param
    /// gap included, which is the `i == 0` arm of that same walk — a line comment anywhere
    /// in the delimited list, and an own-line block after the last param. Each of these
    /// would otherwise be swallowed or collapsed by an inline layout.
    ///
    /// ⚠️ **The `(`→first-param gap does not get a SECOND, wider question.** A predicate
    /// anchored on the `(`'s LINE — "is this block below the `(`?" — is the one-sided
    /// reading, so a block merely written below the `(` forced the list open even when it
    /// hugged its param (`(⏎/* c */ a: string)`, which prettier collapses); the walk above
    /// already covers that gap with the shared two-sided classification
    /// ([`Printer::block_comment_owns_its_line`]), which sees the param on the comment's
    /// line and collapses. The delimiter-line question a `(`-anchored reading belongs to is
    /// about a comment *on* the delimiter's line, which is a
    /// [`Printer::delimiter_line_comment_prefix`] concern, not a force-multiline one.
    ///
    /// `comments_present` is the caller's window gate (its window is a superset of every
    /// range asked here), so a comment-free list pays one blank-line scan and nothing else.
    fn type_params_force_multiline(
        &self,
        params: &[ast::Expression],
        paren_pos: Option<u32>,
        end_boundary: u32,
        comments_present: bool,
    ) -> bool {
        if self.has_blank_line_between_params(params) {
            return true;
        }
        if !comments_present {
            return false;
        }
        // `paren_pos` is the `(` itself, as the value-side caller passes it — the walk
        // opens its first gap just past the delimiter.
        self.has_leading_own_line_comment_in_params(params, paren_pos)
            || self.has_line_comments_in_delimited_list(params, ast::Expression::span, end_boundary)
            || params.last().is_some_and(|last| {
                self.has_own_line_block_comment_before_closer(last.span().end, end_boundary)
            })
    }

    /// The sole parameter a type-side list HUGS ([`Printer::hugs_sole_parameter`]), for both
    /// callers — the signature path and the function/constructor-type path.
    ///
    /// A hugged object pattern takes the parameter's nesting rule
    /// (`PatternContext::FunctionParameter`, through the value side's own
    /// [`Printer::build_function_parameter_doc`]), exactly as a function with a body does:
    /// prettier's hug returns the pattern's contents without its group, which drops the
    /// `shouldBreak` a nested pattern sets, so `({ a: { b } }: T) => U` stays inline here
    /// as `function f({ a: { b } }: T) {}` does. Beside a second parameter nothing hugs and
    /// the pattern is an ordinary one, which a type-side parent breaks.
    fn build_hugged_type_param_doc(
        &self,
        param: &ast::Expression,
        window_has_comments: bool,
    ) -> DocId {
        self.build_group_less_hugged_param_doc(param, window_has_comments)
            .unwrap_or_else(|| match &param.kind {
                ast::ExpressionKind::ObjectPattern(_) => self.build_function_parameter_doc(param),
                _ => self.build_function_type_param_expression_doc(param),
            })
    }

    /// A type-side parameter list item: the freeze-aware layer over
    /// [`Self::build_function_type_param_expression_doc`]. An alone-on-line
    /// format-ignore directive leading parameter `i` freezes it verbatim (Rule A).
    /// Shared by all three type-side loops — the signature path, the
    /// function/constructor-type path, and their common multiline layout — so the
    /// placement question is asked once per position. The value-side twin is
    /// `build_function_parameter_item_doc` (a type-side list meets parameter
    /// decorators only in a bodyless signature — an ambient `declare function`, an
    /// overload, an abstract method — and honors only the outer freeze position there).
    fn build_function_type_param_item_doc(
        &self,
        paren_pos: Option<u32>,
        params: &[ast::Expression],
        i: usize,
    ) -> DocId {
        self.param_frozen_span(paren_pos, params, i).map_or_else(
            || self.build_function_type_param_expression_doc(&params[i]),
            |frozen| self.build_frozen_span_doc(frozen),
        )
    }

    /// Build a Doc for a function type parameter expression with wrapping type annotations.
    ///
    /// For Identifiers, uses wrapping type annotations so generic type arguments
    /// break at print width (e.g., `param: Map<LongA, LongB>` breaks inside `<>`).
    pub(super) fn build_function_type_param_expression_doc(&self, expr: &ast::Expression) -> DocId {
        let d = self.d();
        match &expr.kind {
            ast::ExpressionKind::Identifier(id) => self.build_identifier_doc_with_wrapping_type(id),
            ast::ExpressionKind::RestElement(rest) => {
                // Comments between `...` and the argument (e.g., `.../* c */ args`); a
                // line comment breaks so it can't swallow the rest parameter.
                let dots_end = rest.span.start + "...".len() as u32;
                let arg_start = self.view.expr(rest.argument).span().start;
                let comments_doc = self.build_trailing_comments_hang_next(dots_end, arg_start);
                let mut parts: DocBuf = smallvec![
                    d.text("..."),
                    comments_doc,
                    self.build_function_type_param_expression_doc(self.view.expr(rest.argument)),
                ];
                // The optional `?` marker and the `: type` annotation, with the comment
                // landings both of their gaps need — `wrap` is true to match the
                // `Identifier` arm above, which breaks its annotation's generic arguments
                // at print width. See `push_rest_element_tail_doc`, shared with the
                // value-side `build_rest_element_doc`.
                self.push_rest_element_tail_doc(&mut parts, rest, true);
                self.with_param_decorators(
                    rest.decorators(self.view),
                    d.concat(&parts),
                    expr.span.start,
                )
            }
            _ => self.build_expression_doc(expr),
        }
    }

    /// Build parameter list docs for function/constructor types
    /// Returns docs that should be pushed to a parts vector
    fn build_function_params_doc(
        &self,
        params: &[ast::Expression],
        paren_search_start: u32,
    ) -> DocBuf {
        let d = self.d();
        let mut parts = DocBuf::new();

        // Find paren position for comment handling (skip comments to avoid matching `(` inside them)
        let paren_pos = find_char_skipping_comments(
            self.source.as_bytes(),
            paren_search_start as usize,
            self.source.len(),
            b'(',
        )
        .map(|p| p as u32);

        if params.is_empty() {
            parts.push(
                self.build_empty_params_with_comments_doc(paren_pos, self.source.len() as u32),
            );
        } else {
            // Check for line comments or own-line block comments between/after params (force multiline)
            let close_paren_pos =
                paren_pos.and_then(|p| self.matching_close_paren_of_params(p, params));
            // Use last param end as fallback if close paren not found (no trailing check)
            let end_boundary =
                close_paren_pos.unwrap_or_else(|| params.last().map_or(0, |p| p.span().end));

            // Zero-comment fast gate (see `build_params_doc_with_comments`): every
            // comment sub-query below is bounded within `[paren, end_boundary]`
            // (with no located paren, the leading queries anchor at 0, so the
            // window widens to stay a superset), so when no comment lies there
            // each is provably empty/false.
            let window_has_comments = {
                let window_start = paren_pos.unwrap_or(0);
                self.has_comments_on_page_between(window_start, end_boundary)
            };

            // The hardline layout and the decision that routes to it are both shared with
            // the signature path: a line comment anywhere in the list or the `(` gap would
            // be swallowed by the inline path below, an own-line block would collapse into
            // it, and an author blank line must survive.
            if self.type_params_force_multiline(
                params,
                paren_pos,
                end_boundary,
                window_has_comments,
            ) {
                return self.build_type_params_multiline_parts(params, paren_pos);
            }

            // The sole-parameter hug, through the gate the value-param and signature
            // paths share ([`Printer::hugs_sole_parameter`] — prettier's
            // `shouldHugTheOnlyFunctionParameter`): an object-type annotation, a mapped
            // type, or a destructuring pattern keeps `(a: {` welded to the signature while
            // its own doc breaks, instead of the parameter LIST breaking around it. The
            // object-literal annotation takes the shared group-less arm
            // ([`Printer::build_hugged_literal_param_doc`]); every other shape hugs its
            // ordinary doc.
            if self.hugs_sole_parameter(
                params,
                paren_pos.map(|p| p + 1),
                close_paren_pos,
                window_has_comments,
            ) {
                parts.push(
                    d.parens(self.build_hugged_type_param_doc(&params[0], window_has_comments)),
                );
            } else if !window_has_comments {
                // Zero-comment fast path: plain params joined by `,` + line — no
                // per-gap comma scans or comment lookups. Renders identically (the
                // skipped pushes are empty comment docs and the empty after-comma
                // buffer).
                let mut param_parts = DocBuf::new();
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        param_parts.push(d.text(","));
                        param_parts.push(d.line());
                    }
                    param_parts.push(self.build_function_type_param_expression_doc(p));
                }
                parts.push(d.text("("));
                parts.push(d.indent(d.concat(&[d.softline(), d.concat(&param_parts)])));
                parts.push(d.softline());
                parts.push(d.text(")"));
            } else {
                let mut param_parts = DocBuf::new();
                // Block comment trailing the last param after its source comma — preserved
                // past where the comma was (no trailing comma; prettier relocates before;
                // see conformance_prettier_ts_comments.md §Comment relocation).
                let mut last_after_comma = DocBuf::new();
                let mut prev_end = paren_pos.map_or(0, |p| p + 1); // After `(`
                for (i, p) in params.iter().enumerate() {
                    // Leading comments start past the previous param's claimed trailing
                    // run, and past the blocks its comma keeps.
                    let mut leading_start = prev_end;
                    if i > 0 {
                        leading_start =
                            self.push_type_param_comma(&mut param_parts, prev_end, p.span().start);
                        param_parts.push(d.line());
                    }

                    // Leading comments (after the previous comma / stranded blocks, or `(`),
                    // through the shared emitter so the separator is prettier's
                    // `printLeadingComment` — in particular the soft `line` a run the author
                    // gave its own line takes, which breaks with this list rather than
                    // gluing the pair to a param the broken list puts below it.
                    param_parts.extend(self.build_leading_comments_multiline(
                        leading_start,
                        p.span().start,
                        None,
                    ));

                    param_parts.push(self.build_function_type_param_item_doc(paren_pos, params, i));

                    // Trailing block comments (before comma or `)`)
                    let param_end = p.span().end;
                    if i + 1 < params.len() {
                        let next_start = params[i + 1].span().start;
                        prev_end =
                            self.push_item_trailing_run(&mut param_parts, param_end, next_start);
                    } else {
                        // Last param: trailing comments before `)` (`end_boundary` is
                        // the close paren, or the last param end fallback).
                        self.append_last_trailing_block_comments_split(
                            &mut param_parts,
                            &mut last_after_comma,
                            param_end,
                            end_boundary,
                        );
                    }
                }
                parts.push(d.text("("));
                parts.push(d.indent(d.concat(&[d.softline(), d.concat(&param_parts)])));
                // No trailing comma on the last param (trailingComma: 'none').
                // Preserved after-comma block comment(s) on the last param
                parts.extend(last_after_comma);
                parts.push(d.softline());
                parts.push(d.text(")"));
            }
        }
        parts
    }

    /// Push the separator comma of a width-laid-out type-side param list, with the
    /// **stranded** blocks it keeps on its line, and return where the next param's leading
    /// run opens. Shared by the signature path ([`Self::build_signature_params_doc`]) and
    /// the function/constructor-type path ([`Self::build_function_params_doc`]).
    ///
    /// `run_end` is the end of the previous param's claimed trailing run
    /// ([`Printer::push_item_trailing_run`]), so a comment in `[run_end, comma)` stands on
    /// a line of its own before the comma and leads the next param
    /// (`(a: A⏎/* p */, /* t */⏎b: B)`). The comma then keeps nothing: the leading run
    /// resumes past whatever the comma keeps, which would DROP `/* p */`, and printing it
    /// after `/* t */` would swap the two. The whole gap leads the param in source order,
    /// as at a call's arguments.
    fn push_type_param_comma(&self, parts: &mut DocBuf, run_end: u32, param_start: u32) -> u32 {
        parts.push(self.d().text(","));
        let comma = self.find_list_comma(run_end, param_start);
        if self.has_comments_to_emit_between(run_end, comma) {
            return run_end;
        }
        self.push_stranded_after_comma_blocks(parts, comma, param_start)
            .unwrap_or(run_end)
    }

    /// Emit the multiline (hardline) parameter layout shared by the two type-side
    /// param paths: the type-member signature path (`build_signature_params_doc`, when
    /// a comment / blank line forces multiline) and the function/constructor-type path
    /// (`build_function_params_doc`). Renders `(⏎\t<param>,⏎\t…⏎)` — each param via
    /// `build_function_type_param_expression_doc`, with comments preserved in every gap
    /// (the `(`-line trailing-comment pull, inter-param commas, trailing before `)`).
    ///
    /// Returns the assembled parts **ungrouped**: the signature caller wraps them in
    /// its own group; the function-type caller lets the outer function-type group
    /// govern (a group around hardline-only content is a no-op, so both agree).
    fn build_type_params_multiline_parts(
        &self,
        params: &[ast::Expression],
        paren_pos: Option<u32>,
    ) -> DocBuf {
        let d = self.d();
        let mut parts = DocBuf::new();
        let mut inner_parts = DocBuf::new();

        let open_paren = paren_pos.unwrap_or(0);
        let mut prev_end = open_paren + 1; // After `(`

        // A line comment trailing the opening `(` is kept on the `(` line (divergence
        // from prettier, which relocates it to its own line as the first param's
        // leading comment). See conformance_prettier_ts_comments.md §Comment relocation
        // (Function/constructor-type `(` trailing). Same mechanism as the call-`(`
        // and object/array/block open-delimiter family.
        let (paren_prefix, paren_pull_pos) = paren_pos.map_or_else(
            || (None, None),
            |open| {
                self.delimiter_line_comment_prefix(
                    open,
                    self.param_start_with_decorators(&params[0]),
                )
            },
        );

        for (i, p) in params.iter().enumerate() {
            // The param's RENDERED start — its first decorator when it has any. Same
            // reason as `build_signature_params_doc`'s: this emitter serves a bodyless
            // function signature too, whose params can be decorated, and a gap reaching
            // past the `@` double-prints the comment inside it.
            let param_start = self.param_start_with_decorators(p);
            let param_end = p.span().end;
            let is_last = i == params.len() - 1;

            // Leading comments (after previous comma or `(`); for the first param,
            // exclude comments already pulled onto the `(` line.
            let skip_delim = if i == 0 { paren_pull_pos } else { None };
            inner_parts.extend(self.build_leading_comments_multiline(
                prev_end,
                param_start,
                skip_delim,
            ));

            inner_parts.push(self.build_function_type_param_item_doc(paren_pos, params, i));

            if !is_last {
                let next_start = self.param_start_with_decorators(&params[i + 1]);
                prev_end = self.emit_multiline_comma_with_comments(
                    &mut inner_parts,
                    param_end,
                    next_start,
                    BlankRule::NextLineEmpty,
                );
            } else {
                // Last param: no trailing comma (trailingComma: 'none') + comments before `)`
                let close_paren = paren_pos
                    .and_then(|p| self.matching_close_paren(p))
                    .unwrap_or(param_end);
                inner_parts.extend(self.build_trailing_gap_comments(param_end, close_paren));
                prev_end = close_paren;
            }
        }

        parts.push(d.text("("));
        if let Some(prefix) = paren_prefix {
            parts.push(prefix);
        }
        parts.push(d.indent_hardline(d.concat(&inner_parts)));
        parts.push(d.hardline());
        parts.push(d.text(")"));
        parts
    }
}
