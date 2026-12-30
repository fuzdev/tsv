// Hug predicates: whether a signature, sole parameter or return type keeps a call argument
// hugged

use super::is_huggable_pattern;
use super::params::SHORT_PARAM;
use super::signature::{
    arrow_signature_has_breaking_comments, function_signature_has_breaking_comments,
};
use crate::ast;
use crate::ast::AstView;
use crate::printer::AssumedBreak;
use crate::printer::ShareTag;
use crate::printer::types::helpers::{
    is_huggable_type, type_element_holds_brace_type, type_literal_members_hold_brace_type,
};
use crate::printer::{Printer, unwrap_parenthesized};
use smallvec::SmallVec;
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;

/// Whether `arrow`'s signature **will break** as a hugged call argument — the doc half of
/// prettier's `ArgExpansionBailout`, beside the source half
/// [`arrow_signature_has_breaking_comments`].
///
/// Under `expandLastArg` / `expandFirstArg` prettier throws the bailout when
/// `willBreak(returnTypeDoc)` (`printArrowFunctionSignature`) or, with parameters present,
/// `willBreak(typeParametersDoc) || willBreak(printed)` (`printFunctionParameters`), and the
/// call breaks every argument out. A break forced inside the signature — an object or object
/// type the author expanded, a blank line between parameters, a matrix array, a member chain
/// the chain printer breaks — is the same fact as a break a comment forces there, and the
/// call answers it the same way: whatever forced it, the hug would render the signature's
/// head on the callee's line.
///
/// Asked of the signature's own docs, built here — parameters and return type, never the
/// body, so asking costs a signature and not the subtree. No source scan can stand in for
/// the build: the doc layer forces breaks from source that holds no newline at all
/// (`[[1, 2], [3, 4]]`, `x.a(() => 1).b(() => 2).c(() => 3)`). Each half the oracle gates is
/// gated here too: an **empty** parameter list takes `printFunctionParameters`'
/// `parameters.length === 0` return ahead of the throw, so only the return type is asked.
///
/// **One carve-out, tsv's:** a block-bodied arrow keeps the hug when the only break in its
/// hugged sole parameter is the author's expansion of that parameter's own top-level object
/// type ([`sole_param_object_type_start`]). Prettier prints that literal without
/// a group, so the expansion never reaches its bailout; tsv keeps the expansion, keeps the
/// hug for a block body, and breaks the call out for an expression body (see
/// `docs/conformance_prettier_ts.md` §Hugged sole-parameter object type). Any other break in
/// that parameter refuses as prettier's does, and so do the return type and the type
/// parameters.
fn arrow_signature_will_break(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> bool {
    let d = printer.d();
    if let Some(return_type) = &arrow.return_type
        && d.will_break(printer.build_arrow_return_type_doc(return_type, arrow.params_start))
    {
        return true;
    }
    if arrow.params.is_empty() {
        return false;
    }
    if let Some(type_params) = &arrow.type_parameters
        && d.will_break(printer.build_type_parameter_declaration_doc_wrapping(type_params))
    {
        return true;
    }
    let window_start = arrow.params_start.unwrap_or(span.start);
    if params_cannot_force_break(
        printer,
        printer.view.exprs(arrow.params),
        window_start,
        arrow.arrow_token,
    ) {
        return false;
    }
    let unforced = if arrow.body.is_expression() {
        None
    } else {
        sole_param_object_type_start(
            printer,
            printer.view.exprs(arrow.params),
            arrow.params_start,
            || printer.arrow_params_end(arrow),
        )
    };
    printer.ask_signature_params(unforced, || {
        d.will_break(printer.build_arrow_params_doc_ungrouped(arrow, span))
    })
}

/// Whether a parameter list's doc provably carries **no forced break**, answered from the
/// AST and two window reads instead of building the list — the fast path of the signature
/// questions ([`arrow_signature_will_break`], [`function_signature_refuses_hug`]), which only
/// ever ask a parameter list's `will_break`.
///
/// `true` when every parameter is flat ([`param_is_flat`]) and
/// `start..end` — the signature from its `(` (or a bare parameter) to the `=>` or the body,
/// so it covers every gap the list's emitters read — holds no line break and no comment on
/// page. A parameter list's doc gets a forced break from exactly these sources:
///
/// - a **comment**: a line comment, an own-line block, a format-ignore directive's frozen
///   slice — none on page in the window;
/// - a **source line break**: an author blank line between parameters, a line-continuation
///   or other newline-bearing literal text — none in the window. Asked of the comment
///   line-break table, which stays real in the canonical reprint, so the answer never rests
///   on a newline the layout table erased;
/// - a **parameter property**'s modifiers, or a **sub-doc that breaks on its own**: an
///   expanded object or object type, a matrix array, a nested pattern, a member chain, a
///   default value that is more than one token, a decorator's arguments — none of which a
///   flat parameter has.
///
/// Print width never forces a break, so a list too long for its line is still `false` here,
/// as `will_break` answers it.
fn params_cannot_force_break(
    printer: &Printer<'_>,
    params: &[ast::Expression],
    start: u32,
    end: u32,
) -> bool {
    params
        .iter()
        .all(|param| param_is_flat(printer.view, param))
        && !printer.comment_has_newline_between(start, end)
        && !printer.has_comments_on_page_between(start, end)
}

/// A parameter whose doc holds no break of its own making — only text, the separators
/// between its pieces, and the soft lines of a type list — so that, with no comment and no
/// line break in its source, nothing in it is forced to break. Undecorated, and one of:
///
/// - an identifier, optional or not, with a flat annotation ([`annotation_is_flat`]) or none;
/// - a flat object pattern `{ a, b: c, ...d }` or array pattern `[a, , ...b]` — bare
///   identifier leaves only, no computed key, no nested pattern, no default — with a flat
///   annotation or none;
/// - a rest element `...a` over a bare identifier, with a flat annotation or none;
/// - a default `a = x` whose binding is such an identifier and whose value is a single
///   literal or identifier token.
fn param_is_flat(view: AstView<'_>, param: &ast::Expression) -> bool {
    match &param.kind {
        ast::ExpressionKind::Identifier(id) => {
            id.decorators(view).unwrap_or_default().is_empty()
                && annotation_is_flat(view, id.type_annotation(view))
        }
        ast::ExpressionKind::ObjectPattern(pattern) => {
            pattern.decorators(view).unwrap_or_default().is_empty()
                && annotation_is_flat(view, pattern.type_annotation(view))
                && view
                    .pat_props(pattern.properties)
                    .iter()
                    .all(|property| match property {
                        ast::ObjectPatternProperty::Property(property) => {
                            !property.computed
                                && !property.method
                                && is_bare_identifier(view, view.expr(property.key))
                                && is_bare_identifier(view, view.expr(property.value))
                        }
                        ast::ObjectPatternProperty::RestElement(rest) => {
                            rest.type_annotation(view).is_none()
                                && is_bare_identifier(view, view.expr(rest.argument))
                        }
                    })
        }
        ast::ExpressionKind::ArrayPattern(pattern) => {
            pattern.decorators(view).unwrap_or_default().is_empty()
                && annotation_is_flat(view, pattern.type_annotation(view))
                && view.expr_opt_list(pattern.elements).iter().all(|element| {
                    element
                        .as_ref()
                        .is_none_or(|element| match &view.expr(*element).kind {
                            ast::ExpressionKind::RestElement(rest) => {
                                rest.type_annotation(view).is_none()
                                    && is_bare_identifier(view, view.expr(rest.argument))
                            }
                            _ => is_bare_identifier(view, view.expr(*element)),
                        })
                })
        }
        ast::ExpressionKind::RestElement(rest) => {
            rest.decorators(view).unwrap_or_default().is_empty()
                && is_bare_identifier(view, view.expr(rest.argument))
                && annotation_is_flat(view, rest.type_annotation(view))
        }
        ast::ExpressionKind::AssignmentPattern(default) => {
            view.opt_decorators(default.decorators)
                .unwrap_or_default()
                .is_empty()
                && matches!(
                    &view.expr(default.left).kind,
                    ast::ExpressionKind::Identifier(id)
                        if id.decorators(view).unwrap_or_default().is_empty()
                            && annotation_is_flat(view, id.type_annotation(view))
                )
                && matches!(
                    view.expr(default.right).kind,
                    ast::ExpressionKind::Literal(_) | ast::ExpressionKind::Identifier(_)
                )
        }
        _ => false,
    }
}

/// An identifier with no annotation and no decorator — a pattern's leaf.
fn is_bare_identifier(view: AstView<'_>, expr: &ast::Expression) -> bool {
    matches!(
        &expr.kind,
        ast::ExpressionKind::Identifier(id)
            if id.type_annotation(view).is_none()
                && id.decorators(view).unwrap_or_default().is_empty()
    )
}

/// An absent annotation, or one whose type is flat ([`type_is_flat`]), a top-level union or
/// intersection of flat members included.
fn annotation_is_flat(view: AstView<'_>, annotation: Option<&ast::TSTypeAnnotation>) -> bool {
    annotation.is_none_or(|annotation| match view.ty(annotation.type_annotation) {
        &ast::TSType::Union(ast::TSUnionType { types, .. })
        | &ast::TSType::Intersection(ast::TSIntersectionType { types, .. }) => view
            .ty_list(types)
            .iter()
            .all(|&member| type_is_flat(view, view.ty(member))),
        other => type_is_flat(view, other),
    })
}

/// A type printed as text and type lists only: a keyword type, the `this` type, a string /
/// number / bigint literal type, a type reference (qualified names included) whose type
/// arguments are flat, a flat element's array type, `keyof` / `unique` / `readonly` over a
/// flat type, a flat indexed access, or a `typeof` query without type arguments. Unions are
/// admitted only at the annotation's top level ([`annotation_is_flat`]), so no type argument
/// list here holds one. Template literal types (substitutions are arbitrary types), object
/// types, function types, tuples and the rest are out.
fn type_is_flat(view: AstView<'_>, ty: &ast::TSType) -> bool {
    match ty {
        ast::TSType::Keyword(_)
        | ast::TSType::ThisType(_)
        | ast::TSType::Literal(
            ast::TSLiteralType::String(_)
            | ast::TSLiteralType::Number(_)
            | ast::TSLiteralType::BigInt(_)
            | ast::TSLiteralType::UnaryExpression(_),
        ) => true,
        ast::TSType::TypeReference(reference) => {
            reference.type_arguments.as_ref().is_none_or(|args| {
                view.ty_list(args.params)
                    .iter()
                    .all(|&arg| type_is_flat(view, view.ty(arg)))
            })
        }
        ast::TSType::Array(array) => type_is_flat(view, view.ty(array.element_type)),
        ast::TSType::TypeOperator(operator) => {
            type_is_flat(view, view.ty(operator.type_annotation))
        }
        ast::TSType::IndexedAccess(access) => {
            type_is_flat(view, view.ty(access.object_type))
                && type_is_flat(view, view.ty(access.index_type))
        }
        ast::TSType::TypeQuery(query) => query.type_arguments.is_none(),
        _ => false,
    }
}

/// The position of the object-type literal annotating a **hugged** sole parameter at its top
/// level — `(a: { … })`, `({ a }: { … })` — whose authored expansion the hug policy does not
/// read ([`Printer::unforced_param_type_literal`]); `None` when the list has no such literal.
///
/// Exactly prettier's group-less node: `printObject` drops the group of an object type whose
/// path is `typeAnnotation → typeAnnotation → shouldHugTheOnlyParameter`, so the literal must
/// annotate the parameter itself — an identifier or a destructuring pattern straight in the
/// list, not one under a default. Only the author's expansion of that literal goes unread:
/// a blank line between its own members still breaks the signature when the literal prints
/// expanded (prettier's `isNextLineEmpty` separator is a `hardline`, outside the dropped
/// group; one written flat prints flat, its blank dropped, so the hug stays), and its members
/// are not that node, so a nested literal the author expanded breaks it too, as do a
/// pattern's own breaks (an expanded default object, a nested pattern, a blank line between
/// a destructured parameter's properties).
fn sole_param_object_type_start(
    printer: &Printer<'_>,
    params: &[ast::Expression],
    open: Option<u32>,
    close: impl FnOnce() -> Option<u32>,
) -> Option<u32> {
    sole_param_object_type(printer, params, open, close).map(|literal| literal.span.start)
}

/// The literal [`sole_param_object_type_start`] names, as the node.
///
/// The annotation's shape is read first and the hug's gap and directive reads only for a
/// list it admits, so `close` — the list's `)`, a source scan for most callers — is located
/// only then. Both halves are pure reads, so the order is free.
fn sole_param_object_type<'a>(
    printer: &Printer<'a>,
    params: &'a [ast::Expression],
    open: Option<u32>,
    close: impl FnOnce() -> Option<u32>,
) -> Option<&'a ast::TSTypeLiteral> {
    let [param] = params else {
        return None;
    };
    let annotation = match &param.kind {
        ast::ExpressionKind::Identifier(id) => id.type_annotation(printer.view),
        ast::ExpressionKind::ObjectPattern(pattern) => pattern.type_annotation(printer.view),
        ast::ExpressionKind::ArrayPattern(pattern) => pattern.type_annotation(printer.view),
        _ => None,
    }?;
    let ast::TSType::TypeLiteral(literal) =
        unwrap_parenthesized(printer.view, printer.view.ty(annotation.type_annotation))
    else {
        return None;
    };
    printer
        .hugs_sole_parameter(params, open, close(), true)
        .then_some(literal)
}

