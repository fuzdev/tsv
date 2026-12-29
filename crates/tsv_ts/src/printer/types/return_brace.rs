// A signature whose return type holds a brace type that breaks for width: the sole parameter stays on the signature's line.

use super::Printer;
use super::function_types::should_group_function_parameters;
use super::helpers::{is_huggable_type, is_simple_type_arg};
use crate::ast::{self, TSType, TyId};
use smallvec::SmallVec;
use tsv_lang::doc::arena::DocId;

/// How many type lists deep a brace type's line is read. A deeper one is left to the
/// parameter break: no return type a reader meets nests further, and a gate's probe pads at
/// most four levels past its own ([`tsv_lang::doc::arena::DocArena::line_probe`]).
const MAX_LIST_DEPTH: usize = 5;

/// The line one brace type of a return type stands on once every type list around it has
/// broken, flat: where it overflows, the brace type breaks.
struct BraceLine {
    /// Indent levels below the signature's own line, at least one.
    depth: usize,
    /// The line, its comma included.
    doc: DocId,
    /// Whether the line runs on into what follows the signature (`{ … } {`).
    continues: bool,
}

type BraceLines = SmallVec<[BraceLine; 2]>;

impl<'a> Printer<'a> {
    /// The parameters and return type of a signature, for the caller's signature group.
    ///
    /// Prettier's `printReturnType` pair: the parameters group on their own where
    /// [`should_group_function_parameters`] says so, and otherwise break with the signature
    /// group. Every signature shape builds through here (function declarations, class and
    /// object methods, function expressions, type members, bodyless signatures, function and
    /// constructor types), so none can answer the question its own way.
    ///
    /// `gaps_start` is where the signature's own gaps begin: its type parameters or its `(`.
    pub(in crate::printer) fn build_signature_core_doc(
        &self,
        params_doc: DocId,
        return_doc: Option<DocId>,
        params: &[ast::Expression],
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        return_type: Option<&ast::TSTypeAnnotation>,
        gaps_start: u32,
    ) -> DocId {
        let d = self.d();
        let (Some(return_type), Some(return_doc)) = (return_type, return_doc) else {
            return params_doc;
        };
        if should_group_function_parameters(
            self.view,
            params,
            type_parameters,
            Some(return_type),
            Some(return_doc),
            d,
        ) {
            return d.concat(&[d.group(params_doc), return_doc]);
        }
        let plain = d.concat(&[params_doc, return_doc]);
        self.build_return_brace_states(
            plain,
            params_doc,
            return_doc,
            params,
            type_parameters,
            return_type,
            gaps_start,
        )
        .unwrap_or(plain)
    }

