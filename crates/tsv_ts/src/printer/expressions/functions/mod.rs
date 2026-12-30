// Function expression printing for TypeScript
//
// This module handles function-related expressions:
// - Arrow function expressions (async, parameters, return types, body)
// - Function expressions (parameters, return types, body)
//
// Note: Block statements are in blocks.rs as a reusable utility
//
// ## Module Organization
//
// - `arrow_body` - arrow bodies: the wrapping builder, expression and block bodies, gap comments
// - `arrow_chain` - curried arrow chains: chain contexts, the stacked layout, the chain doc
// - `hug` - hug predicates for signatures, sole parameters and return types
// - `params` - function parameter lists and their comment seams
// - `signature` - arrow and function signature pieces, end offsets, breaking-comment gates

use crate::ast;
use crate::ast::AstView;
use crate::printer::ArrowChainContext;
use crate::printer::class_common::ClassHeaderOptions;
use crate::printer::class_common::ClassTypeParamsGap;
use crate::printer::class_expr_has_decorators;
use crate::printer::needs_parens::leftmost_no_lookahead;
use crate::printer::statements::function::FunctionHeadModifier;
use crate::printer::{Printer, is_multiline_template_expression};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::{DocArena, DocId};
use tsv_lang::source_scan::has_newline_before_position;

mod arrow_body;
mod arrow_chain;
mod hug;
mod params;
mod signature;

pub(in crate::printer) use hug::{SoleParamForm, SoleParamShape};
// Named only by intra-doc links elsewhere; no code path imports it.
#[cfg(doc)]
pub(in crate::printer) use hug::SoleParamLiteral;
pub(in crate::printer) use hug::{
    arrow_signature_refuses_hug, callback_signature_refuses_hug, flat_sole_param_literal,
    function_return_hug_break, nested_member_lines, sole_param_literal, width_broken_param_types,
};
pub(in crate::printer) use signature::{arrow_signature_has_breaking_comments, arrow_token_end};

/// Whether an arrow body stays on the `=>` line for a reason that a forced chain break
/// cannot overrule — the two unconditional disjuncts of prettier's `shouldPutBodyOnSameLine`
/// (`print/arrow-function.js`):
///
/// - `shouldAlwaysAddParens` — a **sequence** body, which hugs "so that the required
///   parentheses end up on their own lines". Its parens are the sequence's own hanging
///   layout ([`SeqLayout::Hanging`](crate::printer::expressions::operators::SeqLayout::Hanging));
///   breaking after the `=>` would put the `(` on the body's line and lose that shape.
/// - `mayBreakAfterShortPrefix` — an **object**, **array** or nested **arrow** body (block
///   bodies are handled by their own arm), plus `isTemplateOnItsOwnLine`: a multiline
///   template hugs when its backtick shares the `=>`'s line and breaks when the author put it
///   on its own, which keeps both authorings stable.
///
/// ⚠️ **One rule, two printers.** The plain arrow body ([`Printer::build_arrow_expression_body`])
/// and the curried chain's ([`Printer::build_arrow_chain_doc`]) are twins over prettier's one
/// `shouldPutBodyOnSameLine`, and they have already drifted: the chain builder was missing
/// the sequence disjunct, so a chain broken by `arrow_chain_should_break` hung `(a, b)` on
/// the next line while its twin hugged it. Add a body kind here, not at a call site.
///
/// Read through [`Printer::arrow_body_hugs`], which subtracts the one body whose doc opens
/// with a hoisted run — a kind belongs here, the run exclusion there.
///
/// The third disjunct is deliberately NOT here: `shouldAddParensIfNotBreak` (a ternary body)
/// is the one prettier gates on `!shouldBreakChain`, and it renders differently besides —
/// parens in the flat form only ([`ternary_body_parens_group`]) — so each printer states it
/// as its own arm.
fn arrow_body_always_hugs(view: AstView<'_>, expr: &ast::Expression, source: &str) -> bool {
    matches!(
        expr.kind,
        ast::ExpressionKind::SequenceExpression(_)
            | ast::ExpressionKind::ObjectExpression(_)
            | ast::ExpressionKind::ArrayExpression(_)
            | ast::ExpressionKind::ArrowFunctionExpression(_)
    ) || (is_multiline_template_expression(view, expr)
        && !has_newline_before_position(source, expr.span().start))
}