/// A block-bodied callback argument whose hugged sole parameter's object type
/// ([`sole_param_object_type_start`]) takes a form whose hug a print-width break can move
/// between passes — so the hug ladders give it a convergence state
/// (`calls::AssumedParamHug`). [`sole_param_literal`] names every form, and its
/// [`SoleParamShape`] says which states apply at a site, so every ladder asks one question:
///
/// - the literal written FLAT ([`SoleParamForm::Flat`], [`SoleParamForm::FlatHoldingNested`];
///   [`flat_sole_param_literal`]). The hug keeps an authored expansion of that literal for a
///   block body (the cataloged divergence), so a literal that breaks only for width on the
///   broken-out argument line would read back as the hug: prettier's form there is not a tsv
///   fixed point. The hug ladders admit the hug with the literal assumed expanded instead,
///   through a state gated on that very line ([`AssumedBreak::TypeLiteral`]). A flat literal
///   holding a nested brace type takes that state only where the nested shape's states do
///   not apply ([`SoleParamShape::flat_state_applies`]).
/// - the literal written EXPANDED, holding a nested non-empty brace type
///   ([`type_literal_members_hold_brace_type`]; [`SoleParamForm::Nested`]). Prettier prints
///   the hug with the literal flat, and where that does not fit it breaks every argument out
///   with the literal broken for width inside it and the nested type flat — which reads back
///   as an authored expansion, and the hug keeps it. The hug ladders print their hug states
///   with the expansion unread ([`Printer::unforced_param_type_literal`]), and admit the
///   authored hug only through a state gated on the broken-out argument line, printed the
///   same way, fitting: the expansion survives only where prettier's broken-out form would
///   hold the literal flat, so its width break never reads back as the hug
///   ([`SoleParamShape::nested_states_apply`]).
///
/// A generic `function` takes none of the nested shape's states: prettier keeps its hug with
/// the literal flat and breaks the type parameters instead (`function <⏎T⏎>(a: { … }): {`),
/// never the arguments out, and tsv keeps the hug — the authored one, or the flat literal's
/// state. Where the hug flattens the parameters, that hug is admitted only while it holds the
/// line of each member holding a nested brace type ([`SoleParamShape::member_gate_applies`]).
///
/// A comment in the signature changes nothing: the callback takes the layout of its
/// comment-free twin. Every state prints the callback through the builders that print it
/// elsewhere, so the comment rides along wherever the signature puts it, measured like the
/// text around it, and one that forces a break refuses the hug itself
/// ([`callback_signature_refuses_hug`]). A literal whose members hold a blank line is out:
/// read expanded, it refuses the hug.
pub(in crate::printer) struct SoleParamLiteral<'a> {
    /// The literal's span start — the [`AssumedBreak::TypeLiteral`] position of the flat
    /// shape, the [`Printer::unforced_param_type_literal`] one of the nested shape.
    pub(in crate::printer) literal: u32,
    /// The callback's block body, which every printing of the callback shares.
    pub(in crate::printer) body: &'a ast::BlockStatement,
    /// The literal's classification, which decides per site which state applies.
    pub(in crate::printer) shape: SoleParamShape,
    /// The literal itself, whose members a member chain measures for the nested shape
    /// (`chain::builder`, the nested hug's refusal).
    pub(in crate::printer) node: &'a ast::TSTypeLiteral,
    /// The break that ends the broken-out argument's line before the body does: a `function`
    /// whose sole parameter groups on its own ([`should_group_function_parameters`]) with an
    /// object return type, which breaks after that type's `{` ([`function_return_type_break`]).
    ///
    /// [`should_group_function_parameters`]: crate::printer::types::function_types::should_group_function_parameters
    pub(in crate::printer) return_break: Option<AssumedBreak>,
}

