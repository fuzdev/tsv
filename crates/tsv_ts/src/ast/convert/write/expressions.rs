// Expression dispatcher: emit each `Expression` variant's wire JSON.

use super::declarations::write_class_expression;
use super::functions::{
    call_callee_flags, write_arrow_function_expression, write_await_expression,
    write_call_expression_tail, write_conditional_expression, write_function_expression,
    write_member_expression_tail, write_new_expression, write_yield_expression,
};
use super::patterns::{
    write_assignment_pattern, write_object_pattern, write_property, write_rest_element,
    write_template_literal,
};
use super::types::{write_type, write_type_parameter_instantiation};
use super::{
    ChildKey, CommentAttach, CommentMode, Ctx, Sink, close_node, node_header, write_array,
    write_bare_node, write_chain_any, write_identifier_parts, write_identifier_plain,
    write_literal, write_name_field, write_type_annotation_field, write_type_arguments_field,
};
use crate::ast;
use crate::ast::AstView;
use smallvec::SmallVec;
use tsv_lang::Span;

/// What a call/member/non-null node has inherited from its parent about the
/// optional chain it sits on.
///
/// The two decided states are the opposite verdicts of the same question, so
/// they are one value rather than two flags — a node reaches at most one, and
/// both let it skip the `has_optional_in_chain` walk entirely.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::ast::convert) enum ChainState {
    /// Nothing inherited — the node resolves the question for itself. A
    /// parenthesized child seals its own chain and lands here.
    #[default]
    Unresolved,
    /// The node emits inside an optional chain a `ChainExpression` already
    /// wraps further up the spine.
    InChain,
    /// The node's spine is already known optional-free: the parent's own walk
    /// covered it and reached it unsealed, so the answer would be the tail of a
    /// walk already run. Without this, every spine node re-walks its own suffix
    /// and an `n`-deep chain costs `O(n²)`.
    KnownFree,
}

/// Emission-time expression state.
///
/// `chain` is the inherited optional-chain verdict (see [`ChainState`]).
/// `strip_optional` is a pre-computed decision that adjusts the `optional` field along
/// a call/member spine — the unparenthesized-decorator quirk: `optional` is omitted
/// along the call/member spine.
///
/// `strip_optional` survives a `CommentBoundPair` unwrap (it acts on the unwrapped inner
/// expression) and dies at a `ChainExpression` wrap ([`flags_after_wrap`]). It is read by
/// the call/member arms alone. Every other arm drops it, save `TSInstantiationExpression`,
/// which passes it through to its expression (a call-less decorator `@a.b<T>` wraps its
/// member spine in one). `chain` does *not* survive the unwrap: a cast's parens seal the
/// chain.
///
/// Every node writes its own `optional`: the callee of an optional call with type
/// arguments (`a.b?.<T>(x)`) is not optional unless it carries its own `?.`, where
/// acorn-typescript marks it so (a correction, `docs/conformance_svelte_ts.md` §TypeScript
/// Corrections).
#[derive(Clone, Copy, Default)]
pub(in crate::ast::convert) struct ExprFlags {
    pub(in crate::ast::convert) chain: ChainState,
    pub(in crate::ast::convert) strip_optional: bool,
}

/// Emit an expression's wire JSON in a fresh context (not inside a chain).
pub(super) fn write_expression(w: &mut Sink<'_>, expr: &ast::Expression, ctx: &Ctx<'_>) {
    write_expression_inner(w, expr, ctx, ExprFlags::default());
}

/// Emit a JSON array of expressions (params, arguments, elements without
/// holes) — the writer's most common list shape.
pub(super) fn write_expressions<'a>(
    w: &mut Sink<'_>,
    items: impl IntoIterator<Item = &'a ast::Expression>,
    ctx: &Ctx<'_>,
) {
    write_array(w, items, |w, e| write_expression(w, e, ctx));
}

/// Emit a JSON array of hole-carrying elements (`[a, , b]` — `None` is `null`).
///
/// `ArrayPattern` only: `ArrayExpression` takes `write_body_array_holes`, which is
/// this plus the last-in-body mark acorn's trailing rule reads.
fn write_expression_holes<'a>(
    w: &mut Sink<'_>,
    items: impl IntoIterator<Item = &'a Option<ast::ExprId>>,
    ctx: &Ctx<'_>,
) {
    write_array(w, items, |w, e| match e {
        Some(expr) => write_expression(w, ctx.view.expr(*expr), ctx),
        None => null_item!(w),
    });
}

