//! Call-argument and arrow shape predicates shared by the call, new, and chain printers.

use super::arg_wrapping::could_expand_arrow_arg;
use crate::ast::AstView;
use crate::ast::ExprId;
use crate::ast::{self, Expression, ExpressionKind, TSType};
use crate::printer::Printer;
use crate::printer::expressions::functions::{arrow_token_end, has_leftmost_arrow_body_parens};
use crate::printer::needs_parens::strip_non_null_wrappers;
use crate::printer::types::helpers::{is_simple_type, unwrap_parenthesized};
use tsv_lang::Span;
use tsv_lang::source_scan::has_newline_after_position;

/// Prettier's `isBooleanTypeCoercion` (`utilities/is-boolean-type-coercion.js`): a plain
/// `Boolean(x)` call — the `!!x` coercion spelled as a call.
///
/// A `shouldNotIndent` term (`key === "arguments" && isBooleanTypeCoercion(parent)`,
/// binaryish.js), so its argument's binary chain takes no continuation indent, exactly as
/// `!!(a || b)`'s operand does. Every conjunct is prettier's, and a wrong answer is a wrong
/// indent in one direction or the other:
///
/// - the callee is the bare identifier `Boolean` — `new Boolean(…)` is a `NewExpression`,
///   not a call, and indents like any other argument position;
/// - **exactly one argument** — `Boolean(a || b, c)` is not a coercion, so its chain
///   indents;
/// - **not optional** — `Boolean?.(a || b)` is read as an ordinary optional call by
///   prettier and indents.
///
/// Asked through [`mark_boolean_coercion_argument`] alone, which is how the answer reaches
/// the argument.
fn is_boolean_type_coercion(call: &ast::CallExpression, printer: &Printer<'_>) -> bool {
    if call.optional || call.arguments.len() != 1 {
        return false;
    }
    let ExpressionKind::Identifier(id) = &printer.view.expr(call.callee).kind else {
        return false;
    };
    printer.with_ident_name(id, |s| s == "Boolean")
}

/// Route a `Boolean()` coercion's lone argument to the flat chain layout
/// ([`is_boolean_type_coercion`]), as a [`Printer::mark_flat_chain`] mark on the argument.
///
/// Called ONCE per call by each call-argument entry point — the plain call's
/// `build_call_doc_with_wrapping` and the member chain's `build_call_args_doc_for_chain_impl`
/// (per `conditional_group` candidate, since each re-enters it) — ahead of every layout. A
/// mark rather than a flat builder named at a layout site: the six argument layouts (the
/// plain default list, the plain comment paths, the freeze-aware item builder, the chain's
/// single-argument, force-expanded and comment arms) all bottom out in
/// `Printer::build_arg_expression_doc`, which reads the mark, so a commented or chain-headed
/// coercion answers exactly as the plain default one does. Prettier reaches the same answer
/// from the other side — its member-chain printer reprints a call's arguments through the
/// same `printCallArguments`, where the parent is still the `Boolean(…)` call. A no-op for
/// every other call, `new Boolean(…)` included.
pub(super) fn mark_boolean_coercion_argument(printer: &Printer<'_>, call: &ast::CallExpression) {
    // Two of the coercion's own conditions, asked first: they read nothing through the
    // view, and a call expression that fails one makes no call here.
    if call.optional || call.arguments.len() != 1 {
        return;
    }
    mark_argument_if_boolean_coercion(printer, call);
}

/// [`mark_boolean_coercion_argument`] past its pre-test: the whole predicate, then the mark.
/// Out of line so the pre-test is all a call site carries.
#[inline(never)]
fn mark_argument_if_boolean_coercion(printer: &Printer<'_>, call: &ast::CallExpression) {
    if is_boolean_type_coercion(call, printer) {
        printer.mark_flat_chain(printer.view.expr(printer.view.expr_list(call.arguments)[0]));
    }
}

/// Check if an argument is "hopefully short" enough to stay inline
///
/// Matches Prettier's `isHopefullyShortCallArgument` logic, which is STRICTER
/// than `isSimpleCallArgument`. Key differences:
/// - Call expressions with > 1 argument are NOT short (even if structurally simple)
/// - Binary expressions check both sides with depth=1
/// - An `as` / `satisfies` cast is short only under [`cast_is_hopefully_short`]; an
///   angle-bracket assertion (`<T>x`) is never short
/// - A JSDoc cast is transparent: the question is re-asked of the wrapped expression,
///   so the rules above still fire through it (`is_simple_call_argument` has no such
///   case, which is what keeps the transparency one level deep)
///
/// Used to determine if tail args can stay inline after a function callback.
fn is_hopefully_short_arg(view: AstView<'_>, expr: &Expression) -> bool {
    match &expr.kind {
        // Prettier: if (node.type === "ParenthesizedExpression") recurse into node.expression.
        // A JSDoc cast is prettier's retained `ParenthesizedExpression` — its annotation
        // attaches to the INNER expression, so the wrapper is transparent here and the
        // shortness question is asked of what it wraps. The recursion is one level deep on
        // purpose: `is_simple_call_argument` has no paren case, so a cast nested inside
        // another argument stays opaque, matching prettier.
        ExpressionKind::CommentBoundPair(cast) => {
            is_hopefully_short_arg(view, view.expr(view.comment_pair(*cast).inner))
        }

        // Prettier: `isBinaryCastExpression(node) || node.type === "TypeCastExpression"` —
        // the `as` / `satisfies` pair (the Flow spellings have no tsv equivalent).
        ExpressionKind::TSAsExpression(cast) => cast_is_hopefully_short(
            view,
            view.ty(cast.type_annotation),
            view.expr(cast.expression),
        ),
        ExpressionKind::TSSatisfiesExpression(cast) => cast_is_hopefully_short(
            view,
            view.ty(cast.type_annotation),
            view.expr(cast.expression),
        ),

        // An angle-bracket assertion (`<T>x`) is NEVER short: prettier's
        // `isBinaryCastExpression` does not list `TSTypeAssertion`, so it falls past the cast
        // branch to `isSimpleCallArgument`, which has no case for it either. Stated here
        // rather than left to the fallthrough (which now answers the same) because the
        // asymmetry with the two arms above IS the rule, and it is asked about exactly here:
        // `<T>{}` and `{} as T` are one seed written two ways, and only one of them hugs.
        ExpressionKind::TSTypeAssertion(_) => false,

        // Prettier: if (isCallLikeExpression(node) && getCallArguments(node).length > 1) return false
        _ if CallLikeArguments::of(view, expr).is_some_and(|arguments| arguments.len() > 1) => {
            false
        }

        // Prettier: if (isBinaryish(node)) check both sides with depth=1
        // Note: Our AST uses BinaryExpression for logical ops (&&, ||, ??) too
        ExpressionKind::BinaryExpression(bin) => {
            is_simple_call_argument(view, view.expr(bin.left), 1)
                && is_simple_call_argument(view, view.expr(bin.right), 1)
        }

        // Prettier: return isRegExpLiteral(node) || isSimpleCallArgument(node)
        // All regex is "hopefully short" regardless of pattern length — the pattern
        // length check in is_simple_call_argument only matters for chain 3+ calls.
        ExpressionKind::RegexLiteral(_) => true,
        _ => is_simple_call_argument(view, expr, 2),
    }
}