/// Each member of `literal` — a literal written either way ([`SoleParamForm::Nested`],
/// [`SoleParamForm::FlatHoldingNested`]) — that holds a nested brace type, printed as the line
/// it takes where the literal breaks, its comments and `;` included
/// ([`Printer::type_member_line_doc`]): the lines whose overflow in a broken-out argument
/// breaks a nested type for width.
pub(in crate::printer) fn nested_member_lines(
    printer: &Printer<'_>,
    literal: &ast::TSTypeLiteral,
) -> SmallVec<[DocId; 2]> {
    printer
        .view
        .type_members(literal.members)
        .iter()
        .enumerate()
        .filter(|(_, member)| type_element_holds_brace_type(printer.view, member))
        .map(|(i, _)| printer.type_member_line_doc(literal, i))
        .collect()
}

/// The parameters of the callback `arg` whose object or mapped type, written flat, breaks for
/// width inside a broken-out parameter list: each with the break to assume
/// ([`AssumedBreak`]), the type that names it, and the parameter's line in that list
/// ([`Printer::param_line_doc`]). Empty for a callback without one.
///
/// Read only where the list itself breaks: a lone parameter that hugs the parentheses
/// ([`Printer::hugs_sole_parameter`]) is [`sole_param_literal`]'s, and a `function` that is the
/// call's only or first argument (`hugs_as_function`) hugs the call with its parameters broken
/// inside it. A curried arrow lays its heads out apart, and is not read.
///
/// The type must annotate the parameter itself — an identifier, or one with a default value
/// that cannot break, which would otherwise break in the type's place.
/// A parameter shorter than [`SHORT_PARAM`] is passed over before a doc is built for it.
pub(in crate::printer) fn width_broken_param_types<'a>(
    printer: &Printer<'a>,
    arg: &'a ast::Expression,
    hugs_as_function: bool,
) -> SmallVec<[(AssumedBreak, &'a ast::TSType, DocId); 1]> {
    let mut found = SmallVec::new();
    let view = printer.view;
    let (params, open, body_start) = match arg.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = view.arrow_fn(arrow);
            if matches!(
                &arrow.body,
                ast::ArrowFunctionBody::Expression(body)
                    if matches!(view.expr(*body).kind, ast::ExpressionKind::ArrowFunctionExpression(_))
            ) {
                return found;
            }
            // Without its own parentheses the arrow has one untyped parameter.
            let Some(open) = arrow.params_start else {
                return found;
            };
            (view.exprs(arrow.params), open, arrow.body.span(view).start)
        }
        ast::ExpressionKind::FunctionExpression(func) if !hugs_as_function => {
            let func = view.fn_expr(func);
            (
                view.exprs(func.params),
                func.params_start,
                func.body.span.start,
            )
        }
        _ => return found,
    };
    let close = || {
        printer
            .find_closing_paren(open, body_start)
            .map(|after_paren| after_paren - 1)
    };
    for (i, param) in params.iter().enumerate() {
        let (binding, default) = match &param.kind {
            ast::ExpressionKind::AssignmentPattern(assign) => {
                (view.expr(assign.left), Some(view.expr(assign.right)))
            }
            _ => (param, None),
        };
        let ast::ExpressionKind::Identifier(id) = &binding.kind else {
            continue;
        };
        let Some(annotation) = id.type_annotation(view) else {
            continue;
        };
        let ty = view.ty(annotation.type_annotation);
        let assumed = match unwrap_parenthesized(view, ty) {
            ast::TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
                AssumedBreak::TypeLiteral(literal.span.start)
            }
            ast::TSType::Mapped(mapped) => AssumedBreak::MappedType(mapped.span.start),
            _ => continue,
        };
        let Span { start, end } = param.span();
        if ((end - start) as usize) < SHORT_PARAM
            || (params.len() == 1 && printer.hugs_sole_parameter(params, Some(open), close(), true))
            || default.is_some_and(|value| {
                let value = printer.build_arg_expression_doc(value);
                printer.d().can_break(value)
            })
        {
            continue;
        }
        if let Some(line) = printer.param_line_doc(params, i, Some(open), close) {
            found.push((assumed, ty, line));
        }
    }
    found
}

