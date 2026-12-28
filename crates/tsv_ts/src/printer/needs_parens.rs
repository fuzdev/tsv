// Centralized parenthesization logic for TypeScript printer
//
// This module implements prettier's parenthesization system with a single entry point:
// `needs_parens(expr, ctx)` - determines if an expression needs parens in a given context.
//
// ## Architecture
//
// prettier's parenthesization (`parentheses/needs-parentheses.js`) works by:
// - Switching on the node type (expression being printed)
// - Each case examines the parent context and key (which child position)
// - Returns true if parens needed, false otherwise
//
// We model the "parent context + key" as a `ParenContext` enum.
//
// ## References
// - `needsParentheses` (`parentheses/needs-parentheses.js`) and its parent-side half
//   `parentNeedsParentheses` (`parentheses/parent-needs-parentheses.js`)
// - `printPathNoParens`'s caller (`print/index.js`, the application layer)

use crate::ast::AstView;
use crate::ast::{
    ArrowFunctionBody, AssignmentOperator, BinaryExpression, BinaryOperator, CallExpression,
    Expression, ExpressionKind, LiteralValue, TSInstantiationExpression, UnaryOperator,
    UpdateOperator,
};
use crate::printer::chain::child_stops_optional_chain;
use crate::printer::class_expr_has_decorators;
use crate::printer::comments::{paren_shell_close_after, printed_left_spine_step};
use crate::printer::expressions::conditional::ternary_branch_needs_parens;
use smallvec::SmallVec;
use tsv_lang::Span;

/// Context for parenthesization decisions
///
/// This enum captures WHERE an expression appears in the AST, which determines
/// whether it needs parentheses.
///
/// Every payload is one byte at the same offset, so the tag stays a byte of its own that
/// the dispatch in [`fn@needs_parens`] jumps on directly, and a constant context folds that
/// dispatch away wherever the function inlines. A payload of two bytes would let rustc
/// encode the tag in a niche of the wider one, which costs a decode on every dispatch and
/// keeps the inliner from folding a constant context: [`CallShape`] packs its two facts
/// into one byte for that reason.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ParenContext {
    /// Variable declarator init: `const x = <expr>`
    VariableInit,

    /// `for`-in / `for`-of iterable: `for (const x of <expr>)`
    ///
    /// An assignment as a value takes clarity parens here exactly as it does at a
    /// declarator init. Prettier's `for` exemption for an assignment is keyed on
    /// `ForStatement` init/update — a C-style header's own clause expression — and does
    /// not reach `ForInStatement` / `ForOfStatement`.
    ForInOfRight,

    /// TypeScript export assignment value: `export = <expr>`
    ///
    /// The `export default` twin, minus its leftmost-token rule
    /// ([`export_default_needs_parens`]) — nothing here can reparse as a declaration.
    ExportAssignment,

    /// Enum member initializer: `enum E { A = <expr> }`
    ///
    /// Prettier's assignment rule parenthesizes by default and `TSEnumMember` is not among
    /// its exemptions, so an assignment value takes clarity parens here as at a declarator
    /// init (`A = (a = b)`).
    EnumMemberInit,

    /// Expression statement: `<expr>;`
    ExpressionStatement,

    /// Binary left operand: `<expr> + y`
    BinaryLeft { parent_op: BinaryOperator },

    /// Binary right operand: `x + <expr>`
    BinaryRight { parent_op: BinaryOperator },

    /// Callee position: `<expr>()`. `shape` holds the call's two facts its callee's pair
    /// reads ([`CallShape`]), from [`ParenContext::callee_of`].
    Callee { shape: CallShape },

    /// New expression callee: `new <expr>()`
    NewCallee,

    /// Tagged template tag: `` <expr>`template` ``
    ///
    /// Same precedence rules as `Callee`, plus an optional chain always needs
    /// parens here — an optional chain can't be a template tag per spec
    /// (`` a?.b`x` `` is a syntax error), so the parens seal it.
    TaggedTemplateTag,

    /// Base of member/call chain: `<expr>.method()`
    ChainBase,

    /// Inside TSNonNullExpression: `<expr>!`
    NonNull,

    /// Left side of `as` or `satisfies`: `<expr> as T`
    /// Only angle-bracket `<T>x` needs parens here (as/satisfies are left-associative)
    TypeAssertion,

    /// Expression in angle-bracket assertion: `<T><expr>`
    /// All type assertions need parens here
    AngleBracketAssertion,

    /// Expression in TSInstantiationExpression: `<expr><T>`. `source_pair` is the
    /// printer's answer where the SOURCE settles the pair, facts the printer holds and the
    /// node alone does not: an instantiation `<expr>` that keeps a pair ahead of this second
    /// list ([`instantiation_keeps_pair_before_type_args`], which reads whether this node's
    /// own owner continues its chain), or an optional chain an authored pair seals
    /// ([`instantiation_operand_is_sealed_chain`]).
    InstantiationExpression { source_pair: bool },

    /// Argument of a unary operator: `!<expr>`, `typeof <expr>`, `-<expr>`.
    /// Carries the parent operator so a `+`/`-` operand that would re-tokenize
    /// (`+(+x)` → `++x`, `-(--x)` → `---x`) gets parenthesized.
    UnaryArgument { parent_op: UnaryOperator },

    /// Argument of an update operator: `<expr>++`, `++<expr>`.
    /// An operand looser than a member access keeps its parens — bare `a as T++`
    /// binds `++` to `T`, `a * b++` binds it to `b`. `postfix` names which side the
    /// operator prints on: an instantiation operand keeps its parens only ahead of
    /// a postfix operator (`(f<T>)++`), the one placement where the operator would
    /// follow the type argument list.
    UpdateArgument { postfix: bool },

    /// Argument of await: `await <expr>`
    AwaitArgument,

    /// Argument of yield: `yield <expr>`
    /// Only AssignmentExpression needs parens (yield has lower precedence than binary/conditional)
    YieldArgument,

    /// Arrow function body (expression form): `() => <expr>`
    ArrowBody,

    /// Object property value: `{key: <expr>}`
    ObjectPropertyValue,

    /// Default value of a parameter/pattern (`(a = <expr>) =>`) or a class
    /// property value (`a = <expr>;`)
    DefaultValue,

    /// Spread element argument: `...<expr>`
    SpreadArgument,

    /// Call/array/new argument: `fn(<expr>)`, `[<expr>]`, `new Fn(<expr>)`
    /// Assignment expressions need parens for clarity
    Argument,

    /// Template literal expression: `${<expr>}`
    /// Assignment expressions need parens for clarity
    TemplateLiteralExpression,

    /// Computed `[<expr>]` bracket — an object/class computed property key
    /// (`{[<expr>]: value}`, `class C { [<expr>] }`) or a computed member-access
    /// index (`arr[<expr>]`, `obj?.[<expr>]`). An assignment expression is
    /// parenthesized for clarity in all three (a sequence self-parenthesizes).
    ComputedPropertyKey,

    /// Statement test condition: `if (<expr>)`, `while (<expr>)`, `for (;<expr>;)`,
    /// `do {} while (<expr>)` — and a switch **case** test (`case (<expr>):`), which
    /// asks the same question and takes the same answer.
    /// Assignment expressions need double-parens for clarity: `while ((x = y))`
    StatementTest,

    /// Superclass of a class heritage clause: `class C extends <expr> {}`
    /// Prettier wraps everything that isn't a bare identifier/member/call/literal
    /// (incl. `new`, tagged templates, and non-null, which are valid `extends`
    /// operands but still parenthesized for clarity).
    SuperClass,

    /// Left side of an assignment: `<expr> = …` / `<expr> += …`, whole or as a
    /// destructuring default's target. Every left the grammar's
    /// `LeftHandSideExpression` does not derive bare keeps a pair — see the arm in
    /// [`needs_parens`]. Non-null `x!` is valid bare, so it isn't wrapped (matches
    /// prettier). `operator` is the assignment's own (`=` for a destructuring default):
    /// an instantiation target keeps its pair only ahead of a `>`-led one.
    AssignmentTarget { operator: AssignmentOperator },
}

impl ParenContext {
    /// Whether the position is an operator's operand — a binary's, an assertion's, a
    /// prefix or postfix operator's, a spread's, a member chain's base — where
    /// [`fn@needs_parens`] parenthesizes only the operators and the looser forms
    /// (`printer_adds_operand_pair`'s kind test) — and, as a member chain's base, a
    /// numeric literal (`(0).x`), which the parser charges at the chain instead
    /// (`chain_base_pair`).
    #[inline]
    #[must_use]
    pub(crate) const fn is_operator_position(self) -> bool {
        matches!(
            self,
            ParenContext::BinaryLeft { .. }
                | ParenContext::BinaryRight { .. }
                | ParenContext::TypeAssertion
                | ParenContext::AngleBracketAssertion
                | ParenContext::UnaryArgument { .. }
                | ParenContext::UpdateArgument { .. }
                | ParenContext::AwaitArgument
                | ParenContext::SpreadArgument
                | ParenContext::NonNull
                | ParenContext::ChainBase
        )
    }
}

/// Whether `expr` is an `in` binary expression — the operator that must be
/// parenthesized inside a `for` header init so it isn't read as the `for (x in
/// y)` separator. Shared by `needs_parens` (the ambient for-init rule) and the
/// surgical `in`-wrap at positions that build an expression without a
/// `needs_parens` check.
pub(crate) fn is_in_binary(expr: &Expression) -> bool {
    matches!(&expr.kind, ExpressionKind::BinaryExpression(b) if b.operator == BinaryOperator::In)
}

/// The owner of a second type argument list that follows an instantiation expression's
/// close directly (`f<T><U>…`) — what [`instantiation_keeps_pair_before_type_args`] reads
/// to know whether a pair ahead of that list would cut an optional chain away from it.
#[derive(Clone, Copy)]
pub(crate) enum SecondTypeArgs {
    /// A call's, a `new`'s, a tag's or another instantiation's list: `f<T><U>(x)`,
    /// `new f<T><U>()`, `` f<T><U>`x` ``, `f<T><U>`.
    Expression,
    /// A class heritage's list (`extends (f<T>)<U>`), whose bare spelling no parser but
    /// acorn-typescript takes: tsc and tsv read `extends f<T>` and stop at the `<`.
    Heritage,
}

/// Whether an instantiation expression `head` keeps a paren pair ahead of the second type
/// argument list that follows it, owned by `follow`.
///
/// The tree holds two lists only where tsc's comparison reading of the bare spelling does
/// not parse (`Parser::parse_type_arguments_or_rewind` reads the comparison wherever it
/// does): `f<T><U>`, `new a.b<T><U>()`, `f<T><U, V>(x)`. acorn-typescript — the parser
/// Svelte compiles through — reads the bare spelling as two lists, the same tree as the
/// paired `(f<T>)<U>(x)`, and tsc rejects it, so the pair is the one form both read alike —
/// the repair `fn<T> >= 1` gets — and an authored one is kept.
///
/// The one exception is a head that ends an OPEN optional chain (`a?.b<T><U>()`): a pair
/// there would cut the chain in two — acorn reads the whole call short-circuited, the
/// paired `(a?.b<T>)<U>()` calls whatever the chain produced — and no paren-free spelling
/// tsc accepts exists, so the bare spelling stays, acorn's reading intact and tsc
/// rejecting it as it did the input. A heritage's list is outside the exception: nothing
/// follows it for the pair to cut away from the chain.
pub(crate) fn instantiation_keeps_pair_before_type_args(
    view: AstView<'_>,
    source: &str,
    head: &Expression,
    follow: SecondTypeArgs,
) -> bool {
    matches!(head.kind, ExpressionKind::TSInstantiationExpression(_))
        && (paren_shell_close_after(source, head.span().end).is_some()
            || matches!(follow, SecondTypeArgs::Heritage)
            || !ends_open_optional_chain(view, head))
}

/// Whether an instantiation expression starting at `inst_start` instantiates an optional
/// chain the author SEALED with a pair — `(a?.b)<T>`, or its non-null spelling
/// `(a?.b)!<T>` — which the printer keeps.
///
/// The pair is where the chain ends. Bare, the type arguments join the chain
/// (`a?.b<T>`), and so does whatever follows the instantiation: a tag or a `new` callee
/// written that way is a syntax error (`` a?.b<T>`t` ``, `new a?.b()<T>()`), and a plain
/// call joins it too (`a?.b<T>()` short-circuits the call). Where nothing follows, or an
/// optional link does, the two spellings behave alike at runtime and type alike to tsc, but
/// acorn-typescript — whose tree Svelte compiles — reads them as two trees
/// (`((a?.b)<T>)?.()` printed `a?.b<T>?.()` is one chain where the author wrote two).
pub(crate) fn instantiation_operand_is_sealed_chain(
    view: AstView<'_>,
    inst_start: u32,
    operand: &Expression,
) -> bool {
    child_stops_optional_chain(view, inst_start, false, operand)
        || operand.is_sealing_non_null(view)
}

/// Whether the instantiation `head` instantiates an optional chain, sealed by an authored
/// pair or not (`a?.b<T>`, `(a?.b)<T>`): the one instantiation an optional call takes as
/// its callee bare. A pair around the whole instantiation would end the chain there
/// (`(a?.b<T>)?.()` is two chains to acorn-typescript where `a?.b<T>?.()` is one), so the
/// optional call continues it instead, and its `?.` carries the short-circuit on.
pub(crate) fn instantiates_optional_chain(
    view: AstView<'_>,
    head: &TSInstantiationExpression,
) -> bool {
    let mut level = view.expr(head.expression);
    while let ExpressionKind::TSInstantiationExpression(inst) = &level.kind {
        level = view.expr(inst.expression);
    }
    level.has_optional_in_chain(view) || level.is_sealing_non_null(view)
}

/// Whether the instantiation chain `head` is built on an optional chain no authored pair
/// has sealed (`a?.b<T>`, not `(a?.b)<T>`).
fn ends_open_optional_chain(view: AstView<'_>, head: &Expression) -> bool {
    let mut level = head;
    while let ExpressionKind::TSInstantiationExpression(inst) = &level.kind {
        if level.span().start < view.expr(inst.expression).span().start {
            return false;
        }
        level = view.expr(inst.expression);
    }
    level.has_optional_in_chain(view)
}