/// Span of the node at an expression's leftmost (no-lookahead) position that an arrow
/// body must parenthesize, or `None` if the leftmost token needs no pair.
///
/// Two node kinds qualify, for one reason — a concise body cannot START with their first
/// token, so the pair goes around *just that node*:
///
/// - an **object literal**, whose `{` is ambiguous with a block body — `{} as T`,
///   `{}.prop`, `{} && a`, `{} ? a : b`, `{}.b++`;
/// - a **decorated class expression**, whose `@` is not a token `ConciseBody` admits —
///   `@dec class {}.k`, `@dec class {}()`, `@dec class {} ? a : b`, and the rest of the
///   same eight shapes. An *undecorated* `class {}` opens a concise body fine and stays
///   bare, as prettier keeps it.
///
/// Delegates to the shared `leftmost_no_lookahead` walk (prettier's
/// `startsWithNoLookaheadToken`, also used by the expression-statement paren path) and
/// keeps the result only when it is one of those two. Assignment and sequence *bodies* are
/// excluded — they get whole-body parens instead — matching prettier's
/// needs-parentheses.js arrow-body carve-out (which still recurses through *nested*
/// assignments/sequences, so the carve-out guards only the top-level body type).
///
/// Returns the node's span so the printer wraps exactly it (keyed by span, robust to a
/// chain rebuilding its base across conditional-group variants) and never a same-shaped
/// node nested deeper.
fn leftmost_arrow_body_parens_span(view: AstView<'_>, expr: &ast::Expression) -> Option<Span> {
    if matches!(
        expr.kind,
        ast::ExpressionKind::AssignmentExpression(_) | ast::ExpressionKind::SequenceExpression(_)
    ) {
        return None;
    }
    let leftmost = leftmost_no_lookahead(view, expr);
    match &leftmost.kind {
        ast::ExpressionKind::ObjectExpression(_) => Some(leftmost.span),
        &ast::ExpressionKind::ClassExpression(c)
            if class_expr_has_decorators(view, view.class_expr(c)) =>
        {
            Some(leftmost.span)
        }
        _ => None,
    }
}

/// Join a curried chain's head signatures with ` =>` and each gap's own tail — a bare
/// `line`, or that gap's `=>`-glued comment run plus the break it forces
/// ([`Printer::push_arrow_gap_glued_head`]).
///
/// A per-gap separator rather than one shared `join_doc`: the `=>` a glued run belongs to
/// lives in the separator here, so the run cannot ride the following signature the way it
/// does at every other arrow gap.
///
/// `tails[i]` sits between `sigs[i]` and `sigs[i + 1]`; a short slice falls back to a plain
/// `line`, which is what the uncommented chain has always emitted.
fn join_arrow_chain_heads(d: &DocArena, sigs: &[DocId], tails: &[DocId]) -> DocId {
    let mut parts = DocBuf::with_capacity(sigs.len().saturating_mul(3).saturating_sub(2));
    for (i, &sig) in sigs.iter().enumerate() {
        if i > 0 {
            parts.push(d.text(" =>"));
            parts.push(tails.get(i - 1).copied().unwrap_or_else(|| d.line()));
        }
        parts.push(sig);
    }
    d.concat(&parts)
}

/// What [`Printer::push_arrow_gap_glued_head`] emitted onto the `=>` line, and what its
/// caller still owes below. Its existence IS the "something was glued" answer — the
/// emitter returns `None` when it pushed nothing, so there is no state in which a caller
/// can read a resume position that never moved.
struct ArrowGapGluedHead {
    /// Where the remaining, own-line run resumes — past the `//` that ended the `=>` line.
    resume: u32,
    /// An author blank between that `//` and what follows it, which only this seam can
    /// emit.
    blank_below: bool,
}

/// Prepend an optional leading comment run to a doc, allocating nothing when there is none.
///
/// One spelling for every consumer of an [`Printer::arrow_gap_leading_run`]-shaped
/// `Option`: [`Printer::build_arrow_body_doc_with_leading`] (which decides which side of the
/// body's parens the run belongs on), the arm that emits its paren tokens itself, the
/// block-body own-line arm, and the chain's inter-head gap. The no-run case must stay
/// node-free: this sits on the arrow-body hot path.
#[inline]
pub(in crate::printer) fn prepend_leading(
    d: &DocArena,
    leading: Option<DocId>,
    doc: DocId,
) -> DocId {
    match leading {
        Some(run) => d.concat(&[run, doc]),
        None => doc,
    }
}