/// The break prettier's params group measures a `function`'s flat parameters up to, when that
/// group is its own: prettier's `shouldGroupFunctionParameters` (one parameter, type
/// parameters that allow grouping, an object return type) wraps the parameters in a group of
/// their own, and its `fits` reads the rest commands in break mode, so the return type's `{`
/// ends the measured line (`function (a: { … }): {`).
///
/// `None` for any other return type: one that will break already ends the measured line at
/// its own forced break, and one that does not group the parameters leaves the line to the body's.
fn function_return_type_break(
    view: AstView<'_>,
    func: &ast::FunctionExpression,
) -> Option<AssumedBreak> {
    let return_type = func.return_type.as_ref()?;
    if !crate::printer::types::function_types::type_params_allow_grouping(
        view,
        func.type_parameters.as_ref(),
    ) {
        return None;
    }
    match unwrap_parenthesized(view, view.ty(return_type.type_annotation)) {
        ast::TSType::TypeLiteral(literal) => Some(AssumedBreak::TypeLiteral(literal.span.start)),
        ast::TSType::Mapped(mapped) => Some(AssumedBreak::MappedType(mapped.span.start)),
        _ => None,
    }
}

/// [`SoleParamLiteral`] for `arg` when the author wrote the literal flat and its state applies
/// at the site (`flattens_params`: whether its hug flattens the parameters;
/// [`SoleParamShape::flat_state_applies`]), or `None`.
pub(in crate::printer) fn flat_sole_param_literal<'a>(
    printer: &Printer<'a>,
    arg: &'a ast::Expression,
    flattens_params: bool,
) -> Option<SoleParamLiteral<'a>> {
    sole_param_literal(printer, arg).filter(|sole| sole.shape.flat_state_applies(flattens_params))
}