impl ParenContext {
    /// The [`ParenContext::Callee`] context of `call`'s callee.
    pub(crate) fn callee_of(call: &CallExpression) -> Self {
        Self::Callee {
            shape: CallShape::new(call.type_args.is_some(), call.optional),
        }
    }
}

/// The facts of a call that its callee's pair reads, packed into one byte so
/// [`ParenContext`] keeps a tag of its own (see its doc).
///
/// - `own_list`: whether the call has a type argument list of its own, which leaves an
///   instantiation callee's pair to the second-list rule
///   ([`instantiation_keeps_pair_before_type_args`]);
/// - `optional`: whether it is an optional call (`<expr>?.()`), whose instantiation callee
///   over an optional chain prints bare ([`instantiates_optional_chain`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CallShape(u8);

impl CallShape {
    const OWN_LIST: u8 = 1;
    const OPTIONAL: u8 = 2;

    /// A plain call: no type argument list of its own, not optional (`<expr>()`).
    pub(crate) const PLAIN: Self = Self(0);

    #[inline]
    #[must_use]
    pub(crate) const fn new(own_list: bool, optional: bool) -> Self {
        let own_list = if own_list { Self::OWN_LIST } else { 0 };
        let optional = if optional { Self::OPTIONAL } else { 0 };
        Self(own_list | optional)
    }

    /// Whether the call has a type argument list of its own (`<expr><T>()`).
    #[inline]
    #[must_use]
    pub(crate) const fn own_list(self) -> bool {
        self.0 & Self::OWN_LIST != 0
    }

    /// Whether the call is optional (`<expr>?.()`).
    #[inline]
    #[must_use]
    pub(crate) const fn optional(self) -> bool {
        self.0 & Self::OPTIONAL != 0
    }
}

/// Determines if an expression needs parentheses in a given context.
///
/// This is the central entry point for all parenthesization decisions.
///
/// `in_for_init` is the ambient "building a `for` header init clause" flag: when
/// set, an `in` binary expression always needs parens (prettier parenthesizes
/// every `in` lexically under the init, regardless of context). It's threaded as
/// a parameter rather than read from a context because parenthesization is a pure
/// function of the node and its surroundings.
pub(super) fn needs_parens(
    view: AstView<'_>,
    expr: &Expression,
    ctx: ParenContext,
    in_for_init: bool,
) -> bool {
    // Ambient for-init rule: an `in` binary always needs parens here. ORed ahead
    // of the context match so it applies uniformly (call args, object values,
    // binary operands, etc.) and never double-wraps a node a context already
    // parenthesizes for precedence (`!(a in b)`, `(a in b).p`).
    if in_for_init && is_in_binary(expr) {
        return true;
    }
    match ctx {
        // Clarity parens around an assignment, and nothing else: prettier's
        // `AssignmentExpression` rule, default-true ([`assignment_value_needs_parens`]).
        // A sequence supplies its own pair, and every other operand at these positions
        // (`??`, `as`, a ternary, `await`) is bare in prettier too.
        // - a declarator init, a `for`-in/of iterable, `export =`, an enum member:
        //   `const x = (y = z);`, `for (const x of (y = z))`, `export = (y = z);`,
        //   `enum E { A = (y = z) }`
        // - an object property value (not in an `ObjectPattern`, which the caller never
        //   asks): `{key: (a = b)}`
        // - a parameter / pattern default or a class property value:
        //   `(a = (b = c)) =>`, `a = (this.a = b);`
        // - a call / array / `new` argument, a template literal expression, a computed
        //   key or index: `fn((a = b))`, `[(a = b)]`, `${(a = b)}`, `{[(a = b)]: c}`
        // - a `yield` argument (unlike `await`, `yield` is looser than a binary or a
        //   ternary, so those stay bare): `yield (x ??= y)`
        // - a statement test, where the doubled pair signals an intentional assignment
        //   rather than a typo for `==`: `while ((x = y))`, `if ((x = getValue()))`
        ParenContext::VariableInit
        | ParenContext::ForInOfRight
        | ParenContext::ExportAssignment
        | ParenContext::EnumMemberInit
        | ParenContext::ObjectPropertyValue
        | ParenContext::DefaultValue
        | ParenContext::Argument
        | ParenContext::TemplateLiteralExpression
        | ParenContext::ComputedPropertyKey
        | ParenContext::YieldArgument
        | ParenContext::StatementTest => assignment_value_needs_parens(expr),

        // Object pattern assignment needs parens: `({a} = x);`
        ParenContext::ExpressionStatement => needs_parens_expression_statement(view, expr),

        // Binary operand precedence
        ParenContext::BinaryLeft { parent_op } => {
            needs_parens_binary_operand(view, expr, parent_op, false, in_for_init)
        }
        ParenContext::BinaryRight { parent_op } => {
            needs_parens_binary_operand(view, expr, parent_op, true, in_for_init)
        }

        // Callee: `(a ? b : c)()`, `(a + b)()`, `(() => {})()`, `(x as T)()`, `(<T>x)()`, etc.
        // TaggedTemplateTag (`(x as T)`template``) shares these precedence rules; both it
        // and NewCallee add the optional-chain rule below.
        // Note: SequenceExpression already adds its own parens in build_sequence_doc
        // Note: ClassExpression needs parens only in NewCallee: `class {}()` is valid but `new class {}()` is not
        ParenContext::Callee { .. } | ParenContext::NewCallee | ParenContext::TaggedTemplateTag => {
            if matches!(ctx, ParenContext::NewCallee) {
                // ClassExpression only needs parens in `new` context
                if matches!(expr.kind, ExpressionKind::ClassExpression(_)) {
                    return true;
                }
                // A `new` callee holding a call on its left spine that no pair encloses
                // takes one too, so the arguments bind to the `new` rather than to the
                // inner call (`new (f())()`). That rule reads which pairs the printer keeps
                // for a reason the source settles, so it is the printer's to answer
                // (`Printer::new_callee_holds_bare_call`), not this function's.
            }
            // A `new` callee or template tag may NOT be an (unsealed) optional chain
            // per spec — `new a?.b()` / `` a?.b`x` `` are syntax errors. So the parens
            // are *always* required (unlike the boundary-dependent member/call/non-null
            // cases, which depend on what follows the chain). The plain call `Callee`
            // context is excluded: `(a?.b)()` strips to the valid `a?.b()`. A non-null
            // assertion that seals the chain (`(a?.b)!`) is handled by the sealed-base
            // rendering, not here (`has_optional_in_chain` returns false for it). An
            // instantiation of an open chain is still that chain (`new (a?.b<T>)()`,
            // `` (a?.b()?.k<T>)`t` ``), so the test reads through its lists
            // ([`ends_open_optional_chain`]).
            if matches!(
                ctx,
                ParenContext::NewCallee | ParenContext::TaggedTemplateTag
            ) && ends_open_optional_chain(view, expr)
            {
                return true;
            }
            // An instantiation called, constructed or tagged keeps its pair (`(f<T>)()`,
            // `new (f<T>)()`, `` (f<T>)`x` ``): bare, its list is the call's, the `new`'s or
            // the tag's own type arguments, a different tree to tsc and acorn-typescript
            // alike (`f<T>()` is a generic call), and over an open optional chain the pair is
            // where the chain ends. An optional call's callee takes it too (`(T<U>)?.(a)`,
            // the same tree as the bare spelling, which acorn-typescript reads as the
            // instantiation called), except over an optional chain, which the call continues
            // bare ([`instantiates_optional_chain`]); a call with a list of its own
            // (`(f<T>)<U>()`) is the second-list rule's. Prettier's
            // `TSInstantiationExpression` callee/tag rule.
            if let ExpressionKind::TSInstantiationExpression(inst) = &expr.kind
                && match ctx {
                    ParenContext::Callee { shape } => {
                        !shape.own_list()
                            && (!shape.optional() || !instantiates_optional_chain(view, inst))
                    }
                    _ => true,
                }
            {
                return true;
            }
            is_await_or_yield(expr)
                || is_type_assertion(expr)
                || is_function_like(expr)
                || is_unary_or_update(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::ConditionalExpression(_)
                        | ExpressionKind::BinaryExpression(_)
                        | ExpressionKind::AssignmentExpression(_)
                )
        }

        // Chain base: `(a + b).method()`, `(await x).method()`, `(yield x).method()`, etc.
        // Numeric literals need parens for `.method()` calls: `0.toString()` is invalid syntax.
        // Prettier normalizes `0..toString()` to `(0).toString()`.
        //
        // Update/unary expressions and arrow functions as a member-access object
        // also need parens: `(++c).p`, `(-a).p`, `(!a).p`, `(typeof a).p`,
        // `(() => 1).p`. Without them the prefix operator binds to the member
        // access (`-a.p` is `-(a.p)`) or the arrow body absorbs it (`() => 1.p` is
        // an arrow returning `1.p`). Function/class/object expressions do NOT need
        // them — their brace-delimited bodies make the parens redundant, and
        // prettier strips them (`(function () {}).p` → `function () {}.p`).
        //
        // An instantiation expression does: a `.`/`?.` after a type argument list is
        // rejected outright (`A<T>.x`, tsc's "cannot be followed by a property access"),
        // a `[` re-lexes it as a relational chain (`A<T>[0]` is `(A < T) > [0]`), and
        // dropping the type args instead would be data loss — `(A<T>).x` keeps the pair
        // (prettier agrees for a member object). The chain linearizer reads this
        // verdict for its base node, so an instantiation reached as a member object or a
        // `!` operand becomes a parenthesized base by the same rule.
        ParenContext::ChainBase => {
            is_lower_precedence(expr)
                || is_numeric_literal(expr)
                || is_unary_or_update(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::TSInstantiationExpression(_)
                )
        }

        // Spread argument: `...(a || b)`, `...(a ? b : c)`, `...(await x)`, `...(x as T)`
        ParenContext::SpreadArgument => is_lower_precedence(expr),

        // Non-null: `(a + b)!`, `(!x)!`, `(a ? b : c)!`, `(yield x)!`, `(++x)!`, etc.
        // UpdateExpression needs parens too: `(++x)!` is `NonNull(++x)`, but `++x!`
        // parses as `++(x!)` (`Update(NonNull)`) — a different AST. An arrow function
        // needs parens as well (`((a) => a)!` — bare `(a) => a!` is `(a) => (a!)`, and
        // a block-body `(a) => {}!` can't postfix the arrow at all → unreparseable).
        // Function/class expressions don't: their brace-delimited bodies make the
        // parens redundant, and prettier strips them. An instantiation expression
        // does: a `!` starts an expression, so it cannot follow a type argument list
        // (`f<T>!` does not parse — tsc's `canFollowTypeArgumentsInExpression`), and
        // prettier keeps that pair too.
        ParenContext::NonNull => {
            is_lower_precedence(expr)
                || is_unary_or_update(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::TSInstantiationExpression(_)
                )
        }

        // Type assertion (as/satisfies): `(a + b) as T`, `(await x) as T`, `(<U>x) as T`
        // Arrow functions need parens because `(...args) => x as T` parses as `(...args) => (x as T)`
        // Ternary/assignment need parens: `(a ? b : c) as T` vs `a ? b : c as T` (different semantics)
        // Only angle-bracket assertions need parens here (as/satisfies are left-associative)
        //
        // One more pair is kept by the JOIN of two tokens rather than by kind — the
        // instantiation-tail rule of the binary-left arm, with the keyword as the follower:
        // an operand whose last printed token is a type argument list's `>` keeps its pair
        // (`(f<T>) as T`, `(-f<T>) satisfies T`). tsc takes the list ahead of any binary
        // operator, `as` and `satisfies` included, but acorn-typescript — the parser Svelte
        // compiles with — gives it up ahead of any token that can start an expression on the
        // same line, and a word can: bare, `f<T> as T` does not parse there (nor under tsv's
        // own parser), and `f<T> as [T]` is the comparison `f < T > as[T]`. Prettier strips
        // it ("Instantiation expression parens").
        ParenContext::TypeAssertion => {
            is_await_or_yield(expr)
                || ends_with_instantiation_close(view, expr, in_for_init)
                || matches!(
                    expr.kind,
                    ExpressionKind::BinaryExpression(_)
                        | ExpressionKind::ConditionalExpression(_)
                        | ExpressionKind::AssignmentExpression(_)
                        | ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::TSTypeAssertion(_)
                )
        }

        // Angle-bracket assertion: `<T>(a + b)`, `<T>(<U>x)`, `<T>(x as U)`, `<T>(a ? b : c)`
        // Both need parens for: await/yield, all type assertions, binary, conditional, assignment, arrow
        ParenContext::AngleBracketAssertion => needs_parens_unary_arg_common(expr),

        // Unary argument: `!(a + b)`, `!(await x)`, `!(<T>x)`, `typeof (a ? b : c)`.
        // The shared rule, plus the `+`/`-` same-sign guard so an operand that
        // would re-tokenize with the parent (`+(+x)`, `-(--x)`, `+(++x)`) is
        // parenthesized (prettier's UnaryExpression/UpdateExpression cases).
        // An operand led by a *forward-binding* comment (a JSDoc cast, a bundler
        // annotation) also takes a wrapping pair — `!(/** @type {A} */ (x).y)`, not
        // `!/** @type {A} */ (x).y` — because bare, the comment reads as annotating the
        // operator rather than the operand. That is NOT decided here: the comment sits in
        // the gap between the operator and the operand, so `build_unary_doc` sees it
        // positionally and adds the parens itself. Deciding it here too would double-wrap.
        ParenContext::UnaryArgument { parent_op } => {
            needs_parens_unary_arg_common(expr) || needs_parens_unary_same_sign(expr, parent_op)
        }

        // Update argument: `(a * b)++`, `(-b)++`, `(a = b)++`, `(a as T)++`, `(f<T>)++`.
        //
        // The same shape as `NonNull` above, for the same reason: an update operator
        // binds on its operand exactly as `!` does, so every operand looser than a
        // member access takes the pair (bar a sequence, looser still — `build_sequence_doc`
        // prints its own). Bare, the operator captures the wrong operand
        // (`a * b++` is `a * (b++)`, `-b++` is `-(b++)`, `(a) => a++` is an arrow whose
        // body is the update) — a different tree, and at the postfix spelling one the
        // author could not have written, since the operand's grammar there is a
        // `LeftHandSideExpression`. The parser ACCEPTS these: an invalid update target
        // is a deferred early error (the "Assigning to rvalue" acorn reports), so the
        // printer has to print the tree it was handed. The prefix operand's grammar is
        // the wider `UnaryExpression`, which admits a unary, another update and an
        // `await` bare — but none of those is a valid target either, so the one rule
        // costs only a redundant pair on code no program can run.
        //
        // The instantiation half is postfix-only: a `++` starts an expression, so it
        // cannot follow a type argument list (tsc's `canFollowTypeArgumentsInExpression`)
        // and bare `f<T>++` does not parse at all, while a prefix `++f<T>` leaves nothing
        // after the `>` — so `++(f<T>)` still strips. A BARE instantiation is the only
        // operand this clause can ever see: the precedence clauses ahead of it already
        // parenthesize every composite operand, so the join axis — the operand's
        // rightmost printed token, `ends_with_instantiation_close` — is read only where a
        // composite operand can reach it bare (a joining binary left, the left of `as` /
        // `satisfies`, a `>`-led or `/=` assignment target).
        ParenContext::UpdateArgument { postfix } => {
            is_lower_precedence(expr)
                || is_unary_or_update(expr)
                || matches!(expr.kind, ExpressionKind::ArrowFunctionExpression(_))
                || (postfix && matches!(expr.kind, ExpressionKind::TSInstantiationExpression(_)))
        }

        // Instantiation: `(<T>() => {})<U>`, `(x as A)<T>`, `(<T>x)<U>`, `(await x)<T>`, `(a = b)<T>`
        // Ternary/binary/assignment need parens to preserve semantics:
        // `(a ? b : c)<T>` vs `a ? b : c<T>` (different - ternary result vs alternate instantiated)
        // A unary or update operand does too: bare, the operator takes the instantiation
        // (`typeof a<T>` is `typeof (a<T>)`, `-a<T>` is `-(a<T>)`), and a postfix update
        // has no bare spelling at all (`a++<T>` does not parse).
        // An instantiation instantiated again takes the pair the printer decided.
        ParenContext::InstantiationExpression { source_pair } => {
            source_pair
                || is_await_or_yield(expr)
                || is_type_assertion(expr)
                || is_function_like(expr)
                || is_unary_or_update(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::ConditionalExpression(_)
                        | ExpressionKind::AssignmentExpression(_)
                        | ExpressionKind::BinaryExpression(_)
                )
        }

        // Await argument: `await (a + b)`, `await (x as T)`, `await (<T>x)`, `await (a ? b : c)`
        // Parens needed for precedence/semantics - await has higher precedence than ?:
        // Assignment: `await (x ??= y)` — without parens, parses as `(await x) ??= y` (syntax error)
        // `await` takes a UnaryExpression operand, so the lower-precedence yield and
        // arrow forms need parens too: `await (yield x)` (bare `await yield x` is a
        // syntax error), `await (() => {})` (bare `await () => {}` is invalid).
        ParenContext::AwaitArgument => {
            is_type_assertion(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::BinaryExpression(_)
                        | ExpressionKind::ConditionalExpression(_)
                        | ExpressionKind::AssignmentExpression(_)
                        | ExpressionKind::YieldExpression(_)
                        | ExpressionKind::ArrowFunctionExpression(_)
                )
        }

        // Arrow body: `() => ({})`, `() => (x = y)`, `() => (@dec class {})`
        // Note: ConditionalExpression is handled specially in build_arrow_body_doc
        // using if_break - parens only when inline, not when on new line
        ParenContext::ArrowBody => match &expr.kind {
            ExpressionKind::ObjectExpression(_) | ExpressionKind::AssignmentExpression(_) => true,
            // A DECORATED class expression cannot open a concise body: `@` is not a token
            // `ConciseBody` admits, so `() => @dec class {}` does not reparse. An
            // undecorated `class {}` opens one fine and stays bare, as prettier keeps it.
            // The same leftmost-token question a composite body asks through
            // `leftmost_arrow_body_parens_span`, at the body's own root.
            &ExpressionKind::ClassExpression(c) => {
                class_expr_has_decorators(view, view.class_expr(c))
            }
            _ => false,
        },

        // Superclass: `extends (a + b)`, `extends (a ? b : c)`, `extends (await x)`,
        // `extends ((a) => b)`, `extends (x as T)`, `extends (-x)`. The
        // lower-precedence and unary/update forms cover the operator cases; beyond
        // those prettier also parenthesizes `new`, tagged templates, and a bare object
        // (which would otherwise be read as the class body) — all valid `extends`
        // operands it still wraps for clarity. Bare identifiers, member/call chains,
        // literals, untagged templates, and `class`/`function` expressions stay
        // unparenthesized. `SequenceExpression` is absent because `build_sequence_doc`
        // already adds its own parens.
        //
        // Prettier first strips the chain-element wrappers (non-null `!` — and, in
        // ESTree, the `ChainExpression` optional-chain wrapper, which tsv folds into
        // member/call nodes) and tests the *inner* expression (#18652): a lone
        // `extends (Base!)` drops to `extends Base!`, while `extends (new Base()!)`
        // keeps the parens because the stripped `new` still wraps.
        ParenContext::SuperClass => {
            // An instantiation superclass keeps its pair (`extends (f<T>)`): bare, its list
            // is the heritage's own type arguments, another tree (prettier's
            // `TSInstantiationExpression` superclass rule).
            if matches!(expr.kind, ExpressionKind::TSInstantiationExpression(_)) {
                return true;
            }
            let stripped = strip_non_null_wrappers(view, expr);
            is_lower_precedence(stripped)
                || is_unary_or_update(stripped)
                || matches!(
                    stripped.kind,
                    ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::NewExpression(_)
                        | ExpressionKind::TaggedTemplateExpression(_)
                        | ExpressionKind::ObjectExpression(_)
                )
                // A *decorated* class expression must be parenthesized —
                // `extends @deco class {}` reads the `@deco` as decorating the
                // enclosing class and the inner `class {}` as the heritage body,
                // producing unreparseable output. A bare (undecorated) class
                // expression stays unwrapped (prettier keeps `extends class {}`).
                || matches!(
                    &stripped.kind,
                    &ExpressionKind::ClassExpression(c) if class_expr_has_decorators(view, view.class_expr(c))
                )
        }

        // An assignment's left must be a `LeftHandSideExpression`; a target that is not
        // one bare parsed only because the author parenthesized it (the deferred
        // `AssignmentTargetType` early error — tsc's parser accepts the pair), so the
        // pair is load-bearing and stays, by KIND, under every assignment operator:
        // - a type assertion (`(x as T) = …`; bare, `x as T = 1` is a parse error);
        // - an operator expression — unary, update, `await`, binary, logical — whose
        //   bare reprint (`-a = 1`) is a grammar error;
        // - an alternative of `AssignmentExpression` itself — conditional, arrow,
        //   `yield` — whose bare reprint absorbs the `=` (`a ? b : c = 1` is
        //   `a ? b : (c = 1)`), a different program;
        // - a function expression, whose body tsc's parser does not continue past into
        //   an `=` (TS2809 on `x = function () {} = 1`); a class expression it does, so
        //   that one stays bare.
        // Prettier strips all but the assertions (docs/conformance_prettier_ts.md
        // §TypeScript, "Non-LHS assignment target parens"). Non-null `x!` is a valid
        // bare target, so it isn't wrapped.
        //
        // One more pair is kept by the JOIN of two tokens rather than by kind — the
        // instantiation-tail rule of the binary-left arm, one operator family over: a
        // target whose last printed token is a type argument list's `>` keeps its pair
        // ahead of a `>`-led `>>=` / `>>>=`, before which tsc's grammar takes no type
        // argument list (`f<T> >>= c` does not parse; `(f<T>) >>= c` does), and ahead of a
        // `/=`, which can start a regular expression and so refuses the list on the same
        // line (`f<T>⏎/= c` parses; the joined `f<T> /= c` does not). Prettier strips it
        // too ("Instantiation expression parens").
        ParenContext::AssignmentTarget { operator } => {
            (matches!(
                operator,
                AssignmentOperator::RightShiftAssign
                    | AssignmentOperator::UnsignedRightShiftAssign
                    | AssignmentOperator::DivideAssign
            ) && ends_with_instantiation_close(view, expr, in_for_init))
                || is_type_assertion(expr)
                || matches!(
                    expr.kind,
                    ExpressionKind::UnaryExpression(_)
                        | ExpressionKind::UpdateExpression(_)
                        | ExpressionKind::AwaitExpression(_)
                        | ExpressionKind::BinaryExpression(_)
                        | ExpressionKind::ConditionalExpression(_)
                        | ExpressionKind::ArrowFunctionExpression(_)
                        | ExpressionKind::YieldExpression(_)
                        | ExpressionKind::FunctionExpression(_)
                )
        }
    }
}

