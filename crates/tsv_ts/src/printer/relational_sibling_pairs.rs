//! The pairs a comma list keeps as the author wrote them, from an element holding a `<` to a
//! later one whose `>` may close the type-argument region it opens: a pair around any node
//! holding either operator, and the pairs the printer's style decides between the two.

use super::calls::callee_heads_chain;
use super::chain::{
    chain_paren_leading_gap, computed_gap_has_own_line_block, find_bracket_position,
};
use super::comments::printed_left_spine_step;
use super::expressions::functions::has_leftmost_arrow_body_parens;
use super::needs_parens::{is_numeric_literal, strip_non_null_wrappers};
use super::{
    ParenContext, Printer, any_node_opening_close_operand, class_expr_has_decorators, needs_parens,
};
use crate::ast::AstView;
use crate::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, AssignmentOperator, BinaryExpression,
    BinaryOperator, Decorator, Expression, ExpressionKind, LiteralValue, MemberExpression,
    ObjectPatternProperty, ObjectProperty, UnaryOperator,
};
use crate::parser::is_jsdoc_type_cast_comment;
use smallvec::{SmallVec, smallvec};
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;

/// The position an expression child stands at, as far as the region rules ask
/// ([`Printer::mark_region_source_pairs`]): the positions where the printer's style puts a
/// pair around an assignment, and the one where it puts a pair around a conditional.
#[derive(Clone, Copy)]
enum ChildSlot {
    /// A call, `new` or `import()` argument (`list_end` is the call's own end, just past
    /// its `)`), an array element or a sequence operand (`list_end` is `None`).
    Element { list_end: Option<u32> },
    /// An object literal property's value.
    PropertyValue,
    /// A template literal's `${…}` substitution, tagged or not.
    TemplateExpression,
    /// An arrow function's expression body.
    ArrowBody,
    /// A `new` expression's callee, or a head down its spine
    /// ([`Printer::mark_region_source_pairs`]).
    NewCallee,
    /// The object of a member, or the callee of a call printed as a link of its chain
    /// ([`callee_heads_chain`]), through any `!`: the chain prints no pair there but one the
    /// tree requires.
    ChainHead,
    /// Every other position.
    Other,
}

impl ChildSlot {
    /// Whether an assignment standing here takes the pair the printer's style puts around
    /// it — every position but `Other` — so that, in a region, the pair follows the source
    /// ([`Printer::mark_region_source_pairs`]).
    fn assignment_pair_follows_source(self) -> bool {
        !matches!(self, Self::Other | Self::NewCallee | Self::ChainHead)
    }
}

/// Visit each expression child of `expr` with the position it stands at, stopping at the
/// first `visit` answers `true` for (and answering whether one did). Function, class and
/// block bodies are the walk's boundary: their statements and members are not expression
/// children. Parameters, decorators, a superclass and an arrow's expression body are
/// children and are visited; types contain no value expressions.
///
/// The one notion of an expression child the comma-list owner's questions share, so the
/// opener, the closer and the region marks cannot drift. Every wrapper is explicit; a new
/// expression kind must settle its own children.
fn any_expression_child<'e>(
    view: AstView<'e>,
    expr: &'e Expression,
    mut visit: impl FnMut(&'e Expression, ChildSlot) -> bool,
) -> bool {
    use ChildSlot::{ArrowBody, Element, Other, PropertyValue, TemplateExpression};
    match &expr.kind {
        ExpressionKind::BinaryExpression(binary) => {
            visit(view.expr(binary.left), Other) || visit(view.expr(binary.right), Other)
        }
        ExpressionKind::AssignmentExpression(assign) => {
            visit(view.expr(assign.left), Other) || visit(view.expr(assign.right), Other)
        }
        ExpressionKind::AssignmentPattern(assign) => {
            visit(view.expr(assign.left), Other)
                || visit(view.expr(assign.right), Other)
                || decorators_any(view, view.opt_decorators(assign.decorators), &mut visit)
        }
        ExpressionKind::ObjectExpression(object) => {
            view.obj_props(object.properties)
                .iter()
                .any(|property| match property {
                    ObjectProperty::Property(property) => {
                        visit(view.expr(property.key), Other)
                            || visit(view.expr(property.value), PropertyValue)
                    }
                    ObjectProperty::SpreadElement(spread) => {
                        visit(view.expr(spread.argument), Other)
                    }
                })
        }
        ExpressionKind::ObjectPattern(object) => {
            decorators_any(view, object.decorators(view), &mut visit)
                || view
                    .pat_props(object.properties)
                    .iter()
                    .any(|property| match property {
                        ObjectPatternProperty::Property(property) => {
                            visit(view.expr(property.key), Other)
                                || visit(view.expr(property.value), Other)
                        }
                        ObjectPatternProperty::RestElement(rest) => {
                            visit(view.expr(rest.argument), Other)
                        }
                    })
        }
        ExpressionKind::ArrayExpression(array) => view
            .expr_opt_list(array.elements)
            .iter()
            .flatten()
            .any(|child| visit(view.expr(*child), Element { list_end: None })),
        ExpressionKind::ArrayPattern(array) => {
            decorators_any(view, array.decorators(view), &mut visit)
                || view
                    .expr_opt_list(array.elements)
                    .iter()
                    .flatten()
                    .any(|child| visit(view.expr(*child), Other))
        }
        ExpressionKind::CallExpression(call) => {
            let list_end = Some(expr.span.end);
            visit(view.expr(call.callee), Other)
                || view
                    .expr_list(call.arguments)
                    .iter()
                    .any(|child| visit(view.expr(*child), Element { list_end }))
        }
        ExpressionKind::NewExpression(new) => {
            let list_end = Some(expr.span.end);
            visit(view.expr(new.callee), Other)
                || view
                    .expr_list(new.arguments)
                    .iter()
                    .any(|child| visit(view.expr(*child), Element { list_end }))
        }
        ExpressionKind::MemberExpression(member) => {
            visit(view.expr(member.object), Other) || visit(view.expr(member.property), Other)
        }
        ExpressionKind::ConditionalExpression(cond) => {
            visit(view.expr(cond.test), Other)
                || visit(view.expr(cond.consequent), Other)
                || visit(view.expr(cond.alternate), Other)
        }
        &ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = view.arrow_fn(arrow);
            view.exprs(arrow.params)
                .iter()
                .any(|child| visit(child, Other))
                || match &arrow.body {
                    ArrowFunctionBody::Expression(body) => visit(view.expr(*body), ArrowBody),
                    ArrowFunctionBody::BlockStatement(_) => false,
                }
        }
        &ExpressionKind::FunctionExpression(function) => view
            .exprs(view.fn_expr(function).params)
            .iter()
            .any(|child| visit(child, Other)),
        &ExpressionKind::ClassExpression(class) => {
            let class = view.class_expr(class);
            decorators_any(view, view.opt_decorators(class.decorators), &mut visit)
                || class
                    .super_class
                    .is_some_and(|child| visit(view.expr(child), Other))
        }
        ExpressionKind::UnaryExpression(unary) => visit(view.expr(unary.argument), Other),
        ExpressionKind::UpdateExpression(update) => visit(view.expr(update.argument), Other),
        ExpressionKind::SpreadElement(spread) => visit(view.expr(spread.argument), Other),
        ExpressionKind::RestElement(rest) => visit(view.expr(rest.argument), Other),
        ExpressionKind::AwaitExpression(await_expr) => visit(view.expr(await_expr.argument), Other),
        ExpressionKind::YieldExpression(yield_expr) => yield_expr
            .argument
            .is_some_and(|child| visit(view.expr(child), Other)),
        ExpressionKind::SequenceExpression(sequence) => view
            .expr_list(sequence.expressions)
            .iter()
            .any(|child| visit(view.expr(*child), Element { list_end: None })),
        ExpressionKind::TemplateLiteral(template) => view
            .expr_list(template.expressions)
            .iter()
            .any(|child| visit(view.expr(*child), TemplateExpression)),
        &ExpressionKind::TaggedTemplateExpression(tagged) => {
            let tagged = view.tagged_tpl(tagged);
            visit(view.expr(tagged.tag), Other)
                || view
                    .expr_list(tagged.quasi.expressions)
                    .iter()
                    .any(|child| visit(view.expr(*child), TemplateExpression))
        }
        ExpressionKind::TSTypeAssertion(assertion) => visit(view.expr(assertion.expression), Other),
        ExpressionKind::TSAsExpression(assertion) => visit(view.expr(assertion.expression), Other),
        ExpressionKind::TSSatisfiesExpression(assertion) => {
            visit(view.expr(assertion.expression), Other)
        }
        ExpressionKind::TSInstantiationExpression(instantiation) => {
            visit(view.expr(instantiation.expression), Other)
        }
        ExpressionKind::TSNonNullExpression(non_null) => {
            visit(view.expr(non_null.expression), Other)
        }
        ExpressionKind::TSParameterProperty(property) => {
            visit(view.expr(property.parameter), Other)
        }
        ExpressionKind::ImportExpression(import) => {
            let list_end = Some(expr.span.end);
            visit(view.expr(import.source), Element { list_end })
                || import
                    .options
                    .is_some_and(|options| visit(view.expr(options), Element { list_end }))
        }
        ExpressionKind::CommentBoundPair(cast) => {
            visit(view.expr(view.comment_pair(*cast).inner), Other)
        }
        ExpressionKind::ParenthesizedExpression(paren) => visit(view.expr(paren.expression), Other),
        ExpressionKind::Literal(_)
        | ExpressionKind::Identifier(_)
        | ExpressionKind::PrivateIdentifier(_)
        | ExpressionKind::RegexLiteral(_)
        | ExpressionKind::ThisExpression(_)
        | ExpressionKind::Super(_)
        | ExpressionKind::MetaProperty(_) => false,
    }
}

/// Whether any decorator's expression satisfies `visit` — a decorator is an `Other` child.
fn decorators_any<'e>(
    view: AstView<'e>,
    decorators: Option<&'e [Decorator]>,
    visit: &mut impl FnMut(&'e Expression, ChildSlot) -> bool,
) -> bool {
    decorators.is_some_and(|items| {
        items
            .iter()
            .any(|item| visit(view.expr(item.expression), ChildSlot::Other))
    })
}

/// The region a comma list holds, as the indexes of its two ends: the first element but the
/// last holding a binary `<` / `<<`, and the last one behind it holding a binary the parser
/// flagged `may_close_type_arguments`.
///
/// The source preflight — a `<` byte ahead of the last element — keeps the expression walks off
/// every list that cannot open one; the opener is found once from the left and the closer once
/// from the right, never per candidate.
pub(crate) fn comma_list_region<'e>(
    view: AstView<'e>,
    source: &str,
    elements: impl Clone + DoubleEndedIterator<Item = Option<&'e Expression>> + ExactSizeIterator,
) -> Option<(usize, usize)> {
    let len = elements.len();
    // A region needs a closer, and a document whose parse flagged none holds none.
    if len < 2 || !view.holds_type_argument_closer() {
        return None;
    }
    // The source the elements ahead of the last one cover. A tree built for printing
    // need not hold its elements in source order, so the window is their hull, and a
    // span outside the source skips nothing.
    let (start, end) = elements
        .clone()
        .take(len - 1)
        .flatten()
        .fold((u32::MAX, 0), |(start, end), expr| {
            (start.min(expr.span().start), end.max(expr.span().end))
        });
    if start < end
        && source
            .as_bytes()
            .get(start as usize..end as usize)
            .is_some_and(|heads| !heads.contains(&b'<'))
    {
        return None;
    }
    let opener = elements
        .clone()
        .take(len - 1)
        .position(|element| element.is_some_and(|expr| holds_region_opener(view, expr)))?;
    let closer = elements
        .enumerate()
        .skip(opener + 1)
        .rev()
        .find_map(|(i, element)| {
            element
                .is_some_and(|expr| holds_region_closer(view, expr))
                .then_some(i)
        })?;
    Some((opener, closer))
}