/// Prettier's `shouldAddParensIfNotBreak` for a ternary arrow body: the parens exist only in
/// the FLAT rendering and are dropped the moment the group breaks, the body hanging on its own
/// line instead.
///
/// Both terminal-body printers build exactly this — the plain arrow body
/// ([`Printer::build_arrow_expression_body`]) and the curried chain's
/// ([`Printer::build_arrow_chain_doc`]). Only their `will_break` fallback differs
/// (`hang_after_operator` vs `indent_line`), so that stays at each site; the leading `" "` is
/// each caller's too, since one pushes into a buffer and the other returns a concat.
///
/// ⚠️ The third ternary-paren site is **not** this shape and must not be folded in:
/// [`Printer::build_arrow_body_doc_with_leading`] uses a bare `if_break(body, parens(body))`
/// with no group, indent or softline, because its callers have already forced a break. It reads
/// like the same rule and would change layout.
fn ternary_body_parens_group(d: &DocArena, body: DocId) -> DocId {
    d.group(d.concat(&[
        d.if_break(d.empty(), d.text("(")),
        d.indent(d.concat(&[d.softline(), body])),
        d.if_break(d.empty(), d.text(")")),
    ]))
}

/// [`ternary_body_parens_group`] with the space after `=>` inside its flat half (` (`): the
/// plain arrow body's form when a comment run the author broke after leads the body, whose
/// broken layout puts nothing past `=>` on its line (prettier's own-line arm). Measured from
/// the signature, the group in break mode then adds no column past `=>`.
fn ternary_body_parens_group_spaced(d: &DocArena, body: DocId) -> DocId {
    d.group(d.concat(&[
        d.if_break(d.empty(), d.text(" (")),
        d.indent(d.concat(&[d.softline(), body])),
        d.if_break(d.empty(), d.text(")")),
    ]))
}

/// Walk a curried arrow chain's heads from `head` inwards, calling `visit` with each head
/// and the **previous** head's `=>` end (`None` at the chain's own head, whose leading gap
/// belongs to the enclosing site), and returning the terminal non-arrow body.
///
/// One walk, two consumers: [`Printer::build_arrow_chain_doc`] builds a signature per head,
/// and [`Printer::chain_comment_outside_emitted_regions`] collects the regions that builder
/// prints. The predicate's region list is an **assertion about the builder**, so the two
/// must visit the same heads and the same gaps — a copied traversal that stopped one head
/// short would leave a region unclaimed by either, which is a DROPPED comment.
fn walk_arrow_chain<'a>(
    view: AstView<'a>,
    head: &'a ast::ArrowFunctionExpression,
    head_span: Span,
    mut visit: impl FnMut(&'a ast::ArrowFunctionExpression, Span, Option<u32>),
) -> &'a ast::ArrowFunctionBody {
    let mut current = head;
    let mut current_span = head_span;
    let mut gap_start = None;
    loop {
        visit(current, current_span, gap_start);
        gap_start = Some(arrow_token_end(current));
        match &current.body {
            ast::ArrowFunctionBody::Expression(b) => match &view.expr(*b).kind {
                &ast::ExpressionKind::ArrowFunctionExpression(inner) => {
                    current = view.arrow_fn(inner);
                    current_span = view.expr(*b).span;
                }
                _ => break &current.body,
            },
            ast::ArrowFunctionBody::BlockStatement(_) => break &current.body,
        }
    }
}

/// Whether an expression's leftmost position holds a node an arrow body must
/// parenthesize. See [`leftmost_arrow_body_parens_span`].
pub(in crate::printer) fn has_leftmost_arrow_body_parens(
    view: AstView<'_>,
    expr: &ast::Expression,
) -> bool {
    leftmost_arrow_body_parens_span(view, expr).is_some()
}

/// Whether the node at an arrow body's leftmost position that takes a pair is the body
/// itself (a bare object, a bare decorated class) rather than a node inside it.
pub(in crate::printer) fn arrow_body_is_its_own_leftmost_pair(
    view: AstView<'_>,
    expr: &ast::Expression,
) -> bool {
    leftmost_arrow_body_parens_span(view, expr) == Some(expr.span())
}