//
// Simple predicates (expression type groupings)
//

/// Strip trailing non-null assertion (`!`) wrappers, returning the inner expression.
///
/// tsv's mirror of prettier's `stripChainElementWrappers`: tsv has no distinct
/// `ChainExpression` node (optional chains fold into member/call), so only the
/// non-null wrapper needs unwrapping. Shared by the `extends`-clause paren decision
/// (#18652: `extends (Base!)` → `extends Base!`, the `!` binds tightly so the
/// heritage paren is redundant) and the call-arg arrow-body check
/// (`arrow_body_is_call_through_non_null`, `couldExpandArg`'s
/// `isCallExpression(stripChainElementWrappers(body))` — `=> fn()!` is a call body
/// that hugs the open paren).
pub(in crate::printer) fn strip_non_null_wrappers<'a>(
    view: AstView<'a>,
    mut expr: &'a Expression,
) -> &'a Expression {
    while let ExpressionKind::TSNonNullExpression(non_null) = &expr.kind {
        expr = view.expr(non_null.expression);
    }
    expr
}

/// `await x` or `yield x` - always need parens together in most contexts
fn is_await_or_yield(expr: &Expression) -> bool {
    matches!(
        expr.kind,
        ExpressionKind::AwaitExpression(_) | ExpressionKind::YieldExpression(_)
    )
}

/// Lower precedence expressions that need parens in chain/spread/non-null contexts
/// Combines: await/yield + type assertions + binary/conditional/assignment
fn is_lower_precedence(expr: &Expression) -> bool {
    is_await_or_yield(expr)
        || is_type_assertion(expr)
        || matches!(
            expr.kind,
            ExpressionKind::BinaryExpression(_)
                | ExpressionKind::ConditionalExpression(_)
                | ExpressionKind::AssignmentExpression(_)
        )
}

/// `x as T`, `x satisfies T`, or `<T>x` - TypeScript type assertions
fn is_type_assertion(expr: &Expression) -> bool {
    matches!(
        expr.kind,
        ExpressionKind::TSAsExpression(_)
            | ExpressionKind::TSSatisfiesExpression(_)
            | ExpressionKind::TSTypeAssertion(_)
    )
}

/// The rule shared by a unary operator's argument and an angle-bracket
/// assertion's operand: await/yield, any type assertion, and the
/// lower-precedence binary / conditional / assignment / arrow forms all need
/// parens.
fn needs_parens_unary_arg_common(expr: &Expression) -> bool {
    is_await_or_yield(expr)
        || is_type_assertion(expr)
        || matches!(
            expr.kind,
            ExpressionKind::BinaryExpression(_)
                | ExpressionKind::ConditionalExpression(_)
                | ExpressionKind::AssignmentExpression(_)
                | ExpressionKind::ArrowFunctionExpression(_)
        )
}

/// Prettier's UnaryExpression/UpdateExpression-under-UnaryExpression rule: a
/// `+`/`-` operand that would re-tokenize with the parent operator needs parens
/// — a same-operator unary (`+(+x)`, `-(-x)`) or a matching-sign *prefix* update
/// (`+(++x)`, `-(--x)`). Otherwise `+ +` / `- -` / `+ ++` / `- --` glue into
/// `++` / `--` / `+++` / `---`. Postfix updates (`+(x++)` → `+x++`) bind tightly
/// and never merge, so they're excluded; `!`/`~`/`typeof`/`void`/`delete` never
/// form a longer token, so only `+`/`-` parents apply.
fn needs_parens_unary_same_sign(expr: &Expression, parent_op: UnaryOperator) -> bool {
    let (unary_sign, update_sign) = match parent_op {
        UnaryOperator::Plus => (UnaryOperator::Plus, UpdateOperator::Increment),
        UnaryOperator::Minus => (UnaryOperator::Minus, UpdateOperator::Decrement),
        _ => return false,
    };
    match &expr.kind {
        ExpressionKind::UnaryExpression(u) => u.operator == unary_sign,
        ExpressionKind::UpdateExpression(u) => u.prefix && u.operator == update_sign,
        _ => false,
    }
}

/// Arrow function or function expression
fn is_function_like(expr: &Expression) -> bool {
    matches!(
        expr.kind,
        ExpressionKind::ArrowFunctionExpression(_) | ExpressionKind::FunctionExpression(_)
    )
}

/// Prefix/postfix unary or update expression (`-x`, `!x`, `typeof x`, `void x`,
/// `delete x`, `++x`, `x--`). These bind looser than member access, call, and
/// the postfix `!` non-null operator, so they need parens as a member-access
/// object (`(-x).p`), a chain callee (`(-x)()`), or a non-null operand (`(++x)!`)
/// — without them the operator captures the wrong operand (`-x.p` is `-(x.p)`;
/// `++x!` is `++(x!)`). `UpdateExpression` is easy to omit when adding such a
/// context (it was missed for `ChainBase` and `NonNull`); routing every
/// postfix/access-precedence arm through this predicate keeps them in lockstep.
fn is_unary_or_update(expr: &Expression) -> bool {
    matches!(
        expr.kind,
        ExpressionKind::UnaryExpression(_) | ExpressionKind::UpdateExpression(_)
    )
}