/// How the author wrote a [`SoleParamLiteral`], and what it holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum SoleParamForm {
    /// Written flat, holding no nested brace type.
    Flat,
    /// Written flat, its members holding a nested non-empty brace type
    /// ([`type_literal_members_hold_brace_type`]).
    FlatHoldingNested,
    /// The nested shape: written expanded, holding a nested non-empty brace type.
    Nested,
}

/// A [`SoleParamLiteral`]'s classification: which of the hug ladders' states apply at a
/// site whose hug flattens the callback's parameters (prettier's `shouldExpandParameters`)
/// or not.
#[derive(Clone, Copy)]
pub(in crate::printer) struct SoleParamShape {
    /// How the literal was written, and what it holds.
    pub(in crate::printer) form: SoleParamForm,
    /// Whether the callback is an arrow (its body builds through
    /// `Printer::arrow_block_body_doc`) rather than a `function`.
    pub(in crate::printer) is_arrow: bool,
    /// Whether the callback is a `function` with type parameters, whose hug prettier keeps by
    /// breaking them, never the arguments out: the nested shape's states are not its.
    pub(in crate::printer) generic: bool,
}

impl SoleParamShape {
    /// Whether the flat shape's state ([`AssumedBreak::TypeLiteral`]) applies.
    ///
    /// A flat literal holding a nested brace type takes it only where the nested shape's
    /// states do not apply ([`Self::nested_states_apply`]): there the broken-out form, the
    /// literal broken for width with its nested type flat, reads back as the nested shape,
    /// whose states keep that form. Elsewhere — a `function` under `new`, as a lone or first
    /// argument, or with type parameters — that break would read back as an authored
    /// expansion the hug keeps, so the hug is the settled form, as for a flat literal
    /// without one.
    pub(in crate::printer) fn flat_state_applies(self, flattens_params: bool) -> bool {
        match self.form {
            SoleParamForm::Flat => true,
            SoleParamForm::FlatHoldingNested => {
                !(self.is_arrow || (flattens_params && !self.generic))
            }
            SoleParamForm::Nested => false,
        }
    }

    /// Whether the nested shape's states apply: an arrow anywhere, a `function` without type
    /// parameters where its hug flattens the parameters.
    pub(in crate::printer) fn nested_states_apply(self, flattens_params: bool) -> bool {
        self.form == SoleParamForm::Nested && !self.generic && (self.is_arrow || flattens_params)
    }

    /// Whether the site's hug is gated on the lines of the literal's members holding a
    /// nested brace type ([`nested_member_lines`]): a `function` with type parameters whose
    /// hug flattens its parameters. There the call refuses a hug whose nested type the
    /// author expanded ([`callback_signature_refuses_hug`]), so a hug that breaks a nested
    /// type for width would refuse itself on the next pass; where a member's line overflows
    /// the hug, every argument breaks out instead.
    pub(in crate::printer) fn member_gate_applies(self, flattens_params: bool) -> bool {
        self.form != SoleParamForm::Flat && self.generic && flattens_params
    }
}

/// [`SoleParamLiteral`] for `arg`, of any form, or `None`.
pub(in crate::printer) fn sole_param_literal<'a>(
    printer: &Printer<'a>,
    arg: &'a ast::Expression,
) -> Option<SoleParamLiteral<'a>> {
    if printer.canonical {
        return None;
    }
    let (literal, body, is_arrow, return_break) = match arg.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = printer.view.arrow_fn(arrow);
            let ast::ArrowFunctionBody::BlockStatement(body) = &arrow.body else {
                return None;
            };
            let literal = sole_param_object_type(
                printer,
                printer.view.exprs(arrow.params),
                arrow.params_start,
                || printer.arrow_params_end(arrow),
            )?;
            (literal, body, true, None)
        }
        ast::ExpressionKind::FunctionExpression(func) => {
            let func = printer.view.fn_expr(func);
            let literal = sole_param_object_type(
                printer,
                printer.view.exprs(func.params),
                Some(func.params_start),
                || {
                    printer
                        .find_closing_paren(func.params_start, func.body.span.start)
                        .map(|after_paren| after_paren - 1)
                },
            )?;
            (
                literal,
                &func.body,
                false,
                function_return_type_break(printer.view, func),
            )
        }
        _ => return None,
    };
    // Written expanded, only a literal holding a nested brace type has a state; written flat,
    // either does, each where it applies at the site ([`SoleParamShape`]).
    let holds_nested = type_literal_members_hold_brace_type(printer.view, literal);
    let form = match (printer.literal_authored_expanded(literal), holds_nested) {
        (false, false) => SoleParamForm::Flat,
        (false, true) => SoleParamForm::FlatHoldingNested,
        (true, true) => SoleParamForm::Nested,
        (true, false) => return None,
    };
    let generic = matches!(arg.kind, ast::ExpressionKind::FunctionExpression(func)
        if printer.view.fn_expr(func).type_parameters.is_some());
    // A member chain refuses the nested shape where its broken-out form would break the
    // nested type ([`Printer::nested_hug_refused`]) — only ever one whose states apply
    // ([`SoleParamShape::nested_states_apply`]), so never a generic `function`'s.
    if form == SoleParamForm::Nested && printer.nested_hug_refused.get() == Some(literal.span.start)
    {
        return None;
    }
    // A blank line between the literal's members refuses the hug once the literal is read
    // expanded (`type_literal_force_multiline`) — it prints as a `hardline` in both
    // formatters — so for it the broken-out form is the only one: no state applies.
    if printer.type_literal_members_hold_blank_line(literal) {
        return None;
    }
    Some(SoleParamLiteral {
        literal: literal.span.start,
        body,
        shape: SoleParamShape {
            form,
            is_arrow,
            generic,
        },
        return_break,
        node: literal,
    })
}