/// Prettier's **cast branch of `isHopefullyShortCallArgument`**: an `as` / `satisfies`
/// cast is short when its target type is simple and the expression it wraps is a simple
/// call argument at depth 1.
///
/// The type is read through two rewrites before [`is_simple_type`] sees it, both
/// prettier's:
///
/// 1. **Array element**, at most twice — `T[]` and `T[][]` are as short as `T`, `T[][][]`
///    is not (prettier stops after two, and so does this).
/// 2. **A lone type argument** of a type reference — `A<B>` is as short as `B`, while
///    `A<B, C>` keeps the reference itself, which is never simple once it carries type
///    arguments. That one-argument boundary is the whole reason `{} as Record<K, V>`
///    breaks all args where `{} as T` hugs.
///
/// Parens are unwrapped at each step because prettier's TS AST has no
/// `TSParenthesizedType` node — `(T)[]` reaches its check already as `T[]`.
fn cast_is_hopefully_short(
    view: AstView<'_>,
    type_annotation: &TSType,
    expression: &Expression,
) -> bool {
    let mut ty = unwrap_parenthesized(view, type_annotation);
    for _ in 0..2 {
        let TSType::Array(array) = ty else { break };
        ty = unwrap_parenthesized(view, view.ty(array.element_type));
    }
    if let TSType::TypeReference(reference) = ty
        && let Some(type_arguments) = &reference.type_arguments
        && let &[lone] = view.ty_list(type_arguments.params)
    {
        ty = view.ty(lone);
    }

    is_simple_type(view, ty) && is_simple_call_argument(view, expression, 1)
}

/// The **call-like family** prettier's `isCallLikeExpression` names — a call, a `new`, or a
/// dynamic `import(…)` — read through its `getCallArguments`. An import's "arguments" are its
/// specifier plus the optional options object, which is why this is not simply a slice.
///
/// One spelling of a closed list that both [`is_hopefully_short_arg`] and
/// [`is_simple_call_argument`] ask about. A member present in one of them and missing from
/// the other is exactly the drift this exists to prevent — `import(…)` was missing from both.
#[derive(Clone, Copy)]
enum CallLikeArguments<'a> {
    /// A call's or `new`'s callee and argument list.
    Called {
        callee: &'a Expression,
        arguments: &'a [ExprId],
    },
    /// A dynamic import's specifier and optional options object. It has **no callee**, and
    /// prettier's simplicity test skips the callee arm for it rather than failing on it.
    Imported {
        source: &'a Expression,
        options: Option<&'a Expression>,
    },
}

impl<'a> CallLikeArguments<'a> {
    /// The call-like reading of `expr`, or `None` when it is not call-like.
    fn of(view: AstView<'a>, expr: &'a Expression) -> Option<Self> {
        match &expr.kind {
            ExpressionKind::CallExpression(call) => Some(Self::Called {
                callee: view.expr(call.callee),
                arguments: view.expr_list(call.arguments),
            }),
            ExpressionKind::NewExpression(new_expr) => Some(Self::Called {
                callee: view.expr(new_expr.callee),
                arguments: view.expr_list(new_expr.arguments),
            }),
            ExpressionKind::ImportExpression(import_expr) => Some(Self::Imported {
                source: view.expr(import_expr.source),
                options: view.opt_expr(import_expr.options),
            }),
            _ => None,
        }
    }

    /// Prettier's `getCallArguments(node).length`.
    fn len(self) -> usize {
        match self {
            Self::Called { arguments, .. } => arguments.len(),
            Self::Imported { options, .. } => 1 + usize::from(options.is_some()),
        }
    }

    /// The callee whose own simplicity prettier tests, or `None` where it has none to test.
    fn callee(self) -> Option<&'a Expression> {
        match self {
            Self::Called { callee, .. } => Some(callee),
            Self::Imported { .. } => None,
        }
    }

    /// Whether every argument satisfies `predicate`.
    fn all(self, view: AstView<'a>, mut predicate: impl FnMut(&'a Expression) -> bool) -> bool {
        match self {
            Self::Called { arguments, .. } => {
                arguments.iter().all(|arg| predicate(view.expr(*arg)))
            }
            Self::Imported { source, options } => {
                predicate(source) && options.is_none_or(predicate)
            }
        }
    }
}