/// Whether `expr` is an instantiation expression reached through the prefix forms that
/// print their operand bare after the operator — a unary operator's, an `await`'s, a
/// `yield`'s, an angle-bracket assertion's: `f<T>`, `-f<T>`, `await f<T>`, `<U>f<T>`.
/// Prettier's `isInstantiationExpressionOperand` walk, which parenthesizes such an operand
/// under every binary operator ([`binary_operand_pair`]).
fn is_instantiation_operand<'a>(view: AstView<'a>, mut expr: &'a Expression) -> bool {
    loop {
        expr = match &expr.kind {
            ExpressionKind::TSInstantiationExpression(_) => return true,
            ExpressionKind::UnaryExpression(unary) => view.expr(unary.argument),
            ExpressionKind::AwaitExpression(await_expr) => view.expr(await_expr.argument),
            ExpressionKind::YieldExpression(yield_expr) => match view.opt_expr(yield_expr.argument)
            {
                Some(argument) => argument,
                None => return false,
            },
            ExpressionKind::TSTypeAssertion(assertion) => view.expr(assertion.expression),
            _ => return false,
        };
    }
}

/// Whether a binary operator's printed spelling JOINS a `>` the operand before it ended on
/// — one table for two askers: the unfrozen binary-left rule
/// ([`needs_parens_binary_operand`], via `ends_with_instantiation_close`) and the tail half
/// of the frozen `new X<T>` slice's join question
/// ([`super::Printer::frozen_slice_absorbs_left_binding_suffix`]).
///
/// The answer is a REJECTION table over the three parsers that grade the output — tsc,
/// acorn-typescript and tsv itself — plus the one operator pair that rebinds silently. A tail
/// joins when the bare spelling is not a form all three read as the input meant:
///
/// - `+` and `-` are the operators that also OPEN an expression, so the `>` takes the
///   operator's own right-hand side and the whole thing reads as a relational chain
///   (`new X<T> + 1` is `((new X) < T) > +1` at every parser, tsv included) — accepted
///   everywhere and a different tree everywhere;
/// - `>`, `>>` and `>>>` are rejected by all three;
/// - `<` and `>=` are rejected by **tsc** (`'>' expected` / `Expression expected`), and so by
///   prettier, which is a front end for it. acorn-typescript and tsv accept them as the same
///   tree, which is exactly why no reparse of tsv's own output can see the loss;
/// - `<<` is the mirror: tsc accepts it as the same tree, and **acorn-typescript** rejects it.
///   tsv is acorn's drop-in, so the pair stays.
///
/// Every other operator lets all three backtrack to the type arguments, which is what makes
/// the bare spelling AST-identical there.
///
/// This is the TAIL half of the `canFollowTypeArgumentsInExpression` seam — an operand that
/// ENDS on a `>`. Its DUAL, an operand that ends on the `>`'s left and whose own `<`…`>`
/// region would re-lex as the argument list, lives in the arm of
/// [`needs_parens_binary_operand`] keyed on
/// `ast::BinaryExpression::relexes_as_type_arguments`. Neither half is derivable from
/// the other, and a change to one is a question about the other: the two are findable from
/// here and from there, and nowhere else.
pub(in crate::printer) const fn joins_a_trailing_angle_bracket(op: BinaryOperator) -> bool {
    matches!(
        op,
        BinaryOperator::Plus
            | BinaryOperator::Minus
            | BinaryOperator::LessThan
            | BinaryOperator::GreaterThan
            | BinaryOperator::GreaterThanEquals
            | BinaryOperator::LeftShift
            | BinaryOperator::RightShift
            | BinaryOperator::UnsignedRightShift
    )
}

/// Whether the LAST token `expr` prints is the closing `>` of an instantiation
/// expression's type argument list — the instantiation itself, or a node whose
/// rightmost child prints bare at its end (a binary's printed right operand — the
/// innermost one of a rebalanced same-operator logical chain — a prefix
/// operator's argument, an angle-bracket assertion's operand, a conditional's
/// alternate, an arrow's expression body, an `await` / `yield` argument). A child that
/// takes its own pair in that position ends the operand on a `)` instead, so the walk
/// stops there; every other node ends on a token of its own (`!`, `)`, `]`, `}`, a
/// name, a literal). A shell the PRINTER retains for a comment is invisible here —
/// the walk asks `needs_parens`, which does not see that decision — so such an
/// operand takes a redundant outer pair, at this arm and at every other alike. The
/// `new X<T>` spelling ends on the `()` the printer always emits, so it is not in
/// the class, and `as` / `satisfies` end on a TYPE rather than on an expression, so
/// nothing can re-lex their tail.
///
/// The conditional, arrow, `await` and `yield` descents are live only at a position
/// that pairs none of those kinds — a Svelte block head, asked through
/// `crate::__private::prints_ending_on_instantiation_close`. Every `ParenContext` arm that reads
/// this walk (a joining binary left, a `>`-led or `/=` assignment target, the left of
/// `as` / `satisfies`) already pairs all four by kind, so there the walk only agrees
/// with a pair the arm takes anyway: one pair, never two. An arrow's CONDITIONAL body is
/// the one layout-dependent end — flat, the arrow prints it in a pair of its own, and
/// broken it prints it bare — so the walk takes the broken answer, which costs a
/// redundant outer pair in the flat layout and is sound in both.
pub(crate) fn ends_with_instantiation_close(
    view: AstView<'_>,
    expr: &Expression,
    in_for_init: bool,
) -> bool {
    match &expr.kind {
        ExpressionKind::TSInstantiationExpression(_) => true,
        ExpressionKind::ConditionalExpression(conditional) => {
            ends_with_instantiation_close(view, view.expr(conditional.alternate), in_for_init)
                && !ternary_branch_needs_parens(view.expr(conditional.alternate))
        }
        &ExpressionKind::ArrowFunctionExpression(arrow) => match view.arrow_fn(arrow).body {
            // A sequence body prints its own pair; a conditional one takes the arrow's
            // pair only when flat (see above), so it counts as bare.
            ArrowFunctionBody::Expression(body) => {
                let body = view.expr(body);
                ends_with_instantiation_close(view, body, in_for_init)
                    && (matches!(body.kind, ExpressionKind::ConditionalExpression(_))
                        || (!needs_parens(view, body, ParenContext::ArrowBody, in_for_init)
                            && !matches!(body.kind, ExpressionKind::SequenceExpression(_))))
            }
            ArrowFunctionBody::BlockStatement(_) => false,
        },
        ExpressionKind::AwaitExpression(await_expr) => {
            let argument = view.expr(await_expr.argument);
            ends_with_instantiation_close(view, argument, in_for_init)
                && !needs_parens(view, argument, ParenContext::AwaitArgument, in_for_init)
        }
        ExpressionKind::YieldExpression(yield_expr) => {
            yield_expr.argument.is_some_and(|argument| {
                let argument = view.expr(argument);
                ends_with_instantiation_close(view, argument, in_for_init)
                    && !needs_parens(view, argument, ParenContext::YieldArgument, in_for_init)
            })
        }
        // The PRINTED right operand: a same-operator logical chain nested to the right
        // (`a ?? (b ?? f<T>)`) prints rebalanced, with no pair (`a ?? b ?? f<T>`), so its
        // last operand is the innermost right one (`BinaryExpression::rebalanced_right`). A
        // pair a comma-list region keeps there is not seen, which costs nothing: every
        // position that reads this walk pairs a logical operand by kind. Every other
        // operator's right operand is its own.
        ExpressionKind::BinaryExpression(binary) => {
            let right = binary.rebalanced_right(view);
            let ctx = ParenContext::BinaryRight {
                parent_op: binary.operator,
            };
            ends_with_instantiation_close(view, right, in_for_init)
                && (!needs_parens(view, right, ctx, in_for_init)
                    || prints_bare_behind_region_close(view, binary, right, in_for_init))
        }
        ExpressionKind::UnaryExpression(unary) => {
            let ctx = ParenContext::UnaryArgument {
                parent_op: unary.operator,
            };
            ends_with_instantiation_close(view, view.expr(unary.argument), in_for_init)
                && !needs_parens(view, view.expr(unary.argument), ctx, in_for_init)
        }
        ExpressionKind::UpdateExpression(update) if update.prefix => {
            let ctx = ParenContext::UpdateArgument { postfix: false };
            ends_with_instantiation_close(view, view.expr(update.argument), in_for_init)
                && !needs_parens(view, view.expr(update.argument), ctx, in_for_init)
        }
        ExpressionKind::TSTypeAssertion(assertion) => {
            let ctx = ParenContext::AngleBracketAssertion;
            ends_with_instantiation_close(view, view.expr(assertion.expression), in_for_init)
                && !needs_parens(view, view.expr(assertion.expression), ctx, in_for_init)
        }
        _ => false,
    }
}

/// Numeric literal - needs parens in chain base context because `0.toString()` is invalid.
/// Prettier normalizes `0..toString()` to `(0).toString()`.
fn is_numeric_literal(expr: &Expression) -> bool {
    matches!(
        &expr.kind,
        ExpressionKind::Literal(lit) if matches!(lit.value, LiteralValue::Number(_))
    )
}

//
// Complex helpers (non-trivial logic)
//

/// Expression statement: `<expr>;`
/// Object/function/class expressions and object pattern assignments need parens
/// when they start the statement, to avoid being reparsed as a block, function
/// declaration, or class declaration. `({...});`, `(function () {});`,
/// `(class {});` — matches prettier's "statement starts with `{`/`function`/`class`"
/// rule (parentheses/needs-parentheses.js).
fn needs_parens_expression_statement(view: AstView<'_>, expr: &Expression) -> bool {
    match &expr.kind {
        // Object expression: `({...});` needs parens to avoid being parsed as a block
        ExpressionKind::ObjectExpression(_) => true,
        // Function/class expression: `(function () {});` / `(class {});` need parens
        // to avoid being reparsed as a declaration (which also changes meaning —
        // an anonymous declaration is a syntax error).
        ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_) => true,
        // Object pattern assignment: `({a, b} = obj);` needs parens — and so does a
        // compound operator's object LITERAL left (`({ a } += x);`), which the parser keeps
        // a literal and the printer lays out as the pattern prettier reads there. The pair
        // goes around the whole assignment, as for the pattern: `({ a }) += x` does not
        // parse under acorn ("Assigning to rvalue").
        ExpressionKind::AssignmentExpression(assign) => matches!(
            view.expr(assign.left).kind,
            ExpressionKind::ObjectPattern(_) | ExpressionKind::ObjectExpression(_)
        ),
        // Sequence: check the first expression
        ExpressionKind::SequenceExpression(seq) => view
            .expr_list(seq.expressions)
            .first()
            .is_some_and(|first| needs_parens_expression_statement(view, view.expr(*first))),
        _ => false,
    }
}

/// Walk to the leftmost (first-printed) leaf of an expression, mirroring
/// prettier's `startsWithNoLookaheadToken` (utilities/starts-with-no-lookahead-token.js).
///
/// Used to decide whether an expression statement must be wrapped in parens
/// because its leftmost token is an object/function/class — e.g. `(class {}).foo`
/// wraps the class, not the whole member expression. Recurses through the
/// positions that print first (`.left`, `.object`, `.callee`, `.test`, …) and
/// stops at IIFE callees/tags (already parenthesized) to match prettier.
pub(crate) fn leftmost_no_lookahead<'a>(view: AstView<'a>, expr: &'a Expression) -> &'a Expression {
    leftmost_no_lookahead_reached(view, expr, LeftmostText::Printed).0
}

/// Which text a leftmost walk reads the first token of.
///
/// The two differ at one node: a function or class dividend ([`is_function_dividend`]),
/// whose pair the binary's own builder supplies — and a verbatim slice has no builder.
// TODO: the walks' older stops — an IIFE callee or tag, a non-LHS assignment target — rest
// on a printed pair too, and still stand under `Frozen`: `(⏎// prettier-ignore⏎function ()
// {}()⏎);` freezes to a line that opens on `function`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeftmostText {
    /// The printed form: a function or class dividend takes its own pair, so the division
    /// opens on that `(` and the walk stops there — descending would wrap it twice.
    Printed,
    /// A format-ignore freeze of the walked expression: its verbatim slice stands in for
    /// the builders, so a dividend opens on a pair only where the author wrote one. A bare
    /// one (`function () {}   / 2`) opens on its keyword, and the walk reads through to it.
    Frozen,
}

impl LeftmostText {
    /// The text a value prints as: its verbatim slice when a freeze replaces its builders.
    pub(crate) const fn of_value(frozen: bool) -> Self {
        if frozen { Self::Frozen } else { Self::Printed }
    }
}