/// The break a hug that flattens a `function` callback's parameters is measured up to: the
/// first `{` of its return type, when that type will not break on its own.
///
/// Prettier hugs a last argument that will break (a block body) in
/// `conditionalGroup([[…, group(last, { shouldBreak: true })], allArgsBrokenOut()])`, and its
/// `fits` measures every group nested in a broken one in break mode, so the hug is measured
/// only up to the callback's first line break. Where the hug flattens the parameters
/// (`shouldExpandParameters`: a plain call's last of several arguments, the parameters
/// `removeLines`'d), that break is the return type's first `{`. tsv's inline state measures
/// the hug flat up to the body's `{`; measured that way, a hug that fits only up to the
/// return type's `{` would break every argument out, and prettier's form would read back as
/// the hug with that type authored expanded — a second fixed point. The hug ladders admit
/// the hug with the `{` assumed broken ([`AssumedBreak`]), measured like any state.
///
/// The `{` is the return type's own (an object or mapped type), the one in its sole type
/// argument (`Promise<{`, [`Printer::sole_type_arg_hug_break`]), or the first object member
/// of a hugged union (`{ … } | null`). Distinct from [`SoleParamLiteral::return_break`],
/// which models prettier's parameter GROUPING (`shouldGroupFunctionParameters`) and so
/// takes the object and mapped return types alone: a `Promise<{ … }>` return does not group.
///
/// `None` unless the callback has at most one parameter, of any type, and type parameters
/// that allow grouping (`type_params_allow_grouping`): otherwise tsv's hug does not hold
/// the parameters flat in this measurement, so the state would admit a hug that breaks
/// them, which prettier never prints. `None` too for a bare object return type the author
/// expanded (a perf early-out: the assumed break would be the authored one), an empty
/// object type (no break inside it).
pub(in crate::printer) fn function_return_hug_break(
    printer: &Printer<'_>,
    arg: &ast::Expression,
) -> Option<AssumedBreak> {
    if printer.canonical {
        return None;
    }
    let &ast::ExpressionKind::FunctionExpression(func) = &arg.kind else {
        return None;
    };
    let func = printer.view.fn_expr(func);
    if func.params.len() > 1
        || !crate::printer::types::function_types::type_params_allow_grouping(
            printer.view,
            func.type_parameters.as_ref(),
        )
    {
        return None;
    }
    let return_type = printer.view.ty(func.return_type.as_ref()?.type_annotation);
    let brk = return_type_hug_brace(printer, return_type)?;
    if crate::printer::is_brace_block_multiline(printer.source, return_type.span()) {
        return None;
    }
    Some(brk)
}

/// The `{` [`function_return_hug_break`] assumes broken in `ty`, read through every paren
/// shell the printer strips — at the top, around a sole type argument, and around a hugged
/// union's members — so the predicate reads the printed form, and a shell the author wrote
/// cannot refuse a hug its stripped twin takes.
fn return_type_hug_brace(printer: &Printer<'_>, ty: &ast::TSType) -> Option<AssumedBreak> {
    let member_brace = |union: &ast::TSUnionType| {
        printer
            .view
            .ty_list(union.types)
            .iter()
            .find_map(
                |&member| match unwrap_parenthesized(printer.view, printer.view.ty(member)) {
                    ast::TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
                        Some(AssumedBreak::TypeLiteral(literal.span.start))
                    }
                    _ => None,
                },
            )
    };
    match unwrap_parenthesized(printer.view, ty) {
        ast::TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
            Some(AssumedBreak::TypeLiteral(literal.span.start))
        }
        ast::TSType::Mapped(mapped) => Some(AssumedBreak::MappedType(mapped.span.start)),
        ast::TSType::TypeReference(reference) => {
            let args = reference.type_arguments.as_ref()?;
            if let &[arg] = printer.view.ty_list(args.params) {
                let arg = printer.view.ty(arg);
                let peeled = unwrap_parenthesized(printer.view, arg);
                let is_shell = |ty: &ast::TSType| matches!(ty, ast::TSType::Parenthesized(_));
                let shell = is_shell(arg)
                    || matches!(peeled, ast::TSType::Union(union)
                        if printer.view.ty_list(union.types).iter().any(|&member| is_shell(printer.view.ty(member))));
                if shell {
                    return match peeled {
                        ast::TSType::TypeLiteral(literal) if !literal.members.is_empty() => {
                            Some(AssumedBreak::TypeLiteral(literal.span.start))
                        }
                        ast::TSType::Mapped(mapped) => {
                            Some(AssumedBreak::MappedType(mapped.span.start))
                        }
                        ast::TSType::Union(union) if printer.union_prints_hugged(union) => {
                            member_brace(union)
                        }
                        _ => None,
                    };
                }
            }
            printer.sole_type_arg_hug_break(args)
        }
        ast::TSType::Union(union) if printer.union_prints_hugged(union) => member_brace(union),
        _ => None,
    }
}