/// Check if an expression is a huggable pattern for function parameters.
///
/// Prettier's `shouldHugTheOnlyFunctionParameter` hugs a single object/array pattern,
/// keeping `({` and `}: Type)` together while letting the pattern's content break.
///
/// A pattern with a default hugs only when the default is an identifier or an EMPTY
/// object/array — the three spellings whose default cannot itself take the width. A
/// non-empty literal or a call default makes the parameter list expand instead, the
/// pattern staying flat inside it (`destructuring_param_default_long`).
///
/// Shared with the signature-param path (`build_signature_params_doc`) so bodyless
/// declarations (declare / overload) and type-member signatures (method / call /
/// construct) hug the lone param exactly like value-param functions do.
fn is_huggable_pattern(view: AstView<'_>, expr: &ast::Expression) -> bool {
    match &expr.kind {
        ast::ExpressionKind::ObjectPattern(_) | ast::ExpressionKind::ArrayPattern(_) => true,
        ast::ExpressionKind::AssignmentPattern(ap) => {
            matches!(
                view.expr(ap.left).kind,
                ast::ExpressionKind::ObjectPattern(_) | ast::ExpressionKind::ArrayPattern(_)
            ) && match &view.expr(ap.right).kind {
                ast::ExpressionKind::Identifier(_) => true,
                ast::ExpressionKind::ObjectExpression(obj) => obj.properties.is_empty(),
                ast::ExpressionKind::ArrayExpression(arr) => arr.elements.is_empty(),
                _ => false,
            }
        }
        _ => false,
    }
}

/// [`Printer::head_forced_chain_lead`]'s verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum HeadForcedChainLead {
    /// The seam breaks after its operator and the heads stack at one indent under it, as
    /// with no comment: an empty gap, a run of single-line blocks glued through to the
    /// first head (it leads that head below the break), or a gap that stacks the chain
    /// under the break it forces ([`Printer::seam_break_stacks_curried_chain`]).
    Stacked,
    /// A PRESERVED multi-line block glued through to the value: its own lines are the
    /// break, so the seam takes none after its operator — the first head rides the
    /// comment's closing line and the rest indent under it, the chain's default shape.
    /// The width-driven chain's answer too ([`Printer::build_led_curried_chain_doc`]), and
    /// prettier's for both.
    PreservedBlock,
    /// A run the author gave lines of its own above the chain (`=⏎/* c */⏎({}) => …`,
    /// `= /* c */⏎({}) => …`): prettier's leading own-line comment. The seam breaks after
    /// its operator for the run and the chain takes its default shape below it — the heads
    /// past the first indented under it — as the width-driven chain does.
    OwnLineRun,
}

impl HeadForcedChainLead {
    /// The context the chain is built under: [`ArrowChainContext::AssignmentRhs`] makes the
    /// arrow printer decline its own chain layout so the seam's break stacks the heads;
    /// `None` is the default shape.
    pub(in crate::printer) fn chain_context(self) -> ArrowChainContext {
        match self {
            Self::Stacked => ArrowChainContext::AssignmentRhs { leading_run: None },
            Self::PreservedBlock | Self::OwnLineRun => ArrowChainContext::None,
        }
    }
}