/// [`leftmost_no_lookahead`], plus the one fact about *how* the walk arrived: whether
/// the leftmost node is the OBJECT of a computed, non-optional member expression.
///
/// That is the shape `ExpressionStatement`'s `[lookahead ∉ { `let [` }]` restriction
/// keys on, and the walk is the only place that knows it — by the time a caller holds
/// the leftmost node the step that reached it is gone. One walk answers both questions
/// so the two readings can't drift.
pub(crate) fn leftmost_no_lookahead_reached<'a>(
    view: AstView<'a>,
    expr: &'a Expression,
    text: LeftmostText,
) -> (&'a Expression, bool) {
    // A loop down the leftmost spine, not a recursion: a chain is as long as the spine
    // limit lets it be, and a frame per link is what the stack contract prices
    fn walk<'a>(
        view: AstView<'a>,
        mut expr: &'a Expression,
        text: LeftmostText,
        mut computed_member_object: bool,
    ) -> (&'a Expression, bool) {
        loop {
            (expr, computed_member_object) = match &expr.kind {
                // Binary and logical share `BinaryExpression` here — recurse into `.left`, except
                // into a function or class dividend that opens on its own pair
                // ([`dividend_opens_on_its_pair`]).
                ExpressionKind::BinaryExpression(b) => {
                    if dividend_opens_on_its_pair(view, expr, b, text) {
                        return (expr, computed_member_object);
                    }
                    (view.expr(b.left), false)
                }
                // A non-LHS target that takes its own pair (`(function () {}) = 1`, `(a + b)
                // = 1`) already prints `(` first, so the walk stops there, as at an IIFE
                // callee — descending would wrap a leading function a second time. A cast
                // target's pair is older and prettier's: prettier still descends through it
                // and wraps the leftmost node inside (`(({}).x as T) = 1`), so for the three
                // cast kinds the walk goes on, matching it.
                ExpressionKind::AssignmentExpression(a) => {
                    if !is_type_assertion(view.expr(a.left))
                        && needs_parens(
                            view,
                            view.expr(a.left),
                            ParenContext::AssignmentTarget {
                                operator: a.operator,
                            },
                            false,
                        )
                    {
                        return (expr, computed_member_object);
                    }
                    (view.expr(a.left), false)
                }
                ExpressionKind::MemberExpression(m) => {
                    (view.expr(m.object), m.computed && !m.optional)
                }
                ExpressionKind::ConditionalExpression(c) => (view.expr(c.test), false),
                ExpressionKind::SequenceExpression(s) => {
                    match view.expr_list(s.expressions).first() {
                        Some(&first) => (view.expr(first), false),
                        None => return (expr, computed_member_object),
                    }
                }
                // IIFEs (`(function () {})()` / `` (function () {})`x` ``) are already
                // parenthesized by their callee/tag, so prettier stops the walk there.
                ExpressionKind::CallExpression(call) => {
                    if matches!(
                        view.expr(call.callee).kind,
                        ExpressionKind::FunctionExpression(_)
                    ) {
                        return (expr, computed_member_object);
                    }
                    (view.expr(call.callee), false)
                }
                &ExpressionKind::TaggedTemplateExpression(t) => {
                    let t = view.tagged_tpl(t);
                    if matches!(view.expr(t.tag).kind, ExpressionKind::FunctionExpression(_)) {
                        return (expr, computed_member_object);
                    }
                    (view.expr(t.tag), false)
                }
                // Postfix update (`x++`) prints its argument first; prefix (`++x`) does not.
                ExpressionKind::UpdateExpression(u) if !u.prefix => (view.expr(u.argument), false),
                ExpressionKind::TSAsExpression(e) => (view.expr(e.expression), false),
                ExpressionKind::TSSatisfiesExpression(e) => (view.expr(e.expression), false),
                ExpressionKind::TSNonNullExpression(e) => (view.expr(e.expression), false),
                ExpressionKind::TSInstantiationExpression(e) => (view.expr(e.expression), false),
                _ => return (expr, computed_member_object),
            };
        }
    }
    walk(view, expr, text, false)
}

/// Whether `export default <expr>;` wraps the expression in parens — for either of two
/// independent reasons.
///
/// **Semantic:** its first *printed* token would be a bare `function`/`class` keyword,
/// which the grammar reads as a (hoisted) declaration, leaving the rest of the expression
/// (`.m()`, `= 1`, `as T`) dangling and unreparseable. Mirrors prettier's
/// `startsWithNoLookaheadToken(expr, isFunctionOrClass)` (parentheses/needs-parentheses.js).
///
/// **Clarity:** the value is an assignment ([`assignment_value_needs_parens`]) — the same
/// answer every other value position gives. The two overlap only on an assignment whose
/// leftmost token is a class/function, and either reason alone emits the one pair.
///
/// ⚠️ A `true` here does **not** mean the pair encloses the value's trailing comment gap:
/// it closes at the expression, so `export default`'s terminator split passes
/// `operand_parens_printed: false` (see `build_export_default_value_doc`).
///
/// Unlike the shared `leftmost_no_lookahead`, the callee/tag/object descent is
/// **paren-aware**: it stops when that child is itself parenthesized (a binary
/// tag `(f(){}+x)`, a lower-precedence callee, …), because the printed form then
/// starts with `(` and needs no outer paren. That avoids the double-wrap the raw
/// walk hits — prettier's own util docstring flags it as "overzealous if there
/// already are necessary grouping parentheses". So does the binary-left descent at a
/// function or class dividend, which takes its own pair (`export default (function () {})
/// / 2;`) — in the text the value prints as (`text`, [`LeftmostText`]: a frozen value's
/// verbatim slice has the pair only where the author wrote it). The other descents
/// (conditional test, cast operand, …) print the keyword bare, so they recurse
/// unconditionally like `leftmost_no_lookahead`.
pub(crate) fn export_default_needs_parens(
    view: AstView<'_>,
    expr: &Expression,
    text: LeftmostText,
) -> bool {
    // Two independent reasons for one pair — the value-position assignment rule below,
    // and the leftmost-token rule this function is named for.
    assignment_value_needs_parens(expr)
        || matches!(
            export_default_leftmost(view, expr, text).kind,
            ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_)
        )
}

/// An assignment used as a VALUE takes clarity parens (`const x = (y = z);`).
///
/// Prettier's rule for `AssignmentExpression` is default-TRUE with a short exemption
/// list, so this is the whole answer at every position that asks only it — the
/// `needs_parens` arm naming them, plus `export default`. The exemptions it does grant —
/// a C-style `for` header's own init/update clause, an expression statement, a chained
/// assignment's RHS, an object-pattern property value — are each answered by *their*
/// context arm returning false, never here.
///
/// One predicate and one arm rather than a `matches!` per position: spelled per
/// position, a position that never asked was a silent miss (`for (let i = (a = b); ;)`,
/// `for (const x of (a = b))`, `export = (a = b)` and an enum member's `A = (a = b)` all
/// dropped the pair).
fn assignment_value_needs_parens(expr: &Expression) -> bool {
    matches!(expr.kind, ExpressionKind::AssignmentExpression(_))
}

fn export_default_leftmost<'a>(
    view: AstView<'a>,
    mut expr: &'a Expression,
    text: LeftmostText,
) -> &'a Expression {
    // A loop down the leftmost spine, not a recursion: a chain is as long as the spine limit
    // lets it be, and a frame per link is what the stack contract prices
    loop {
        expr = match &expr.kind {
            // A division whose function or class dividend opens on its own pair starts with
            // that `(`, like the paren-aware descents below: the walk stops at the division.
            ExpressionKind::BinaryExpression(b)
                if dividend_opens_on_its_pair(view, expr, b, text) =>
            {
                return expr;
            }
            ExpressionKind::BinaryExpression(b) => view.expr(b.left),
            ExpressionKind::AssignmentExpression(a) => view.expr(a.left),
            ExpressionKind::ConditionalExpression(c) => view.expr(c.test),
            // A `SequenceExpression` self-parenthesizes in `build_sequence_doc` (its printed
            // form always starts with `(`), so — like the paren-aware member/call/tag descents
            // below — the walk stops here instead of recursing to the leftmost operand.
            // Recursing would double-wrap a class/function-leftmost sequence:
            // `export default ((class {}, x))` instead of prettier's `(class {}, x)`.
            ExpressionKind::SequenceExpression(_) => return expr,
            ExpressionKind::UpdateExpression(u) if !u.prefix => view.expr(u.argument),
            ExpressionKind::TSAsExpression(e) => view.expr(e.expression),
            ExpressionKind::TSSatisfiesExpression(e) => view.expr(e.expression),
            ExpressionKind::TSNonNullExpression(e) => view.expr(e.expression),
            ExpressionKind::TSInstantiationExpression(e) => view.expr(e.expression),
            // Descents that cross a would-be-parenthesized child: stop there, since its
            // leading `(` already guards any inner keyword.
            ExpressionKind::MemberExpression(m)
                if !needs_parens(view, view.expr(m.object), ParenContext::ChainBase, false) =>
            {
                view.expr(m.object)
            }
            ExpressionKind::CallExpression(call)
                if !needs_parens(
                    view,
                    view.expr(call.callee),
                    ParenContext::callee_of(call),
                    false,
                ) =>
            {
                view.expr(call.callee)
            }
            &ExpressionKind::TaggedTemplateExpression(t)
                if !needs_parens(
                    view,
                    view.expr(view.tagged_tpl(t).tag),
                    ParenContext::TaggedTemplateTag,
                    false,
                ) =>
            {
                view.expr(view.tagged_tpl(t).tag)
            }
            _ => return expr,
        };
    }
}

/// Whether the `<` region of a relational chain would open on a `(` in the PRINTED form —
/// the second disjunct of the relational arm in [`needs_parens_binary_operand`], and the
/// half `BinaryExpression::relexes_as_type_arguments` cannot answer.
///
/// That flag is a byte scan the parser ran over the SOURCE, and its `(` head arm looks
/// THROUGH a shell, because the shell the arm was written for is one the printer STRIPS:
/// `a < (arr[b - 1]) > c` prints as `a < arr[b - 1] > c`, so the two authorings of that one
/// document owe one verdict (`npm run paren:audit`'s `< > operand` class enumerates
/// exactly that pair). Where the printer KEEPS the shell the look-through grades the wrong
/// text — the content is no type, so the scan declines the pair, while the `(` it looked
/// through is still in the output, and a `(`-headed region IS a type-argument list to a
/// reader that grades bracket matching and the follow token rather than the body. Both of
/// the resulting spellings are documents the printer itself would emit:
/// `x < (a = b) > (t, u)` is rejected flat, and `x < (a = b) > c` the moment a width puts a
/// line terminator past the `>`.
///
/// The question is about the region's FIRST PRINTED BYTE, not about the operand NODE, so
/// this walks the operand's leftmost printed spine. A `(` inherited from a descendant opens
/// the region exactly as the operand's own would: `x < (a = b)[0] > (t, u)` prints the
/// assignment's required pair and the member prints nothing ahead of it, so the region still
/// opens on `(` — and a bare spelling there is a document tsv cannot reparse.
///
/// Two nodes carry a pair no position asks for, and both are tested at every step rather
/// than at the root alone:
///
/// - a [`CommentBoundPair`](crate::ast::CommentBoundPair), whose parens are semantically
///   required — strip them and the cast stops being one — so its own doc always prints
///   them. A `/** @type {T} */` the author glued to the shell of a `<` operand is the same
///   document as the shell without it, and the region reads alike either way: the head scan
///   steps over a comment;
/// - a `SequenceExpression`, which supplies its own grouping pair in `build_sequence_doc`.
///   (The region-keyed reading already commits on a sequence — the `,` spells the argument
///   separator — so this is belt-and-braces, and it is here because the rule is about the
///   printed `(`, not about which reading happens to reach it.)
///
/// **Which `(` opens the region, and what may stand between the root and it.** The walk
/// goes down the printed left spine to the first child that prints in a pair
/// ([`printed_left_spine_step`]), and the node directly above that child decides
/// ([`RegionHop`]):
///
/// - a plain **computed** member, whose `[` is the one postfix the type grammar gives a
///   parenthesized type. The reading of the region then carries on past the `]`, so the
///   pair is owed only where every node above is such a member or a list hop: any other
///   hop puts a token there that no reading continues past — `.` (a qualified name needs
///   an identifier head, never a `)`), a plain call's `(`, a plain template's backtick, an
///   operator, a `?` — and an OPTIONAL member or call prints `?.` first, whose `?` is not
///   a type token either;
/// - an **argument list** — an instantiation's, a generic call's, a generic tagged
///   template's. The parser's own lookahead keeps a region claimed where a `<` stands
///   behind a shell that heads it, and reads nothing past that list (the parser's
///   `OperandEnd::RegionHeadShell`), so whatever stands ABOVE the list on the spine is
///   beside the point: `x < (typeof a)<C>(e).m > c` owes the pair that
///   `x < (typeof a)<C>(e) > c` does. The pair is owed there on the shells the recorded
///   flag does not already answer for ([`shell_content_may_read_as_a_type`]);
/// - anything else closes the region at the `)`, and no pair is owed.
///
/// A hop that could put a type SEPARATOR behind the `)` instead (`,`, `|`, `&`) cannot be
/// reached without the operand ROOT itself taking a pair first, since each of those binds
/// looser than `<` and a sequence self-parenthesizes — so the root test above has already
/// answered. The one other token a type operand may be followed by, `extends`, is no
/// expression token, so no printed `)` is ever followed by it.
///
/// ⚠️ The one token in that list whose answer is a tsv POSITION rather than a grammar fact
/// is the non-null `!`: it is tsc's `JSDocNonNullableType`, so a compiler reading
/// `(a = b)! ` would carry on, while tsv's own parse follows acorn-typescript and stops —
/// the drop-in contract. A parse that ever admitted `!` after a `)` would put the non-null
/// hop in this walk.
///
/// Over-approximating within the admitted hops is free: a pair around the `>`'s left operand
/// ends the region on a `)`, which continues no type-argument list, so a pair this adds
/// where the bare form would have re-parsed is noise and never a hazard. The arm stays
/// LAYOUT-BLIND with the rest of the family — whether the `>` ends a line is not knowable
/// where parens are decided, and the follow token past the `)` is read the same way at every
/// width — so the pair stands at every width.
fn relational_region_opens_on_a_kept_shell(
    view: AstView<'_>,
    operand: &Expression,
    in_for_init: bool,
) -> bool {
    // The root's own pair is the one its POSITION derives — the same `needs_parens` call
    // `Printer::build_binary_operand_doc` makes for a `<`'s right operand.
    let mut node = operand;
    if prints_its_own_paren_pair(node)
        || needs_parens(
            view,
            node,
            ParenContext::BinaryRight {
                parent_op: BinaryOperator::LessThan,
            },
            in_for_init,
        )
    {
        return true;
    }
    // Then down the printed left spine to the first child that prints in a pair — the
    // `(` the region opens on — each step asked through the context its own builder passes
    // for that child ([`printed_left_spine_step`]), so the two cannot drift.
    let mut open = true;
    loop {
        let Some((child, parenthesized)) = printed_left_spine_step(view, node, in_for_init) else {
            return false;
        };
        let hop = RegionHop::of(view, node);
        if prints_its_own_paren_pair(child) || parenthesized {
            return match hop {
                RegionHop::Index => open,
                // A `<` behind the shell keeps the region claimed by the parser's own
                // lookahead whatever stands above the list, and the recorded flag has
                // already answered for every content but one kind — so the pair is owed
                // on those shells alone ([`shell_content_may_read_as_a_type`]), and on a
                // self-parenthesizing child as it is at the root.
                RegionHop::List => {
                    shell_content_may_read_as_a_type(view, child)
                        || prints_its_own_paren_pair(child)
                }
                RegionHop::Closing => false,
            };
        }
        open &= hop != RegionHop::Closing;
        node = child;
    }
}