/// Whether a second argument keeps the "expand first arg" hug — prettier's
/// `shouldExpandFirstArg` minus its first-argument half, i.e. its three named refusals plus
/// `isHopefullyShortCallArgument(secondArg) && !couldExpandArg(secondArg)`.
///
/// `leading_gap_start` is where this argument's leading gap opens (the previous argument's
/// printed end) — [`could_expand_collection_arg`] needs it to ask prettier's
/// `hasComment(node)` of a bare collection.
///
/// The `has_comments` closure answers whether a comment OCCUPIES THE PAGE in a range — the
/// on-page axis, since `hasComment` is a pure layout question that an owned annotation
/// satisfies. Callers pass `printer.has_comments_on_page_between`.
pub(super) fn is_short_second_arg_for_expand_first<F>(
    view: AstView<'_>,
    arg: &Expression,
    leading_gap_start: u32,
    has_comments: F,
) -> bool
where
    F: Fn(u32, u32) -> bool,
{
    match &arg.kind {
        // The three kinds prettier's `shouldExpandFirstArg` names outright. A spread needs
        // no arm of its own: `isSimpleCallArgument` has no case for one either, so it is
        // refused below exactly as prettier refuses it.
        ExpressionKind::ArrowFunctionExpression(_)
        | ExpressionKind::FunctionExpression(_)
        | ExpressionKind::ConditionalExpression(_) => false,
        // `!couldExpandArg(secondArg)`
        _ if could_expand_collection_arg(view, arg, leading_gap_start, &has_comments) => false,
        // `isHopefullyShortCallArgument(secondArg)`. A truly empty, uncommented `{}` / `[]`
        // reaches this arm and is simple by the vacuous `all` over its members — as it is in
        // prettier, which likewise gives an empty collection no arm of its own.
        _ => is_hopefully_short_arg(view, arg),
    }
}

/// Prettier's **`couldExpandArg` collection arms**: an object or array that would expand —
/// non-empty, or carrying a comment — asked through the `as` / `satisfies` / `<T>` casts
/// `couldExpandArg` recurses into (never through `!`, which it does not look past).
///
/// **Which comments count depends on the spelling, and that asymmetry is prettier's.**
/// `hasComment` is asked of whatever the recursion landed on, so for a BARE collection a
/// comment written before it attaches to the collection and blocks the hug, while for a
/// cast-wrapped one it attaches to the **cast** — which is why `/* c */ {} as T` still hugs
/// and `/* c */ {}` does not. Hence the range: `leading_gap_start` for a bare collection,
/// the collection's own start for a wrapped one.
///
/// A JSDoc cast is deliberately absent: prettier keeps its parens, so `couldExpandArg` sees
/// an opaque paren node rather than the collection inside and expands-first even for a
/// non-empty one. The transparency a cast does get is in [`is_hopefully_short_arg`] —
/// pinned by `calls/expand_first_jsdoc_cast_second_arg`.
fn could_expand_collection_arg<F>(
    view: AstView<'_>,
    arg: &Expression,
    leading_gap_start: u32,
    has_comments: &F,
) -> bool
where
    F: Fn(u32, u32) -> bool,
{
    let (collection, comments_from) = match &arg.kind {
        ExpressionKind::ObjectExpression(_) | ExpressionKind::ArrayExpression(_) => {
            (arg, leading_gap_start)
        }
        ExpressionKind::TSAsExpression(_)
        | ExpressionKind::TSSatisfiesExpression(_)
        | ExpressionKind::TSTypeAssertion(_) => unwrap_ts_type_wrappers(view, arg),
        _ => return false,
    };

    match &collection.kind {
        ExpressionKind::ObjectExpression(obj) => {
            !obj.properties.is_empty() || has_comments(comments_from, collection.span.end)
        }
        ExpressionKind::ArrayExpression(arr) => {
            !arr.elements.is_empty() || has_comments(comments_from, collection.span.end)
        }
        _ => false,
    }
}

/// Whether an arrow's expression body is a call, looking through a trailing `!`.
///
/// Matches prettier's `isCallExpression(stripChainElementWrappers(body))` in
/// `couldExpandArg`: `(x) => fn()` and `(x) => fn()!` are both call bodies, so the
/// arrow hugs the call's open paren rather than breaking at it.
pub(super) fn arrow_body_is_call_through_non_null(view: AstView<'_>, body: &Expression) -> bool {
    matches!(
        strip_non_null_wrappers(view, body).kind,
        ExpressionKind::CallExpression(_)
    )
}

/// Check if an arrow function body is a ternary expression
///
/// Check if an arrow body is a ternary that needs conditional paren treatment.
///
/// Matches Prettier's `couldExpandArg` logic for conditional expressions:
/// - Flat: `(x) => (x ? y : z)` - parens prevent ambiguity with `<=`
/// - Break: `(x) =>\n  x ? y : z,` - no parens needed, clearly arrow body
///
/// Call expressions, objects, and arrays are handled by other code paths.
pub(super) fn is_ternary_arrow_body(body: &Expression) -> bool {
    matches!(body.kind, ExpressionKind::ConditionalExpression(_))
}

/// Whether an arrow's expression body breaks after `=>` with the space before it that a
/// `fits` measurement counts ([`super::arg_wrapping`]'s break-body state): prettier's
/// `shouldAddParensIfNotBreak` — a ternary that does not take its own pair
/// ([`has_leftmost_arrow_body_parens`]), printed
/// `" ", group([ifBreak("", "("), indent([softline, body]), …])` — and only while the body
/// stays on the `=>` line, which a comment ending its line refuses
/// ([`arrow_body_has_leading_own_line_comment`]).
pub(super) fn arrow_body_breaks_after_space(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    body: &Expression,
) -> bool {
    is_ternary_arrow_body(body)
        && !has_leftmost_arrow_body_parens(printer.view, body)
        && !arrow_body_has_leading_own_line_comment(printer, arrow, body)
}

/// Whether a comment in an arrow's `=>`→body gap ends its line — prettier's
/// `hasLeadingOwnLineComment(text, body)` (a leading comment with a newline after it), the
/// conjunct of `shouldPutBodyOnSameLine` that sends the body to `indent([line, body])`, with
/// no space after `=>` (`(a) => /* c */⏎a ? b : c`). The break-body states measure their
/// `=>` line by it ([`arrow_body_breaks_after_space`] and the lone ternary ladder).
pub(super) fn arrow_body_has_leading_own_line_comment(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    body: &Expression,
) -> bool {
    printer
        .comments_in_source_between(arrow_token_end(arrow), body.span().start)
        .any(|c| has_newline_after_position(printer.source, c.span.end))
}