impl<'a> Printer<'a> {
    /// Build a Doc for an arrow function (simple, non-wrapping version for nested contexts)
    pub(super) fn build_arrow_doc(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> DocId {
        // For nested contexts where we don't want independent wrapping decisions,
        // use the wrapping version which will be evaluated in context
        self.build_arrow_doc_wrapping(arrow, span)
    }

    /// Build a Doc for just the function expression signature (type params, params, return type).
    /// Body is printed separately via imperative printer to preserve comments.
    ///
    /// One depth-tracked scan locates the params' close `)`; every boundary derived
    /// from it shares that scan (same contract as `build_callable_signature_doc`).
    /// Returns the doc plus the signature end — where comments before the body
    /// begin: the return type's end when present, otherwise just past the `)`
    /// (falling back to the body start if the paren can't be located).
    fn build_function_expression_signature_doc(
        &self,
        func: &ast::FunctionExpression,
    ) -> (DocId, u32) {
        let d = self.d();
        let mut sig_parts = DocBuf::new();

        let body_start = func.body.span.start;

        // Type parameters (TypeScript generics): <T, U>
        // Use _wrapping version for width-based line breaking
        if let Some(type_params) = &func.type_parameters {
            sig_parts.push(self.build_type_parameter_declaration_doc_wrapping(type_params));
        }

        // Params + return type in their own group, with the type parameters left OUTSIDE
        // it — the declaration twin's shape, and prettier's: `printFunction` emits
        // `print("typeParameters")` beside `group([parametersDoc, returnTypeDoc])`, never
        // inside it. Grouping all three together made a break forced inside `<…>` break the
        // parameter list along with it (`function <⏎// c⏎T>(⏎x: T⏎)`), which the declaration
        // and class-method paths — the same signature, through the same helper — never did.
        let (sig_doc, sig_end) = self.build_callable_signature_doc(
            self.view.exprs(func.params),
            func.type_parameters.as_ref(),
            func.return_type.as_ref(),
            func.params_start,
            body_start,
        );
        self.append_signature_head_gap_comments(
            &mut sig_parts,
            self.type_params_paren_gap(func.type_parameters.as_ref()),
            None,
            sig_doc,
        );

        (d.concat(&sig_parts), sig_end)
    }

    /// Build a Doc for function expression body (type params, params, return type, body).
    ///
    /// Used for method shorthand in objects where the key is printed separately.
    /// For standalone function expressions, use `build_function_doc` instead.
    pub(in crate::printer) fn build_function_doc_body(
        &self,
        func: &ast::FunctionExpression,
    ) -> DocId {
        let d = self.d();
        // sig_end bounds the outer comment detection before the body.
        let (sig_doc, sig_end) = self.build_function_expression_signature_doc(func);

        let mut parts: DocBuf = smallvec![sig_doc];
        self.append_body_with_sig_comments(&mut parts, sig_end, &func.body);
        d.concat(&parts)
    }

    /// Build a Doc for a standalone function expression with width-aware wrapping.
    ///
    /// This includes:
    /// - `async` keyword if present
    /// - `function` keyword
    /// - `*` for generators
    /// - optional name
    /// - type parameters
    /// - parameters and return type
    /// - body
    pub(in crate::printer) fn build_function_doc(&self, func: &ast::FunctionExpression) -> DocId {
        let d = self.d();
        let mut parts: DocBuf = DocBuf::new();

        // `async`, the gap before `function`, the keyword and a generator `*` — the
        // same head the declaration prints. The cursor it returns is where the
        // keyword→name gap starts; reading that gap from `func.span.start` instead
        // let it swallow the `async`→`function` comment and reprint it after the
        // keyword.
        let head_end = self.push_function_keyword_head(
            &mut parts,
            func.span.start,
            func.id
                .as_ref()
                .map_or(func.params_start, |id| id.span.start),
            FunctionHeadModifier::from_async(func.r#async),
            func.generator,
        );

        // Optional function name
        if let Some(id) = &func.id {
            // Comments between keywords and the name (same as FunctionDeclaration)
            parts.push(self.build_keyword_to_name_comments(head_end, id.span.start));
            parts.push(self.build_identifier_doc(id));

            // Comments between name and type params/parens: `function fn1/* c */ <T>()` or `fn1 /* c */()`
            self.push_signature_head_comments(
                &mut parts,
                id.span.end,
                func.type_parameters.as_ref(),
                func.params_start,
            );
        }

        // Space before type params or params if no name: `function <T>` or `function ()`
        // Also extract comments between keyword and next element: `function /* c */ ()`
        // Line comments get hardline to prevent absorbing parens: `function // c\n()`
        if func.id.is_none() {
            let next_start = func
                .type_parameters
                .as_ref()
                .map_or(func.params_start, |tp| tp.span.start);
            // From `head_end`, not from the span start: the `async`→`function` gap is
            // already printed, and re-reading it here printed those comments TWICE.
            parts.push(self.build_keyword_to_name_comments(head_end, next_start));
        }

        // Type params, params, return type, and body (signature_doc handles type params)
        parts.push(self.build_function_doc_body(func));

        d.concat(&parts)
    }

    /// Build a Doc for a class expression (`class …`, named or anonymous).
    pub(in crate::printer) fn build_class_expression_doc(
        &self,
        class_expr: &ast::ClassExpression,
        class_expr_span: Span,
    ) -> DocId {
        let super_class = self.view.opt_expr(class_expr.super_class);
        let d = self.d();

        // With a decorated class expression (`@dec class {}`), span.start points
        // at the first decorator's `@`, so derive the first keyword's position
        // from after the decorators (falls back to span.start when undecorated). An
        // `abstract` one (`export default @dec abstract class {}`) leads with that
        // modifier, and the `class` keyword follows it.
        let first_keyword_start = self.find_keyword_after_decorators(
            self.view.opt_decorators(class_expr.decorators),
            if class_expr.r#abstract {
                "abstract"
            } else {
                "class"
            },
            class_expr_span.start,
        );
        let abstract_end = class_expr
            .r#abstract
            .then(|| first_keyword_start + "abstract".len() as u32);
        let class_keyword_start = abstract_end
            .and_then(|end| self.find_keyword_in_range(end, class_expr_span.end, "class"))
            .unwrap_or(first_keyword_start);

        // Compute heritage positions once (shared with the class-declaration printer).
        let positions = self.class_heritage_positions(
            class_keyword_start,
            class_expr.id.as_ref(),
            class_expr.type_parameters.as_ref(),
            super_class,
            class_expr.super_type_parameters.as_ref(),
            self.view.heritages(class_expr.implements),
        );

        // Heritage layout (shared with the class-declaration printer).
        let layout = self.class_header_layout(
            &positions,
            super_class,
            class_expr.super_type_parameters.as_ref(),
            self.view.heritages(class_expr.implements),
        );

        let mut parts = DocBuf::new();

        // Leading decorators (`@dec class {}`), each on its own line.
        if let Some(dec_doc) = self.build_decorators_doc(
            self.view.opt_decorators(class_expr.decorators),
            first_keyword_start,
        ) {
            parts.push(dec_doc);
        }

        // `abstract`, with any comment between it and `class` kept inline
        if let Some(end) = abstract_end {
            parts.push(d.text("abstract"));
            if let Some(c) = self.build_inline_comments_between_doc_opt(end, class_keyword_start) {
                parts.push(c);
            }
            parts.push(d.text(" "));
        }

        // 'class' keyword
        parts.push(d.text("class"));

        // Optional class name
        if let Some(id) = &class_expr.id {
            // Comments between `class` keyword and name
            parts.push(self.build_keyword_to_name_comments(class_keyword_start, id.span.start));
            parts.push(self.build_identifier_doc(id));
        }
        // The name→body and `class`→body gaps are NOT emitted here: `header_end` already
        // falls back to the name's end (or the `class` keyword's) when there is no heritage
        // and no type params, so `build_class_header_doc` resolves every class shape's
        // header→`{` gap through the one seam. Emitting them here instead is what made the
        // bare-name and anonymous forms answer that gap differently from their siblings.

        // Type parameters (`class<T>`) and the gap before them — shared with the
        // declaration printer, which is what keeps the anonymous arm's open gap a
        // single hole.
        self.push_class_type_params(
            &mut parts,
            class_expr.type_parameters.as_ref(),
            class_expr
                .id
                .as_ref()
                .map_or(ClassTypeParamsGap::Keyword(class_keyword_start), |id| {
                    ClassTypeParamsGap::Name(id.span.end)
                }),
        );

        // Build heritage docs (shared with the class-declaration printer).
        let extends_doc = self.build_class_extends_doc(
            super_class,
            class_expr.super_type_parameters.as_ref(),
            positions.extends_keyword_start,
        );
        let implements_doc = self.build_class_implements_doc(
            self.view.heritages(class_expr.implements),
            layout.is_group(),
            positions.implements_keyword_start,
        );

        // Assemble the header (group-wrapped); the body is appended outside the
        // group so its hardlines don't affect the header's fit check.
        // Resolved once for the header placement and the body emission, as in the
        // declaration printer.
        let frozen_body = self.gap_frozen_span(positions.header_end, class_expr.body.span);
        let header_doc = self.build_class_header_doc(
            parts,
            &positions,
            extends_doc,
            implements_doc,
            self.view.heritages(class_expr.implements),
            ClassHeaderOptions {
                body_is_empty: class_expr.body.body.is_empty(),
                body_start: class_expr.body.span.start,
                layout,
                body_frozen: frozen_body.is_some(),
            },
        );

        d.concat(&[
            header_doc,
            self.build_class_body_doc(&class_expr.body, frozen_body),
        ])
    }
}