/// Whether a paren shell around `expr`, kept ahead of an argument list, is one the chain's
/// pair is owed on — a shell the parser's type-argument lookahead reads as a
/// parenthesized type with a list behind it.
///
/// The recorded flag (`BinaryExpression::relexes_as_type_arguments`) answers for most of
/// them by itself: its reading looks through the shell at the content, and a content it
/// claims — an arrow function, a sequence, an instantiation — sets the flag whether the
/// shell is kept or not. What it cannot answer is the content that reads as a type NAME:
/// behind a name the reading steps over the list as the name's own and grades what
/// follows it, which is right where the printer strips the shell (`(A)<C>(e)` prints as
/// `A<C>(e)`, a generic call no type spells) and wrong where it keeps one, since the
/// printed `(`…`)<C>` is a parenthesized type the lookahead claims whatever follows the
/// list. The shells the printer keeps there are an instantiation's unary operand —
/// `(typeof a)<C>`, `(!a)<C>`, `(-1)<C>` — and a union or intersection's own pair
/// (`(a | b)<C>`).
///
/// A unary operand answers only where its own operand ends as a type operand does, and a
/// union or intersection only where every member does ([`ends_like_a_type_operand`]):
/// one that holds a call is no type to the parser's grade of the shell, which then makes
/// no claim behind it.
///
/// **Known gap.** The parser's claim behind a shell that heads the region asks nothing of
/// what the shell holds, so it also covers kept shells this filter omits — a conditional,
/// an assignment, a relational or shift chain, an angle-bracket assertion, a bare-name
/// arrow function, a unary operand that ends on a call (`(a ? b : c)<C>`, `(a = b)<C>`,
/// `(a < b)<C>`, `(<B>a)<C>`, `(typeof a())<C>`). Those chains still print paired, by the
/// clarity pair every `<` left of a `>` takes (`should_flatten`), so the gap is in this
/// filter and not in the output.
fn shell_content_may_read_as_a_type(view: AstView<'_>, expr: &Expression) -> bool {
    match &expr.kind {
        ExpressionKind::UnaryExpression(unary) => match unary.operator {
            UnaryOperator::Typeof | UnaryOperator::Bang => {
                ends_like_a_type_operand(view, view.expr(unary.argument))
            }
            UnaryOperator::Minus => is_numeral(view.expr(unary.argument)),
            UnaryOperator::Plus
            | UnaryOperator::Void
            | UnaryOperator::Delete
            | UnaryOperator::Tilde => false,
        },
        ExpressionKind::BinaryExpression(_) => ends_like_a_type_operand(view, expr),
        _ => false,
    }
}

/// Whether `expr` prints ending on an operand a type-argument list may stand behind in
/// the lookahead's reading: a name or qualified name, `this`, a literal, an object or
/// array, a group, a member of one, or one of those under `typeof` / `!` or ahead of a
/// non-null `!`.
fn ends_like_a_type_operand(view: AstView<'_>, expr: &Expression) -> bool {
    let mut expr = expr;
    // A loop down the spine, not a recursion: a chain is as long as the spine limit lets it
    // be, and a frame per link is what the stack contract prices. Each link's own conditions
    // are pure, so asking them before the rest of the spine answers what a recursion would.
    loop {
        expr = match &expr.kind {
            ExpressionKind::Identifier(_)
            | ExpressionKind::ThisExpression(_)
            | ExpressionKind::Literal(_)
            | ExpressionKind::ObjectExpression(_)
            | ExpressionKind::ArrayExpression(_)
            | ExpressionKind::SequenceExpression(_)
            | ExpressionKind::ImportExpression(_) => return true,
            ExpressionKind::MemberExpression(member) if !member.optional => {
                view.expr(member.object)
            }
            ExpressionKind::TSNonNullExpression(non_null) => view.expr(non_null.expression),
            ExpressionKind::UnaryExpression(unary) => match unary.operator {
                UnaryOperator::Typeof | UnaryOperator::Bang => view.expr(unary.argument),
                UnaryOperator::Minus => return is_numeral(view.expr(unary.argument)),
                _ => return false,
            },
            ExpressionKind::BinaryExpression(binary)
                if matches!(
                    binary.operator,
                    BinaryOperator::Pipe | BinaryOperator::Ampersand
                ) && ends_like_a_type_operand(view, view.expr(binary.right)) =>
            {
                view.expr(binary.left)
            }
            _ => return false,
        };
    }
}

/// Whether `expr` is a numeric or BigInt literal — the operand a `-` makes a negative
/// literal TYPE of.
fn is_numeral(expr: &Expression) -> bool {
    matches!(
        &expr.kind,
        ExpressionKind::Literal(literal)
            if matches!(literal.value, LiteralValue::Number(_) | LiteralValue::BigInt)
    )
}

/// What a node prints directly behind the child that opens its printed form, as the
/// reading of a type-argument region that opened on that child's `(` takes it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RegionHop {
    /// A plain computed member's `[` — the one postfix the type grammar gives a
    /// parenthesized type. The region stays open through it.
    Index,
    /// The `<` of an argument list — an instantiation's, a generic call's, a generic
    /// tagged template's. Behind a shell the parser's lookahead keeps the region claimed
    /// there, reading nothing past the list.
    List,
    /// Anything else, each a token neither reading continues past
    /// ([`relational_region_opens_on_a_kept_shell`] names them). An OPTIONAL member or
    /// generic call is one: it prints `?.` first.
    Closing,
}

impl RegionHop {
    fn of(view: AstView<'_>, node: &Expression) -> Self {
        match &node.kind {
            ExpressionKind::MemberExpression(member) if member.computed && !member.optional => {
                Self::Index
            }
            ExpressionKind::CallExpression(call) if call.type_args.is_some() && !call.optional => {
                Self::List
            }
            &ExpressionKind::TaggedTemplateExpression(tagged)
                if view.tagged_tpl(tagged).type_arguments.is_some() =>
            {
                Self::List
            }
            ExpressionKind::TSInstantiationExpression(_) => Self::List,
            _ => Self::Closing,
        }
    }
}

/// A node whose own doc prints a paren pair whatever position it sits in, so no
/// context-keyed question reaches it — see [`relational_region_opens_on_a_kept_shell`],
/// which names why each one is on that list.
fn prints_its_own_paren_pair(expr: &Expression) -> bool {
    matches!(
        expr.kind,
        ExpressionKind::CommentBoundPair(_) | ExpressionKind::SequenceExpression(_)
    )
}

/// Whether `expr`, the LEFT operand of `parent_op`, is a function or class expression divided
/// — the operand [`needs_parens_binary_operand`] always parenthesizes, since acorn reads the
/// `/` after a bare one's body as a regex wherever its tokenizer takes the keyword for a
/// statement's.
fn is_function_dividend(expr: &Expression, parent_op: BinaryOperator) -> bool {
    parent_op == BinaryOperator::Slash
        && matches!(
            expr.kind,
            ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_)
        )
}

/// Whether the division `expr` opens, in the text a leftmost walk reads ([`LeftmostText`]),
/// on the `(` of a pair around its function or class dividend ([`is_function_dividend`]) —
/// so the walk stops at the division, as at an IIFE callee, where descending to the keyword
/// would wrap it a second time (`((function () {})) / 2;`, `export default ((function () {})
/// / 2);`).
///
/// The printed form always has that pair. A frozen slice has it where the author wrote it,
/// which the spans say: the division's begins at the `(` the parser erased from its left
/// operand, so a dividend starting later than its division sits inside one.
fn dividend_opens_on_its_pair(
    view: AstView<'_>,
    expr: &Expression,
    binary: &BinaryExpression,
    text: LeftmostText,
) -> bool {
    is_function_dividend(view.expr(binary.left), binary.operator)
        && match text {
            LeftmostText::Printed => true,
            LeftmostText::Frozen => view.expr(binary.left).span().start > expr.span().start,
        }
}

/// Why a binary operand prints in a paren pair ([`binary_operand_pair`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::printer) enum OperandPair {
    /// It does not.
    None,
    /// The tree, or a join of two tokens, needs it: stripped, the operand reads as
    /// another program or as none.
    Owed,
    /// For the reader alone: the bare spelling parses to the same tree, and no token
    /// on either side of the pair is one it keeps apart. `a && (await b)`,
    /// `(a % b) + c`, `(a * b) / c`, `(a << b) << c`, `(!a) in b`.
    ///
    /// The one position that withholds it is the operand behind a `>` that may close a
    /// type-argument region, where a `(` commits the list
    /// ([`clarity_pairs_behind_region_close`]) — which reads one pair of another
    /// position as this kind too, a called or tagging function expression's
    /// (`(function () {})()`).
    Clarity,
}

/// Binary operand: `<expr> op y` or `x op <expr>`. `in_for_init` is the ambient
/// for-init flag, read only by the instantiation-tail walk below (it asks the
/// printed shape of the operand's own children).
fn needs_parens_binary_operand(
    view: AstView<'_>,
    expr: &Expression,
    parent_op: BinaryOperator,
    is_right: bool,
    in_for_init: bool,
) -> bool {
    binary_operand_pair(view, expr, parent_op, is_right, in_for_init) != OperandPair::None
}

/// The left operand of a `parent_op` binary as the binary the binary-chain printer
/// FLATTENS into its chain, if it does: its operator chains with `parent_op`
/// (`can_flatten_with`) and it takes no pair in this position, asked through
/// `needs_pair` — `Printer::needs_parens` in the printer, the context-free
/// [`fn@needs_parens`] in the parser. Any other left operand (a binary that does not
/// chain, an `as` / `satisfies` assertion, which owes a pair here) the chain printer
/// builds as an operand of its own, re-entering the expression printer for it.
///
/// One predicate, read by both sides of the depth limit: the chain collectors
/// (`Printer::flattenable_left`), which decide what the walk recurses through, and the
/// parser's binary link (`Parser::binary_link_units`), which prices that walk against
/// `SPINE_LIMIT` — so the two cannot drift. The printer's `needs_pair` answers differ
/// from the context-free one only at a pair the author wrote, which the parser charged
/// as a nesting level when it read it, or at a clarity pair it withholds, which only
/// flattens a link the parser priced as a re-entry; the `for`-header `in` rule the parser
/// reads from its own flag.
#[inline]
pub(crate) fn flattened_left_operand(
    parent_op: BinaryOperator,
    left: &Expression,
    needs_pair: impl FnOnce(&Expression, ParenContext) -> bool,
) -> Option<&BinaryExpression> {
    let ExpressionKind::BinaryExpression(left_binary) = &left.kind else {
        return None;
    };
    let flattens = parent_op.can_flatten_with(left_binary.operator)
        && !needs_pair(left, ParenContext::BinaryLeft { parent_op });
    flattens.then_some(left_binary)
}

/// Whether the binary-chain printer builds `left`, the left operand of a `parent_op`
/// binary, as an operand of its own rather than flattening it into the chain, where the
/// operand continues the chain's left spine: a binary [`flattened_left_operand`] does not
/// flatten, or an `as` / `satisfies` assertion (whose own operand may be the next binary).
/// Every other operand ends the spine, and is built once per chain whatever it is.
///
/// The parser's question at a binary link (`Parser::binary_link_units`), answered with
/// [`fn@needs_parens`] and the parser's own reading of the `for`-header flag
/// (`in_for_init`: inside a header's init, where every `in` binary takes a pair).
pub(crate) fn binary_left_operand_reenters(
    view: AstView<'_>,
    parent_op: BinaryOperator,
    left: &Expression,
    in_for_init: bool,
) -> bool {
    match left.kind {
        ExpressionKind::BinaryExpression(_) => {
            flattened_left_operand(parent_op, left, |left, ctx| {
                needs_parens(view, left, ctx, in_for_init)
            })
            .is_none()
        }
        ExpressionKind::TSAsExpression(_) | ExpressionKind::TSSatisfiesExpression(_) => true,
        _ => false,
    }
}

/// Whether the printer writes a pair around `operand` in `ctx` — a binary's operand, an
/// assertion's operand, a prefix operator's, a spread's, a class heritage, a `new` callee,
/// an instantiation's operand — the parser's question where the source wrote none
/// (`Parser::count_operand_pairs`, `Parser::count_prefix_operand_pairs`, which charge each
/// such pair as a level of the output's nesting, so a format's output parses again).
/// Answered by [`fn@needs_parens`] with the parser's reading of the `for`-header flag, less
/// the pairs counted elsewhere: an assignment and an `in` binary inside a `for` header count
/// their own wherever they stand (`Parser::self_pair`), and a sequence its own
/// (`Parser::sequence_pair`). The printer's answer differs from the context-free one only
/// where it withholds a clarity pair, so the parser may charge a pair the output lacks,
/// never miss one it holds.
///
/// Inline, it answers the commonest operands without [`fn@needs_parens`]: a name or a
/// literal anywhere, a member, call or other primary in an operator's position
/// ([`operator_operand_takes_no_pair`]), a binary operand of a binary whose two operators
/// decide its pair, and anything but an object or class as an arrow's concise body; the
/// rest take [`fn@needs_parens`] out of line.
#[inline]
pub(crate) fn printer_adds_operand_pair(
    view: AstView<'_>,
    operand: &Expression,
    ctx: ParenContext,
    in_for_header: bool,
) -> bool {
    match operand.kind {
        // no context parenthesizes a name, and only a member's object takes a pair around
        // a literal (`(1).a`), which `Parser::chain_base_pair` asks of [`fn@needs_parens`]
        ExpressionKind::Identifier(_)
        | ExpressionKind::Literal(_)
        | ExpressionKind::AssignmentExpression(_)
        | ExpressionKind::SequenceExpression(_) => return false,
        _ if ctx.is_operator_position() && operator_operand_takes_no_pair(operand) => return false,
        ExpressionKind::BinaryExpression(ref child) => {
            if let Some(pair) = binary_operand_takes_pair_by_operators(child, ctx, in_for_header) {
                return pair;
            }
        }
        // an arrow's concise body takes a pair as an object, a decorated class, or an `in`
        // binary in a `for` header, and as nothing else
        ExpressionKind::ObjectExpression(_) | ExpressionKind::ClassExpression(_) => {}
        _ if matches!(ctx, ParenContext::ArrowBody) => return false,
        _ => {}
    }
    printer_adds_operand_pair_by_rule(view, operand, ctx, in_for_header)
}