/// Whether an expression is an object literal with properties — the narrow
/// `couldExpandArg` an `import(…)`'s **options** argument asks for its expand-last states.
/// Deliberately not [`could_expand_collection_arg`]: that one answers the expand-FIRST
/// question, which looks through casts and counts comments; this one is a plain shape test
/// on the last argument.
pub(super) fn is_expandable_object(expr: &Expression) -> bool {
    matches!(&expr.kind, ExpressionKind::ObjectExpression(obj) if !obj.properties.is_empty())
}

/// Whether a lone or last argument hugs as ONE doc, through the container ladder: an
/// object or array literal, cast or not ([`is_array_or_object_unwrapped`]), or a function
/// prettier's `couldExpandArg` expands under a cast ([`is_cast_wrapped_expandable_function`]).
///
/// Every caller is a routing site that picks a ladder by this answer — the plain call's and
/// `new`'s single-argument arms, the expand-last tail, and the member chain's multi-argument
/// arm — so they cannot disagree on which arguments take it.
///
/// **A comment the argument prints ahead of its first token refuses**, read on page
/// ([`Printer::cast_shell_run_leads`]): a run in a stripped grouping shell inside the
/// argument's span leads it once printed, which is prettier's `hasComment(lastArg, Leading)`
/// on the reparse. The `(`→argument gap ahead of the span is each caller's own gate.
pub(super) fn hugs_as_container(arg: &Expression, printer: &Printer<'_>) -> bool {
    (is_array_or_object_unwrapped(arg, printer)
        || is_cast_wrapped_expandable_function(printer.view, arg))
        && !printer.cast_shell_run_leads(arg)
}

/// A function argument wrapped in a cast (`as` / `satisfies` / `<T>`, any depth) that
/// prettier's `couldExpandArg` expands: it recurses through the casts (never through `!`)
/// to a `function`, or to an arrow [`could_expand_arrow_arg`] expands. A class has no arm.
///
/// Prettier prints the hugged argument with `expandLastArg` set on the CAST, whose printer
/// does not pass it on — so the function inside prints as it would anywhere: parameters
/// never flattened, no `ArgExpansionBailout`, no softline after a broken expression body.
/// That is the container ladder over the argument's own doc ([`hugs_as_container`]), never
/// the reassembling arms a BARE arrow or `function` takes.
///
/// No emptiness clause, unlike the collection arms: prettier's `FunctionExpression` arm has
/// none, so `fn(function () {} as Record<…>)` hugs and breaks the type inside the hug.
pub(super) fn is_cast_wrapped_expandable_function(view: AstView<'_>, arg: &Expression) -> bool {
    if !matches!(
        arg.kind,
        ExpressionKind::TSAsExpression(_)
            | ExpressionKind::TSSatisfiesExpression(_)
            | ExpressionKind::TSTypeAssertion(_)
    ) {
        return false;
    }
    match &unwrap_ts_type_wrappers(view, arg).0.kind {
        ExpressionKind::FunctionExpression(_) => true,
        &ExpressionKind::ArrowFunctionExpression(arrow) => {
            could_expand_arrow_arg(view, view.arrow_fn(arrow))
        }
        _ => false,
    }
}

/// The container half of prettier's `couldExpandArg`: an object or array literal — read
/// through the TS casts — that is NON-EMPTY, or empty but carrying a comment
/// (`arg.properties.length > 0 || hasComment(arg)`, and the array twin).
///
/// The emptiness clause is load-bearing under a cast: an empty `{}` / `[]` has nothing to
/// expand, so a hug state of it renders as its flat state and falls through — but
/// `<T[]>[]` puts the cast's own `<…>` group inside the hug, and a walk that reaches it
/// selects the hug and breaks the TYPE (`fn(cb, <⏎\tT[]⏎>[])`) where prettier, refusing the
/// expansion, breaks every argument out (`calls/empty_container_cast_last_arg_long`). The
/// comment clause reads **on page** from where a leading comment starts attaching to the
/// container ([`unwrap_ts_type_wrappers`]) through its end: a dangling comment makes an
/// empty literal print multi-line, and a comment after a `<T>` assertion's `>` is the
/// literal's own leading one — which is why `<T[]>/* c */ []` expands where `<T[]>[]` does
/// not.
///
/// What leads the whole ARGUMENT is deliberately not read here, the one axis on which this
/// stops short of `hasComment`. It can only matter for an EMPTY bare container, and an empty
/// one has nothing to break: its hug state renders as its flat state, so every ladder this
/// feeds lands on the same bytes whether the clause admits it or not. The expand-FIRST twin,
/// where the same comment does decide, takes that gap as a parameter
/// ([`could_expand_collection_arg`]).
pub(super) fn is_array_or_object_unwrapped(expr: &Expression, printer: &Printer<'_>) -> bool {
    let (inner, leading_from) = unwrap_ts_type_wrappers(printer.view, expr);
    let non_empty = match &inner.kind {
        ExpressionKind::ArrayExpression(arr) => !arr.elements.is_empty(),
        ExpressionKind::ObjectExpression(obj) => !obj.properties.is_empty(),
        _ => return false,
    };
    non_empty || printer.has_comments_on_page_between(leading_from, inner.span().end)
}