/// Whether `arrow`'s signature refuses a hug that renders its head on the callee's line —
/// prettier's `ArgExpansionBailout`, whatever forces the break: a comment
/// ([`arrow_signature_has_breaking_comments`]) or a break the signature's own docs carry
/// (an authored-expanded object, a blank line between parameters).
///
/// THE question every arrow hug asks before it renders the signature hugged — the
/// expand-last ladders, the lone-argument hugs, and the expand-first hug alike, in every
/// callee spelling — so no site can answer it from one half alone.
pub(in crate::printer) fn arrow_signature_refuses_hug(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> bool {
    arrow_signature_has_breaking_comments(printer, arrow, span)
        || arrow_signature_will_break(printer, arrow, span)
}

/// [`arrow_signature_refuses_hug`] for a `function` expression argument of a plain call with
/// `arg_count` arguments — the expand-last bailout only, since `printFunction` sets
/// `shouldExpandParameters` under `expandLastArg` alone.
///
/// The comment half is [`function_signature_has_breaking_comments`], asked as before. The
/// doc half is gated by `printFunction`'s own condition: the call has more than one
/// argument, or every parameter is an untyped identifier — so a lone callback with a typed
/// or patterned parameter keeps the hug with its parameters broken, in both formatters. Only
/// the parameter list is asked (`printFunction` reads neither type parameters nor return type
/// at the throw), and the block-bodied arrow's carve-out holds here too: the authored
/// expansion of a hugged sole parameter's own object type is not read.
fn function_signature_refuses_hug(
    printer: &Printer<'_>,
    func: &ast::FunctionExpression,
    arg_count: usize,
) -> bool {
    let params = printer.view.exprs(func.params);
    if function_signature_has_breaking_comments(printer, func) {
        return true;
    }
    if func.params.is_empty()
        || !(arg_count > 1
            || params
                .iter()
                .all(|param| is_untyped_identifier_param(printer.view, param)))
    {
        return false;
    }
    if params_cannot_force_break(printer, params, func.params_start, func.body.span.start) {
        return false;
    }
    let close = printer
        .find_closing_paren(func.params_start, func.body.span.start)
        .map(|after_paren| after_paren - 1);
    let unforced = sole_param_object_type_start(printer, params, Some(func.params_start), || close);
    // The list is built only to be asked, and every layout candidate of a member chain asks
    // it again, so the build is shared across them ([`ShareTag::SignatureParamsProbe`]).
    let key = printer.chain_share_key_of(
        func,
        Span::new(func.params_start, func.body.span.start),
        ShareTag::SignatureParamsProbe,
    );
    printer.ask_signature_params(unforced, || {
        printer.d().will_break(printer.chain_shared_doc(key, || {
            printer.build_params_doc_with_comments(params, Some(func.params_start), close)
        }))
    })
}

/// A parameter `printFunction` counts toward its "every parameter is an untyped identifier"
/// test.
fn is_untyped_identifier_param(view: AstView<'_>, param: &ast::Expression) -> bool {
    matches!(&param.kind, ast::ExpressionKind::Identifier(id) if id.type_annotation(view).is_none())
}

/// Whether a callback argument of a plain call with `arg_count` arguments refuses the
/// expand-last hug — [`arrow_signature_refuses_hug`] or [`function_signature_refuses_hug`] by
/// the callback's kind.
///
/// The kind-agnostic entry point, so a hug state gates on one question rather than
/// re-deciding per callback kind. Every arm that reached for the arrow predicate alone left
/// the `function` spelling ungated.
pub(in crate::printer) fn callback_signature_refuses_hug(
    printer: &Printer<'_>,
    arg: &ast::Expression,
    arg_count: usize,
) -> bool {
    match arg.kind {
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            arrow_signature_refuses_hug(printer, printer.view.arrow_fn(arrow), arg.span)
        }
        ast::ExpressionKind::FunctionExpression(func) => {
            function_signature_refuses_hug(printer, printer.view.fn_expr(func), arg_count)
        }
        _ => false,
    }
}

/// Check if an expression has a huggable type annotation.
///
/// Parameters with huggable type annotations like `a?: { b: T }` should be hugged:
/// - The opening `{` stays on the same line as the parameter name
/// - The content expands internally
/// - The closing `}` comes on its own line
///
/// This matches Prettier's behavior where `fn(a?: {` stays together.
///
/// NOTE: Does NOT recurse into AssignmentPattern. When a param has a default value
/// like `a: { b: T } = {}`, the `= {}` prevents hugging — prettier breaks the
/// param list instead. Destructuring patterns with defaults (`{a, b} = {}`) are
/// handled separately by `is_huggable_pattern`.
///
/// Shared with the signature-param path (`build_signature_params_doc`) — see
/// `is_huggable_pattern`.
fn has_huggable_type_annotation(view: AstView<'_>, expr: &ast::Expression) -> bool {
    match &expr.kind {
        ast::ExpressionKind::Identifier(id) => id
            .type_annotation(view)
            .is_some_and(|ann| is_huggable_type(view, view.ty(ann.type_annotation))),
        _ => false,
    }
}

impl<'a> Printer<'a> {
    /// Run `ask` — a parameter list built only to be ASKED whether it will break — with
    /// `test_call_flat_params` cleared and `unforced` naming the literal whose authored
    /// expansion the question does not read ([`Self::unforced_param_type_literal`]),
    /// restoring both afterwards.
    ///
    /// The test-call flag is consumed by the first parameter list built under it, so the
    /// question must not take it from the build that prints: it asks the list as an ordinary
    /// one, and the printing build still finds the flag set.
    fn ask_signature_params(&self, unforced: Option<u32>, ask: impl FnOnce() -> bool) -> bool {
        let prev_flat = self.test_call_flat_params.replace(false);
        let prev_unforced = self.unforced_param_type_literal.replace(unforced);
        let answer = ask();
        self.unforced_param_type_literal.set(prev_unforced);
        self.test_call_flat_params.set(prev_flat);
        answer
    }

    /// Whether `arrow` has an empty parameter list with a comment inside its parens (or in the
    /// gap behind them) — the one signature prettier's `expandLastArg` / `expandFirstArg`
    /// printing does not flatten, since `printFunctionParameters` returns an empty list
    /// before its `removeLines`. **On page**: an owned comment occupies the line as well.
    pub(in crate::printer) fn arrow_empty_params_hold_comments(
        &self,
        arrow: &ast::ArrowFunctionExpression,
    ) -> bool {
        arrow.params.is_empty()
            && arrow
                .params_start
                .is_some_and(|open| self.has_comments_on_page_between(open, arrow.arrow_token))
    }