/// Emit an expression's wire JSON, dispatching on its variant (chain flags
/// threaded via `ExprFlags`).
///
/// The dispatch's front: the two leaf kinds — a literal and an identifier, more than
/// half of all calls — are answered here, and every other kind goes on to
/// [`write_expression_full_dispatch`], whose arms share one frame and six callee-saved
/// registers that a leaf arm handing off to its writer would set up and tear down for
/// nothing.
///
/// ⚠️ Out of line, and every arm a tail call, for one reason: the dispatch IS the
/// expression recursion, so this function must add nothing to its frames.
#[inline(never)]
pub(in crate::ast::convert) fn write_expression_inner(
    w: &mut Sink<'_>,
    expr: &ast::Expression,
    ctx: &Ctx<'_>,
    flags: ExprFlags,
) {
    match &expr.kind {
        ast::ExpressionKind::Literal(lit) => write_literal(w, lit, ctx),
        // A variable reference — no `?`, no binding extra — is the bare node
        // `write_identifier_plain` writes, in a smaller frame than the general form.
        ast::ExpressionKind::Identifier(id) if id.extra.is_none() && !id.optional => {
            write_identifier_plain(w, id, ctx);
        }
        ast::ExpressionKind::Identifier(id) => write_expression_identifier(w, id, ctx),
        _ => write_expression_full_dispatch(w, expr, ctx, flags),
    }
}

/// A JSDoc cast in an island whose canonical reader discards grouping pairs
/// (`CommentAttach::removes_parens`): acorn's walk entered the cast's
/// `ParenthesizedExpression` before its inner node, so the pair runs as a **silent frame**
/// around the inner emission — it takes the comments the pair took (the cast's own
/// `@type` comment among them, which leads the pair) and the inner sees the pair's `)` as
/// its parent's end — and emits nothing, since `remove_parens` discards the pair with
/// whatever it claimed.
#[cold]
#[inline(never)]
fn write_comment_bound_pair_paren_frame(
    w: &mut Sink<'_>,
    span: Span,
    inner: &ast::Expression,
    ctx: &Ctx<'_>,
    flags: ExprFlags,
    attach: &CommentAttach<'_>,
) {
    attach.paren_open(span);
    write_expression_inner(w, inner, ctx, flags);
    attach.paren_close(span);
}

/// An `Identifier` in expression position — the arm both dispatches share.
// Out of line so the front stays frameless: inlined, this arm's frame is set up on entry
// to the front, ahead of its kind test, by every kind.
#[inline(never)]
fn write_expression_identifier(w: &mut Sink<'_>, id: &ast::Identifier, ctx: &Ctx<'_>) {
    write_identifier_parts(
        w,
        id.span,
        id.ident_name(),
        id.optional,
        id.type_annotation(ctx.view),
        id.decorators(ctx.view),
        ctx,
    );
}

/// A binary or logical expression and the binaries down its left spine, written without
/// recursing down that spine — the chain's length is bounded only by `SPINE_LIMIT`, so a
/// recursion per link would spend a frame per operator. Each binary's header and `left`
/// key outermost first, then the leftmost operand, then each binary's operator, right
/// operand and close innermost first: the bytes, and the order of the comment-attach
/// node events, of the recursion down the left.
#[inline(never)]
fn write_binary_chain(w: &mut Sink<'_>, binary: &ast::BinaryExpression, span: Span, ctx: &Ctx<'_>) {
    // LogicalExpression for `&&`/`||`/`??`, BinaryExpression otherwise.
    const fn node_type(operator: ast::BinaryOperator) -> &'static str {
        match operator {
            ast::BinaryOperator::AmpersandAmpersand
            | ast::BinaryOperator::PipePipe
            | ast::BinaryOperator::QuestionQuestion => "LogicalExpression",
            _ => "BinaryExpression",
        }
    }
    tape! {
        // The node's tape entry, by its operator (resolved at build time per operator).
        fn entry_of(operator: ast::BinaryOperator) -> u16 {
            by_variant!(operator, ast::BinaryOperator => [
                Plus, Minus, Star, Slash, Percent, LessThan, GreaterThan, LessThanEquals,
                GreaterThanEquals, EqualsEquals, EqualsEqualsEquals, BangEquals, BangEqualsEquals,
                AmpersandAmpersand, PipePipe, QuestionQuestion, Ampersand, Pipe, Caret, LeftShift,
                RightShift, UnsignedRightShift, StarStar, Instanceof, In,
            ], |op| -> u16 { ::tsv_lang::tape::entry_id(node_type(op)) })
        }
    }
    let mut spine: SmallVec<[(&ast::BinaryExpression, Span); 8]> = SmallVec::new();
    let (mut node, mut node_span) = (binary, span);
    loop {
        tape! { let entry = entry_of(node.operator); }
        node_header!(w, @dyn node_type(node.operator) => entry, node_span, ctx);
        keyed!(w, @in entry => "LogicalExpression" | "BinaryExpression", ",\"left\":");
        spine.push((node, node_span));
        match &ctx.view.expr(node.left).kind {
            ast::ExpressionKind::BinaryExpression(left) => {
                node_span = ctx.view.expr(node.left).span;
                node = left;
            }
            _ => {
                write_expression(w, ctx.view.expr(node.left), ctx);
                break;
            }
        }
    }
    for &(node, node_span) in spine.iter().rev() {
        tape! { let entry = entry_of(node.operator); }
        keyword!(
            w,
            @in "LogicalExpression" | "BinaryExpression",
            ",\"operator\":\"",
            quoted,
            node.operator => as_str,
            ast::BinaryOperator => [
                Plus, Minus, Star, Slash, Percent, LessThan, GreaterThan, LessThanEquals,
                GreaterThanEquals, EqualsEquals, EqualsEqualsEquals, BangEquals, BangEqualsEquals,
                AmpersandAmpersand, PipePipe, QuestionQuestion, Ampersand, Pipe, Caret, LeftShift,
                RightShift, UnsignedRightShift, StarStar, Instanceof, In,
            ],
            |op| node_type(op)
        );
        keyed!(w, @in entry => "LogicalExpression" | "BinaryExpression", "\",\"right\":");
        write_expression(w, ctx.view.expr(node.right), ctx);
        close_node(w, node_type(node.operator), node_span, ctx);
    }
}