/// Unwrap the TypeScript cast wrappers (`as`, `satisfies`, `<T>`) to get the inner
/// expression, together with the position from which a LEADING comment attaches to that
/// inner expression rather than to something around it.
///
/// Mirrors Prettier's `couldExpandArg`, which looks through `isBinaryCastExpression`
/// (`as`/`satisfies`) and `TSTypeAssertion` (`<T>x`) but NOT `TSNonNullExpression`: a
/// `{...}!` / `[...]!` argument is not treated as an expandable object/array, so it does
/// not hug the call parens.
///
/// **The window is the half `hasComment` reads and a span cannot give.** `couldExpandArg`
/// recurses and only then asks `hasComment` of whatever it landed on, so the question is
/// which comments attach THERE. A `<T>` assertion is the one wrapper that puts source AHEAD
/// of what it wraps, so a comment written after its `>` is the inner node's own leading
/// comment: `<T[]>/* c */ []` satisfies the clause where `<T[]>[]` does not. Every other
/// spelling starts where the inner node does — under `as` / `satisfies` the inner comes
/// FIRST, so a comment ahead of it precedes the whole CAST and attaches there
/// (`/* c */ [] as T` does not expand). Nested assertions take the innermost `>`.
///
/// What leads the whole ARGUMENT is the caller's question, since only the caller knows where
/// that gap opens — see [`could_expand_collection_arg`] and
/// [`is_array_or_object_unwrapped`], which answer it differently and say why.
fn unwrap_ts_type_wrappers<'a>(
    view: AstView<'a>,
    mut expr: &'a Expression,
) -> (&'a Expression, u32) {
    let mut leading_from = expr.span().start;
    loop {
        expr = match &expr.kind {
            ExpressionKind::TSAsExpression(cast) => view.expr(cast.expression),
            ExpressionKind::TSSatisfiesExpression(cast) => view.expr(cast.expression),
            ExpressionKind::TSTypeAssertion(cast) => {
                leading_from = view.ty(cast.type_annotation).span().end;
                view.expr(cast.expression)
            }
            _ => return (expr, leading_from),
        };
    }
}

/// Check if an expression is a function with a block body.
///
/// Matches arrow functions with block bodies (`() => { ... }`) and
/// function expressions (`function() { ... }`). These contain hardlines.
#[inline]
pub(super) fn is_block_function(view: AstView<'_>, expr: &Expression) -> bool {
    matches!(
        &expr.kind,
        &ExpressionKind::ArrowFunctionExpression(arrow)
            if matches!(view.arrow_fn(arrow).body, ast::ArrowFunctionBody::BlockStatement(_))
    ) || matches!(expr.kind, ExpressionKind::FunctionExpression(_))
}

/// Prettier's **`isReactHookCallWithDepsArray`** (`print/call-arguments.js`): a
/// zero-parameter block-body arrow immediately followed by an array literal —
/// `useEffect(() => {…}, [a, b])`, or the three-argument
/// `useImperativeHandle(ref, () => {…}, [a, b])` whose first argument is a plain
/// identifier.
///
/// The shape is the whole rule: prettier reads **no callee name**, so any call written this
/// way takes the layout, `new` and member-chain calls included (one `printCallArguments`
/// serves them all). It is also the FIRST thing that printer asks, above `anyArgEmptyLine`
/// and every specialized layout — which is why an author blank line between the callback and
/// the deps array is collapsed rather than preserved here.
///
/// The `!args.some(hasComment)` conjunct asks about comments **attached to an argument**,
/// not comments anywhere inside one: a comment in the callback's body or beside a deps
/// element leaves the layout alone, while one leading or trailing an argument, or dangling on
/// it (the callback's empty parameter list, an empty deps array), refuses it. The caller
/// supplies that answer through `arg_gap_has_comment`, which it asks of the gaps around the
/// arguments — `(`→first, each inter-argument gap, last→`)` — and of the dangling positions,
/// on the ON-PAGE axis, since an owned annotation glued to an argument is a comment
/// prettier's `hasComment` sees.
pub(super) fn is_react_hook_call_with_deps_array<F>(
    view: AstView<'_>,
    args: &[ExprId],
    arg_gap_has_comment: F,
) -> bool
where
    F: Fn() -> bool,
{
    let base = match args.len() {
        2 => 0,
        3 if matches!(view.expr(args[0]).kind, ExpressionKind::Identifier(_)) => 1,
        _ => return false,
    };

    is_hook_callback_with_deps(view, view.expr(args[base]), view.expr(args[base + 1]))
        && !arg_gap_has_comment()
}

/// The shape half of [`is_react_hook_call_with_deps_array`] — prettier's
/// `isValidHookCallbackAndDepsFormat` minus its comment conjunct: a zero-parameter
/// block-body arrow followed by an array literal.
///
/// Split out for `import(…)`, whose AST carries `source` + `options` rather than an argument
/// slice; prettier reaches it through the same `printCallArguments` (`ImportExpression` is in
/// that printer's header list), so the shape question must have one answer for both.
pub(super) fn is_hook_callback_with_deps(
    view: AstView<'_>,
    callback: &Expression,
    deps: &Expression,
) -> bool {
    matches!(
        callback.kind,
        ExpressionKind::ArrowFunctionExpression(arrow)
            if view.arrow_fn(arrow).params.is_empty()
                && matches!(view.arrow_fn(arrow).body, ast::ArrowFunctionBody::BlockStatement(_))
    ) && matches!(deps.kind, ExpressionKind::ArrayExpression(_))
}