    /// The settled layout of a signature whose return type holds a brace type
    /// (`Promise<{ … }>`) that will break for width, ahead of its broken-out parameters.
    ///
    /// Prettier asks whether the return type *is* broken (`willBreak`), so a flat `{ … }` too
    /// wide for its line breaks the parameters out first and then itself; its next pass reads
    /// the `{` as authored open and brings the parameter back. tsv asks whether a brace type
    /// *will* break under the broken-out parameters and prints the second form at once. The
    /// question is one of width, so it is a gate on the line each brace type stands on in that
    /// layout ([`Self::return_brace_on_own_line`]); any line overflowing admits the state.
    ///
    /// The state is the signature group broken with the parameters grouped on their own —
    /// what [`Self::build_signature_core_doc`] builds for a return type authored open. Nothing
    /// is rebuilt under an assumption: the parameters' line is longer than the gated one, so
    /// the brace type breaks there too.
    ///
    /// `None` where the question does not arise: no brace type whose line can be read, a hugged
    /// parameter that prints an object type or an array pattern (it never breaks out), a
    /// decorated parameter, a break the parameters force, a comment in a gap.
    #[expect(clippy::too_many_arguments)] // the signature's docs beside the nodes they print
    fn build_return_brace_states(
        &self,
        plain: DocId,
        params_doc: DocId,
        return_doc: DocId,
        params: &[ast::Expression],
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        return_type: &ast::TSTypeAnnotation,
        gaps_start: u32,
    ) -> Option<DocId> {
        let [param] = params else {
            return None;
        };
        let ty = self.view.ty(return_type.type_annotation);
        if !may_hold_brace_type(ty)
            || self.measuring_return_brace.get()
            || !super::function_types::type_params_allow_grouping(self.view, type_parameters)
        {
            return None;
        }
        let d = self.d();
        if d.will_break(plain)
            || self.param_has_decorators(param)
            || self.has_comments_on_page_between(gaps_start, return_type.span.end)
        {
            return None;
        }

        // The probes build a type again; a signature inside one is measured flat, so it takes
        // no states of its own and the rebuilds do not multiply with nesting.
        self.measuring_return_brace.set(true);
        let mut lines = BraceLines::new();
        let own_line = match self.unwrap_redundant_parens(ty) {
            TSType::Union(union) if !self.union_prints_hugged(union) => {
                self.push_union_member_lines(union, 1, true, &mut lines);
                false
            }
            ty => self.return_brace_on_own_line(ty, 0, &mut lines),
        };
        self.measuring_return_brace.set(false);

        if !own_line && lines.is_empty() {
            return None;
        }
        let closer = self.broken_params_closer_doc(param)?;
        let settled = d.group_break(d.concat(&[d.group(params_doc), return_doc]));
        let mut states: SmallVec<[DocId; 4]> = SmallVec::new();
        states.push(plain);
        if own_line {
            let probe = d.concat(&[closer, return_doc]);
            states.push(d.gated_state_when_own_line_overflows(probe, settled));
        }
        for line in lines {
            let probe = if line.continues {
                line.doc
            } else {
                d.line_probe(line.depth - 1, line.doc)
            };
            states.push(d.gated_state(probe, settled));
        }
        states.push(plain);
        Some(d.conditional_group(&states))
    }

    /// What closes a broken-out sole parameter ahead of the return type: `)`, or a hugged
    /// object pattern's `}: Props)`. `None` for a parameter that hugs some other way, whose
    /// list never breaks around it.
    fn broken_params_closer_doc(&self, param: &ast::Expression) -> Option<DocId> {
        let d = self.d();
        if !self.hugs_sole_parameter(std::slice::from_ref(param), None, None, false) {
            return Some(d.text(")"));
        }
        let ast::ExpressionKind::ObjectPattern(pattern) = &param.kind else {
            return None;
        };
        match pattern.type_annotation(self.view) {
            None => Some(d.text("})")),
            Some(ann) if is_huggable_type(self.view, self.view.ty(ann.type_annotation)) => None,
            Some(ann) => Some(d.concat(&[
                d.text("}"),
                self.build_type_annotation_doc(ann),
                d.text(")"),
            ])),
        }
    }

