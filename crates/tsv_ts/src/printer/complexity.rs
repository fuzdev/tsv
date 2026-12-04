// Assignment-layout complexity predicates over type annotations and destructuring targets.

use super::{Printer, unwrap_parenthesized};
use crate::ast;

impl<'a> Printer<'a> {
    /// Check if identifier has a complex type annotation (nested generics)
    ///
    /// Corresponds to prettier's `hasComplexTypeAnnotation`:
    /// - Type reference with >1 type parameters
    /// - At least one type param has nested generics OR is a conditional type
    ///
    /// Example: `Map<string, Array<number>>` - Map has 2 params, second has nested generic
    pub(crate) fn id_has_complex_type_annotation(&self, expr: &ast::Expression) -> bool {
        crate::__private::pattern_type_annotation(self.view, expr)
            .is_some_and(|ann| self.type_has_complex_annotation(self.view.ty(ann.type_annotation)))
    }

    /// Check if a type has complex nested type parameters
    ///
    /// Both arms ask the type *inside* any redundant paren shell (`unwrap_parenthesized`):
    /// prettier's AST holds no `TSParenthesizedType`, so its predicate sees the reference /
    /// conditional directly, and a shell the output strips must not flip the layout
    /// (`(A extends B ? C : D)` as an argument, `(Map<…>)` around the annotation).
    fn type_has_complex_annotation(&self, ts_type: &ast::TSType) -> bool {
        match unwrap_parenthesized(self.view, ts_type) {
            ast::TSType::TypeReference(type_ref) => {
                // Must have >1 type argument
                let &type_args = match &type_ref.type_arguments {
                    Some(args) => &args.params,
                    None => return false,
                };

                if type_args.len() <= 1 {
                    return false;
                }

                // At least one arg must have nested generics or be a conditional type
                self.view
                    .ty_list(type_args)
                    .iter()
                    .any(|&param| self.type_has_nested_generics(self.view.ty(param)))
            }
            _ => false,
        }
    }

    /// Check if a type has nested type parameters or is a conditional type
    fn type_has_nested_generics(&self, ts_type: &ast::TSType) -> bool {
        match unwrap_parenthesized(self.view, ts_type) {
            ast::TSType::TypeReference(type_ref) => {
                // Has type arguments means nested generics
                type_ref.type_arguments.is_some()
            }
            ast::TSType::Conditional(_) => true,
            _ => false,
        }
    }

    /// Check if a type alias has complex type parameters
    ///
    /// Corresponds to prettier's `isComplexTypeAliasParams`:
    /// - >1 type parameter
    /// - At least one has a constraint or default value
    ///
    /// Example: `type Foo<T extends string, U = number> = ...`
    pub(crate) fn type_alias_has_complex_params(
        &self,
        type_params: Option<&ast::TSTypeParameterDeclaration>,
    ) -> bool {
        let params = match type_params {
            Some(p) => self.view.type_params(p.params),
            None => return false,
        };

        if params.len() <= 1 {
            return false;
        }

        // At least one param has a constraint or default
        params
            .iter()
            .any(|param| param.constraint.is_some() || param.default.is_some())
    }

    /// Whether `expr` is a COMPLEX destructuring target — prettier's
    /// `isComplexDestructuring`: an object pattern with more than two properties, at
    /// least one of which is renamed (not shorthand) or carries a default.
    ///
    /// Example: `const { a, b = 1, c } = obj` — 3 properties, one has a default.
    ///
    /// The two hosts prettier asks it for are the two this serves: a declarator's `id`
    /// and an assignment expression's `left` (`isAssignmentOrVariableDeclarator`). Both
    /// answer it the same way — `AssignmentLeft::ComplexPattern` / the declarator's
    /// break-lhs arm — so keep them in step: a rule added to one is a rule missing from
    /// the other.
    ///
    /// A compound operator's object LITERAL left answers it too, as the pattern prettier's
    /// parser reads there ([`Printer::build_compound_target_doc`]): a renamed property, or a
    /// shorthand with a default, which the literal holds as an `=` assignment.
    pub(crate) fn is_complex_destructuring_target(&self, expr: &ast::Expression) -> bool {
        if let ast::ExpressionKind::ObjectExpression(obj) = &expr.kind {
            return obj.properties.len() > 2
                && self
                    .view
                    .obj_props(obj.properties)
                    .iter()
                    .any(|prop| match prop {
                        ast::ObjectProperty::Property(p) => {
                            !p.shorthand
                                || matches!(
                                    self.view.expr(p.value).kind,
                                    ast::ExpressionKind::AssignmentExpression(_)
                                )
                        }
                        ast::ObjectProperty::SpreadElement(_) => false,
                    });
        }
        let ast::ExpressionKind::ObjectPattern(obj) = &expr.kind else {
            return false;
        };

        if obj.properties.len() <= 2 {
            return false;
        }

        // At least one property has a default value or is not shorthand
        self.view.pat_props(obj.properties).iter().any(|prop| {
            match prop {
                ast::ObjectPatternProperty::Property(p) => {
                    // Has default if value is AssignmentPattern
                    let has_default = matches!(
                        self.view.expr(p.value).kind,
                        ast::ExpressionKind::AssignmentPattern(_)
                    );
                    // Not shorthand if key != value
                    let not_shorthand = !p.shorthand;
                    has_default || not_shorthand
                }
                ast::ObjectPatternProperty::RestElement(_) => false,
            }
        })
    }

    /// Find the position of `=` character in the source between two positions
    /// Skips over comments to avoid matching `=` inside them.
    /// Also skips `==` and `===` comparison operators (we want assignment `=`).
    pub(crate) fn find_equals_position(&self, start: u32, end: u32) -> u32 {
        let bytes = self.source.as_bytes();
        let start_pos = start as usize;
        let end_pos = end as usize;
        let mut i = start_pos;

        while i < end_pos {
            if let Some(new_i) = tsv_lang::source_scan::skip_comment(bytes, i, end_pos) {
                i = new_i;
                continue;
            }
            // Check for assignment `=` (not `==` or `===`)
            if bytes[i] == b'=' && (i + 1 >= end_pos || bytes[i + 1] != b'=') {
                return i as u32;
            }
            i += 1;
        }
        // Fallback: return midpoint if `=` not found
        usize::midpoint(start_pos, end_pos) as u32
    }
}