/// Check if an expression is a "simple" call argument (Prettier's `isSimpleCallArgument`)
///
/// Uses depth-limited recursion (typically depth=2) to prevent checking arbitrarily
/// deep structures. Returns false at depth 0.
///
/// Simple cases:
/// - Literals, identifiers, `this`, `super`
/// - Template literals without newlines (with simple expressions)
/// - Objects with simple property values
/// - Arrays with simple elements
/// - Call-like nodes ([`CallLikeArguments`]) with a simple callee and few simple arguments
/// - Member expressions with simple object and property
/// - Update expressions, and unary ones over `!` / `-` / `+` / `~`
///
/// Everything else is NOT simple — notably a TS cast, a meta property, and `typeof` / `void` /
/// `delete`, each of which prettier leaves to its own closing `return false`.
///
/// Reference: prettier's `isSimpleCallArgument` (`utilities/is-simple-call-argument.js`)
pub(crate) fn is_simple_call_argument(view: AstView<'_>, expr: &Expression, depth: usize) -> bool {
    if depth == 0 {
        return false;
    }

    // Prettier opens with `node = stripChainElementWrappers(node)` — the chain-element
    // wrappers ONLY, at the same depth. A cast (`as` / `satisfies` / `<T>`) is deliberately
    // not looked through: prettier has no case for one, so it falls to the closing
    // `_ => false`. That refusal is load-bearing at both callers — a cast argument is what
    // force-expands a 3+ call member chain
    // (`call_has_complex_args`) and what refuses the expand-first hug through
    // `is_hopefully_short_arg`.
    //
    // The spine — a call-like node's callee, a member's object — is walked in a loop, not a
    // recursion: both stay at THIS depth, so a chain is as long as the spine limit lets it be,
    // and a frame per link is what the stack contract prices. Each link's own conditions are
    // pure, so asking them before the rest of the spine answers what the recursion answered.
    let mut expr = expr;
    let expr = loop {
        expr = strip_non_null_wrappers(view, expr);

        // Call-like nodes: the callee must be simple at THIS depth, the arguments must fit
        // within the remaining depth, and each must be simple one level shallower. Prettier
        // skips the callee arm for a dynamic `import(…)`
        // (`node.type === "ImportExpression" || isSimpleCallArgument(node.callee, depth)`)
        // rather than failing on it — it has no callee. Answered ahead of the match because a
        // match guard cannot bind; the family is disjoint from every arm below.
        if let Some(arguments) = CallLikeArguments::of(view, expr) {
            if !(arguments.len() <= depth
                && arguments.all(view, |argument| {
                    is_simple_call_argument(view, argument, depth - 1)
                }))
            {
                return false;
            }
            match arguments.callee() {
                Some(callee) => {
                    expr = callee;
                    continue;
                }
                None => return true,
            }
        }

        // Member expressions: object must be simple, property is simple if not computed
        // (or if computed with a simple expression)
        if let ExpressionKind::MemberExpression(member) = &expr.kind {
            // Non-computed properties (identifiers) are always simple; computed properties
            // must have a simple expression
            if member.computed && !is_simple_call_argument(view, view.expr(member.property), depth)
            {
                return false;
            }
            expr = view.expr(member.object);
            continue;
        }
        break expr;
    };

    match &expr.kind {
        // Simple literals are always simple (Prettier: isLiteral)
        ExpressionKind::Literal(_) => true,

        // Regex: simple only if pattern is short (Prettier: getStringWidth(pattern) <= 5).
        // Uses the precomputed pattern width so this stays source-free.
        ExpressionKind::RegexLiteral(regex) => usize::from(regex.pattern_width) <= 5,

        // Single-word types are simple (Prettier: `isSingleWordType`). A meta property
        // (`import.meta`, `new.target`) is deliberately NOT one — prettier lists neither it
        // nor any `Meta*` node in `isSingleWordType` or `isLiteral`, so it falls to the
        // closing `_ => false`. `PrivateIdentifier` is on prettier's list but unreachable
        // here: a bare `#x` is only ever the left side of `#x in o`, and `a.#b` is answered
        // by the member arm's non-computed short-circuit before it asks.
        ExpressionKind::Identifier(_)
        | ExpressionKind::ThisExpression(_)
        | ExpressionKind::Super(_) => true,

        // Template literals: simple if no newlines and expressions are simple
        ExpressionKind::TemplateLiteral(template) => {
            // Check both raw and cooked for newlines (Prettier checks both).
            // `has_newline` covers the raw side (and the no-escape `Verbatim`
            // cooked, which equals raw); only a `Decoded` cooked can introduce a
            // newline raw lacks (a `\n` escape) — and it owns its string, so this
            // stays source-free.
            let has_newline = view.quasis(template.quasis).iter().any(|q| {
                q.has_newline
                    || matches!(q.cooked, ast::TemplateCooked::Decoded(c) if view.text(c).contains('\n'))
            });
            if has_newline {
                return false;
            }
            // Check all expressions are simple at reduced depth
            view.expr_list(template.expressions)
                .iter()
                .all(|e| is_simple_call_argument(view, view.expr(*e), depth - 1))
        }

        // Objects: simple if all properties are non-computed and values are simple
        ExpressionKind::ObjectExpression(obj) => {
            view.obj_props(obj.properties)
                .iter()
                .all(|prop| match prop {
                    ast::ObjectProperty::Property(p) => {
                        !p.computed
                            && (p.shorthand
                                || is_simple_call_argument(view, view.expr(p.value), depth - 1))
                    }
                    // Spread properties are not simple
                    ast::ObjectProperty::SpreadElement(_) => false,
                })
        }

        // Arrays: simple if all elements are simple (None = hole, which is simple)
        ExpressionKind::ArrayExpression(arr) => {
            view.expr_opt_list(arr.elements).iter().all(|elem| {
                elem.as_ref()
                    .is_none_or(|e| is_simple_call_argument(view, view.expr(*e), depth - 1))
            })
        }

        // Unary expressions with simple operands. Prettier's
        // `simpleCallArgumentUnaryOperators` is exactly these four — `typeof`, `void` and
        // `delete` are all absent, so a `typeof x` argument is NOT simple.
        ExpressionKind::UnaryExpression(unary) => {
            matches!(
                unary.operator,
                ast::UnaryOperator::Minus
                    | ast::UnaryOperator::Plus
                    | ast::UnaryOperator::Bang
                    | ast::UnaryOperator::Tilde
            ) && is_simple_call_argument(view, view.expr(unary.argument), depth)
        }

        // Update expressions (++x, x++)
        ExpressionKind::UpdateExpression(update) => {
            is_simple_call_argument(view, view.expr(update.argument), depth)
        }

        // Everything else is not simple: arrow functions, function expressions, and
        // spread elements (matches prettier — no SpreadElement case), etc.
        _ => false,
    }
}