/// [`printer_adds_operand_pair`] for a binary operand of a binary where its two operators
/// alone decide (`None` elsewhere): a right operand, or a left one under an operator that
/// joins no `>` it may end on — so neither the instantiation-tail join nor the `>`-over-`<`
/// region arm of [`binary_operand_pair`] can answer, and an `in` operand inside a `for`
/// header counts its own pair.
#[inline]
fn binary_operand_takes_pair_by_operators(
    child: &BinaryExpression,
    ctx: ParenContext,
    in_for_header: bool,
) -> Option<bool> {
    let (parent_op, is_right) = match ctx {
        ParenContext::BinaryLeft { parent_op } => (parent_op, false),
        ParenContext::BinaryRight { parent_op } => (parent_op, true),
        _ => return None,
    };
    if !is_right && joins_a_trailing_angle_bracket(parent_op) {
        return None;
    }
    if in_for_header && child.operator == BinaryOperator::In {
        return Some(false);
    }
    Some(binary_child_pair(parent_op, child.operator, is_right) != OperandPair::None)
}

/// Whether `operand` is a kind [`printer_adds_operand_pair`] answers `false` for at every
/// operator position ([`ParenContext::is_operator_position`]): a name, a literal, an
/// assignment or a sequence (which count their own pair), and a primary or a member-chain
/// link, which binds tighter than every operator and which no operator position's arm
/// names (it ends on a token of its own, so no instantiation-tail join reaches it either).
#[inline]
#[must_use]
pub(crate) const fn operator_operand_takes_no_pair(operand: &Expression) -> bool {
    matches!(
        operand.kind,
        ExpressionKind::Identifier(_)
            | ExpressionKind::Literal(_)
            | ExpressionKind::AssignmentExpression(_)
            | ExpressionKind::SequenceExpression(_)
            | ExpressionKind::MemberExpression(_)
            | ExpressionKind::CallExpression(_)
            | ExpressionKind::ThisExpression(_)
            | ExpressionKind::TSNonNullExpression(_)
            | ExpressionKind::ArrayExpression(_)
            | ExpressionKind::ObjectExpression(_)
            | ExpressionKind::TemplateLiteral(_)
            | ExpressionKind::NewExpression(_)
    )
}

/// [`printer_adds_operand_pair`] past its kind test.
#[inline(never)]
fn printer_adds_operand_pair_by_rule(
    view: AstView<'_>,
    operand: &Expression,
    ctx: ParenContext,
    in_for_header: bool,
) -> bool {
    !(in_for_header && is_in_binary(operand)) && needs_parens(view, operand, ctx, in_for_header)
}

/// Whether the printer writes a pair around `object` as a member access's object — a
/// numeric literal (`(1).toString()`) where it is the head the parser asks about
/// (`Parser::chain_base_pair`).
pub(crate) fn printer_parenthesizes_chain_base(view: AstView<'_>, object: &Expression) -> bool {
    needs_parens(view, object, ParenContext::ChainBase, false)
}

/// [`needs_parens_binary_operand`], with the reason the pair is there.
///
/// Every [`OperandPair::Owed`] arm is asked ahead of every [`OperandPair::Clarity`] one,
/// so an operand that takes a pair for two reasons answers with the one that cannot be
/// withheld: `(await f<T>) + 1` is owed by the `>` its `await` operand ends on, though
/// the `await` alone would take a clarity pair there.
fn binary_operand_pair(
    view: AstView<'_>,
    expr: &Expression,
    parent_op: BinaryOperator,
    is_right: bool,
    in_for_init: bool,
) -> OperandPair {
    // These expressions need parens when used as operands of binary expressions: each
    // binds looser than any binary operator.
    // e.g., `a && (b ? c : d)` - without parens it becomes `(a && b) ? c : d`
    // e.g., `(x as string) in obj` - without parens it becomes `x as (string in obj)`
    // e.g., `b || ((fn) => fn)` - without parens it becomes `(b || fn) => fn` (syntax error)
    // (`await` binds tighter than all of them; its pair is the clarity arm further down.)
    if matches!(
        expr.kind,
        ExpressionKind::ConditionalExpression(_)
            | ExpressionKind::AssignmentExpression(_)
            | ExpressionKind::TSAsExpression(_)
            | ExpressionKind::TSSatisfiesExpression(_)
            | ExpressionKind::ArrowFunctionExpression(_)
            | ExpressionKind::YieldExpression(_)
    ) {
        return OperandPair::Owed;
    }

    // Unary expressions as left operand of ** require parens (ES2016+ syntax rule)
    // `-2 ** 3` is a syntax error; must be `(-2) ** 3` or `-(2 ** 3)` — and an `await`
    // operand is a `UnaryExpression` to that rule (`await a ** 2`). An angle-bracket
    // assertion is the TypeScript twin: tsc rejects `<T>x ** 3` with the same diagnostic
    // family, and acorn-typescript reads it as `<T>(x ** 3)` — a different tree. Prettier
    // strips this pair, a cataloged ◆prettier_bug.
    if !is_right
        && parent_op == BinaryOperator::StarStar
        && matches!(
            expr.kind,
            ExpressionKind::UnaryExpression(_)
                | ExpressionKind::TSTypeAssertion(_)
                | ExpressionKind::AwaitExpression(_)
        )
    {
        return OperandPair::Owed;
    }

    // A function or class expression as the left operand of `/` keeps its pair — `(function
    // () {}) / 2`, `(class {}) / 2` — in every position, async, generator, named and decorated
    // forms included. The grammar reads a bare `function () {} / 2` as a division, but acorn
    // (the parser Svelte runs over every `<script>` and template expression) decides each `/`
    // by a token-context heuristic: where its tokenizer takes the keyword for a statement's —
    // among them a template expression's first token, an anonymous `async function`, a
    // decorated class, a `yield` or `await` operand, a conditional's alternate outside any
    // `(…)`, object literal or `${…}` — it reads the `/` after the body as a regex, and the
    // document no longer parses. One rule over every function and class expression rather
    // than acorn's positions: the pair is right by the grammar wherever it lands, and only a
    // model of acorn's context stack could say where it is not needed. (acorn-typescript has
    // a misread of its own the pair can meet — an empty object type before a `)`, `(function
    // (): {} {}) / 2` — tracked apart from this rule.) Prettier strips the pair everywhere, a
    // cataloged divergence. This is the direct case of one invariant — no function or class
    // body's `}` prints directly before a `/` — whose indirect case, a body the left operand
    // ENDS on (`!function () {} / 2`), is `Printer::mark_dividend_tail`.
    if !is_right && is_function_dividend(expr, parent_op) {
        return OperandPair::Owed;
    }

    // A left operand whose LAST printed token is an instantiation's closing `>` takes
    // the pair ahead of an operator whose first token joins that `>`
    // ([`joins_a_trailing_angle_bracket`], the per-operator table the frozen `new X<T>`
    // slice reads too): `+` and `-` continue it as a relational chain (`f<T> + 1` re-lexes
    // as `f < T > +1`, a different program) and `<`, `>`, `>=`, `<<`, `>>` and `>>>` leave a
    // form tsc or acorn-typescript rejects (`f<T> >= 1` does not parse). The axis is the JOIN
    // of the operand's last token and the operator's first, not the operand's node or
    // precedence — `-fn<T> + 1` and `<T>fn<U> + 1` rebind exactly as `fn<T> + 1` does,
    // so the walk follows the rightmost printed child (`ends_with_instantiation_close`).
    // Every other binary operator follows a bare instantiation (`f<T> * 1`, `f<T> <= 1`),
    // where the clarity arm below pairs it all the same. Prettier pairs these too.
    if !is_right
        && joins_a_trailing_angle_bracket(parent_op)
        && ends_with_instantiation_close(view, expr, in_for_init)
    {
        return OperandPair::Owed;
    }

    // The DUAL of the arm above, read off the same `canFollowTypeArgumentsInExpression`
    // seam from the other side. There the operand IS an instantiation and the operator's
    // first token re-lexes its closing `>`; here the operand is a relational `<` chain
    // whose own printed `<`…`>` region would BE a type-argument list, and the enclosing
    // `>` is the close. `(fn < A[T]) > (t, u)` and `(x < y) > { a: 1 }` are the same tree
    // in the spelling every parser reads alike; bare, both re-parse as something else —
    // a `CallExpression` with type arguments where the printer folded the author's break
    // away, an instantiation plus a free-standing statement where it added one of its own
    // (past a line break tsv's own parse commits the list ahead of any expression, so
    // width alone reaches it; which followers commit, for each parser, is stated in the
    // catalog entry). Prettier prints the pair at both.
    //
    // The axis is the JOIN of two tokens, not the operand's node — the same doctrine — so
    // the question was answered where the tokens still exist: the parser recorded it on
    // the `<` node (`BinaryExpression::relexes_as_type_arguments`), at the `>` that closes
    // the region. It is deliberately LAYOUT-BLIND: whether the `>` ends a line is
    // unknowable here, so the pair stands at every width, the ones that never break
    // included. And it is REGION-keyed rather than shape-keyed: an operand that is no type
    // owes nothing here, whatever it is parenthesized with, and takes the clarity pair
    // below instead.
    //
    // The recorded flag answers for every region the parser and the printer read as one
    // text. The second disjunct is the rest of them — the region whose head the PRINTER
    // writes, a `(` the operand keeps ([`relational_region_opens_on_a_kept_shell`]).
    if !is_right
        && parent_op == BinaryOperator::GreaterThan
        && matches!(
            &expr.kind,
            ExpressionKind::BinaryExpression(child)
                if child.operator == BinaryOperator::LessThan
                    && (child.relexes_as_type_arguments
                        || relational_region_opens_on_a_kept_shell(view, view.expr(child.right), in_for_init))
        )
    {
        return OperandPair::Owed;
    }
    // TODO: the `<` parent's twin of the arm above is missing, so `new f<A<B>><U>(x)` (tsc's
    // `(new f < A) < (B >> <U>(x))`) prints `new f() < A < B >> <U>x`, whose region `<A<B>>`
    // closes on the shift, which acorn-typescript re-lexes as a type-argument list (tsv and
    // tsc read it back as the same program). That pair has to be graded
    // over the PRINTED right operand (the printer strips and adds pairs there, and tsc reads a
    // leading parenthesized type through to a `>`), since a source-keyed rule changes some
    // programs and pairs plain-JS shift chains no parser misreads.

    // An operand that IS an instantiation expression — directly, or as the operand of a
    // prefix operator, an `await` or an angle-bracket assertion printed bare around it —
    // keeps a CLARITY pair under every binary operator but the logical ones (prettier's
    // `LogicalExpression`, which its rule does not name), on either side: `(f<T>) * 2`,
    // `x == (f<T>)`, `(-f<T>) * 2`, `x + (<U>f<T>)`. The bare spelling is the same tree
    // wherever the operator's first token does not join the `>` (those owe the pair, the
    // arm above), so the pair is for the reader: a type argument list then never stands
    // beside an operator that could be read as its close. Prettier's rule (its
    // `BinaryExpression`-parent check over the operand's prefix chain), with the one
    // exception it makes: the right operand of `instanceof` / `in` stays bare when it is
    // the instantiation itself (`x instanceof f<T>`).
    if !parent_op.is_logical()
        && is_instantiation_operand(view, expr)
        && !(is_right
            && matches!(parent_op, BinaryOperator::In | BinaryOperator::Instanceof)
            && matches!(expr.kind, ExpressionKind::TSInstantiationExpression(_)))
    {
        return OperandPair::Clarity;
    }

    // A unary left operand of `in` / `instanceof` keeps CLARITY parens (prettier's
    // `parentheses/needs-parentheses.js`, the `UnaryExpression` → `BinaryExpression` arm).
    // The parse is unambiguous either way — `!` binds tighter than a relational operator —
    // but `!a in b` reads as `!(a in b)` to a human, so the parens say which one the author
    // wrote. An UpdateExpression is deliberately NOT covered: it falls through to this same
    // arm in prettier, which keys the rule on `node.type === "UnaryExpression"`, so
    // `a++ in b` stays bare.
    if !is_right
        && matches!(parent_op, BinaryOperator::In | BinaryOperator::Instanceof)
        && matches!(expr.kind, ExpressionKind::UnaryExpression(_))
    {
        return OperandPair::Clarity;
    }

    // `await` binds tighter than every binary operator, so `a && await b` is the tree
    // `a && (await b)` is: the pair is for clarity (Prettier style). Asked BELOW the arms
    // that owe one — the `**` rule and the instantiation join above — which an `await`
    // operand can meet too.
    if matches!(expr.kind, ExpressionKind::AwaitExpression(_)) {
        return OperandPair::Clarity;
    }

    let ExpressionKind::BinaryExpression(child) = &expr.kind else {
        return OperandPair::None;
    };
    binary_child_pair(parent_op, child.operator, is_right)
}