/// Every expression kind's arm, the leaf kinds' included, so this is a total answer on
/// its own; [`write_expression_inner`] answers the leaves before reaching it.
// Out of line: inlined into its front, its frame would be paid by the leaf kinds the
// front answers first.
#[inline(never)]
fn write_expression_full_dispatch(
    w: &mut Sink<'_>,
    expr: &ast::Expression,
    ctx: &Ctx<'_>,
    flags: ExprFlags,
) {
    match &expr.kind {
        // JSDoc cast is internal-only: emit the inner expression (paren-free
        // public AST). `chain: ChainState::Unresolved` — the cast's parens seal any chain;
        // strip passes through (it acts on the converted inner).
        ast::ExpressionKind::CommentBoundPair(cast) => {
            let flags = ExprFlags {
                // The cast's parens seal the chain, so the inner
                // expression inherits no verdict — `/** @type {T} */
                // (a?.b)` still opens its own wrap.
                chain: ChainState::Unresolved,
                ..flags
            };
            if let CommentMode::Attach(attach) = ctx.comments
                && attach.removes_parens()
            {
                write_comment_bound_pair_paren_frame(
                    w,
                    expr.span,
                    ctx.view.expr(ctx.view.comment_pair(*cast).inner),
                    ctx,
                    flags,
                    attach,
                );
            } else {
                write_expression_inner(
                    w,
                    ctx.view.expr(ctx.view.comment_pair(*cast).inner),
                    ctx,
                    flags,
                );
            }
        }
        // Preserved grouping parens (snippet parameters): emit the wrapper with
        // its paren-covering span, then the inner expression. Only produced under
        // the parser's `preserve_parens` mode, so it never appears elsewhere.
        ast::ExpressionKind::ParenthesizedExpression(paren) => {
            node_header!(w, "ParenthesizedExpression", expr.span, ctx);
            keyed!(w, "ParenthesizedExpression", ",\"expression\":");
            write_expression(w, ctx.view.expr(paren.expression), ctx);
            close_node(w, "ParenthesizedExpression", expr.span, ctx);
        }
        // Unreachable through the front (this function's only caller), which answers both
        // kinds first; kept so the match stays total. Leaf behavior belongs in the front
        // and the shared writers, or it never runs.
        ast::ExpressionKind::Literal(lit) => write_literal(w, lit, ctx),
        ast::ExpressionKind::Identifier(id) => write_expression_identifier(w, id, ctx),
        ast::ExpressionKind::PrivateIdentifier(pid) => {
            node_header!(w, "PrivateIdentifier", expr.span, ctx);
            // The name excludes the leading `#` (the public shape): the
            // trailing `raw_len` bytes of the span.
            write_name_field(w, pid.name, expr.span.end - pid.name.raw_len, ctx);
            close_node(w, "PrivateIdentifier", expr.span, ctx);
        }
        ast::ExpressionKind::ObjectExpression(obj) => {
            node_header!(w, "ObjectExpression", expr.span, ctx);
            keyed!(w, "ObjectExpression", ",\"properties\":");
            super::write_body_array(w, ctx.view.obj_props(obj.properties), ctx, |w, p| {
                write_object_property(w, p, ctx);
            });
            close_node(w, "ObjectExpression", expr.span, ctx);
        }
        ast::ExpressionKind::ArrayExpression(arr) => {
            node_header!(w, "ArrayExpression", expr.span, ctx);
            keyed!(w, "ArrayExpression", ",\"elements\":");
            super::write_body_array_holes(w, ctx.view.expr_opt_list(arr.elements), ctx, |w, e| {
                write_expression(w, ctx.view.expr(*e), ctx);
            });
            close_node(w, "ArrayExpression", expr.span, ctx);
        }
        ast::ExpressionKind::UnaryExpression(unary) => {
            node_header!(w, "UnaryExpression", unary.span, ctx);
            keyword!(
                w,
                "UnaryExpression",
                ",\"operator\":\"",
                quoted,
                unary.operator => as_str,
                ast::UnaryOperator => [Minus, Plus, Bang, Typeof, Void, Delete, Tilde]
            );
            // Constant: acorn's `UnaryExpression` is always prefix (postfix
            // `++`/`--` is an `UpdateExpression`).
            fixed!(w, "UnaryExpression", "\",\"prefix\":true,\"argument\":");
            write_expression(w, ctx.view.expr(unary.argument), ctx);
            close_node(w, "UnaryExpression", unary.span, ctx);
        }
        ast::ExpressionKind::UpdateExpression(update) => {
            node_header!(w, "UpdateExpression", expr.span, ctx);
            keyword!(
                w,
                "UpdateExpression",
                ",\"operator\":\"",
                quoted,
                update.operator => as_str,
                ast::UpdateOperator => [Increment, Decrement]
            );
            pick!(
                w,
                "UpdateExpression",
                update.prefix,
                "\",\"prefix\":true,\"argument\":",
                "\",\"prefix\":false,\"argument\":"
            );
            write_expression(w, ctx.view.expr(update.argument), ctx);
            close_node(w, "UpdateExpression", expr.span, ctx);
        }
        ast::ExpressionKind::BinaryExpression(binary) => {
            write_binary_chain(w, binary, expr.span, ctx);
        }
        &ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            write_arrow_function_expression(w, ctx.view.arrow_fn(arrow), expr.span, ctx);
        }
        &ast::ExpressionKind::FunctionExpression(func) => {
            write_function_expression(w, ctx.view.fn_expr(func), ctx);
        }
        &ast::ExpressionKind::ClassExpression(class_expr) => {
            write_class_expression(w, ctx.view.class_expr(class_expr), expr.span, ctx);
        }
        ast::ExpressionKind::SpreadElement(spread) => {
            node_header!(w, "SpreadElement", spread.span, ctx);
            keyed!(w, "SpreadElement", ",\"argument\":");
            write_expression(w, ctx.view.expr(spread.argument), ctx);
            close_node(w, "SpreadElement", spread.span, ctx);
        }
        ast::ExpressionKind::CallExpression(_)
        | ast::ExpressionKind::MemberExpression(_)
        | ast::ExpressionKind::TSNonNullExpression(_) => write_chain(w, expr, ctx, flags),
        ast::ExpressionKind::NewExpression(new_expr) => {
            write_new_expression(w, new_expr, expr.span, ctx);
        }
        ast::ExpressionKind::ConditionalExpression(cond) => {
            write_conditional_expression(w, cond, expr.span, ctx);
        }
        ast::ExpressionKind::TemplateLiteral(template) => {
            write_template_literal(w, template, expr.span, ctx);
        }
        &ast::ExpressionKind::TaggedTemplateExpression(tagged) => {
            let tagged = ctx.view.tagged_tpl(tagged);
            node_header!(w, "TaggedTemplateExpression", expr.span, ctx; mask {
                "typeArguments" => tagged.type_arguments.is_some(),
            });
            keyed!(w, "TaggedTemplateExpression", ",\"tag\":");
            write_expression(w, ctx.view.expr(tagged.tag), ctx);
            keyed!(w, "TaggedTemplateExpression", ",\"quasi\":");
            write_template_literal(w, &tagged.quasi, tagged.quasi_span, ctx);
            write_type_arguments_field::<{ at!("TaggedTemplateExpression") }>(
                w,
                tagged.type_arguments.as_ref(),
                ctx,
            );
            close_node(w, "TaggedTemplateExpression", expr.span, ctx);
        }
        ast::ExpressionKind::AwaitExpression(await_expr) => {
            write_await_expression(w, *await_expr, expr.span, ctx);
        }
        ast::ExpressionKind::YieldExpression(yield_expr) => {
            write_yield_expression(w, *yield_expr, expr.span, ctx);
        }
        ast::ExpressionKind::SequenceExpression(seq) => {
            node_header!(w, "SequenceExpression", expr.span, ctx);
            keyed!(w, "SequenceExpression", ",\"expressions\":");
            write_expressions(
                w,
                ctx.view
                    .expr_list(seq.expressions)
                    .iter()
                    .map(|e| ctx.view.expr(*e)),
                ctx,
            );
            close_node(w, "SequenceExpression", expr.span, ctx);
        }
        ast::ExpressionKind::RegexLiteral(regex) => {
            // Regex uses "Literal" type in acorn/Svelte AST; `value` is `{}`.
            // the tape's `Literal/RegexLiteral` variant: a `regex` record, no `bigint`
            node_header!(w, "Literal" @ "Literal/RegexLiteral", expr.span, ctx);
            raw!(w, "Literal/RegexLiteral", ",\"value\":{},\"raw\":");
            w.string(expr.span.text(ctx.source));
            raw!(w, "Literal/RegexLiteral", ",\"regex\":{\"pattern\":");
            w.string(regex.pattern(ctx.source));
            keyed!(w, "~RegexValue", ",\"flags\":");
            w.string(regex.flags(ctx.source));
            // Close the inner `regex` object, then the `Literal` node.
            raw!(w, "}");
            close_node(w, "Literal", expr.span, ctx);
        }
        ast::ExpressionKind::ThisExpression(_) => {
            write_bare_node(w, "ThisExpression", ent!("ThisExpression"), expr.span, ctx);
        }
        ast::ExpressionKind::Super(_) => {
            write_bare_node(w, "Super", ent!("Super"), expr.span, ctx);
        }
        ast::ExpressionKind::AssignmentExpression(assign) => {
            // The `=` left keeps its type-assertion wrapper (`(x as T) = 1` →
            // `TSAsExpression`): acorn-typescript's `toAssignable` validates through the
            // assertion but preserves the node. A JSDoc cast is not an assertion node at
            // all in the public AST, and `write_expression` already peels it.
            node_header!(w, "AssignmentExpression", expr.span, ctx);
            keyword!(
                w,
                "AssignmentExpression",
                ",\"operator\":\"",
                quoted,
                assign.operator => as_str,
                ast::AssignmentOperator => [
                    Assign, AddAssign, SubtractAssign, MultiplyAssign, DivideAssign,
                    RemainderAssign, ExponentiateAssign, LeftShiftAssign, RightShiftAssign,
                    UnsignedRightShiftAssign, BitwiseOrAssign, BitwiseXorAssign, BitwiseAndAssign,
                    LogicalOrAssign, LogicalAndAssign, NullishAssign,
                ]
            );
            keyed!(w, "AssignmentExpression", "\",\"left\":");
            write_expression(w, ctx.view.expr(assign.left), ctx);
            keyed!(w, "AssignmentExpression", ",\"right\":");
            write_expression(w, ctx.view.expr(assign.right), ctx);
            close_node(w, "AssignmentExpression", expr.span, ctx);
        }
        ast::ExpressionKind::ObjectPattern(obj) => {
            write_object_pattern(w, obj, expr.span, ctx);
        }
        ast::ExpressionKind::ArrayPattern(arr) => {
            super::patterns::pattern_header(
                w,
                "ArrayPattern",
                ent!("ArrayPattern"),
                expr.span,
                arr.optional,
                arr.type_annotation(ctx.view),
                arr.decorators(ctx.view).is_some(),
                ctx,
            );
            keyed!(w, "ArrayPattern", ",\"elements\":");
            write_expression_holes(w, ctx.view.expr_opt_list(arr.elements), ctx);
            if arr.optional {
                raw!(w, "ArrayPattern", ",\"optional\":true");
            }
            write_type_annotation_field::<{ at!("ArrayPattern") }>(
                w,
                arr.type_annotation(ctx.view),
                ctx,
            );
            super::declarations::write_decorators_field::<{ at!("ArrayPattern") }>(
                w,
                arr.decorators(ctx.view),
                ctx,
            );
            close_node(w, "ArrayPattern", expr.span, ctx);
        }
        ast::ExpressionKind::AssignmentPattern(pattern) => {
            write_assignment_pattern(w, pattern, ctx, expr.span);
        }
        ast::ExpressionKind::RestElement(rest) => {
            write_rest_element(w, rest, ctx);
        }
        ast::ExpressionKind::TSTypeAssertion(type_assert) => {
            node_header!(w, "TSTypeAssertion", expr.span, ctx);
            keyed!(w, "TSTypeAssertion", ",\"typeAnnotation\":");
            write_type(w, ctx.view.ty(type_assert.type_annotation), ctx);
            keyed!(w, "TSTypeAssertion", ",\"expression\":");
            write_expression(w, ctx.view.expr(type_assert.expression), ctx);
            close_node(w, "TSTypeAssertion", expr.span, ctx);
        }
        ast::ExpressionKind::TSAsExpression(as_expr) => {
            node_header!(w, "TSAsExpression", expr.span, ctx);
            keyed!(w, "TSAsExpression", ",\"expression\":");
            write_expression(w, ctx.view.expr(as_expr.expression), ctx);
            keyed!(w, "TSAsExpression", ",\"typeAnnotation\":");
            write_type(w, ctx.view.ty(as_expr.type_annotation), ctx);
            close_node(w, "TSAsExpression", expr.span, ctx);
        }
        ast::ExpressionKind::TSSatisfiesExpression(sat_expr) => {
            node_header!(w, "TSSatisfiesExpression", expr.span, ctx);
            keyed!(w, "TSSatisfiesExpression", ",\"expression\":");
            write_expression(w, ctx.view.expr(sat_expr.expression), ctx);
            keyed!(w, "TSSatisfiesExpression", ",\"typeAnnotation\":");
            write_type(w, ctx.view.ty(sat_expr.type_annotation), ctx);
            close_node(w, "TSSatisfiesExpression", expr.span, ctx);
        }
        ast::ExpressionKind::TSInstantiationExpression(inst_expr) => {
            node_header!(w, "TSInstantiationExpression", expr.span, ctx);
            keyed!(w, "TSInstantiationExpression", ",\"expression\":");
            write_expression_inner(
                w,
                ctx.view.expr(inst_expr.expression),
                ctx,
                ExprFlags {
                    chain: ChainState::Unresolved,
                    // A call-less decorator (`@a.b<T>`) wraps its member spine in one
                    // of these, so the strip walks through it too.
                    strip_optional: flags.strip_optional,
                },
            );
            keyed!(w, "TSInstantiationExpression", ",\"typeArguments\":");
            write_type_parameter_instantiation(w, &inst_expr.type_arguments, ctx);
            close_node(w, "TSInstantiationExpression", expr.span, ctx);
        }
        ast::ExpressionKind::ImportExpression(import_expr) => {
            node_header!(w, "ImportExpression", expr.span, ctx);
            keyed!(w, "ImportExpression", ",\"source\":");
            write_expression(w, ctx.view.expr(import_expr.source), ctx);
            phase_keyword!(w, import_expr.phase, "ImportExpression", ",\"phase\":");
            // The second argument is ESTree's `options`, always emitted and `null` when
            // absent (acorn-typescript's own `arguments` array is read as it at compare time).
            raw!(w, "ImportExpression", ",\"options\":");
            match &import_expr.options {
                Some(opts) => write_expression(w, ctx.view.expr(*opts), ctx),
                None => raw!(w, "null"),
            }
            close_node(w, "ImportExpression", expr.span, ctx);
        }
        &ast::ExpressionKind::MetaProperty(meta) => {
            let meta = ctx.view.meta_prop(meta);
            node_header!(w, "MetaProperty", expr.span, ctx);
            keyed!(w, "MetaProperty", ",\"meta\":");
            write_identifier_plain(w, &meta.meta, ctx);
            keyed!(w, "MetaProperty", ",\"property\":");
            write_identifier_plain(w, &meta.property, ctx);
            close_node(w, "MetaProperty", expr.span, ctx);
        }
        ast::ExpressionKind::TSParameterProperty(param_prop) => {
            // acorn quirk: when the parameter is an AssignmentPattern whose left
            // has no type annotation, its span/loc expand to include the
            // accessibility modifier keyword (the whole parameter property).
            let param = ctx
                .view
                .expr(param_prop.parameter)
                .unwrap_comment_bound_pairs(ctx.view);
            let override_ap = if let ast::ExpressionKind::AssignmentPattern(ap) = &param.kind {
                let has_type_ann = match &ctx
                    .view
                    .expr(ap.left)
                    .unwrap_comment_bound_pairs(ctx.view)
                    .kind
                {
                    ast::ExpressionKind::Identifier(id) => id.type_annotation(ctx.view).is_some(),
                    ast::ExpressionKind::ArrayPattern(arr) => {
                        arr.type_annotation(ctx.view).is_some()
                    }
                    ast::ExpressionKind::ObjectPattern(obj) => {
                        obj.type_annotation(ctx.view).is_some()
                    }
                    _ => false,
                };
                (!has_type_ann).then_some(ap)
            } else {
                None
            };
            node_header!(w, "TSParameterProperty", expr.span, ctx; mask {
                "accessibility" => param_prop.accessibility.is_some(),
                "readonly" => param_prop.readonly,
                "override" => param_prop.r#override,
            });
            if let Some(acc) = param_prop.accessibility {
                keyword!(
                    w,
                    "TSParameterProperty",
                    ",\"accessibility\":",
                    token,
                    acc => as_str,
                    ast::Accessibility => [Public, Private, Protected]
                );
            }
            if param_prop.readonly {
                raw!(w, "TSParameterProperty", ",\"readonly\":true");
            }
            if param_prop.r#override {
                raw!(w, "TSParameterProperty", ",\"override\":true");
            }
            keyed!(w, "TSParameterProperty", ",\"parameter\":");
            if let Some(ap) = override_ap {
                write_assignment_pattern(w, ap, ctx, expr.span);
            } else {
                write_expression(w, ctx.view.expr(param_prop.parameter), ctx);
            }
            close_node(w, "TSParameterProperty", expr.span, ctx);
        }
    }
}