    /// Whether a brace type of `ty` breaks on the line `ty` itself starts on, nothing on that
    /// line able to break ahead of it; the brace types that stand on lines of their own, inside
    /// a type list `depth` levels down, are pushed to `lines`.
    ///
    /// The brace type itself, and what holds one without a break of its own around it: an array
    /// or a type operator over it, an indexed access into it, a type predicate, a hugged union
    /// (`{ … } | null`, `Promise<{ … }> | null`), an intersection with one simple member, the
    /// return of a parameterless function type (or one whose return *is* the brace type), and
    /// the `<…>` that hugs it ([`Self::sole_type_arg_hug_break`]). A `<…>` that does not hug,
    /// and a tuple, break their elements onto lines of their own.
    ///
    /// Anything else answers `false`, which leaves the signature its parameter break: say an
    /// intersection of two brace types (which of them breaks changes once the parameter is
    /// back on the line), a longer one, a conditional type, an operand in a pair its position
    /// requires.
    fn return_brace_on_own_line(&self, ty: &TSType, depth: usize, lines: &mut BraceLines) -> bool {
        // An operand whose required pair the operator prints is not read.
        let operand = |id: TyId| {
            let ty = self.unwrap_redundant_parens(self.view.ty(id));
            (!matches!(
                ty,
                TSType::Union(_)
                    | TSType::Intersection(_)
                    | TSType::Function(..)
                    | TSType::Constructor(..)
                    | TSType::Conditional(_)
            ))
            .then_some(ty)
        };
        match self.unwrap_redundant_parens(ty) {
            TSType::TypeLiteral(literal) => !literal.members.is_empty(),
            TSType::Mapped(_) => true,
            TSType::Array(array) => operand(array.element_type)
                .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines)),
            TSType::TypeOperator(operator) => operand(operator.type_annotation)
                .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines)),
            TSType::IndexedAccess(access) => {
                is_simple_type_arg(self.view, self.view.ty(access.index_type))
                    && operand(access.object_type)
                        .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines))
            }
            TSType::TypePredicate(predicate) => predicate
                .type_annotation
                .is_some_and(|ty| self.return_brace_on_own_line(self.view.ty(ty), depth, lines)),
            TSType::Union(union) => {
                self.union_prints_hugged(union)
                    && self.view.ty_list(union.types).iter().any(|&member| {
                        match self.unwrap_redundant_parens(self.view.ty(member)) {
                            ty @ (TSType::TypeLiteral(_) | TSType::TypeReference(_)) => {
                                self.return_brace_on_own_line(ty, depth, lines)
                            }
                            _ => false,
                        }
                    })
            }
            TSType::Intersection(intersection) => match self.view.ty_list(intersection.types) {
                &[first, second] => {
                    let (first, second) = (self.view.ty(first), self.view.ty(second));
                    (self.is_brace_type(first) && is_simple_type_arg(self.view, second))
                        || (is_simple_type_arg(self.view, first) && self.is_brace_type(second))
                }
                _ => false,
            },
            &TSType::Function(_, id) => {
                let function = self.view.fn_type(id);
                self.function_return_brace_on_own_line(
                    function.type_parameters.as_ref(),
                    self.view.exprs(function.params),
                    &function.return_type,
                    depth,
                    lines,
                )
            }
            &TSType::Constructor(_, id) => {
                let constructor = self.view.ctor_type(id);
                self.function_return_brace_on_own_line(
                    constructor.type_parameters.as_ref(),
                    self.view.exprs(constructor.params),
                    &constructor.return_type,
                    depth,
                    lines,
                )
            }
            TSType::TypeReference(reference) => {
                self.type_args_brace_on_own_line(reference.type_arguments.as_ref(), depth, lines)
            }
            &TSType::Import(_, id) => self.type_args_brace_on_own_line(
                self.view.import_type(id).type_arguments.as_ref(),
                depth,
                lines,
            ),
            TSType::Tuple(tuple) => {
                self.push_list_lines(self.view.ty_list(tuple.element_types), depth, false, lines);
                false
            }
            TSType::NamedTupleMember(member) => operand(member.element_type)
                .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines)),
            TSType::Rest(rest) => operand(rest.type_annotation)
                .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines)),
            TSType::Optional(optional) => operand(optional.type_annotation)
                .is_some_and(|ty| self.return_brace_on_own_line(ty, depth, lines)),
            _ => false,
        }
    }

    /// [`Self::return_brace_on_own_line`] of a function or constructor type. One parameter is
    /// read only ahead of a brace type itself, which groups it; any other list can break first.
    fn function_return_brace_on_own_line(
        &self,
        type_parameters: Option<&ast::TSTypeParameterDeclaration>,
        params: &[ast::Expression],
        return_type: &ast::TSTypeAnnotation,
        depth: usize,
        lines: &mut BraceLines,
    ) -> bool {
        let ty = self.view.ty(return_type.type_annotation);
        match params {
            _ if type_parameters.is_some() => false,
            [] => self.return_brace_on_own_line(ty, depth, lines),
            [param] => {
                self.is_brace_type(ty)
                    && matches!(&param.kind, ast::ExpressionKind::Identifier(id)
                    if id.type_annotation(self.view).is_none_or(|ann| {
                        is_simple_type_arg(self.view, self.view.ty(ann.type_annotation))
                    }))
            }
            _ => false,
        }
    }

    /// [`Self::return_brace_on_own_line`] of a reference's `<…>`.
    fn type_args_brace_on_own_line(
        &self,
        args: Option<&ast::TSTypeParameterInstantiation>,
        depth: usize,
        lines: &mut BraceLines,
    ) -> bool {
        let Some(args) = args else {
            return false;
        };
        if self.sole_type_arg_hug_break(args).is_some() {
            return true;
        }
        self.push_list_lines(self.view.ty_list(args.params), depth, true, lines);
        false
    }

    /// The lines the elements of a broken type list take one level below `depth`. A union that
    /// is a sole type argument breaks into its members there.
    fn push_list_lines(
        &self,
        elements: &[TyId],
        depth: usize,
        type_args: bool,
        lines: &mut BraceLines,
    ) {
        let depth = depth + 1;
        if depth > MAX_LIST_DEPTH {
            return;
        }
        let d = self.d();
        for (i, &element) in elements.iter().enumerate() {
            let ty = self.view.ty(element);
            if type_args
                && elements.len() == 1
                && let TSType::Union(union) = self.unwrap_redundant_parens(ty)
                && !self.union_prints_hugged(union)
            {
                self.push_union_member_lines(union, depth, false, lines);
            } else if self.return_brace_on_own_line(ty, depth, lines) {
                let line = self.build_type_doc(ty);
                lines.push(BraceLine {
                    depth,
                    doc: if i + 1 < elements.len() {
                        d.concat(&[line, d.text(",")])
                    } else {
                        line
                    },
                    continues: false,
                });
            }
        }
    }

    /// The lines a broken union's members take at `depth`, each behind its `| `. Only a member
    /// that breaks on that line is read; one that needs a pair in a union is not.
    /// `signature_end` says the last member's line runs on into what follows the signature.
    fn push_union_member_lines(
        &self,
        union: &ast::TSUnionType,
        depth: usize,
        signature_end: bool,
        lines: &mut BraceLines,
    ) {
        let d = self.d();
        let members = self.view.ty_list(union.types);
        for (i, &member) in members.iter().enumerate() {
            let ty = self.unwrap_redundant_parens(self.view.ty(member));
            if matches!(
                ty,
                TSType::Union(_)
                    | TSType::Intersection(_)
                    | TSType::Function(..)
                    | TSType::Constructor(..)
            ) {
                continue;
            }
            // Lines inside the member sit past the union's own alignment.
            let inside = lines.len();
            let on_own_line = self.return_brace_on_own_line(ty, depth, lines);
            lines.truncate(inside);
            if on_own_line {
                lines.push(BraceLine {
                    depth,
                    doc: d.concat(&[d.text("| "), self.build_type_doc(ty)]),
                    continues: signature_end && i + 1 == members.len(),
                });
            }
        }
    }

    /// Whether `ty` is a brace type with something to break: a non-empty object type or a
    /// mapped type.
    fn is_brace_type(&self, ty: &TSType) -> bool {
        match self.unwrap_redundant_parens(ty) {
            TSType::TypeLiteral(literal) => !literal.members.is_empty(),
            TSType::Mapped(_) => true,
            _ => false,
        }
    }
}

/// Whether `ty`'s kind can hold a brace type — the cheap refusal ahead of every scan: a
/// keyword, a literal or a bare reference is what most signatures return.
fn may_hold_brace_type(ty: &TSType) -> bool {
    match ty {
        TSType::Keyword(_)
        | TSType::Literal(_)
        | TSType::ThisType(_)
        | TSType::TypeQuery(_)
        | TSType::Infer(..)
        | TSType::Conditional(_) => false,
        TSType::TypeReference(reference) => reference.type_arguments.is_some(),
        _ => true,
    }
}