/// [`binary_operand_pair`] for a binary operand once only the two operators decide it:
/// the pair a `child_op` binary takes as an operand of `parent_op`, on the right where
/// `is_right`.
#[inline]
fn binary_child_pair(
    parent_op: BinaryOperator,
    child_op: BinaryOperator,
    is_right: bool,
) -> OperandPair {
    // Special case: Logical operators (&&, ||, ??) mixing requires parens
    if parent_op.is_logical() && child_op.is_logical() && parent_op != child_op {
        return OperandPair::Owed;
    }

    let parent_prec = parent_op.precedence();
    let child_prec = child_op.precedence();

    // 1. Child has weaker precedence
    if child_prec < parent_prec {
        return OperandPair::Owed;
    }

    // 2. Right operand with same precedence - preserve programmer's grouping
    if is_right && child_prec == parent_prec {
        return OperandPair::Owed;
    }

    // 3. Same precedence but can't flatten. A LEFT operand by now, so the bare spelling
    // re-associates onto it by itself — except under `**`, the one right-associative
    // operator, where `(a ** b) ** c` is not `a ** b ** c`.
    if child_prec == parent_prec && !parent_op.can_flatten_with(child_op) {
        return if parent_op == BinaryOperator::StarStar {
            OperandPair::Owed
        } else {
            OperandPair::Clarity
        };
    }

    // 4. Special handling for modulo (the child binds tighter: clarity)
    if parent_prec < child_prec && child_op == BinaryOperator::Percent {
        return if matches!(parent_op, BinaryOperator::Plus | BinaryOperator::Minus)
            || parent_op.is_bitwise()
        {
            OperandPair::Clarity
        } else {
            OperandPair::None
        };
    }

    // 5. Bitwise operators with different precedence (the child binds tighter: clarity)
    if parent_op.is_bitwise() && child_prec != parent_prec {
        return OperandPair::Clarity;
    }

    OperandPair::None
}

/// The clarity pairs that would stand between `close` — a `>`, `>>` or `>>>` that may
/// close a type-argument region (`BinaryExpression::may_close_type_arguments`) — and the
/// first token of its right operand: the spans of the nodes that print BARE there.
///
/// A `(` directly behind such a token commits the list on any line, for every parser:
/// `fn(a < b, c > (await d))` is the generic call `a<b, c>(await d)`, and
/// `fn(a < b, c > (d % e) + f)` the call `a<b, c>(d % e)` plus `f`. Printed from
/// `fn(a < b, c > await d)` that `(` is the printer's own invention, so two comparisons
/// become one call's type arguments in a single pass — and nothing between the `<` and
/// the `>` can be reworded to prevent it (the family's other half, the pair around a
/// chain's `<` operand, ends a region of the `>`'s OWN left operand and does not reach a
/// sibling's). What CAN be left out is the pair: a clarity pair is one the tree does not
/// need ([`OperandPair::Clarity`]), so the operand prints as the author's bare spelling
/// would, the same tree to every parser.
///
/// The walk runs from the right operand down its printed left spine, since the `(` in
/// question is whichever one prints first: `c > ((await d) % e) + f` opens on the `%`
/// operand's pair and then on the `await`'s, and both are withheld. One pair on that
/// spine is no binary operand's and is a clarity pair all the same: the one around a
/// function expression that is called or used as a tag (`(function () {})()`,
/// `` (function () {})`t` ``), which a statement's first token needs and no other
/// position does — behind an operator `function () {}()` is the same call to every
/// parser. The walk ends at the first token that is no clarity pair of the printer's own:
///
/// - **a pair the AUTHOR wrote** (`source_holds_pair`) stays, with everything inside it.
///   Behind a region that reads as a list that `(` is no pair at all but the generic
///   call's argument list, so the parser never built this comparison; where one WAS
///   built, the region reads as no list to the parser that built it (an operator or a
///   call stands inside it, or one oracle alone reads a type there), and the author's
///   spelling is the one each of them read. Both authorings are therefore fixed points
///   where the pair is harmless: `a < b && c > (await d)` and `a < b && c > await d`.
///   An instantiation operand's pair is the exception, withheld authored or not: it is
///   the pair that ENDS the comparison, so the token past it — which the walk cannot see
///   — decides whether the comparison needs a pair of its own, and only the bare spelling
///   lets the parent ask ([`prints_bare_behind_region_close`]): `c > f<T> == 1` prints
///   bare, and `c > f<T> >= 1` prints `(c > f<T>) >= 1`. The comparison's own authored
///   pair is a separate question, which a comma-list region answers yes
///   (`Printer::relational_sibling_pair_is_kept`): `(c > (f<T>)) == 1` prints
///   `(c > f<T>) == 1`.
/// - **a pair the tree owes, or one whose `)` keeps two tokens apart**, ends the walk
///   with nothing withheld at all — the operand still opens on a `(`, so leaving out the
///   pairs above it would change the output and not what it reads as. The second kind is
///   a clarity pair in name only: a binary operand that ends on a function or class
///   body's `}` reads differently, or not at all, once the token past the `)` stands
///   directly behind it (`(await function () {}) / 2` — `Printer::mark_dividend_tail`).
///   An operand that ends on an instantiation's `>` is not that kind: below the close's
///   own operand an operator that joins the `>` owes the pair (the walk ends there), and
///   at the close's own operand the comparison's pair answers for the follower. A called
///   function's pair is not asked: what follows its `)` is the call's own `(`, `?.`, `<`
///   or template, never an operator.
///
/// Prettier pairs the instantiation operand behind the close all the same
/// (`fn(a < b, c > (f<T>))`, a generic call), a cataloged ◆prettier_bug.
///
/// It is LAYOUT-BLIND with the rest of the family, and keyed on the same SUPERSET: which
/// regions are open is the parser's answer, and no model of what each parser's list
/// grammar takes — so the pair is also withheld where it would have been harmless.
// TODO: the pairs the PRINTER adds that this walk stops at still print behind such a
// token and commit the list — a function or class dividend's
// (`fn(a < b, c > function () {} / 2)` prints `c > (function () {}) / 2`), an
// instantiation's ahead of a token that would re-lex its `>` (`c > g<T>⏎+ 1` prints
// `c > (g<T>) + 1`), a numeric literal's as a member object (`c > 0..toString()` prints
// `c > (0).toString()`), and the clarity pair around an operand that ends on one of the
// first two. Each is a pair the printed tokens need as they stand (the dividend rule asks
// no position, the instantiation's bare spelling is a line break, and the literal's is
// one the number printer does not emit), so the answer there is a pair on the `<` side,
// or around the comparison, synthesized where no authored pair is present: a comma-list
// owner keeps the author's (`Printer::relational_sibling_pair_is_kept`), and invents none.
pub(in crate::printer) fn clarity_pairs_behind_region_close(
    view: AstView<'_>,
    close: &BinaryExpression,
    in_for_init: bool,
    source_holds_pair: impl Fn(&Expression) -> bool,
) -> SmallVec<[Span; 2]> {
    let mut withheld = SmallVec::new();
    let mut node = view.expr(close.right);
    if prints_its_own_paren_pair(node) {
        return SmallVec::new();
    }
    // The pair `node` takes where it stands, and whether that position is a binary
    // operand's — the one whose `)` an operator follows.
    let mut pair = binary_operand_pair(view, node, close.operator, true, in_for_init);
    let mut is_operand = true;
    loop {
        match pair {
            OperandPair::None => {}
            OperandPair::Owed => return SmallVec::new(),
            OperandPair::Clarity => {
                if source_holds_pair(node) && !is_instantiation_operand(view, node) {
                    break;
                }
                if is_operand && ends_on_a_function_or_class_body(view, node, in_for_init) {
                    return SmallVec::new();
                }
                withheld.push(node.span());
            }
        }
        let Some((child, parenthesized)) = printed_left_spine_step(view, node, in_for_init) else {
            break;
        };
        if prints_its_own_paren_pair(child) {
            return SmallVec::new();
        }
        (pair, is_operand) = match &node.kind {
            _ if !parenthesized => (OperandPair::None, false),
            ExpressionKind::BinaryExpression(parent) => (
                binary_operand_pair(view, child, parent.operator, false, in_for_init),
                true,
            ),
            ExpressionKind::CallExpression(_) | ExpressionKind::TaggedTemplateExpression(_)
                if is_called_function(child) =>
            {
                (OperandPair::Clarity, false)
            }
            // A pair some other position asks for — a callee's, a member object's.
            _ => (OperandPair::Owed, false),
        };
        node = child;
    }
    withheld
}

/// Whether `right`, the right operand of `close`, prints BARE although it takes a clarity
/// pair there: `close` may close a type-argument region and
/// [`clarity_pairs_behind_region_close`] withholds the pair, so the comparison ends on
/// whatever `right` ends on — an instantiation's `>`, which the token past the comparison
/// may join (`(c > f<T>) >= 1` keeps its pair behind an open `a < b,`).
///
/// Exact for the one kind this is asked about — an operand that ends on an
/// instantiation's `>` takes its clarity pair as an instantiation operand, which the walk
/// withholds authored or not — so the comparison takes the outer pair a joining follower
/// owes exactly where the bare spelling would lose it.
fn prints_bare_behind_region_close(
    view: AstView<'_>,
    close: &BinaryExpression,
    right: &Expression,
    in_for_init: bool,
) -> bool {
    close.may_close_type_arguments
        && !prints_its_own_paren_pair(right)
        && binary_operand_pair(view, right, close.operator, true, in_for_init)
            == OperandPair::Clarity
}

/// Whether the first token the right operand of `close` prints is the `<` of an
/// angle-bracket assertion (`c > <U>x`, `c > <U>x + 1`, `c > <U>f<T>`), where `close` may
/// close a type-argument region — so the comparison itself owes a pair, at every position.
///
/// Directly behind such a `>`, a `<` is a token acorn-typescript lets follow a type-argument
/// list, so `fn(a < b, c > <U>x)` is to it the instantiation `a<b, c>` compared with `U`, and
/// then with `x` — where tsc, whose `canFollowTypeArgumentsInExpression` refuses the `<`, and
/// tsv's own parse read two comparisons. Withholding the assertion's clarity pair is what puts
/// the `<` there ([`clarity_pairs_behind_region_close`]: a `(` behind the `>` would commit the
/// list for every parser), so the pair moves out to the comparison, whose `(` stands where no
/// `>` precedes it and ends the region before the `<` is read: `fn(a < b, (c > <U>x))`. The
/// author's pair is kept by the same rule, and one the author left out is added, so tsv's
/// reading is the one every parser takes from the output.
///
/// The first token is read down the printed left spine ([`any_node_opening_close_operand`]): a
/// pair that still prints on it, one the region keeps where the position would strip it
/// included (`region_adds_pair`), opens the operand on a `(` instead, and the comparison owes
/// nothing.
pub(in crate::printer) fn region_close_opens_on_angle_bracket(
    view: AstView<'_>,
    close: &BinaryExpression,
    in_for_init: bool,
    source_holds_pair: impl Fn(&Expression) -> bool,
    region_adds_pair: impl Fn(&Expression) -> bool,
) -> bool {
    any_node_opening_close_operand(
        view,
        close,
        in_for_init,
        source_holds_pair,
        region_adds_pair,
        |node, _| matches!(node.kind, ExpressionKind::TSTypeAssertion(_)),
    )
}

/// Visit each node whose printed form opens directly behind `close`, a `>` that may close a
/// type-argument region, with the node it heads (`None` for the right operand itself): the
/// right operand, then down its printed left spine ([`printed_left_spine_step`]), up to the
/// first pair that prints there — one its position owes or keeps
/// ([`clarity_pairs_behind_region_close`] names those it does not), one of the node's own, or
/// one `region_adds_pair` answers for. Stops at the first node `visit` answers `true` for, and
/// answers whether one did.
pub(in crate::printer) fn any_node_opening_close_operand<'e>(
    view: AstView<'e>,
    close: &BinaryExpression,
    in_for_init: bool,
    source_holds_pair: impl Fn(&Expression) -> bool,
    region_adds_pair: impl Fn(&Expression) -> bool,
    mut visit: impl FnMut(&'e Expression, Option<&'e Expression>) -> bool,
) -> bool {
    let withheld = clarity_pairs_behind_region_close(view, close, in_for_init, source_holds_pair);
    let mut node = view.expr(close.right);
    let mut parent = None;
    let mut parenthesized =
        binary_operand_pair(view, node, close.operator, true, in_for_init) != OperandPair::None;
    loop {
        if prints_its_own_paren_pair(node)
            || (parenthesized && !withheld.contains(&node.span()))
            || region_adds_pair(node)
        {
            return false;
        }
        if visit(node, parent) {
            return true;
        }
        let Some((child, in_pair)) = printed_left_spine_step(view, node, in_for_init) else {
            return false;
        };
        parent = Some(node);
        (node, parenthesized) = (child, in_pair);
    }
}

/// Whether `expr`, a call's callee or a tagged template's tag, is the one kind whose
/// pair there is for the reader alone — a function expression. An arrow's is owed (bare,
/// its body takes the call), and so is every other kind's the position parenthesizes.
pub(in crate::printer) fn is_called_function(expr: &Expression) -> bool {
    matches!(expr.kind, ExpressionKind::FunctionExpression(_))
}

/// Whether the last token `expr` prints is the `}` of a function or class expression's
/// body — the operand [`clarity_pairs_behind_region_close`] leaves in its pair, since a
/// `/` directly behind that `}` is a regex to acorn wherever its tokenizer took the
/// keyword for a statement's (`Printer::mark_dividend_tail`, whose walk this mirrors
/// through `await`, the one kind that walk never meets bare).
fn ends_on_a_function_or_class_body(
    view: AstView<'_>,
    expr: &Expression,
    in_for_init: bool,
) -> bool {
    let mut operand = expr;
    loop {
        let (child, ctx) = match &operand.kind {
            ExpressionKind::FunctionExpression(_) | ExpressionKind::ClassExpression(_) => {
                return true;
            }
            ExpressionKind::AwaitExpression(await_expr) => {
                (view.expr(await_expr.argument), ParenContext::AwaitArgument)
            }
            ExpressionKind::UnaryExpression(unary) => (
                view.expr(unary.argument),
                ParenContext::UnaryArgument {
                    parent_op: unary.operator,
                },
            ),
            ExpressionKind::BinaryExpression(binary) => (
                binary.rebalanced_right(view),
                ParenContext::BinaryRight {
                    parent_op: binary.operator,
                },
            ),
            ExpressionKind::TSTypeAssertion(assertion) => (
                view.expr(assertion.expression),
                ParenContext::AngleBracketAssertion,
            ),
            _ => return false,
        };
        // An operand inside a pair ends on its `)`.
        if needs_parens(view, child, ctx, in_for_init) {
            return false;
        }
        operand = child;
    }
}