/// The deferred half of one link [`write_chain`] walks down: what the node writes after
/// the child its walk continues into.
///
/// Each link's `optional` field is decided as the walk reads the link ([`chain_link`]), ahead
/// of its header, which states on the tape whether the field is written: `None` where it is
/// omitted, else its value.
pub(in crate::ast::convert) enum ChainTail<'e> {
    Call {
        call: &'e ast::CallExpression,
        optional: Option<bool>,
    },
    Member {
        member: &'e ast::MemberExpression,
        optional: Option<bool>,
    },
    NonNull,
}

/// A call, member or non-null expression and the links of those kinds down its spine,
/// written without recursing down the spine — the chain's length is bounded only by
/// `SPINE_LIMIT`, so a recursion per link would spend a frame per link. Down the spine,
/// each link's `ChainExpression` wrap (where it opens one), its header and its child key;
/// then the spine's base through the dispatch, with the flags the last link hands it; then
/// each link's tail and closes, innermost first — the bytes, and the order of the
/// comment-attach node events, of the recursion down the spine. Each link reads the flags
/// its parent hands it exactly as the recursion did (`needs_chain_wrap`, `child_chain`,
/// `flags_after_wrap`).
///
/// Two forms write the same bytes. With no comment attach and on the span-only wire —
/// every ordinary parse — `write_chain_staged` stages the spine into shared runs; any
/// other emission takes [`write_chain_general`], one append per fragment. Debug builds
/// write each staged chain the general way as well and assert the bytes equal
/// (`debug_assert_staged_chain_is_general`).
#[inline]
fn write_chain(w: &mut Sink<'_>, expr: &ast::Expression, ctx: &Ctx<'_>, flags: ExprFlags) {
    write_chain_any(w, expr, ctx, flags);
}

