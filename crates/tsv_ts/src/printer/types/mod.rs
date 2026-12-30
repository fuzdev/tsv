// Type annotation printing for TypeScript
//
// Handles printing of TypeScript-specific type syntax:
// - Type annotations (: Type)
// - Type keywords (number, string, boolean, etc.)
// - Complex types (unions, intersections, generics, etc.)
//
// This module coordinates type printing and delegates to specialized submodules:
// - helpers.rs: Standalone helper functions (parenthesization, unwrapping)
// - type_params.rs: Type parameter declarations and instantiation
// - type_annotation.rs: Type annotations (`: Type`)
// - type_arguments.rs: Type-argument instantiation (`<T, U>`) rendering
// - type_members.rs: Type literal members (PropertySignature, MethodSignature, etc.)
// - type_literal.rs: Type literals (`{ a: T }`) and object alignment
// - function_types.rs: Function types, constructor types, signature params
// - union_intersection/: Union and intersection types
// - return_brace.rs: The sole-parameter signature whose return type's brace type breaks
// - composite.rs: Conditional, mapped, tuple, array types
// - head_memo.rs: The per-call memo of the leading-edge descent
// - literal_types.rs: Literal types (string, number, template literal)
// - postfix.rs: Array and indexed access types
// - keyword_types.rs: Types led or joined by a keyword
// - import_type.rs: Import types
// - tuple_elements.rs: The element forms only a tuple holds
// - leading_edge.rs: The leading edge of a type
// - stripped_shells.rs: A redundant paren shell the output drops, and the operator or keyword gap its comments move to
// - paren_shells.rs: Paren pairs the output keeps
// - transparent.rs: Reading through what does not print

mod composite;
pub(in crate::printer) mod function_types;
mod head_memo;
pub(in crate::printer) mod helpers;
mod import_type;
mod keyword_types;
mod leading_edge;
mod literal_types;
mod paren_shells;
mod postfix;
mod return_brace;
mod stripped_shells;
mod transparent;
mod tuple_elements;
mod type_annotation;
mod type_arguments;
mod type_literal;
mod type_members;
mod type_params;
mod union_intersection;

use leading_edge::{EdgeRun, HeadRegion, HeadStep};
use postfix::ArrayTypeHead;
pub(in crate::printer) use stripped_shells::{
    KeywordValueHead, TrailingBlock, prefix_operator_shell_pair,
};
// Named only by intra-doc links elsewhere; no code path imports it.
#[cfg(doc)]
pub(in crate::printer) use stripped_shells::StrippedParenHang;

// Re-export public items from helpers
pub(super) use helpers::unwrap_parenthesized;

// The array-suffix layout verdict, shared with the type-alias `=` gate
// (`statements/type_declarations.rs`) so the emitter and the gate cannot disagree.
pub(in crate::printer) use composite::ArraySuffixLayout;
pub(in crate::printer) use head_memo::HeadMemo;

// The union value doc an operator seam prints — the alias `=`, the annotation `:`, the
// function-type `=>` and the mapped value — carrying whether it hugs, so the seam's layout
// and the union's cannot disagree.
pub(in crate::printer) use union_intersection::UnionValueDoc;

pub(crate) use type_annotation::{ArrowTailShell, arrow_return_may_take_tight_pair};
pub(in crate::printer) use type_arguments::ShiftRescan;

// Re-export for submodules to use `super::X` instead of `super::super::X`
pub(super) use super::StandaloneGlue;
pub(super) use super::comments::BlankRule;
pub(super) use super::{CommentFilter, CommentSpacing, Printer};

use crate::ast::TSType;
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// [`Printer::build_type_doc`]'s fanout probe.
fn probe_type_build(ts_type: &TSType) {
    tsv_lang::fanout_probe::build(tsv_lang::fanout_probe::Build::Type, ts_type, || {
        let span = ts_type.span();
        (span.start, span.end)
    });
}