/// Whether an expression or one of its expression children ([`any_expression_child`])
/// holds a binary satisfying `predicate`.
///
/// The walk keeps its own stack of the children still to visit rather than recursing: an
/// operand chain's spine is thousands of links deep at the depth limits, and a frame per
/// link spends an engine's main-thread stack whatever the frame (`docs/cli.md` §The other
/// surfaces). The answer is a pure predicate over the subtree, so the visiting order is
/// free.
fn expression_holds_binary<'e>(
    view: AstView<'e>,
    expr: &'e Expression,
    predicate: impl Fn(&BinaryExpression) -> bool,
) -> bool {
    let mut pending: SmallVec<[&'e Expression; 16]> = smallvec![expr];
    while let Some(expr) = pending.pop() {
        if let ExpressionKind::BinaryExpression(binary) = &expr.kind
            && predicate(binary)
        {
            return true;
        }
        any_expression_child(view, expr, |child, _| {
            pending.push(child);
            false
        });
    }
    false
}

/// The key a chain link is recorded under in `Printer::relational_chain_walked_links`: the
/// source its operands cover. A binary node holds no span of its own, and no two binaries
/// cover the same operand source — an ancestor's reaches past its descendant's on one side.
fn chain_link_key(view: AstView<'_>, node: &BinaryExpression) -> Span {
    Span::new(
        view.expr(node.left).span().start,
        view.expr(node.right).span().end,
    )
}

/// Whether `binary` is a `<` / `<<`, the operators that open a type-argument region.
fn opens_region(binary: &BinaryExpression) -> bool {
    matches!(
        binary.operator,
        BinaryOperator::LessThan | BinaryOperator::LeftShift
    )
}

/// The right operand of the `<<` a list element ends on (`a << b`, `y || a << b`,
/// `(x) => a << b`), so that the next element follows what the `<<` leads. A pair around the
/// `<<` is not asked about: behind one, the pairs this answer keeps are only redundant.
fn trailing_shift_operand<'e>(view: AstView<'e>, expr: &'e Expression) -> Option<&'e Expression> {
    let mut node = expr;
    loop {
        let trailing = trailing_operand(view, node)?;
        if let ExpressionKind::BinaryExpression(binary) = &node.kind
            && binary.operator == BinaryOperator::LeftShift
        {
            return Some(trailing);
        }
        node = trailing;
    }
}

/// The operand `expr` ends on, where it is an operator's or an arrow function's expression body.
fn trailing_operand<'e>(view: AstView<'e>, expr: &'e Expression) -> Option<&'e Expression> {
    match &expr.kind {
        ExpressionKind::BinaryExpression(binary) => Some(view.expr(binary.right)),
        ExpressionKind::AssignmentExpression(assign) => Some(view.expr(assign.right)),
        ExpressionKind::ConditionalExpression(cond) => Some(view.expr(cond.alternate)),
        &ExpressionKind::ArrowFunctionExpression(arrow) => match &view.arrow_fn(arrow).body {
            ArrowFunctionBody::Expression(body) => Some(view.expr(*body)),
            ArrowFunctionBody::BlockStatement(_) => None,
        },
        _ => None,
    }
}

/// The last comment to emit in a stretch of the source
/// ([`Printer::last_comment_ahead_is_cast`]).
#[derive(Clone, Copy, Default)]
pub(in crate::printer) struct LastComment {
    start: u32,
    end: u32,
    /// Where it begins, and whether it is a type-cast comment.
    last: Option<(u32, bool)>,
}

/// Whether `expr`, a list's element, holds a plain `<` whose type-argument list could run on
/// into the element behind it: one no bracket of `expr`'s own closes. A pair around the `<` or
/// an operator behind it that ends the list (`(b < c)`, `b < c && d`) is not asked about, so
/// this answers `true` for some that cannot.
fn opens_list_past_its_end(view: AstView<'_>, expr: &Expression) -> bool {
    let mut nodes: SmallVec<[&Expression; 8]> = smallvec![expr];
    while let Some(node) = nodes.pop() {
        match &node.kind {
            ExpressionKind::BinaryExpression(binary) => {
                if binary.operator == BinaryOperator::LessThan {
                    return true;
                }
                nodes.push(view.expr(binary.left));
                nodes.push(view.expr(binary.right));
            }
            ExpressionKind::AssignmentExpression(assign) => nodes.push(view.expr(assign.right)),
            ExpressionKind::ConditionalExpression(cond) => nodes.push(view.expr(cond.alternate)),
            &ExpressionKind::ArrowFunctionExpression(arrow) => {
                if let ArrowFunctionBody::Expression(body) = &view.arrow_fn(arrow).body {
                    nodes.push(view.expr(*body));
                }
            }
            ExpressionKind::YieldExpression(yielded) => {
                nodes.extend(view.opt_expr(yielded.argument));
            }
            ExpressionKind::SpreadElement(spread) => nodes.push(view.expr(spread.argument)),
            _ => {}
        }
    }
    false
}

/// The operand of `expr` whose `<` / `<<` may run on past the end of `expr`. The first such
/// operator down from a list's element is the outermost, so a pair around it closes every list
/// the element leaves open. One in a left operand is not asked about: an operator behind it, or
/// the pair that operator gives it, ends its list.
fn open_operand<'e>(view: AstView<'e>, expr: &'e Expression) -> Option<&'e Expression> {
    match &expr.kind {
        ExpressionKind::YieldExpression(yielded) => view.opt_expr(yielded.argument),
        // Any other operand of a spread prints in a pair of its own.
        ExpressionKind::SpreadElement(spread) => Some(view.expr(spread.argument))
            .filter(|it| matches!(it.kind, ExpressionKind::ArrowFunctionExpression(_))),
        _ => trailing_operand(view, expr),
    }
}

/// Whether a type-argument list stands behind the head of `expr`, its operand or callee.
fn takes_type_arguments(view: AstView<'_>, expr: &Expression) -> bool {
    match &expr.kind {
        ExpressionKind::TSInstantiationExpression(_) => true,
        ExpressionKind::CallExpression(call) => call.type_arguments(view).is_some(),
        _ => false,
    }
}

/// Whether `callee`, a call's or a `new`'s, prints in a pair whose text the type grammar takes
/// for a parameter list (`(k, l)`, `(k = l)`, `(k ? l : m)`): with no `=>` behind it, tsc's
/// recovering parse reads the call's arguments as the type the function returns.
fn callee_reads_as_parameters(view: AstView<'_>, callee: &Expression) -> bool {
    matches!(
        strip_non_null_wrappers(view, callee).kind,
        ExpressionKind::SequenceExpression(_)
            | ExpressionKind::AssignmentExpression(_)
            | ExpressionKind::ConditionalExpression(_)
    )
}

/// Whether `expr` holds an arrow function with a block body where the type grammar may read
/// one: a function type returning a type literal. A type ends at a call's `(`, so one passed to
/// a call is none, nor is one in a function's or a class's body, and one in a parameter's
/// default is read as the expression it is.
///
/// tsc's recovering parse reads on past some of those. In an array it takes a `(…)` and a `{…}`
/// that no type could be followed by for the next elements, so there the lone argument of a call
/// (`[h.map(() => {})]`) and a function expression's body count too, unless an operator, an
/// object or a `.` ends the element first. The lone argument of an `import(…)`, whose own type
/// this is, and of a call [`callee_reads_as_parameters`] answers for count anywhere.
fn holds_arrow_block(view: AstView<'_>, expr: &Expression) -> bool {
    // Each with whether it stands in an array so read.
    let mut pending: SmallVec<[(&Expression, bool); 16]> = smallvec![(expr, false)];
    while let Some((expr, in_array)) = pending.pop() {
        let (in_array, lone_argument) = match &expr.kind {
            &ExpressionKind::ArrowFunctionExpression(arrow) => {
                match &view.arrow_fn(arrow).body {
                    ArrowFunctionBody::Expression(body) => {
                        pending.push((view.expr(*body), in_array));
                    }
                    ArrowFunctionBody::BlockStatement(_) => return true,
                }
                continue;
            }
            ExpressionKind::FunctionExpression(_) if in_array => return true,
            ExpressionKind::ArrayExpression(_) => (true, false),
            ExpressionKind::ImportExpression(import) => (in_array, import.options.is_none()),
            ExpressionKind::CallExpression(call) => (
                in_array,
                view.expr_list(call.arguments).len() == 1
                    && (in_array || callee_reads_as_parameters(view, view.expr(call.callee))),
            ),
            ExpressionKind::NewExpression(new) => (
                in_array,
                view.expr_list(new.arguments).len() == 1
                    && (in_array || callee_reads_as_parameters(view, view.expr(new.callee))),
            ),
            ExpressionKind::MemberExpression(member) => (in_array && member.computed, false),
            ExpressionKind::ObjectExpression(_)
            | ExpressionKind::BinaryExpression(_)
            | ExpressionKind::AssignmentExpression(_)
            | ExpressionKind::ConditionalExpression(_)
            | ExpressionKind::SequenceExpression(_)
            | ExpressionKind::TemplateLiteral(_)
            | ExpressionKind::ClassExpression(_) => (false, false),
            _ => (in_array, false),
        };
        any_expression_child(view, expr, |child, slot| {
            let is_argument = matches!(slot, ChildSlot::Element { list_end: Some(_) });
            if lone_argument || !is_argument {
                pending.push((child, in_array && !is_argument));
            }
            false
        });
    }
    false
}

/// Whether `binary` is one of the two ends a type-argument region can have: a `<` / `<<`
/// ([`opens_region`]), or an operator the parser flagged as one that may close it
/// (`BinaryExpression::may_close_type_arguments`).
fn bounds_region(binary: &BinaryExpression) -> bool {
    opens_region(binary) || binary.may_close_type_arguments
}

/// Whether `expr` holds a binary `<` / `<<` ([`opens_region`]).
fn holds_region_opener(view: AstView<'_>, expr: &Expression) -> bool {
    expression_holds_binary(view, expr, opens_region)
}

/// Whether `expr` holds a binary the parser flagged as one that may close an open region
/// (`BinaryExpression::may_close_type_arguments`).
fn holds_region_closer(view: AstView<'_>, expr: &Expression) -> bool {
    expression_holds_binary(view, expr, |binary| binary.may_close_type_arguments)
}

/// Whether `expr` prints a pair of its own that the pair found around it would double: a
/// sequence, whose own pair is the one the walk finds (`fn((a < b, c), d > (e, f))` would
/// print `((a < b, c))`), a decorated class, and a JSDoc cast, whose own pair holds the
/// comparison, so a redundant one around the cast is left out as prettier leaves it.
///
/// An assignment is not one: its authored pair is kept like any other node's, since a
/// carrier that prints its operands itself — a `for` header's clause — prints no pair of
/// the assignment's style, and stripped there `(x = a < b), e > (f, g)` reads as one
/// generic call.
fn supplies_its_own_pair(view: AstView<'_>, expr: &Expression) -> bool {
    match expr.kind {
        ExpressionKind::SequenceExpression(_) | ExpressionKind::CommentBoundPair(_) => true,
        ExpressionKind::ClassExpression(class) => {
            class_expr_has_decorators(view, view.class_expr(class))
        }
        _ => false,
    }
}

/// Whether `expr` is a non-null that opens on the pair sealing an optional chain
/// (`(c?.d)!`): as a member's object it prints that pair itself, where the chain it heads
/// reaches it, and a second one around the whole would take the first's place.
fn prints_sealed_chain_pair(view: AstView<'_>, expr: &Expression) -> bool {
    let mut node = expr;
    while let ExpressionKind::TSNonNullExpression(non_null) = &node.kind {
        if non_null.seals_optional_chain(view, node.span()) {
            return true;
        }
        node = view.expr(non_null.expression);
    }
    false
}

/// Whether `expr` is text the type grammar reads as the head of a type a `.` runs on from: a
/// name or a chain of them, the literals acorn-typescript and tsv read as one (`null`,
/// `true`), and an `import(…)`. A type ends at the `.` or the call behind any other operand
/// (`this.d`, `g(h).d`, `c!.d`, `[c].d`).
fn leads_type_name(view: AstView<'_>, expr: &Expression) -> bool {
    let mut node = expr;
    loop {
        node = match &node.kind {
            ExpressionKind::Identifier(_)
            | ExpressionKind::Super(_)
            | ExpressionKind::ImportExpression(_) => return true,
            ExpressionKind::Literal(literal) => {
                return matches!(literal.value, LiteralValue::Null | LiteralValue::Boolean(_));
            }
            ExpressionKind::MemberExpression(member) if !member.computed && !member.optional => {
                view.expr(member.object)
            }
            _ => return false,
        };
    }
}

impl<'a> Printer<'a> {
    /// The comma-list owner's region rules, asked before any element doc is built,
    /// including alternate layouts, so a shared argument doc cannot predate its marks.
    ///
    /// A region runs from the first non-last element holding a binary `<` / `<<` to the
    /// last later element holding a binary the parser flagged `may_close_type_arguments`.
    /// The closer is the parser's flag, never a guess from its operator or follower;
    /// grouping pairs re-anchor the region, so a pair kept or left out by these rules
    /// cannot change that flag on the next pass. Inside the `<` holder and every later
    /// element, the closer's own included, the pairs the printer would decide follow the
    /// source ([`Self::mark_region_source_pairs`]): an authored pair around a node holding
    /// a `<` / `<<` or a possible closer is kept, the element itself included, as is one
    /// around a curried chain or its next head, and none of the printer's style is added.
    ///
    /// Two pairs are synthesized: around a `<` whose operand the member chain would fold into a
    /// type ([`Self::folds_index_onto_type`]), and around each one left open ahead of an arrow
    /// function's block body ([`Self::pair_comparisons_ahead_of_body`]). Array holes remain
    /// list positions. [`comma_list_region`] finds the two ends, and an element an enclosing
    /// list's walk already covered is not walked again ([`Self::region_walked_elements`]).
    pub(crate) fn mark_relational_sibling_authored_pairs(
        &self,
        elements: impl Clone
        + DoubleEndedIterator<Item = Option<crate::ast::ExprId>>
        + ExactSizeIterator,
    ) {
        let view = self.view;
        let elements = elements.map(move |element| view.opt_expr(element));
        let Some((opener, closer)) = comma_list_region(view, self.source, elements.clone()) else {
            return;
        };
        // Behind a `<<`, whether every pair ahead prints as the author wrote it.
        let mut behind_shift: Option<bool> = None;
        // Whether a plain `<` behind that `<<` has opened a list that may still run, and
        // whether a `<<` ahead leads a name alone. Behind one, the parser refuses each list a
        // pair around a member's object ends (`Parser::behind_named_shift`), so the pairs that
        // reach here end none and strip as behind any `<<`.
        let mut list_open = false;
        let mut behind_name = false;
        let ahead = elements.clone().take(opener).flatten().last();
        let region = elements.skip(opener).take(closer - opener + 1);
        // Ahead of the walk, which reads these pairs as it does the author's.
        self.pair_comparisons_ahead_of_body(region.clone(), ahead);
        for expr in region.flatten() {
            if let Some(as_written) = behind_shift {
                behind_shift = Some(self.mark_pairs_opening_type_parameters(
                    expr,
                    as_written,
                    !list_open || behind_name,
                ));
                list_open = list_open || opens_list_past_its_end(view, expr);
            }
            if !self.region_walked_elements.is_marked(expr.span()) {
                self.mark_region_source_pairs(expr, ChildSlot::Element { list_end: None });
            }
            if let Some(operand) = trailing_shift_operand(view, expr) {
                behind_shift =
                    Some(self.mark_shift_operand_pairs(operand, behind_shift.unwrap_or(true)));
                // No list runs on past a `<<` and one operand.
                list_open = false;
                behind_name |= matches!(operand.kind, ExpressionKind::Identifier(_))
                    && !self.source_holds_pair_around(operand);
            }
        }
    }

    /// Pair each comparison a region leaves open ahead of an arrow function's block body
    /// (`fn((a < b), () => { return (x, y); }, e > (f, g))`), `region` being its elements and
    /// `ahead` the one its first follows. The type grammar reads such a body as a type literal,
    /// and the statements in it print by their own rules, which no mark here reaches: a pair
    /// added (`return x, y`, `c => d`) or stripped (`((x));`), a `;` dropped or added can each
    /// leave a line of members where the author's was none. With the `<` in a pair no list runs
    /// on to the body, whatever it holds.
    ///
    /// Only where a `>` behind the body may commit the list ([`Self::close_may_commit`]). The
    /// next pass keeps the pair as the author's. A comparison inside frozen text has the pair
    /// around all of that text ([`Self::pair_around_open_comparison`]).
    #[cold]
    #[inline(never)]
    fn pair_comparisons_ahead_of_body<'e>(
        &self,
        region: impl Iterator<Item = Option<&'e Expression>>,
        ahead: Option<&'e Expression>,
    ) where
        'a: 'e,
    {
        let view = self.view;
        let mut previous = ahead;
        // Each element with whether it is frozen.
        let elements: SmallVec<[(&Expression, bool); 8]> = region
            .flatten()
            .map(|expr| {
                let previous = previous.replace(expr);
                (expr, self.gap_ahead_is_frozen(expr.span().start, previous))
            })
            .collect();
        let Some(close) = elements
            .iter()
            .rposition(|&(expr, frozen)| self.holds_committing_close(expr, frozen))
        else {
            return;
        };
        let Some(body) = elements[..=close]
            .iter()
            .rposition(|&(expr, _)| holds_arrow_block(view, expr))
        else {
            return;
        };
        for &(expr, frozen) in &elements[..=body] {
            if let Some(paired) = self.pair_around_open_comparison(expr, frozen) {
                self.mark_relational_sibling_pair(paired.span());
            }
        }
    }

    /// The node to pair for the comparison `expr`, a list's element, leaves open
    /// ([`open_operand`]): the comparison, or the outermost node a directive freezes around it
    /// with no pair of the author's between the two, as frozen text prints as written. Around a
    /// comparison in such a pair a mark changes nothing: the author's pair prints, and ends the
    /// list. A frozen spread takes no pair, as none can stand around its `...`.
    fn pair_around_open_comparison<'e>(
        &self,
        expr: &'e Expression,
        frozen: bool,
    ) -> Option<&'e Expression>
    where
        'a: 'e,
    {
        let mut node = expr;
        let mut frozen = frozen.then_some(expr);
        while !matches!(&node.kind, ExpressionKind::BinaryExpression(binary) if opens_region(binary))
        {
            let operand = open_operand(self.view, node)?;
            if frozen.is_some() && self.source_holds_pair_around(operand) {
                frozen = None;
            }
            if frozen.is_none() && self.child_may_be_frozen(node, operand, None) {
                frozen = Some(operand);
            }
            node = operand;
        }
        let around = frozen.filter(|it| !matches!(it.kind, ExpressionKind::SpreadElement(_)));
        Some(around.unwrap_or(node))
    }

    /// Whether an honored directive freezes the text that opens at `start`: one between it and
    /// the token ahead, any `(`s stepped over, or the list item `previous` it follows behind a
    /// `,`.
    fn gap_ahead_is_frozen(&self, start: u32, previous: Option<&Expression>) -> bool {
        if !self.has_format_ignore {
            return false;
        }
        let byte_at = |at: u32| self.source.as_bytes()[at as usize];
        let mut from = start;
        let gap_start = loop {
            match self.prev_significant_pos(from) {
                Some(at) if byte_at(at) == b'(' => from = at,
                Some(at) if byte_at(at) == b',' => {
                    break previous.map_or(at + 1, |previous| previous.span().end);
                }
                Some(at) => break at + 1,
                None => break 0,
            }
        };
        self.member_gap_frozen(gap_start, start)
    }

    /// Whether a directive may freeze `child`, an expression child of `parent`, `previous` being
    /// the child visited ahead of it: one stands ahead of it, and it is no binary's right operand
    /// and no superclass or decorator of a class, which no directive freezes.
    ///
    /// The printer lays some children out all the same, as an arrow function an arrow function
    /// returns in the chain layout, or a callee it prints in a pair of its own. Each asker
    /// answers right either way: a pair around the child ends the list whether its text is
    /// frozen or not (and refuses that chain layout, so the child is frozen after all), and a `>`
    /// in it is read both ways.
    fn child_may_be_frozen(
        &self,
        parent: &Expression,
        child: &Expression,
        previous: Option<&Expression>,
    ) -> bool {
        let takes_freeze = match &parent.kind {
            ExpressionKind::BinaryExpression(binary) => {
                !std::ptr::eq(self.view.expr(binary.right), child)
            }
            ExpressionKind::ClassExpression(_) => false,
            _ => true,
        };
        takes_freeze && self.gap_ahead_is_frozen(child.span().start, previous)
    }

    /// Whether `expr` holds a `>` that may commit a list open ahead of it
    /// ([`Self::close_may_commit`]). No type runs on past a call's `(`, so one in a call's
    /// arguments closes no such list, but for two calls tsc's recovering parse reads on past
    /// the `(` of: one in an array, an object, a sequence or a `new` callee, whose brackets it
    /// runs to the end of, and one [`callee_reads_as_parameters`] answers for.
    ///
    /// `frozen` is whether a directive freezes `expr`. A `>` in text one may freeze
    /// ([`Self::child_may_be_frozen`]) is read as written too
    /// ([`Self::frozen_close_may_commit`]).
    fn holds_committing_close(&self, expr: &Expression, frozen: bool) -> bool {
        let view = self.view;
        let mut pending: SmallVec<[(&Expression, bool, bool); 16]> =
            smallvec![(expr, false, frozen)];
        while let Some((expr, recovers, frozen)) = pending.pop() {
            let frozen = frozen
                || matches!(&expr.kind, ExpressionKind::MemberExpression(member)
                    if self.member_lookup_frozen(member));
            if let ExpressionKind::BinaryExpression(binary) = &expr.kind
                && binary.may_close_type_arguments
                && (self.close_may_commit(binary) || frozen && self.frozen_close_may_commit(binary))
            {
                return true;
            }
            let callee = match &expr.kind {
                ExpressionKind::CallExpression(call) => Some(call.callee),
                ExpressionKind::NewExpression(new) => Some(new.callee),
                _ => None,
            };
            let ends_at_arguments = !recovers
                && callee.is_some_and(|it| !callee_reads_as_parameters(view, view.expr(it)));
            let brackets = matches!(
                expr.kind,
                ExpressionKind::ArrayExpression(_)
                    | ExpressionKind::ObjectExpression(_)
                    | ExpressionKind::SequenceExpression(_)
                    | ExpressionKind::NewExpression(_)
            );
            let mut previous = None;
            any_expression_child(view, expr, |child, slot| {
                let previous = previous.replace(child);
                if !(ends_at_arguments && matches!(slot, ChildSlot::Element { .. })) {
                    // A property's value is frozen with the property, whose key it follows.
                    let frozen = frozen
                        || self.child_may_be_frozen(expr, child, previous)
                        || matches!(slot, ChildSlot::PropertyValue)
                            && previous
                                .is_some_and(|key| self.child_may_be_frozen(expr, key, None));
                    pending.push((child, recovers || brackets, frozen));
                }
                false
            });
        }
        false
    }

    /// Whether the author wrote a pair or a line break behind the `>` of `close`, which print
    /// there where its text is frozen. [`Self::close_may_commit`] answers for the rest that
    /// commits a list, as it prints the same either way.
    fn frozen_close_may_commit(&self, close: &BinaryExpression) -> bool {
        let view = self.view;
        let right = view.expr(close.right);
        let byte_at = |at: usize| self.source.as_bytes()[at];
        let next = |from| self.next_significant_byte(from, right.span().end);
        let mut operator = next(view.expr(close.left).span().end);
        while let Some(at) = operator
            && byte_at(at) == b')'
        {
            operator = next(at as u32 + 1);
        }
        let Some(behind) = operator.map(|at| (at + close.operator.as_str().len()) as u32) else {
            return false;
        };
        next(behind).is_some_and(|operand| {
            byte_at(operand) == b'(' || !self.is_same_line(behind, operand as u32)
        })
    }

    /// Whether what prints behind the `>` of `close` may commit a type-argument list for one of
    /// the parsers: a `(`, a template, a regex, a name `as` or `satisfies`, which tsc reads as
    /// an operator there, or a line break, which a comment brings there
    /// (`ChainOperator::leads_line`) or a decorated class, whose decorators print on a line of
    /// their own. The region's marks are not set yet, so a pair it keeps is read off the source.
    ///
    /// A comment ahead of the first token prints ahead of it, whatever pair it was written in
    /// (`(/* k */ h).j`). One that spans lines behind it can hold the pair open instead, which
    /// a pair without one would not be (`(h // k⏎)++`), so an operand the author opened on a
    /// `(` counts wherever it holds one.
    fn close_may_commit(&self, close: &BinaryExpression) -> bool {
        let view = self.view;
        let in_for_init = self.in_for_init.get();
        let right = view.expr(close.right);
        let gap_start = view.expr(close.left).span().end;
        if self.opens_on_a_paren(right)
            && self.has_line_spanning_comments_to_emit_between(right.span().start, right.span().end)
        {
            return true;
        }
        let mut commits = false;
        !any_node_opening_close_operand(
            view,
            close,
            in_for_init,
            |operand| self.source_holds_pair_around(operand),
            |operand| {
                self.source_holds_pair_around(operand)
                    && expression_holds_binary(view, operand, bounds_region)
            },
            |node, parent| {
                commits |= match node.kind {
                    // Its pair ahead of a second list, which the spine's step leaves out.
                    ExpressionKind::TSInstantiationExpression(_) => {
                        parent.is_some_and(|parent| takes_type_arguments(view, parent))
                    }
                    ExpressionKind::TemplateLiteral(_) | ExpressionKind::RegexLiteral(_) => true,
                    // Frozen by a directive behind its object, it prints the pair it opens on.
                    ExpressionKind::MemberExpression(member) => {
                        self.member_lookup_frozen(&member) && self.opens_on_a_paren(node)
                    }
                    ExpressionKind::Identifier(name) => {
                        matches!(name.name(self.source, view), "as" | "satisfies")
                    }
                    ExpressionKind::ClassExpression(class) => {
                        class_expr_has_decorators(view, view.class_expr(class))
                    }
                    _ => false,
                };
                !commits
                    && printed_left_spine_step(view, node, in_for_init).is_none()
                    && !self.has_comments_on_page_between(gap_start, node.span().start)
            },
        )
    }

    /// The pairs `expr` opens on where tsc's recovering type-argument parse reads a function
    /// type around it: behind a region's `<<` (its right operand, and each element behind the
    /// one it ends), whose second `<` opens type parameters, a name each, and behind the `>` of
    /// an angle-bracket assertion, which closes them. A `(` there opens that type's parameter
    /// list, which a lone name fills (`(c).d`) and a second `(` does not (`((c).d)`).
    ///
    /// So the author's one pair around a name, a member or a non-null stays, unless a pair that
    /// strips opens its text (`((c)!)`), as does the pair around a member that opens on a kept
    /// one, however many stand around it. A member's object in two pairs takes none: the one
    /// the region would keep opens the parameter list the author's two did not.
    ///
    /// Each pair reads as the author's line does only while those ahead of it do, so past one
    /// that strips, `as_written` is `false` and every pair here strips, the line's own bare
    /// spelling. A number written bare ahead of a member or a call prints bare
    /// ([`Self::withhold_number_pair`]). A pair the printer adds counts as written, as the next
    /// pass finds it so: around a sealed optional chain, and a comparison the printer pairs itself
    /// ([`Self::comparison_owes_region_pair`], [`Self::pair_comparisons_ahead_of_body`]). So does
    /// one a type-cast comment would print in front of ([`Self::cast_would_bind_pair`]). Answers
    /// whether the pairs `expr` opens on print as written too.
    ///
    /// `strips` is `false` where a plain `<` has opened a list of its own behind the `<<`
    /// (`a << 1, b < c, (e).f > (f, g)`). There the pair around a member's object ends that
    /// list, so none is left out here and [`Self::member_shell_is_kept`] decides each: a bare
    /// `e.f` runs the list on to the closer.
    fn mark_pairs_opening_type_parameters(
        &self,
        expr: &Expression,
        as_written: bool,
        strips: bool,
    ) -> bool {
        self.withhold_number_pair(expr);
        let in_pair = self.holds_authored_pair(expr, None)
            || self.comparison_owes_region_pair(expr)
            || self.region_adds_pair(expr);
        if as_written
            && in_pair
            && matches!(
                expr.kind,
                ExpressionKind::Identifier(_)
                    | ExpressionKind::MemberExpression(_)
                    | ExpressionKind::TSNonNullExpression(_)
            )
            && !self.cast_would_bind_pair(expr)
            && (self.opens_on_kept_shell(expr)
                || !(self.stands_in_two_pairs(expr) || self.opens_on_stripped_pair(expr)))
        {
            self.mark_relational_sibling_pair(expr.span());
            return true;
        }
        let mut as_written = as_written && (!in_pair || supplies_its_own_pair(self.view, expr));
        // `y = (c).d` is a type parameter with a default, so its value opens a type too.
        if let ExpressionKind::AssignmentExpression(assign) = &expr.kind
            && assign.operator == AssignmentOperator::Assign
        {
            return self.mark_pairs_opening_type_parameters(
                self.view.expr(assign.right),
                as_written,
                strips,
            );
        }
        let mut node = expr;
        loop {
            let step = printed_left_spine_step(self.view, node, self.in_for_init.get());
            let Some((child, false)) = step else {
                return as_written;
            };
            if self.holds_authored_pair(child, None) {
                as_written &= matches!(&node.kind, ExpressionKind::MemberExpression(member)
                        if self.member_shell_is_kept(member, child))
                    && !self.opens_behind_two_parens(child);
                if as_written {
                    return true;
                }
                if strips {
                    self.mark_region_bare(child.span());
                }
            }
            node = child;
        }
    }

    /// Leave out the pair the printer would put around the number `expr` opens on (`(1).d`,
    /// `(1)!.d`), where the author wrote none: the number has a bare spelling
    /// ([`Self::build_number_ahead_of_dot_doc`]), and a `(` there opens a parameter list the
    /// author's line did not.
    fn withhold_number_pair(&self, expr: &Expression) {
        let mut node = expr;
        while let Some((child, parenthesized)) =
            printed_left_spine_step(self.view, node, self.in_for_init.get())
        {
            if parenthesized {
                if is_numeric_literal(child) && !self.source_holds_pair_around(child) {
                    self.withheld_clarity_pair_targets.mark(child.span());
                }
                return;
            }
            node = child;
        }
    }

    /// Whether a type-cast comment would print in front of the pair around `expr`: one ahead of
    /// it ([`Self::hold_cast_off_pair`]), or one inside, but for one on the pair's line that the
    /// first token owns.
    fn cast_would_bind_pair(&self, expr: &Expression) -> bool {
        let start = expr.span().start;
        self.prev_significant_pos(start).is_some_and(|open| {
            let on_one_line = !self.has_newline_between(open, start);
            !self.hold_cast_off_pair(open)
                || self
                    .comments_in_source_between(open, start)
                    .filter(|c| !(on_one_line && c.owned_by_node))
                    .any(|c| c.is_block && is_jsdoc_type_cast_comment(c.content(self.source)))
        })
    }

    /// [`Self::mark_pairs_opening_type_parameters`] for the right operand of a region's `<<`,
    /// where a pair the position prints (`a << (b + c)`) reads the same however it was written.
    fn mark_shift_operand_pairs(&self, operand: &Expression, as_written: bool) -> bool {
        let position = ParenContext::BinaryRight {
            parent_op: BinaryOperator::LeftShift,
        };
        if needs_parens(self.view, operand, position, self.in_for_init.get()) {
            return as_written;
        }
        self.mark_pairs_opening_type_parameters(operand, as_written, true)
    }

    /// Whether the two tokens ahead of `expr` are both a `(`.
    fn opens_behind_two_parens(&self, expr: &Expression) -> bool {
        self.prev_significant_pos(expr.span().start)
            .is_some_and(|open| self.prev_significant_byte(open) == Some(b'('))
    }

    /// Whether two of the author's pairs stand directly around `expr`, which stands in one.
    fn stands_in_two_pairs(&self, expr: &Expression) -> bool {
        self.paren_shell_close_after(expr.span().end)
            .is_some_and(|close| self.paren_shell_close_after(close).is_some())
            && self.opens_behind_two_parens(expr)
    }

    /// Whether the first pair of the author's down the left spine of `expr` strips. One a
    /// region keeps around a member's object is [`Self::opens_on_kept_shell`]'s to answer.
    fn opens_on_stripped_pair(&self, expr: &Expression) -> bool {
        let mut node = expr;
        while let Some((child, false)) =
            printed_left_spine_step(self.view, node, self.in_for_init.get())
        {
            if self.holds_authored_pair(child, None) {
                return true;
            }
            node = child;
        }
        false
    }

    /// Whether `expr` opens on the pair around a member's object that a region keeps
    /// ([`Self::mark_region_node`]), down a spine of members and non-nulls.
    fn opens_on_kept_shell(&self, expr: &Expression) -> bool {
        let mut node = expr;
        loop {
            node = match &node.kind {
                ExpressionKind::MemberExpression(member) => {
                    let object = self.view.expr(member.object);
                    if self.member_shell_is_kept(member, object) {
                        return true;
                    }
                    object
                }
                ExpressionKind::TSNonNullExpression(non_null) => {
                    self.view.expr(non_null.expression)
                }
                _ => return false,
            };
        }
    }

    /// Whether the author's pair around a member's `object` is one a region keeps: stripped,
    /// `(c).d` is a qualified name, a type, where the pair ends the type at its `)`. A `[` runs
    /// on past the pair (`(c)[0]` is an indexed access type as `c[0]` is), and there the pair
    /// tells only tsc the two apart. A `?.` ends the type with the pair or without.
    ///
    /// So the pair around any other operand strips: bare, a type ends at the `.` behind it
    /// anyway (`this.d`, `g(h).d`). Ahead of a `[` one stays where it holds a comment, which
    /// prints inside it ([`Self::region_shell_trailing_gap`]), but for three: a sequence's and a
    /// sealed optional chain's, which each prints itself, and one around an `import.meta`, no
    /// type without the pair and an `import(…)` type's head with it.
    fn member_shell_is_kept(&self, member: &MemberExpression, object: &Expression) -> bool {
        if member.optional
            || !self.holds_authored_pair(object, None)
            || self.region_withholds_pair(object)
        {
            return false;
        }
        leads_type_name(self.view, object)
            || (member.computed
                && !matches!(
                    object.kind,
                    ExpressionKind::SequenceExpression(_) | ExpressionKind::MetaProperty(_)
                )
                && !object.has_optional_in_chain(self.view)
                && !prints_sealed_chain_pair(self.view, object)
                && self.shell_run(object).is_some())
    }

    /// The end of the outermost of the author's pairs standing directly around a node that
    /// ends at `end`, or `end` itself where there is none.
    fn authored_shells_end(&self, mut end: u32) -> u32 {
        while let Some(after_close) = self.paren_shell_close_after(end) {
            end = after_close;
        }
        end
    }

    /// The gap from what `object` prints to the end of the author's pairs around it, where it
    /// holds a comment.
    #[cold]
    #[inline(never)]
    fn shell_run(&self, object: &Expression) -> Option<(u32, u32)> {
        let start = self.pair_trailing_gap_start(object);
        let end = self.authored_shells_end(object.span().end);
        self.has_comments_to_emit_between(start, end)
            .then_some((start, end))
    }

    /// The gap ahead of a member's `object` that prints inside the pair a region keeps around it,
    /// where it holds a comment: printed ahead of the pair, a `/** @type {T} */` would make it a
    /// cast. `span` is the member's.
    #[inline]
    pub(in crate::printer) fn region_shell_leading_gap(
        &self,
        object: &Expression,
        span: Span,
    ) -> Option<(u32, u32)> {
        let gap = (span.start, object.span().start);
        (self.region_keeps_shell(object) && self.has_comments_to_emit_between(gap.0, gap.1))
            .then_some(gap)
    }

    /// Keep a type-cast comment from binding a pair a region keeps, whose `(` stands at `open`
    /// or, for a member's object, opens the member there. Written ahead of the `,` the pair
    /// stands behind, on a line of its own, a `/** @type {T} */` would print past the comma, in
    /// front of the pair, and make it a cast. So it and the comments beside it trail the element
    /// ahead of the comma.
    ///
    /// `false` where they cannot, and the pair is not to be kept: a `//` ends that element's
    /// line, or a cast's comment is the last one ahead of the comma but stands deeper in that
    /// element, in a pair that strips, or ahead of the list's own `(`, whence it prints in front
    /// of the pair as well.
    fn hold_cast_off_pair(&self, open: u32) -> bool {
        let last_is_cast = |start, end| {
            self.last_comment_to_emit_between(start, end)
                .is_some_and(|c| c.is_block && is_jsdoc_type_cast_comment(c.content(self.source)))
        };
        let statement = self
            .enclosing_statement
            .get()
            .map_or(0, |statement| statement.start);
        if !self.has_comments_on_page_between(statement, open) {
            return true;
        }
        let byte_at = |at: u32| self.source.as_bytes()[at as usize];
        let mut from = open;
        // The `(`s between the pair and the comma: pairs around it, or the list's own.
        let comma = loop {
            let Some(at) = self.prev_significant_pos(from) else {
                return true;
            };
            if byte_at(at) == b',' {
                break at;
            }
            if from != open && last_is_cast(at, from) {
                return false;
            }
            if byte_at(at) != b'(' {
                return true;
            }
            from = at;
        };
        // The holes ahead of that comma.
        from = comma;
        while byte_at(from) == b','
            && let Some(at) = self.prev_significant_pos(from)
        {
            from = at;
        }
        if last_is_cast(from, comma) {
            let run = || self.comments_to_emit_between(from, comma);
            if run().any(|c| !c.is_block) {
                return false;
            }
            for comment in run() {
                self.region_kept_shell_targets.mark(comment.span);
            }
            self.has_region_source_marks.set(true);
            return true;
        }
        // Outside a statement, in a template, only the gap itself is asked.
        self.enclosing_statement.get().is_none()
            || !self.last_comment_ahead_is_cast(statement, comma)
    }

    /// Whether the last comment to emit in `start..end` is a type-cast one. A walk back from
    /// `end` steps over every comment a token owns, so what the last such walk found is kept,
    /// and one that ends further on reads only the comments between. A walk that starts past
    /// the kept stretch replaces it: the comments between the two were never read.
    fn last_comment_ahead_is_cast(&self, start: u32, end: u32) -> bool {
        let known = self.region_last_comment.get();
        let reaches = known.start <= start && start <= known.end && known.end <= end;
        let from = if reaches { known.end } else { start };
        let last = self
            .last_comment_to_emit_between(from, end)
            .map(|c| {
                let is_cast = c.is_block && is_jsdoc_type_cast_comment(c.content(self.source));
                (c.span.start, is_cast)
            })
            .or_else(|| known.last.filter(|_| reaches));
        self.region_last_comment.set(LastComment {
            start: if reaches { known.start } else { start },
            end,
            last,
        });
        last.is_some_and(|(at, is_cast)| is_cast && at >= start)
    }

    /// Whether the comment spanning `span` is one [`Self::hold_cast_off_pair`] binds to the
    /// element ahead of its comma.
    #[inline]
    pub(in crate::printer) fn region_binds_comment_behind(&self, span: Span) -> bool {
        self.region_keeps_shell_at(span)
    }

    /// Whether the pair a region keeps around a member's `object` opens on a multi-line block
    /// the object's first token owns, as a name owns its own.
    pub(in crate::printer) fn kept_shell_opens_on_multiline_comment(
        &self,
        object: &Expression,
    ) -> bool {
        let start = object.span().start;
        self.region_keeps_shell(object)
            && self.prev_significant_pos(start).is_some_and(|open| {
                self.comments_in_source_between(open, start)
                    .any(|c| c.owned_by_node && c.multiline)
            })
    }

    /// The leading gap a chain link's own pair holds ([`chain_paren_leading_gap`]), that of a
    /// pair a region keeps around a member's object included.
    #[inline]
    pub(in crate::printer) fn chain_link_leading_gap(
        &self,
        link: &Expression,
    ) -> Option<(u32, u32)> {
        let own = chain_paren_leading_gap(self.view, link, self.comments);
        if own.is_some() || !self.has_region_source_marks.get() {
            return own;
        }
        self.region_link_leading_gap(link)
    }

    /// [`Self::chain_link_leading_gap`] in a document with a region, out of line.
    #[cold]
    #[inline(never)]
    fn region_link_leading_gap(&self, link: &Expression) -> Option<(u32, u32)> {
        let ExpressionKind::MemberExpression(member) = &link.kind else {
            return None;
        };
        self.region_shell_leading_gap(self.view.expr(member.object), link.span())
    }

    /// [`Self::region_shell_leading_gap`] for the gap behind the object. Ahead of a `[` the
    /// comment could not print past the `)`: no type runs on to a `[` on the next line, so
    /// tsv's own parse refuses a list where one stands there, as it would behind a `//`.
    #[inline]
    pub(in crate::printer) fn region_shell_trailing_gap(
        &self,
        object: &Expression,
    ) -> Option<(u32, u32)> {
        if !self.region_keeps_shell(object) {
            return None;
        }
        self.shell_run(object)
    }

    /// [`Self::mark_relational_sibling_authored_pairs`] for a sequence whose trailing gap is
    /// walked before the sequence is built — a statement's terminator gap
    /// ([`Printer::sequence_printed_end`]), a `for` header's update clause. The walk reads the
    /// pairs the region keeps: unmarked, it takes a comment inside a kept pair for a stripped
    /// shell's, and the comment prints inside the pair and again in the gap. Only a comment in
    /// the last operand, or in the shells it closes in, can move the walk's answer, so a
    /// sequence without one is left to its own build.
    pub(in crate::printer) fn mark_sequence_region_ahead_of_build(
        &self,
        seq: crate::ast::SequenceExpression,
    ) {
        // The region walk's own first gate, asked ahead of the shell scan below.
        if !self.view.holds_type_argument_closer() {
            return;
        }
        let expressions = self.view.expr_list(seq.expressions);
        let Some(last) = self.view.opt_expr(expressions.last().copied()) else {
            return;
        };
        let end = self.authored_shells_end(last.span().end);
        if self.has_comments_to_emit_between(last.span().start, end) {
            self.mark_relational_sibling_authored_pairs(expressions.iter().copied().map(Some));
        }
    }

    /// The chain twin of [`Self::mark_relational_sibling_authored_pairs`]: a `<` whose left
    /// operand holds a `<` / `<<` and whose right operand holds a binary the parser flagged
    /// `may_close_type_arguments` bounds a region inside one comparison chain, and the
    /// pairs the printer would decide inside both operands follow the source
    /// ([`Self::mark_region_source_pairs`]). Stripped, the author's pair around the left
    /// comparison (``(f < A) < C >> `t` ``) or a `typeof` operand's shell
    /// (``f < typeof (b) < C >> `t` ``) leaves a `<`…`>>` run every parser reads as a
    /// type-argument list. Called by both chain collectors down the chain's left spine,
    /// ahead of any operand's build and ahead of the flattening question, which asks the
    /// marks. [`Self::binary_printed_last_operand`] calls it too, when it walks to a value's
    /// end before the chain is built.
    ///
    /// Answers whether the spine below `node` is covered, so the collector stops asking:
    /// `node` marked its operands, or an earlier walk covered `node`
    /// ([`Self::relational_chain_walked_links`]) — the same chain re-entered by another
    /// layout candidate, or a chain anywhere inside a region a walk already visited, a
    /// comma list's included. Every walk ([`Self::mark_region_source_pairs`]) visits a
    /// binary's two operands with `ChildSlot::Other`, the slot this call gives them, so a
    /// covered link's marks are the ones this call would set; and a deeper link of the same
    /// spine lies inside a covered link's left operand. Each binary is walked once.
    pub(in crate::printer) fn mark_relational_chain_region(&self, node: &BinaryExpression) -> bool {
        // A region needs a closer, and a document whose parse flagged none holds none.
        if node.operator != BinaryOperator::LessThan || !self.view.holds_type_argument_closer() {
            return false;
        }
        if self.has_relational_chain_walks.get()
            && self
                .relational_chain_walked_links
                .is_marked(chain_link_key(self.view, node))
        {
            return true;
        }
        // The source preflight: the right operand of an ordinary `<` holds no `>` byte.
        let right = self.view.expr(node.right).span();
        if !self
            .source
            .as_bytes()
            .get(right.start as usize..right.end as usize)
            .is_some_and(|text| text.contains(&b'>'))
        {
            return false;
        }
        self.relational_chain_region_marked(node)
    }

    /// [`Self::mark_relational_chain_region`] past its preflight, out of line: a `>` byte
    /// behind a `<` link is the rare case.
    #[cold]
    fn relational_chain_region_marked(&self, node: &BinaryExpression) -> bool {
        if !(holds_region_opener(self.view, self.view.expr(node.left))
            && holds_region_closer(self.view, self.view.expr(node.right)))
        {
            return false;
        }
        self.mark_region_source_pairs(self.view.expr(node.left), ChildSlot::Other);
        self.mark_region_source_pairs(self.view.expr(node.right), ChildSlot::Other);
        self.relational_chain_walked_links
            .mark(chain_link_key(self.view, node));
        self.has_relational_chain_walks.set(true);
        true
    }

    pub(crate) fn mark_relational_sibling_pair(&self, span: Span) {
        self.relational_sibling_pair_targets.mark(span);
        self.has_relational_sibling_pairs.set(true);
    }

    /// From the `<` holder to the closer ([`Self::mark_relational_sibling_authored_pairs`]),
    /// the pairs the printer otherwise decides print iff the author wrote them, for `expr`
    /// and every expression child of it ([`any_expression_child`], whose boundary — function,
    /// class and block bodies — is this walk's). Whether each node holds an end of a region
    /// ([`bounds_region`]) is answered bottom-up, so the walk stays linear:
    ///
    /// - a pair around a node holding a `<` / `<<` or a possible closer, at whatever position
    ///   and whatever follows the closer ([`Self::relational_sibling_pair_is_kept`]), unless
    ///   the node prints a pair of its own there ([`supplies_its_own_pair`]) or stands on the
    ///   spine of a `new` callee, where a pair changes what is constructed and the printer
    ///   wraps the callee whole around any bare call (`new (g(c > d)!)(x)`,
    ///   [`Printer::new_callee_holds_bare_call`]), or heads a chain, which flattens its pair;
    ///   and one around a curried chain or its next head, whatever the head holds. One `<`
    ///   takes the pair unwritten ([`Self::folds_index_onto_type`]);
    /// - an assignment at a position whose pair is style — an argument, an array element,
    ///   a sequence operand, a property value, a template substitution, an arrow body —
    ///   and an arrow function's conditional body ([`Self::region_withholds_pair`]);
    /// - an arrow function's lone parameter ([`Self::region_param_is_bare`]);
    /// - the pair directly behind `typeof` or a unary `-`, an assignment target's own shell
    ///   (`(c) = d`), and the pair around a member's object (`(c).d`,
    ///   [`Self::member_shell_is_kept`]) ([`Self::region_keeps_shell`]), but for one directly
    ///   behind the closer ([`Self::withhold_member_shells_behind_close`]), one a comparison
    ///   opens on that the printer pairs itself past a type-cast comment
    ///   ([`Self::withhold_member_shells_in_added_pair`]) and one a comment would turn into a
    ///   cast ([`Self::hold_cast_off_pair`]);
    /// - the pair around a superclass whose own text opens on a `(` (`extends ((c).d)`), and
    ///   one around a name or a member behind the region's `<<` or an assertion's `>`
    ///   ([`Self::mark_pairs_opening_type_parameters`]).
    ///
    /// A pair the printer adds there opens on text tsc's recovering type-argument parse
    /// completes — `(c ? d : e)` and `(c = d)` as a function type's parameters, `(x) => x` as a
    /// function type — and a pair it strips there leaves a type behind (`typeof c`, `-1`,
    /// `c.d`) or a comparison whose operands run on past the element's comma, into a nested
    /// list or a `>>` read as two `>`s (`x => c < d`, `c << d < e`), so between the `<` and the
    /// `>` a line the author wrote as two comparisons would read as one generic call. Following
    /// the source keeps the tokens that told each parser the two apart, so it
    /// reads the output as it read the input, unless the printer adds or strips the ones it
    /// told them by elsewhere in the list (`() => { (d)(h) }`, whose body prints as the `{
    /// d(h); }` of a type literal). The tree decides what is marked and the source only whether
    /// the pair was written; what the tree requires (`(c = d) + 1`, `() => ({})`, a sequence's
    /// own pair) is never asked.
    ///
    /// The walk keeps its own stack rather than recursing, for the reason
    /// [`expression_holds_binary`] does. It enters the nodes in the order a recursion
    /// would, setting each node's marks on the way down ([`Self::mark_region_node`]), and
    /// decides each node's own pair on the way back up, once every child has answered
    /// whether it holds an end of a region — the one order that matters, since the marks are
    /// sets and nothing the walk asks reads them.
    fn mark_region_source_pairs<'e>(&self, expr: &'e Expression, slot: ChildSlot)
    where
        'a: 'e,
    {
        /// A step of the walk: enter a child of the node at `parent` (`None` for the root),
        /// or leave the node at an index into `visited` once its children are done.
        enum Step<'e> {
            Enter(&'e Expression, ChildSlot, Option<usize>),
            Leave(usize),
        }
        /// A node entered and not yet left: what its pair decision reads.
        struct Visited<'e> {
            expr: &'e Expression,
            list_end: Option<u32>,
            slot: ChildSlot,
            holds_bound: bool,
            /// Whether it, or a node it stands in, leads with a format-ignore directive
            /// ([`Printer::directive_leads`]).
            behind_directive: bool,
            parent: Option<usize>,
        }
        let mut steps: SmallVec<[Step<'e>; 16]> = smallvec![Step::Enter(expr, slot, None)];
        let mut visited: SmallVec<[Visited<'e>; 16]> = SmallVec::new();
        while let Some(step) = steps.pop() {
            match step {
                Step::Enter(expr, slot, parent) => {
                    let list_end = self.mark_region_node(expr, slot);
                    let index = visited.len();
                    let parent_node = parent.map(|i| &visited[i]);
                    let behind_directive = parent_node.is_some_and(|node| node.behind_directive)
                        || self.directive_leads(expr, parent_node.map(|node| node.expr));
                    visited.push(Visited {
                        expr,
                        list_end,
                        slot,
                        behind_directive,
                        holds_bound: matches!(
                            &expr.kind,
                            ExpressionKind::BinaryExpression(binary) if bounds_region(binary)
                        ),
                        parent,
                    });
                    steps.push(Step::Leave(index));
                    let first_child = steps.len();
                    // the first child of each of these kinds is the head it opens on
                    let mut head_slot = match &expr.kind {
                        ExpressionKind::NewExpression(_) => Some(ChildSlot::NewCallee),
                        ExpressionKind::TSNonNullExpression(_)
                            if matches!(slot, ChildSlot::NewCallee | ChildSlot::ChainHead) =>
                        {
                            Some(slot)
                        }
                        ExpressionKind::MemberExpression(_)
                        | ExpressionKind::CallExpression(_)
                        | ExpressionKind::TaggedTemplateExpression(_)
                        | ExpressionKind::TSInstantiationExpression(_)
                            if matches!(slot, ChildSlot::NewCallee) =>
                        {
                            Some(slot)
                        }
                        ExpressionKind::MemberExpression(_) => Some(ChildSlot::ChainHead),
                        ExpressionKind::CallExpression(call) => {
                            (callee_heads_chain(self.view, self.view.expr(call.callee))
                                && !self.call_takes_template_bypass(call, expr.span()))
                            .then_some(ChildSlot::ChainHead)
                        }
                        _ => None,
                    };
                    any_expression_child(self.view, expr, |child, slot| {
                        let slot = head_slot.take().unwrap_or(slot);
                        steps.push(Step::Enter(child, slot, Some(index)));
                        false
                    });
                    // reversed, so the first child is entered first, as a recursion would
                    steps[first_child..].reverse();
                }
                Step::Leave(index) => {
                    let node = &visited[index];
                    let (holds_bound, parent) = (node.holds_bound, node.parent);
                    if holds_bound
                        && !matches!(node.slot, ChildSlot::NewCallee | ChildSlot::ChainHead)
                        && !supplies_its_own_pair(self.view, node.expr)
                        && (self.holds_authored_pair(node.expr, node.list_end)
                            || self.folds_index_onto_type(node.expr))
                        && (!node.behind_directive || holds_region_opener(self.view, node.expr))
                    {
                        self.mark_relational_sibling_pair(node.expr.span());
                    }
                    if let Some(parent) = parent {
                        visited[parent].holds_bound |= holds_bound;
                    }
                }
            }
        }
    }

    /// The marks [`Self::mark_region_source_pairs`] sets on entering `expr` at `slot`,
    /// ahead of its children — answering the list end its authored-pair question reads.
    fn mark_region_node(&self, expr: &Expression, slot: ChildSlot) -> Option<u32> {
        // A `<` this walk covers is a chain link whose operands it walks with the slot a
        // direct chain-region walk gives them, so that chain need not walk them again
        // ([`Self::mark_relational_chain_region`]).
        if let ExpressionKind::BinaryExpression(binary) = &expr.kind
            && binary.operator == BinaryOperator::LessThan
        {
            self.relational_chain_walked_links
                .mark(chain_link_key(self.view, binary));
            self.has_relational_chain_walks.set(true);
        }
        if let ExpressionKind::BinaryExpression(binary) = &expr.kind
            && binary.may_close_type_arguments
        {
            self.withhold_member_shells_behind_close(binary);
            self.withhold_member_shells_in_added_pair(binary);
        }
        let list_end = match slot {
            ChildSlot::Element { list_end } => {
                self.region_walked_elements.mark(expr.span());
                list_end
            }
            _ => None,
        };
        match &expr.kind {
            ExpressionKind::BinaryExpression(binary)
                if binary.operator == BinaryOperator::LeftShift =>
            {
                self.mark_shift_operand_pairs(self.view.expr(binary.right), true);
            }
            ExpressionKind::AssignmentExpression(assign) => {
                // The target's own shell (`(c) = d`): with the assignment's pair gone, a
                // stripped one would leave `c = d` where the author's `(` stood, which
                // inside an authored sequence pair (`(y, c = d)`) tsc's recovery reads as
                // a function type's parameters.
                if self.holds_authored_pair(self.view.expr(assign.left), None) {
                    self.region_kept_shell_targets
                        .mark(self.view.expr(assign.left).span());
                    self.has_region_source_marks.set(true);
                }
                // Nor bare where an arrow body would open on its `{`, which begins a block.
                if slot.assignment_pair_follows_source()
                    && !self.holds_authored_pair(expr, list_end)
                    && !(matches!(slot, ChildSlot::ArrowBody)
                        && has_leftmost_arrow_body_parens(self.view, self.view.expr(assign.left)))
                {
                    self.mark_region_bare(expr.span());
                }
            }
            &ExpressionKind::ArrowFunctionExpression(arrow) => {
                let arrow = self.view.arrow_fn(arrow);
                // `params_start` is the parameter list's `(`: absent, the lone parameter
                // was written bare.
                if arrow.params_start.is_none() {
                    self.mark_region_bare(expr.span());
                }
                if let ArrowFunctionBody::Expression(body) = &arrow.body {
                    match self.view.expr(*body).kind {
                        ExpressionKind::ConditionalExpression(_)
                            if !self.holds_authored_pair(self.view.expr(*body), None) =>
                        {
                            self.mark_region_bare(self.view.expr(*body).span());
                        }
                        // A curried chain: a pair the author wrote around the chain or
                        // around its next head stays, whatever the head holds, and the
                        // chain written bare prints bare.
                        ExpressionKind::ArrowFunctionExpression(_) => {
                            if self.holds_authored_pair(expr, list_end) {
                                self.mark_relational_sibling_pair(expr.span());
                            }
                            if self.holds_authored_pair(self.view.expr(*body), None) {
                                self.mark_relational_sibling_pair(self.view.expr(*body).span());
                            }
                        }
                        _ => {}
                    }
                }
            }
            ExpressionKind::UnaryExpression(unary)
                if matches!(unary.operator, UnaryOperator::Typeof | UnaryOperator::Minus) =>
            {
                self.mark_head_shells(self.view.expr(unary.argument));
            }
            // A name's own pair strips behind the `>` as at any operand: bare, `<T>c` opens no
            // parameter list and leaves no type a `.` runs on from.
            ExpressionKind::TSTypeAssertion(assertion) => {
                let operand = self.view.expr(assertion.expression);
                if !matches!(operand.kind, ExpressionKind::Identifier(_)) {
                    self.mark_pairs_opening_type_parameters(operand, true, true);
                }
            }
            // Nothing down a `new` callee's spine is the region's, the printer pairing the
            // callee whole.
            ExpressionKind::MemberExpression(member) if !matches!(slot, ChildSlot::NewCallee) => {
                let object = self.view.expr(member.object);
                if self.member_shell_is_kept(member, object)
                    && self.hold_cast_off_pair(expr.span.start)
                {
                    self.region_kept_shell_targets.mark(object.span());
                    self.has_region_source_marks.set(true);
                }
            }
            // A superclass whose own text opens on a `(` (`class extends ((c).d) {}`):
            // tsc's recovery reads `extends (c)` as a conditional type's head, so the pair
            // around the whole stays, and with it those around its heads.
            &ExpressionKind::ClassExpression(class) => {
                if let Some(superclass) = self.view.class_expr(class).super_class {
                    let superclass = self.view.expr(superclass);
                    if self.opens_on_a_paren(superclass)
                        && self.holds_authored_pair(superclass, None)
                        && !supplies_its_own_pair(self.view, superclass)
                    {
                        self.mark_relational_sibling_pair(superclass.span());
                        self.mark_head_shells(superclass);
                    }
                }
            }
            _ => {}
        }
        list_end
    }

    /// Leave out the pair around each member's object that would print directly behind `close`,
    /// a `>` that may close a region (`e > (c).d`, `e > (c)[0] + 1`): a `(` there commits the
    /// type arguments ahead of it, where a name does not. The region held off that reading by
    /// something else the author wrote, which can print as text a type list takes
    /// (`() => { (d)(h) }` as `{ d(h); }`, a type literal), so the pair is no guard of its own
    /// and only a hazard. One inside a pair the operand's position prints stays: that pair's
    /// `(` is the one behind the `>`. A pair the region keeps on the way is not asked about
    /// (its marks are not set yet), and inside one the shell is only redundant.
    fn withhold_member_shells_behind_close(&self, close: &BinaryExpression) {
        any_node_opening_close_operand(
            self.view,
            close,
            self.in_for_init.get(),
            |operand| self.source_holds_pair_around(operand),
            |_| false,
            |node, parent| {
                if parent.is_some_and(|p| matches!(p.kind, ExpressionKind::MemberExpression(_))) {
                    self.mark_region_bare(node.span());
                }
                false
            },
        );
    }

    /// Whether `node` prints as text the type grammar takes whole: a name or a path of them, a
    /// literal, `this`, a template, an array, and the indexes on one of these. A type ends at
    /// the `.` behind any other head, and behind the pair a region keeps there.
    ///
    /// An index on such a pair answers `true` whatever the pair holds: some of it is a type
    /// (`(c | d /* k */)[0]`), and over some of the rest tsv's own parse refuses the list
    /// (`((c).d)[0]`, `(c! /* k */)[0]`).
    fn prints_as_type(&self, expr: &Expression) -> bool {
        let (mut node, mut behind_dot) = (expr, false);
        loop {
            node = match &node.kind {
                ExpressionKind::MemberExpression(member) if !member.optional => {
                    let object = self.view.expr(member.object);
                    if member.computed {
                        if behind_dot || !self.prints_as_type(self.view.expr(member.property)) {
                            return false;
                        }
                        if self.region_keeps_shell(object) {
                            return true;
                        }
                    } else {
                        if self.member_shell_is_kept(member, object) {
                            return false;
                        }
                        behind_dot = true;
                    }
                    object
                }
                ExpressionKind::ThisExpression(_)
                | ExpressionKind::TemplateLiteral(_)
                | ExpressionKind::ArrayExpression(_) => return !behind_dot,
                ExpressionKind::Literal(_) if !behind_dot => return true,
                _ => return leads_type_name(self.view, node),
            };
        }
    }

    /// Whether `expr` is a `<` / `<<` whose right operand prints as a type
    /// ([`Self::prints_as_type`]) but for a `[` on a line of its own. No type runs on to such a
    /// `[`, which is all that ends the list there, and the member chain folds the break
    /// (`a < c.d[0]`) unless a comment keeps it ([`Self::chain_keeps_a_break_before_index`]).
    /// So the comparison takes a pair of its own.
    fn folds_index_onto_type(&self, expr: &Expression) -> bool {
        let ExpressionKind::BinaryExpression(binary) = &expr.kind else {
            return false;
        };
        if !opens_region(binary) {
            return false;
        }
        let mut node = self.view.expr(binary.right);
        let operand = node;
        let mut folds = false;
        while let ExpressionKind::MemberExpression(member) = &node.kind
            && member.computed
        {
            folds |= self.index_is_written_past_a_line_break(member);
            node = self.view.expr(member.object);
        }
        folds && self.prints_as_type(operand) && !self.chain_keeps_a_break_before_index(operand)
    }

    /// Whether the author broke the line ahead of the `[` of `member`, a computed lookup.
    fn index_is_written_past_a_line_break(&self, member: &MemberExpression) -> bool {
        // The `[` itself is in the gap, so a line break behind it is told from one ahead of it.
        let start = self.authored_shells_end(self.view.expr(member.object).span().end);
        self.next_significant_byte(start, self.view.expr(member.property).span().start)
            .is_some_and(|open| self.has_newline_between(start, open as u32))
    }

    /// Whether `operand`, a chain of member lookups that opens on its outermost `[`, prints
    /// with a line break ahead of one of its `[`s. Only a comment keeps one, and only in a gap
    /// the chain itself prints:
    ///
    /// - a `//` ahead of any lookup, or a block on a line of its own ahead of a `[`, at which
    ///   the chain breaks before every lookup (`member_only_has_interior_breaking_comments`);
    /// - a multi-line block ahead of a `[`, which holds the break itself.
    ///
    /// A block ahead of a `.` prints on the object's line, and a comment inside the `[…]`
    /// breaks the brackets alone. One in a pair the region keeps is not the chain's: the pair
    /// is the chain's base, and the lookups behind its `)` stay on that line. A lookup a
    /// format-ignore directive freezes is the base too, but printed as written.
    fn chain_keeps_a_break_before_index(&self, operand: &Expression) -> bool {
        let mut node = operand;
        let mut frozen = false;
        while let ExpressionKind::MemberExpression(member) = &node.kind {
            let object = self.view.expr(member.object);
            frozen |= self.member_lookup_frozen(member);
            if frozen {
                if member.computed && self.index_is_written_past_a_line_break(member) {
                    return true;
                }
                node = object;
                continue;
            }
            // The gap opens where the linearizer opens it.
            let start = self
                .region_shell_trailing_gap(object)
                .map_or_else(|| self.member_gap_start(object), |(_, end)| end);
            let property_start = self.view.expr(member.property).span().start;
            let keeps_break = if member.computed {
                let open = find_bracket_position(self.source, start, property_start);
                self.has_line_spanning_comments_to_emit_between(start, open)
                    || computed_gap_has_own_line_block(self, start, property_start, None)
            } else {
                self.has_line_comments_between(start, property_start)
            };
            if keeps_break {
                return true;
            }
            if self.region_keeps_shell(object) {
                return false;
            }
            node = object;
        }
        false
    }

    /// Leave out the pairs around the members' objects each operand of the `<` that `close`
    /// chains onto opens on (`(k).z < (c).d > (f, g)`), where the printer adds the pair around
    /// that `<` and a type-cast comment or a `<<` that leads a name alone stands ahead
    /// (`BinaryExpression::behind_shell_refusal`): `((k).z < (c).d) > (f, g)` opens the list
    /// on a `(` the source did not, and past such a comment tsv's own parse refuses a type in it
    /// that a `.` runs on from past its `)` (`Parser::cast_comment_may_strip_shell`). Bare, both
    /// passes print `(k.z < c.d) > (f, g)`.
    fn withhold_member_shells_in_added_pair(&self, close: &BinaryExpression) {
        let mut node = self.view.expr(close.left);
        // One comparison under another takes a pair, where a shift takes none.
        if !matches!(&node.kind, ExpressionKind::BinaryExpression(binary)
            if binary.operator == BinaryOperator::LessThan)
            || self.source_holds_pair_around(node)
            || !close.behind_shell_refusal
        {
            return;
        }
        while let ExpressionKind::BinaryExpression(binary) = &node.kind
            && opens_region(binary)
        {
            self.mark_heads_bare(self.view.expr(binary.right));
            node = self.view.expr(binary.left);
        }
        self.mark_heads_bare(node);
    }

    /// Leave out the pair around each member's object down the printed left spine of `expr`,
    /// up to the first pair its position requires.
    fn mark_heads_bare(&self, expr: &Expression) {
        let mut node = expr;
        while let Some((child, false)) =
            printed_left_spine_step(self.view, node, self.in_for_init.get())
        {
            if matches!(node.kind, ExpressionKind::MemberExpression(_)) {
                self.mark_region_bare(child.span());
            }
            node = child;
        }
    }

    fn mark_region_bare(&self, span: Span) {
        self.region_bare_targets.mark(span);
        self.has_region_source_marks.set(true);
    }

    /// Whether the author wrote a grouping pair directly around `expr`: a `(` is the token
    /// before it and a `)` the token after it, whitespace and comments stepped over. Asked
    /// only at a position whose own delimiters are no `(` — except a call argument's, whose
    /// list `(` is the token before its first argument: `list_end`, just past the call's
    /// `)`, tells that `)` from a pair inside it.
    fn holds_authored_pair(&self, expr: &Expression, list_end: Option<u32>) -> bool {
        self.paren_shell_close_after(expr.span().end)
            .is_some_and(|close| list_end.is_none_or(|end| close < end))
            && self.opens_behind_paren(expr)
    }

    /// Whether a format-ignore directive leads `expr`: one between the token ahead of it and
    /// its own first token, an arrow's `(` included, the `(`s of its left spine stepped over.
    /// A directive ahead of the pair around `expr` leads that pair, which stays, but for the
    /// operand of a prefix operator (`parent`), whose shell for the comment is the one pair
    /// around both.
    ///
    /// What a directive freezes is the position's to decide, pairs included, so a pair only a
    /// possible closer would keep is not kept around such a node, nor any inside it: with the
    /// outer pair gone, an inner one's `(` can stand directly behind the `>`. One that freezes
    /// nothing where it stands counts too: printed on a line of its own, it does. Two do not,
    /// since the next pass would read them as leading another node:
    /// - one directly behind a `,`: one written ahead of the `,` prints there, and one that
    ///   freezes takes the whole element as written;
    /// - one its token owns, in a pair the left spine requires: it stays there, the printer's
    ///   own pair around it or the author's, so it leads neither what stands around the pair
    ///   nor, `parent` requiring it, `expr` in it.
    pub(in crate::printer) fn directive_leads(
        &self,
        expr: &Expression,
        parent: Option<&Expression>,
    ) -> bool {
        let start = expr.span().start;
        if !self.has_format_ignore || !self.source.is_char_boundary(start as usize) {
            return false;
        }
        let from = match parent {
            Some(parent) if matches!(parent.kind, ExpressionKind::UnaryExpression(_)) => {
                parent.span().start
            }
            _ => self.prev_significant_pos(start).unwrap_or(0),
        };
        let step = |node| printed_left_spine_step(self.view, node, self.in_for_init.get());
        // Where the first required pair opens, from which an owned comment does not count.
        let mut required_from = parent
            .and_then(step)
            .filter(|(child, in_pair)| *in_pair && child.span() == expr.span())
            .map(|_| from);
        let mut leaf = expr;
        while let Some((child, in_pair)) = step(leaf) {
            if in_pair && required_from.is_none() {
                required_from = Some(leaf.span().start);
            }
            leaf = child;
        }
        let to = leaf.span().start;
        let first = match self.source.as_bytes().get(from as usize) {
            Some(b',') => self
                .next_significant_byte(from + 1, to)
                .map_or(to, |at| at as u32),
            _ => from,
        };
        self.comments_in_source_between(first, to).any(|comment| {
            tsv_lang::is_format_ignore_directive(comment.content(self.source))
                && !(comment.owned_by_node
                    && required_from.is_some_and(|from| comment.span.start >= from))
        })
    }

    /// Whether the token before `expr` is a `(`, whitespace and comments stepped over. A
    /// span outside the source — a tree a tool built for printing — answers no.
    fn opens_behind_paren(&self, expr: &Expression) -> bool {
        let start = expr.span().start;
        self.source.is_char_boundary(start as usize)
            && self.prev_significant_byte(start) == Some(b'(')
    }

    /// Mark the pairs the author wrote around `operand` and around the heads it opens on, for
    /// the operand of a `typeof` or a unary `-`: the pair directly behind the operator, around
    /// the operand itself (`typeof (c)`, `-(1)`) or around the head of a longer operand whose
    /// shell holds only that head (`typeof (c)[d]`, `typeof (c.d).e`, `typeof (c)()`,
    /// `` typeof (c)`x` ``, `typeof (c)!`) — the member object, callee, tag or non-null operand
    /// its printed form opens on — and, inside a pair that is marked, each further one around
    /// the head it opens on in turn (`typeof ((c)())`). A span that opens on a `(` the node's
    /// own token does not belong to is one whose head carries the shell. A superclass whose
    /// own text opens on such a `(` is walked the same way (`class extends ((c)()) {}`).
    ///
    /// The nested pair is what keeps a comment between the operator and a head's shell a
    /// fixed point: the comment prints inside a pair of its own (`typeof (/* j */ (c)())`),
    /// which is the operand's shell on the next pass, and the head's shell inside it is
    /// still the author's.
    fn mark_head_shells<'e>(&'e self, operand: &'e Expression) {
        let mut node = operand;
        // Where the last marked pair's content starts: a head starting there too stands
        // behind that same `(`, which is not a pair of its own.
        let mut marked_start = None;
        // Whether the position `node` stands at prints a pair around it.
        let mut required = false;
        loop {
            if marked_start != Some(node.span().start) && self.opens_behind_paren(node) {
                if self.paren_shell_close_after(node.span().end).is_none() {
                    return;
                }
                // A pair its position requires prints with the comments in it, and a sequence
                // prints its own, which a mark would double.
                if !required && !matches!(node.kind, ExpressionKind::SequenceExpression(_)) {
                    self.region_kept_shell_targets.mark(node.span());
                    self.has_region_source_marks.set(true);
                }
                marked_start = Some(node.span().start);
            }
            if !self.opens_on_a_paren(node)
                || !matches!(
                    node.kind,
                    ExpressionKind::MemberExpression(_)
                        | ExpressionKind::CallExpression(_)
                        | ExpressionKind::TaggedTemplateExpression(_)
                        | ExpressionKind::TSNonNullExpression(_)
                )
            {
                return;
            }
            let Some(head) = printed_left_spine_step(self.view, node, self.in_for_init.get())
            else {
                return;
            };
            (node, required) = head;
        }
    }

    /// Whether `expr`'s own text opens on a `(`.
    fn opens_on_a_paren(&self, expr: &Expression) -> bool {
        self.source.as_bytes().get(expr.span().start as usize) == Some(&b'(')
    }

    /// Whether the region rules leave out the pair the printer's style puts around `expr`
    /// — an assignment at a style position, or an arrow function's conditional body
    /// ([`Self::mark_region_source_pairs`]). A document-level fast gate keeps every
    /// ordinary expression off the set.
    #[inline]
    pub(in crate::printer) fn region_withholds_pair(&self, expr: &Expression) -> bool {
        self.has_region_source_marks.get() && self.region_bare_targets.is_marked(expr.span())
    }

    /// Whether the arrow function spanning `arrow_span` prints its lone parameter without
    /// the pair the printer's style adds, as the author wrote it in a region.
    #[inline]
    pub(in crate::printer) fn region_param_is_bare(
        &self,
        arrow: &ArrowFunctionExpression,
        arrow_span: Span,
    ) -> bool {
        arrow.params_start.is_none()
            && self.has_region_source_marks.get()
            && self.region_bare_targets.is_marked(arrow_span)
    }

    /// Whether `expr` prints inside the pair the author wrote directly behind a `typeof`
    /// or a unary `-` in a region, or around an assignment's target or a member's object
    /// there — a pair its position would otherwise strip.
    #[inline]
    pub(in crate::printer) fn region_keeps_shell(&self, expr: &Expression) -> bool {
        self.region_keeps_shell_at(expr.span())
    }

    /// [`Self::region_keeps_shell`] of the node spanning `span`.
    #[inline]
    pub(in crate::printer) fn region_keeps_shell_at(&self, span: Span) -> bool {
        self.has_region_source_marks.get() && self.region_kept_shell_targets.is_marked(span)
    }

    /// Whether an arrow function's expression body `body` takes the conditional's pair the
    /// arrow prints around it while it stays on the `=>` line (prettier's
    /// `shouldAddParensIfNotBreak`) — every conditional body but one whose leftmost token takes
    /// its own pair ([`has_leftmost_arrow_body_parens`]: `({}).x ? a : b` prints bare, the pair
    /// around the object alone) and one a region leaves bare.
    #[inline]
    pub(in crate::printer) fn arrow_body_takes_ternary_pair(&self, body: &Expression) -> bool {
        matches!(body.kind, ExpressionKind::ConditionalExpression(_))
            && !has_leftmost_arrow_body_parens(self.view, body)
            && !self.region_withholds_pair(body)
            && !self.region_adds_pair(body)
    }

    /// `build`'s doc inside the authored pair the list owner kept around `expr`
    /// ([`Self::relational_sibling_pair_is_kept`]), for a carrier that prints its elements
    /// itself rather than through `needs_parens(Argument)`. The position's own pair around
    /// the same element (a `for` header's `[~In]` pair) answers no there, so it is never
    /// printed twice.
    pub(in crate::printer) fn build_in_relational_sibling_pair(
        &self,
        expr: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        if !self.relational_sibling_pair_is_kept(expr) {
            return build();
        }
        self.build_pair_between_edge_runs(expr, || self.d().parens(build()))
    }

    /// `build`'s doc, which prints the pair a region keeps around `expr` where it keeps one,
    /// and the comments the author wrote in a stripped shell at either edge of `expr`,
    /// outside that pair, where the reparse reads them
    /// ([`Self::build_pair_between_edge_runs`]).
    pub(in crate::printer) fn build_around_relational_sibling_pair(
        &self,
        expr: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        if !self.relational_sibling_pair_is_kept(expr) {
            return build();
        }
        self.build_pair_between_edge_runs(expr, build)
    }

    /// `build`'s doc, the inside of a pair around `expr`, behind the multi-line block `expr`
    /// owns. A pair a region keeps strips the shells inside it, so its `(` can stand ahead of
    /// a comment past `expr`'s own start
    /// ([`Printer::build_value_with_left_spine_owned_comment`]), short of a sequence, whose own
    /// pair holds it.
    pub(in crate::printer) fn build_pair_interior(
        &self,
        expr: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        if !self.has_owned_comments {
            build()
        } else if !self.relational_sibling_pair_is_kept(expr) {
            self.build_value_with_outermost_owned_comment(expr, build)
        } else if self.left_spine_opens_in_sequence_pair(expr) {
            build()
        } else {
            self.build_value_with_left_spine_owned_comment(expr, build)
        }
    }

    /// `build`'s doc, a pair printed around `expr`, between the comments the author wrote in
    /// a stripped shell at either edge of `expr`: ahead of its `(`
    /// ([`Printer::build_pair_and_leading_run`]) and behind its `)`
    /// ([`Printer::build_minted_pair_doc`]).
    pub(in crate::printer) fn build_pair_between_edge_runs(
        &self,
        expr: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        self.build_behind_leading_run_if(expr, true, || self.build_minted_pair_doc(expr, build))
    }

    /// `build`'s doc inside the pair a comma-list region keeps around a **bare** list's
    /// operand `expr` — an operand its host prints without a sequence's pair, through
    /// `crate::__private::build_bare_sequence_operand_docs`: the authored pair around a node
    /// holding an end of the region ([`Self::relational_sibling_pair_is_kept`]), and the
    /// authored pair around an assignment operand inside the region, which a sequence prints
    /// as the pair of its own style and the region rules leave to the source
    /// (`(x = a < b), c > (d, e)`; [`Self::mark_region_source_pairs`]).
    pub(crate) fn build_bare_list_operand(
        &self,
        expr: &Expression,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let in_pair = self.relational_sibling_pair_is_kept(expr)
            || (matches!(expr.kind, ExpressionKind::AssignmentExpression(_))
                && self.region_walked_elements.is_marked(expr.span())
                && !self.region_withholds_pair(expr));
        self.build_behind_leading_run_if(expr, in_pair, || {
            let doc = build();
            if in_pair { self.d().parens(doc) } else { doc }
        })
    }

    /// An assignment's value through the value shell
    /// ([`Self::build_expression_doc_with_paren_comments`]), inside the authored pair kept
    /// around it ([`Self::value_pair_is_kept`]): the kept pair is the position's pair, so a
    /// comment in its gap stays inside it and the shell is never wrapped twice.
    pub(in crate::printer) fn build_value_doc_keeping_pair(
        &self,
        expr: &Expression,
        boundary_end: u32,
    ) -> DocId {
        let kept = self.value_pair_is_kept(expr);
        self.build_behind_leading_run_if(expr, self.relational_sibling_pair_is_kept(expr), || {
            let inner = self.build_expression_doc_with_paren_comments(expr, boundary_end, kept);
            self.wrap_value_position_parens(expr, boundary_end, kept, inner)
        })
    }

    /// [`Self::build_value_doc_keeping_pair`] for a value an honored directive freezes: the
    /// kept pair is the position's, so it holds around the verbatim slice too.
    pub(in crate::printer) fn build_frozen_value_doc_keeping_pair(
        &self,
        expr: &Expression,
        frozen: Span,
        boundary_end: u32,
    ) -> DocId {
        let kept = self.value_pair_is_kept(expr);
        let inner = self.build_frozen_value_shell_doc(expr, frozen, boundary_end, kept);
        self.wrap_value_position_parens(expr, boundary_end, kept, inner)
    }

    /// Whether an assignment's value keeps the author's pair: the one a comma-list owner
    /// recorded ([`Self::relational_sibling_pair_is_kept`]), or the one a host that takes no
    /// comment at the value's end keeps around a comment before its `)`
    /// ([`Printer::value_end_kept_pair`]) — stripped there, the comment could end the value
    /// (`{#each a = (b /* c */)}` printing `{#each a = b /* c */}`, which Svelte rejects).
    /// A sequence prints a pair of its own, which holds such a comment itself
    /// (`Printer::build_shell_value_doc`).
    pub(in crate::printer) fn value_pair_is_kept(&self, expr: &Expression) -> bool {
        self.relational_sibling_pair_is_kept(expr)
            || (!matches!(expr.kind, ExpressionKind::SequenceExpression(_))
                && self.value_end_kept_pair(expr).is_some())
    }

    /// Whether a pair around `expr` is recorded, and its own position adds none
    /// ([`Self::own_position_prints_pair`]): one the author wrote in a comma-list region, or
    /// the one [`Self::mark_trailing_as_assertion_pair`] keeps. A document-level fast gate
    /// means an ordinary expression never probes the set. Marks are never consumed: every
    /// layout candidate asks the same question of the same span.
    #[inline]
    pub(in crate::printer) fn region_adds_pair(&self, expr: &Expression) -> bool {
        self.has_relational_sibling_pairs.get()
            && self.relational_sibling_pair_targets.is_marked(expr.span())
            && !self.own_position_prints_pair(expr)
    }

    /// [`Self::relational_sibling_pair_is_kept`] for a sequence's operand, which takes no
    /// `[~In]` pair from a `for` header: the sequence prints its own pair, and an `in`
    /// inside that needs none.
    pub(in crate::printer) fn sequence_operand_pair_is_kept(&self, expr: &Expression) -> bool {
        (self.has_relational_sibling_pairs.get()
            && self.for_init_in_needs_parens(expr)
            && self.relational_sibling_pair_targets.is_marked(expr.span()))
            || self.relational_sibling_pair_is_kept(expr)
    }

    /// Whether the pair around `expr` in the source is one the printer adds there whoever
    /// asks, so that the mark must not add it again: the pair an arrow body opens on
    /// (`() => ({ ok: c > d }) as T`, [`Printer::leftmost_pair_target`]) and the `for`
    /// header's `[~In]` pair ([`Self::for_init_in_needs_parens`]).
    fn own_position_prints_pair(&self, expr: &Expression) -> bool {
        self.leftmost_pair_target.get() == Some(expr.span()) || self.for_init_in_needs_parens(expr)
    }

    /// Whether `expr` prints a recorded pair ([`Self::region_adds_pair`]) or one it owes.
    ///
    /// The second is the pair a comparison owes behind its own region-closing `>` when a `<`
    /// follows it ([`Self::comparison_owes_region_pair`]), authored or not: the positions that
    /// ask this rather than [`Self::needs_parens`] (a ternary's test and branches, a sequence
    /// operand, an arrow body) must print that pair too.
    ///
    /// Asked of every operand, argument and value, so the document-level gate is inline and
    /// the answer is not: a pair is recorded or owed only where one was marked or the parse
    /// flagged a closer.
    #[inline]
    pub(in crate::printer) fn relational_sibling_pair_is_kept(&self, expr: &Expression) -> bool {
        (self.has_relational_sibling_pairs.get() || self.view.holds_type_argument_closer())
            && self.region_pair_is_kept(expr)
    }

    /// [`Self::relational_sibling_pair_is_kept`] past its gate, out of line.
    #[cold]
    #[inline(never)]
    fn region_pair_is_kept(&self, expr: &Expression) -> bool {
        self.region_adds_pair(expr) || self.comparison_owes_region_pair(expr)
    }
}