/// Whether a LONE call argument's own doc renders with its parameter list FLAT inside the
/// hug states — prettier's `printFunction` `shouldExpandParameters` (`print/function.js`),
/// which under `expandLastArg` hands `printFunctionParameters` a `removeLines`'d list so
/// neither hug state can break it.
///
/// Only a `FunctionExpression` can answer yes — an arrow prints through
/// `printArrowFunction`, which has no such rule — and only when every parameter is a plain
/// `Identifier` with no type annotation. A default value, a destructuring pattern, a rest
/// element or a type annotation each leave the list breakable, so the function hugs and its
/// parameters break inside it; an all-plain-identifier list cannot break there, so the whole
/// argument drops to its own line instead.
///
/// ⚠️ Prettier's full condition is "the parent call has more than one argument, OR every
/// parameter is a plain identifier". This spells the one-argument half, the only half a lone
/// argument can be asked about. The other half of its gate is `isCallExpression(parent)`,
/// which a `new` is not — so the `new` printer passes `false` to
/// [`super::arg_wrapping::ArgOpener::lone_hug_ladder`] rather than asking this.
pub(super) fn lone_arg_params_render_flat(view: AstView<'_>, arg: &Expression) -> bool {
    matches!(&arg.kind, &ExpressionKind::FunctionExpression(func) if view.exprs(view.fn_expr(func).params).iter().all(|param| {
        matches!(&param.kind, ExpressionKind::Identifier(id) if id.type_annotation(view).is_none())
    }))
}

/// Whether the call (or `new`) spanning `span` takes the function-composition layout: its
/// `arguments` form the pattern ([`is_function_composition_args`]) and the call is not a
/// decorator's whole expression ([`Printer::decorator_call_target`]) — prettier's
/// `path.parent.type !== "Decorator" && isFunctionCompositionArguments(args)`
/// (`print/call-arguments.js`).
pub(super) fn is_function_composition_call(
    printer: &Printer<'_>,
    span: Span,
    arguments: &[ExprId],
) -> bool {
    printer.decorator_call_target.get() != Some(span)
        && is_function_composition_args(printer.view, arguments)
}