    /// Whether `arrow` has an empty parameter list with a comment INSIDE its parens
    /// (`(/* c */) =>`) — [`Self::arrow_empty_params_hold_comments`] without the gap behind
    /// them, which prints after the `)` with no break of its own (`() /* c */ =>`). Such a list
    /// is the hug's one breakable signature: `printDanglingCommentsInList` wraps the comment
    /// in softlines.
    pub(in crate::printer) fn arrow_empty_params_enclose_comments(
        &self,
        arrow: &ast::ArrowFunctionExpression,
    ) -> bool {
        // The wider window behind the `)` holds every comment the list does, so an empty one
        // settles it before the `)` scan runs.
        self.arrow_empty_params_hold_comments(arrow)
            && self.arrow_empty_params_enclose_comments_before(arrow, self.arrow_params_end(arrow))
    }

    /// [`Self::arrow_empty_params_enclose_comments`] given the list's end, `params_end`
    /// ([`Self::arrow_params_end`]), for a caller that has already located it.
    pub(super) fn arrow_empty_params_enclose_comments_before(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        params_end: Option<u32>,
    ) -> bool {
        if let (Some(open), Some(close)) = (arrow.params_start, params_end) {
            arrow.params.is_empty() && self.has_comments_on_page_between(open, close)
        } else {
            false
        }
    }

    /// Whether a function expression's empty parameter list encloses a comment
    /// (`function (/* c */) {…}`) — [`Self::arrow_empty_params_enclose_comments`]'s twin, on the
    /// same on-page axis.
    pub(in crate::printer) fn function_empty_params_enclose_comments(
        &self,
        function: &ast::FunctionExpression,
    ) -> bool {
        let (open, body) = (function.params_start, function.body.span.start);
        function.params.is_empty()
            && self.has_comments_on_page_between(open, body)
            && self
                .find_closing_paren(open, body)
                .is_some_and(|close| self.has_comments_on_page_between(open, close))
    }

    /// Whether both delimiter gaps around a lone parameter are free of comments to emit —
    /// the shared precondition of the sole-parameter hug at all three parameter builders.
    ///
    /// A comment in either gap declines the hug outright: the hug arm emits neither gap and
    /// must not grow an emitter for one, so an unclaimed gap would be a DROP
    /// (`docs/comments.md` hazard 4). The breakable path places it instead.
    ///
    /// `open` is the position the parameter's leading gap starts at (just past the `(`) and
    /// `close` the `)`. Either may be `None` when the caller could not locate its parens —
    /// the gap then collapses onto the parameter's own edge and is empty by construction.
    /// `comments_present` is the caller's zero-comment window gate, so a comment-free
    /// signature answers `true` without a search; a caller that has not computed one yet
    /// passes `true`.
    pub(in crate::printer) fn param_delimiter_gaps_empty(
        &self,
        param: &ast::Expression,
        open: Option<u32>,
        close: Option<u32>,
        comments_present: bool,
    ) -> bool {
        !comments_present
            || (open.is_none_or(|o| !self.has_comments_to_emit_between(o, param.span().start))
                && close.is_none_or(|c| !self.has_comments_to_emit_between(param.span().end, c)))
    }

    /// Prettier's **`shouldHugTheOnlyFunctionParameter`** (`print/function-parameters.js`):
    /// a lone parameter that is an object/array pattern, or carries an object-type
    /// annotation, hugs — `({` and `}: T)` stay welded to the signature while the pattern's
    /// own group breaks, instead of the parameter LIST breaking around it.
    ///
    /// Shared by all three parameter builders — the value-param path
    /// ([`Self::build_params_doc_with_comments`] — function declarations, expressions,
    /// methods, arrows), the signature path ([`Self::build_signature_params_doc`] — bodyless
    /// `declare`/overload functions and type-member method/call/construct signatures) and
    /// the function/constructor-TYPE path (`build_function_params_doc`), so the hug cannot
    /// drift between them; each hugs through [`Self::build_hugged_literal_param_doc`] and
    /// its own ordinary parameter doc.
    ///
    /// See [`Self::param_delimiter_gaps_empty`] for the comment precondition and
    /// [`Self::param_has_decorators`] for the decorator one (prettier's
    /// `hasNotParameterDecorator`: any decorator declines the hug, because the decorator
    /// and its binding form a group of their own that the hug cannot express).
    pub(in crate::printer) fn hugs_sole_parameter(
        &self,
        params: &[ast::Expression],
        open: Option<u32>,
        close: Option<u32>,
        comments_present: bool,
    ) -> bool {
        params.len() == 1
            && (is_huggable_pattern(self.view, &params[0])
                || has_huggable_type_annotation(self.view, &params[0]))
            && self.param_delimiter_gaps_empty(&params[0], open, close, comments_present)
            && !self.param_has_decorators(&params[0])
            && !self.param_annotation_holds_own_line_directive(&params[0])
    }

    /// Whether a lone parameter's annotation carries an honored own-line format-ignore
    /// directive — in its `:`→type gap, or inside that type's redundant paren shell
    /// ([`Printer::paren_interior_routed_inner`]).
    ///
    /// It declines the hug, the third precondition beside the two delimiter gaps and the
    /// decorator: the hug arm prints the `:`→literal run INLINE
    /// ([`Printer::build_hugged_literal_param_doc`]), which glues the directive to the
    /// parameter's `p:` — a placement tsv's own floor reads as inert, so the freeze is lost
    /// on the second pass and the author's bytes normalize once. The breakable path honors
    /// it through the annotation's own directive route, which is also where every other
    /// annotation position (a declarator, a class property, a signature member) honors it,
    /// so declining is what keeps the sole-parameter spelling agreeing with its siblings.
    fn param_annotation_holds_own_line_directive(&self, param: &ast::Expression) -> bool {
        let ast::ExpressionKind::Identifier(id) = &param.kind else {
            return false;
        };
        id.type_annotation(self.view).is_some_and(|ann| {
            let colon_end = ann.span.start + 1;
            self.member_gap_frozen(colon_end, self.view.ty(ann.type_annotation).span().start)
                || self
                    .paren_interior_routed_inner(self.view.ty(ann.type_annotation))
                    .is_some()
        })
    }
}