impl<'a> Printer<'a> {
    //
    // Main Type Doc Builders
    //

    /// Build a Doc for a TypeScript type expression.
    ///
    /// A `TypeReference`'s own type arguments always break internally when too wide
    /// (`Promise<LongType | null>` breaks inside the `<>`) — `build_type_arguments_doc` is the
    /// single builder for every type-argument position, so no caller has to opt into that.
    pub(in crate::printer) fn build_type_doc(&self, ts_type: &TSType) -> DocId {
        probe_type_build(ts_type);
        self.build_type_doc_probed(ts_type)
    }

    /// [`Self::build_type_doc`] past its fanout probe, which the caller has taken.
    fn build_type_doc_probed(&self, ts_type: &TSType) -> DocId {
        let d = self.d();
        match ts_type {
            TSType::Keyword(kw) => d.text(kw.kind.as_str()),
            TSType::Literal(lit) => self.build_literal_type_doc(lit),
            TSType::Array(_) | TSType::IndexedAccess(_) => self.build_postfix_type_doc(ts_type),
            TSType::Union(u) => self.build_union_type_doc(u),
            // Default trailing-prefix context; own-line element callers (tuple) invoke
            // `build_intersection_type_doc` directly with `own_line = true`.
            TSType::Intersection(i) => self.build_intersection_type_doc(i, true, false),
            TSType::TypeReference(r) => {
                let name_doc = self.build_entity_name_doc(&r.type_name);
                match &r.type_arguments {
                    // A bare name is its own doc — no buffer.
                    None => name_doc,
                    Some(type_args) => {
                        let mut parts: DocBuf = smallvec![name_doc];
                        // Preserve comments before type args: `Map/* c */ <string, number>`
                        if let Some(doc) = self.build_name_to_type_params_comments_opt(
                            r.type_name.span().end,
                            type_args.span.start,
                            CommentSpacing::Trailing,
                        ) {
                            parts.push(doc);
                        }
                        parts.push(self.build_type_arguments_doc(type_args, ShiftRescan::Splits));
                        d.concat(&parts)
                    }
                }
            }
            TSType::TypeLiteral(t) => self.build_type_literal_doc(t),
            &TSType::Function(_, f) => self.build_function_type_doc(self.view.fn_type(f)),
            &TSType::Constructor(_, c) => self.build_constructor_type_doc(self.view.ctor_type(c)),
            TSType::Tuple(t) => self.build_tuple_type_doc(t),
            // Parenthesized types: unwrap, preserving any comments inside the parens.
            // Parent contexts (IndexedAccess, Array, TypeOperator) add parens when
            // needed based on the inner type.
            TSType::Parenthesized(p) => self.build_parenthesized_type_unwrap_doc(p),
            TSType::TypePredicate(p) => self.build_type_predicate_doc(p),
            TSType::Conditional(c) => {
                // Conditional types use width-aware wrapping:
                // When broken, ternary arms are indented:
                //   check extends extends_type
                //     ? true_type
                //     : false_type
                //
                // The outer-most conditional is wrapped in a group. Nested conditionals
                // (in true_type or false_type) are NOT wrapped in their own group - they
                // inherit breaking from the parent. This matches prettier's behavior.
                d.group(self.build_conditional_type_doc_inner(c))
            }
            TSType::Mapped(m) => self.build_mapped_type_doc(m),
            TSType::TypeOperator(o) => self.build_type_operator_doc(o),
            &TSType::Import(_, i) => self.build_import_type_doc(self.view.import_type(i)),
            TSType::TypeQuery(q) => self.build_type_query_doc(q),
            TSType::Rest(r) => self.build_rest_type_doc(r),
            TSType::Optional(o) => self.build_optional_type_doc(o),
            TSType::NamedTupleMember(n) => self.build_named_tuple_member_doc(n),
            &TSType::Infer(_, i) => self.build_infer_type_doc(self.view.infer_type(i)),
            TSType::ThisType(_) => d.text("this"),
        }
    }
}