/// Check if arguments form a "function composition" pattern that forces expansion.
///
/// Matches Prettier's `isFunctionCompositionArgs` logic:
/// - 2+ arguments
/// - Either: 2+ function/arrow arguments, OR
///   any argument is a call expression containing a function/arrow argument
///
/// A call under non-null assertions (`find((m) => m)!`, `…!!`) still counts: a `!` asserts a
/// type and nothing else, so it does not change the layout. Prettier's
/// `stripChainElementWrappers` peels the same wrappers (`strip_non_null_wrappers`); grouping
/// parens under the `!` are gone from the tree already (`(find(cb))!`).
///
/// This triggers `allArgsBrokenOut()` in Prettier to expand all arguments.
pub(crate) fn is_function_composition_args(view: AstView<'_>, arguments: &[ExprId]) -> bool {
    if arguments.len() <= 1 {
        return false;
    }

    let mut function_count = 0;

    for arg in arguments {
        let arg = view.expr(*arg);
        if matches!(
            arg.kind,
            ExpressionKind::ArrowFunctionExpression(_) | ExpressionKind::FunctionExpression(_)
        ) {
            function_count += 1;
            if function_count > 1 {
                return true;
            }
        } else if let ExpressionKind::CallExpression(call) =
            &strip_non_null_wrappers(view, arg).kind
        {
            // Check if this call has any function/arrow arguments
            if view.expr_list(call.arguments).iter().any(|child_arg| {
                matches!(
                    view.expr(*child_arg).kind,
                    ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::FunctionExpression(_)
                )
            }) {
                return true;
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `f` over a bare expression parsed from `src` (its spans index into `src`) and the
    /// view of the stores it was parsed into.
    fn with_parsed<R>(src: &str, f: impl for<'a> FnOnce(AstView<'a>, &'a Expression) -> R) -> R {
        let mut stores = ast::AstStores::new();
        let (id, _) = crate::__private::parse_expression(
            src,
            0,
            crate::__private::IslandHost::default(),
            &mut stores,
            "end of input",
            &|_, _| Ok(()),
        )
        .expect("expression should parse");
        let view = stores.view();
        f(view, view.expr(id))
    }

    /// Run `f` over the argument list of a parsed call expression.
    fn with_args<R>(src: &str, f: impl for<'a> FnOnce(AstView<'a>, &'a [ExprId]) -> R) -> R {
        with_parsed(src, |view, expr| match expr {
            Expression {
                kind: ExpressionKind::CallExpression(call),
                ..
            } => f(view, view.expr_list(call.arguments)),
            other => panic!("expected a call expression, got: {other:?}"),
        })
    }

    /// The argument shapes whose parameter list stays breakable inside the hug — everything
    /// but a function expression whose parameters are all plain, unannotated identifiers.
    #[test]
    fn lone_arg_params_render_flat_only_for_plain_identifiers() {
        let flat = |src| with_parsed(src, lone_arg_params_render_flat);

        // Plain identifiers — including none at all.
        assert!(flat("(function () {})"));
        assert!(flat("(function (a, b) {})"));

        // Anything the list can break around leaves it breakable.
        assert!(!flat("(function (a: T) {})"));
        assert!(!flat("(function (a = 1) {})"));
        assert!(!flat("(function ({ a }) {})"));
        assert!(!flat("(function ([a]) {})"));
        assert!(!flat("(function (...a) {})"));
        // One non-plain parameter is enough.
        assert!(!flat("(function (a, b: T, c) {})"));

        // Only a function expression answers yes at all — an arrow prints through
        // `printArrowFunction`, which has no such rule.
        assert!(!flat("((a, b) => {})"));
        assert!(!flat("({ a: b })"));
        assert!(!flat("(class {})"));
    }

    #[test]
    fn simple_call_argument_depth_and_shape() {
        // Depth 0 is always "not simple".
        assert!(!with_parsed("x", |view, expr| is_simple_call_argument(
            view, expr, 0
        )));
        // Literals / identifiers are simple at any positive depth.
        assert!(with_parsed("42", |view, expr| is_simple_call_argument(
            view, expr, 1
        )));
        assert!(with_parsed("foo", |view, expr| is_simple_call_argument(
            view, expr, 1
        )));
        // Regex is simple only if the pattern width is <= 5.
        assert!(with_parsed(
            "/abcde/",
            |view, expr| is_simple_call_argument(view, expr, 2)
        ));
        assert!(!with_parsed("/abcdef/", |view, expr| {
            is_simple_call_argument(view, expr, 2)
        }));
        // A call's args must fit within the remaining depth: `f(a)` needs depth >= 2.
        assert!(!with_parsed("f(a)", |view, expr| is_simple_call_argument(
            view, expr, 1
        )));
        assert!(with_parsed("f(a)", |view, expr| is_simple_call_argument(
            view, expr, 2
        )));
        // Spread elements are never simple.
        assert!(!with_parsed(
            "[...x]",
            |view, expr| is_simple_call_argument(view, expr, 2)
        ));
    }

    #[test]
    fn simple_call_argument_looks_through_only_the_chain_wrappers() {
        let simple =
            |src: &str| with_parsed(src, |view, expr| is_simple_call_argument(view, expr, 2));
        // `!` is prettier's `stripChainElementWrappers`, so `x!` is as simple as `x`.
        assert!(simple("x!"));
        // A TS cast is not looked through — prettier has no case for one.
        assert!(!simple("x as T"));
        assert!(!simple("x satisfies T"));
        assert!(!simple("<T>x"));
        // Only four unary operators are simple; `typeof` / `void` / `delete` are not.
        assert!(simple("-x"));
        assert!(simple("!x"));
        assert!(!simple("typeof x"));
        assert!(!simple("void x"));
        assert!(!simple("delete x.y"));
        // A dynamic import is call-like: its specifier plus optional options object are its
        // arguments, and it has no callee to test.
        assert!(simple("import('a')"));
        assert!(simple("import(a, b)"));
        // …and the argument count is still held to the depth.
        assert!(!with_parsed("import(a, b)", |view, expr| {
            is_simple_call_argument(view, expr, 1)
        }));
    }

    #[test]
    fn hopefully_short_reads_a_cast_through_its_type() {
        let short = |src: &str| with_parsed(src, is_hopefully_short_arg);
        // A bare type reference is simple, so the cast-wrapped seed stays short.
        assert!(short("{} as T"));
        assert!(short("{} satisfies T"));
        // A lone type argument is descended into; two of them are not.
        assert!(short("{} as A<B>"));
        assert!(!short("{} as A<B, C>"));
        // An array element type is unwrapped, at most twice.
        assert!(short("{} as T[]"));
        assert!(short("{} as T[][]"));
        assert!(!short("{} as T[][][]"));
        // The wrapped expression must itself be simple at depth 1.
        assert!(!short("fn(a) as T"));
        assert!(!short("({} as A) as B"));
        // An angle-bracket assertion is never short, whatever its type says.
        assert!(!short("<T>{}"));
        // A call-like argument with more than one argument is never short.
        assert!(short("fn(a)"));
        assert!(!short("fn(a, b)"));
        assert!(short("import('a')"));
        assert!(!short("import('a', b)"));
    }

    #[test]
    fn function_composition_args_detection() {
        // Two arrow args ⇒ composition.
        assert!(with_args("compose(a => a, b => b)", |view, args| {
            is_function_composition_args(view, args)
        }));
        // A single arg is never composition.
        assert!(!with_args("f(a => a)", |view, args| {
            is_function_composition_args(view, args)
        }));
        // A call argument that itself wraps a callback ⇒ composition.
        assert!(with_args("compose(x, g(() => {}))", |view, args| {
            is_function_composition_args(view, args)
        }));
        // Two non-function args ⇒ not composition.
        assert!(!with_args("f(a, b)", |view, args| {
            is_function_composition_args(view, args)
        }));
        // A `!` around the callback-wrapping call changes nothing.
        assert!(with_args("compose(g(() => {})!!, x)", |view, args| {
            is_function_composition_args(view, args)
        }));
        // A member read through the `!` is not a call.
        assert!(!with_args("compose(g(() => {})!.x, x)", |view, args| {
            is_function_composition_args(view, args)
        }));
    }

    #[test]
    fn react_hook_deps_array_shape() {
        // The gap-comment conjunct is the caller's; these cases isolate the shape.
        let shape = |src: &str| {
            with_args(src, |view, args| {
                is_react_hook_call_with_deps_array(view, args, || false)
            })
        };

        // Two-argument form: zero-parameter block arrow, then an array literal.
        assert!(shape("useEffect(() => {}, [a, b])"));
        // The callee name is never read — any call written in the shape takes the layout.
        assert!(shape("fn(() => {}, [a])"));
        // An empty deps array still counts; so does an `async` callback.
        assert!(shape("fn(() => {}, [])"));
        assert!(shape("fn(async () => {}, [a])"));

        // A parameter on the callback disqualifies it…
        assert!(!shape("fn((x) => {}, [a])"));
        // …as does an expression body, or a non-array second argument.
        assert!(!shape("fn(() => a, [b])"));
        assert!(!shape("fn(() => {}, {})"));
        assert!(!shape("fn(() => {}, a)"));
        // A spread is not the callback.
        assert!(!shape("fn(...[() => {}], [a])"));

        // Three-argument form: a plain IDENTIFIER first, then the same pair.
        assert!(shape("useImperativeHandle(ref, () => {}, [a])"));
        // Any other first argument refuses it — prettier tests `type === "Identifier"`.
        assert!(!shape("useImperativeHandle(o.p, () => {}, [a])"));
        assert!(!shape("useImperativeHandle(1, () => {}, [a])"));

        // One or four arguments are not the shape at all.
        assert!(!shape("fn(() => {})"));
        assert!(!shape("fn(() => {}, [a], b)"));

        // A comment attached to an argument refuses it, whatever the shape says.
        assert!(!with_args("fn(() => {}, [a])", |view, args| {
            is_react_hook_call_with_deps_array(view, args, || true)
        }));
    }
}