/// [`write_chain`]'s form for a comment-attach or `loc` emission, one append per
/// fragment — the reference `write_chain_staged` is
/// asserted against in debug builds.
#[inline(never)]
pub(in crate::ast::convert) fn write_chain_general(
    w: &mut Sink<'_>,
    expr: &ast::Expression,
    ctx: &Ctx<'_>,
    flags: ExprFlags,
) {
    let mut tails: SmallVec<[(ChainTail<'_>, Span, bool); 8]> = SmallVec::new();
    let (mut expr, mut flags) = (expr, flags);
    loop {
        let Some(link) = chain_link(ctx.view, expr, flags) else {
            write_expression_inner(w, expr, ctx, flags);
            break;
        };
        open_chain_link(w, &link, expr.span, ctx);
        tails.push((link.tail, expr.span, link.needs_chain));
        expr = ctx.view.expr(link.child);
        flags = link.child_flags;
    }
    write_chain_tails(w, &tails, ctx);
}

/// Each link's tail and closes, innermost first (`tails` is outermost first).
#[expect(clippy::inline_always)]
#[inline(always)]
pub(in crate::ast::convert) fn write_chain_tails(
    w: &mut Sink<'_>,
    tails: &[(ChainTail<'_>, Span, bool)],
    ctx: &Ctx<'_>,
) {
    for &(ref tail, span, needs_chain) in tails.iter().rev() {
        match *tail {
            ChainTail::Call { call, optional } => {
                write_call_expression_tail(w, call, span, ctx, optional);
            }
            ChainTail::Member { member, optional } => {
                write_member_expression_tail(w, member, span, ctx, optional);
            }
            ChainTail::NonNull => close_node(w, "TSNonNullExpression", span, ctx),
        }
        if needs_chain {
            close_node(w, "ChainExpression", span, ctx);
        }
    }
}

/// One link of a chain spine as [`write_chain`]'s walk reads it — both forms' shared
/// reading: whether it opens a `ChainExpression` wrap, its header's type, the key and id of
/// the child the walk continues into with the flags it hands that child, and the tail it
/// writes on the way back up.
pub(in crate::ast::convert) struct ChainLink<'e> {
    pub(in crate::ast::convert) needs_chain: bool,
    pub(in crate::ast::convert) node_type: &'static str,
    pub(in crate::ast::convert) child_key: ChildKey,
    pub(in crate::ast::convert) child: ast::ExprId,
    pub(in crate::ast::convert) child_flags: ExprFlags,
    pub(in crate::ast::convert) tail: ChainTail<'e>,
}

/// Read `expr` as a link of the chain spine, given the flags its parent hands it — or
/// `None` for the spine's base, any kind but a call, member or non-null. Each link reads
/// those flags exactly as the recursion did (`needs_chain_wrap`, `child_chain`,
/// `flags_after_wrap`).
#[expect(clippy::inline_always)]
#[inline(always)]
pub(in crate::ast::convert) fn chain_link<'e>(
    view: AstView<'_>,
    expr: &'e ast::Expression,
    flags: ExprFlags,
) -> Option<ChainLink<'e>> {
    Some(match &expr.kind {
        ast::ExpressionKind::CallExpression(call) => {
            let needs_chain = needs_chain_wrap(view, expr, flags);
            let callee_start = view.expr(call.callee).span().start;
            let callee_chain = child_chain(expr.span.start, callee_start, needs_chain, flags);
            let strip = flags_after_wrap(flags, needs_chain);
            ChainLink {
                needs_chain,
                node_type: "CallExpression",
                child_key: child_key!("CallExpression", ",\"callee\":"),
                child: call.callee,
                child_flags: call_callee_flags(callee_chain, strip),
                tail: ChainTail::Call {
                    call,
                    optional: call_optional_field(
                        view,
                        call,
                        expr.span,
                        callee_start,
                        callee_chain,
                        strip,
                    ),
                },
            }
        }
        ast::ExpressionKind::MemberExpression(member) => {
            let needs_chain = needs_chain_wrap(view, expr, flags);
            let object_chain = child_chain(
                expr.span.start,
                view.expr(member.object).span().start,
                needs_chain,
                flags,
            );
            let strip = flags_after_wrap(flags, needs_chain);
            ChainLink {
                needs_chain,
                node_type: "MemberExpression",
                child_key: child_key!("MemberExpression", ",\"object\":"),
                child: member.object,
                child_flags: ExprFlags {
                    chain: object_chain,
                    strip_optional: strip,
                },
                // `optional` is omitted along an unparenthesized decorator's call/member
                // spine.
                tail: ChainTail::Member {
                    member,
                    optional: (!strip).then_some(member.optional),
                },
            }
        }
        ast::ExpressionKind::TSNonNullExpression(non_null) => {
            let needs_chain = needs_chain_wrap(view, expr, flags);
            // A parenthesized inner chain seals at the parens, so the paren-aware
            // child check applies like it does for calls/members.
            let inner_chain = child_chain(
                expr.span.start,
                view.expr(non_null.expression).span().start,
                needs_chain,
                flags,
            );
            ChainLink {
                needs_chain,
                node_type: "TSNonNullExpression",
                child_key: child_key!("TSNonNullExpression", ",\"expression\":"),
                child: non_null.expression,
                // strip dies here: TSNonNullExpression is not a call/member
                // spine node.
                child_flags: ExprFlags {
                    chain: inner_chain,
                    ..ExprFlags::default()
                },
                tail: ChainTail::NonNull,
            }
        }
        _ => return None,
    })
}

/// A call's `optional` field as its tail writes it: `None` where it is omitted, else its
/// value. `strip` omits it (the unparenthesized decorator's call/member spine, see
/// `ExprFlags`), winning over the rest. Otherwise acorn-typescript omits it on a
/// `typeArguments` call unless the call is part of an optional chain; the chain test is the
/// call's own left segment (parens seal the segment).
///
/// Ordered so the chain test runs only when a `typeArguments` call makes it load-bearing: it
/// walks the callee spine, and the overwhelming majority of calls carry no type arguments and
/// would pay that walk to discard the answer. `KnownFree` is the caller having already resolved
/// that spine to optional-free.
#[inline]
fn call_optional_field(
    view: AstView<'_>,
    call: &ast::CallExpression,
    span: Span,
    callee_start: u32,
    callee_chain: ChainState,
    strip: bool,
) -> Option<bool> {
    let written = !strip
        && (call.type_args.is_none()
            || call.optional
            || (callee_chain != ChainState::KnownFree
                && span.start >= callee_start
                && view.expr(call.callee).has_optional_in_chain(view)));
    written.then_some(call.optional)
}

/// Open one link of [`write_chain`]: its `ChainExpression` wrap where it opens one, then its
/// own header — on the tape the header its tail's fields state — and the key of the child the
/// walk continues into.
fn open_chain_link(w: &mut Sink<'_>, link: &ChainLink<'_>, span: Span, ctx: &Ctx<'_>) {
    if link.needs_chain {
        node_header!(w, "ChainExpression", span, ctx);
        keyed!(w, "ChainExpression", ",\"expression\":");
    }
    let slot = copy_pick!((), {
        #[cfg(debug_assertions)]
        assert_eq!(
            ::tsv_lang::tape::shapes::ENTRIES[usize::from(link.child_key.0)].ty,
            Some(link.node_type),
            "a link's child key is its own entry's"
        );
        match link.tail {
            ChainTail::Call { call, optional } => {
                ::tsv_lang::open_header!(w, "CallExpression"; mask {
                    "typeArguments" => call.type_args.is_some(),
                    "optional" => optional.is_some(),
                })
            }
            ChainTail::Member { optional, .. } => {
                ::tsv_lang::open_header!(w, "MemberExpression"; mask {
                    "optional" => optional.is_some(),
                })
            }
            ChainTail::NonNull => ::tsv_lang::open_header!(w, "TSNonNullExpression"),
        }
    });
    node_header(w, link.node_type, span, ctx, slot);
    key_raw!(w, link.child_key);
}

/// Whether this call/member/non-null node opens a `ChainExpression` wrap.
///
/// Only an [`ChainState::Unresolved`] node walks: the other two states are the
/// parent handing down an answer already established.
fn needs_chain_wrap(view: AstView<'_>, expr: &ast::Expression, flags: ExprFlags) -> bool {
    flags.chain == ChainState::Unresolved && expr.has_optional_in_chain(view)
}

/// What a member's object / a call's callee inherits about the current optional
/// chain: a parenthesized child seals its own chain (the span gap over the
/// stripped `(` is the signal), so it inherits nothing and resolves for itself.
///
/// An unsealed child inherits exactly one verdict. Sitting on an optional chain
/// (this node opened one, or was already inside one) puts the child in it.
/// Otherwise this node resolved `has_optional_in_chain` to `false` — by walking
/// or by inheritance — and an optional-free unsealed node has an optional-free
/// child.
fn child_chain(
    parent_start: u32,
    child_start: u32,
    needs_chain: bool,
    flags: ExprFlags,
) -> ChainState {
    if parent_start < child_start {
        return ChainState::Unresolved;
    }
    if needs_chain || flags.chain == ChainState::InChain {
        ChainState::InChain
    } else {
        ChainState::KnownFree
    }
}

/// The strip flag a call/member node keeps for itself: a `ChainExpression` wrap kills it
/// (the flag doesn't reach past the wrapper).
fn flags_after_wrap(flags: ExprFlags, needs_chain: bool) -> bool {
    !needs_chain && flags.strip_optional
}

/// Emit an object-literal property (a `Property` or a `SpreadElement`).
fn write_object_property(w: &mut Sink<'_>, prop: &ast::ObjectProperty, ctx: &Ctx<'_>) {
    match prop {
        ast::ObjectProperty::Property(p) => write_property(w, p, ctx),
        ast::ObjectProperty::SpreadElement(s) => {
            node_header!(w, "SpreadElement", s.span, ctx);
            keyed!(w, "SpreadElement", ",\"argument\":");
            write_expression(w, ctx.view.expr(s.argument), ctx);
            close_node(w, "SpreadElement", s.span, ctx);
        }
    }
}
