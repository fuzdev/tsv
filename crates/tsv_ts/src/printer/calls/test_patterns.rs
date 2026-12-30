// Test function pattern detection for TypeScript call expressions
//
// Detects test framework patterns that Prettier keeps on a single line:
// Jest, Mocha, Jasmine, Playwright, Vitest patterns

use super::super::Printer;
use super::call_paren_open;
use crate::ast::AstView;
use crate::ast::{self, IdentName};
use smallvec::SmallVec;
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;

/// Test function patterns that Prettier keeps on a single line
/// Includes: Jest, Mocha, Jasmine, Playwright, Vitest patterns
const TEST_CALL_PATTERNS: &[&str] = &[
    // Core test functions
    "it",
    "it.only",
    "it.skip",
    "describe",
    "describe.only",
    "describe.skip",
    "test",
    "test.only",
    "test.skip",
    "test.fixme", // Playwright 3.7
    "test.step",
    // Playwright describe variants
    "test.describe",
    "test.describe.only",
    "test.describe.skip",
    "test.describe.fixme", // Playwright 3.7
    "test.describe.parallel",
    "test.describe.parallel.only",
    "test.describe.serial",
    "test.describe.serial.only",
    // Focus/skip prefixes
    "skip",
    "xit",
    "xdescribe",
    "xtest",
    "fit",
    "fdescribe",
    "ftest",
];

/// Get the name channel (+ span start) of an identifier if it's a simple identifier
fn get_identifier_name(expr: &ast::Expression) -> Option<(IdentName, u32, u32)> {
    if let ast::ExpressionKind::Identifier(id) = &expr.kind {
        Some((id.ident_name(), id.span.start, id.span.end))
    } else {
        None
    }
}

/// Build the flat, break-free callee doc (e.g. `test.describe.only`) for the
/// test-call layout, straight from the span-identity member-chain parts of a simple
/// identifier or non-computed, non-optional member chain — no intermediate
/// `String`. Returns `None` for anything else (computed access, optional chains,
/// or non-identifier callees), so the caller falls back to the general callee doc.
///
/// Emitting `source_span` name + `.` doc nodes is byte-identical to the old
/// resolve-and-`join(".")` `String`: identifiers never contain `.`, and
/// the concatenated text nodes carry no break point, so the flat callee still
/// never breaks at `.skip` — at zero heap allocation. `is_test_call` accepts the same
/// callee shapes ([`callee_is_test_pattern`]: an identifier root, identifier properties,
/// no computed or optional link), so the two stay in lockstep on which callees qualify.
///
/// Each `.` goes through the shared dotted-pair printer, which emits the gaps
/// around it — the positions an author can comment in (`describe /* c */.only`,
/// `test./* c */ skip`). Joining the parts with a bare `d.text(".")` scans none of
/// them and drops what's there. It stays break-free: with no comment in a gap the
/// pair is the same three text nodes as before.
///
/// Building from parts makes this a **reassembly** (`docs/comments.md` hazard 1): the callee
/// never routes through `build_expression_doc`, so the comment glued to its first token has
/// no other printer and `/* c */ it('a', fn)` loses it. The call above cannot cover for it —
/// `prepend_owned_leading_comment` hands the claim DOWN when the left-spine child starts
/// where the call does, and that child is exactly this callee. So the claim is made here, at
/// the chain root's own span start: the callee's first printed byte, the left-edge fact
/// [`Printer::prepend_owned_leading_comment_at`] asks each caller for.
pub(super) fn build_test_callee_flat_doc(
    expr: &ast::Expression,
    printer: &Printer<'_>,
) -> Option<DocId> {
    let parts = get_member_chain_parts(printer, expr)?;
    // Parts come out leaf→root; reverse to root→leaf (`test.describe.only`), which is
    // also the AST's own association — each pair's left is everything before its dot.
    let mut iter = parts.iter().rev();
    // A single-part callee (`it`) is the bare name: the loop never runs.
    let &(name, start, mut prev_end) = iter.next()?;
    let mut doc = printer.ident_name_doc(name, start);
    for &(name, start, end) in iter {
        doc = printer.build_dotted_pair_doc(
            doc,
            printer.ident_name_doc(name, start),
            prev_end,
            start,
        );
        prev_end = end;
    }
    Some(printer.prepend_owned_leading_comment_at(expr.span().start, doc))
}

/// Get the member chain parts from an expression
/// Returns parts reversed, e.g. `["skip", "test"]` for `test.skip`.
///
/// `None` at a member a format-ignore directive freezes (`Printer::member_lookup_frozen`):
/// the parts are reassembled into a fresh doc, which would print the directive as a plain
/// comment and reformat the lookup, so the callee takes the general path, whose member
/// printer prints the frozen slice.
///
/// Out of line: its parts buffer is a large frame, and inlined into the call printer it
/// would ride every call the printer re-enters for (a curried call, `f()()`), which the
/// stack contract prices per link.
#[inline(never)]
fn get_member_chain_parts(
    printer: &Printer<'_>,
    expr: &ast::Expression,
) -> Option<SmallVec<[(IdentName, u32, u32); 8]>> {
    let view = printer.view;
    let mut parts: SmallVec<[(IdentName, u32, u32); 8]> = SmallVec::new();

    // Property names outermost first, then the base — a loop down the spine, not a
    // recursion, since a frame per link is what the stack contract prices
    let mut expr = expr;
    loop {
        match &expr.kind {
            ast::ExpressionKind::Identifier(id) => {
                parts.push((id.ident_name(), id.span.start, id.span.end));
                return Some(parts);
            }
            ast::ExpressionKind::MemberExpression(member) => {
                // Don't match computed or optional chains (a[b] or a?.b), nor a frozen member
                if member.computed || member.optional || printer.member_lookup_frozen(member) {
                    return None;
                }
                parts.push(get_identifier_name(view.expr(member.property))?);
                expr = view.expr(member.object);
            }
            _ => return None,
        }
    }
}

/// Whether the test-call FLAT layout applies to `call` — [`is_test_call`] plus the half of
/// prettier's `isTestCall` that reads comments ([`test_call_args_comment_free`]).
///
/// Both routing sites decide the flat layout this way (`calls/mod.rs`'s chain-bypass, and
/// `build_call_doc_with_wrapping`, which asks ONCE and hands the answer down to be read twice —
/// once to build the break-free callee, once to pick the layout), so they cannot disagree
/// about which calls take the flat form.
pub(super) fn test_call_flat_layout_applies(
    call: &ast::CallExpression,
    span: Span,
    printer: &Printer<'_>,
) -> bool {
    is_test_call(call, printer) && test_call_args_comment_free(call, span, printer)
}

/// Whether no argument of a test call carries a comment — the half of
/// [`test_call_flat_layout_applies`] past [`is_test_call`], and asked of a wrapper inside one
/// ([`test_wrapper_flat_layout_applies`]) by the same rule.
///
/// Prettier's `isTestCall` (`utilities/test-libraries.js`) refuses a call any of whose
/// arguments has a comment attached (`args.some((node) => hasComment(node))`), so such a call
/// lays out like any other — its arguments expand, and an author's blank line between them
/// is kept (`anyArgEmptyLine`). A comment attaches to an argument from the argument's gaps:
/// the `(`→first-argument gap, an inter-argument gap, and the last-argument→`)` gap. A few
/// comments INSIDE an argument attach to it as well:
///
/// - an arrow callback's own dangling comments ([`Printer::arrow_holds_dangling_comment`]):
///   one directly before its `=>` (`async () /* c */ => {…}`, `<T,>() /* c */ => {…}`) and
///   one in an empty parameter list (`(/* c */) => {…}`);
/// - one in a `function` callback's empty parameter list (`function (/* c */) {…}`);
/// - a wrapper's ([`angular_test_wrapper`]) ahead of its callee, in the grouping parens the
///   author wrote around it (`(/* c */ fakeAsync)(…)`), which prints ahead of the argument;
/// - one in a wrapper's empty argument list (`fakeAsync(/* c */)`).
///
/// Every other comment inside an argument — a parameter's, one between `=>` and the body, the
/// callback's block, one between a wrapper's name and its `(` (`fakeAsync /* c */ ()`) —
/// attaches to a node inside it and leaves the layout alone.
///
/// **On-page axis**: a glued block comment the argument owns is attached to it all the same,
/// so it counts. See docs/comments.md for the axes.
///
/// Out of line: every call asks [`test_call_flat_layout_applies`], and only a test call
/// gets this far, so the common answer stays a short frame.
#[inline(never)]
pub(super) fn test_call_args_comment_free(
    call: &ast::CallExpression,
    span: Span,
    printer: &Printer<'_>,
) -> bool {
    let arguments = printer.view.expr_list(call.arguments);
    let (Some(first), Some(last)) = (arguments.first(), arguments.last()) else {
        return true;
    };
    let paren_open = call_paren_open(printer, call, span);
    let last_start = printer.view.expr(*last).span().start;
    // Zero-comment fast gate: the `(`→first-argument gap and every inter-argument gap lie
    // inside `[paren_open, last_start)`, and an on-page search is monotone in its window, so
    // ONE search over it settles them all when it finds nothing. The window stops at the last argument, a test call's callback, where
    // a test file's comments overwhelmingly live; a gate spanning it would gate nothing.
    !((printer.has_comments_on_page_between(paren_open, last_start)
        && (printer
            .has_comments_on_page_between(paren_open, printer.view.expr(*first).span().start)
            || arguments.windows(2).any(|pair| {
                printer.has_comments_on_page_between(
                    printer.view.expr(pair[0]).span().end,
                    printer.view.expr(pair[1]).span().start,
                )
            })))
        || printer.has_comments_on_page_between(printer.view.expr(*last).span().end, span.end)
        || arguments.iter().any(|&argument| {
            let argument = printer.view.expr(argument);
            match &argument.kind {
                ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
                    printer.arrow_holds_dangling_comment(printer.view.arrow_fn(*arrow))
                }
                ast::ExpressionKind::FunctionExpression(function) => {
                    printer.function_empty_params_enclose_comments(printer.view.fn_expr(*function))
                }
                ast::ExpressionKind::CallExpression(wrapper) => {
                    let span = argument.span();
                    let callee_start = printer.view.expr(wrapper.callee).span().start;
                    printer.has_comments_on_page_between(span.start, callee_start)
                        || (wrapper.arguments.is_empty()
                            // From the `(` itself: with no argument to stop at,
                            // `call_paren_open` answers the callee's end
                            && printer
                                .find_char_outside_comments(
                                    call_paren_open(printer, wrapper, span),
                                    span.end,
                                    b'(',
                                )
                                .is_some_and(|open| {
                                    printer.has_comments_on_page_between(open, span.end)
                                }))
                }
                _ => false,
            }
        }))
}

/// Check if a call expression is a test function call that should stay on one line
pub(super) fn is_test_call(call: &ast::CallExpression, printer: &Printer<'_>) -> bool {
    // Optional calls (`describe?.(...)`) are never test calls — they format like
    // a normal call (wrap when long), preserving the `?.`. Mirrors prettier's
    // isTestCall guard (`utilities/test-libraries.js`: `node.optional` → false).
    if call.optional {
        return false;
    }

    match call.arguments.len() {
        // The argument's kind first, since most one-argument calls stop there.
        1 => {
            let argument = printer.view.expr(printer.view.expr_list(call.arguments)[0]);
            matches!(argument.kind, ast::ExpressionKind::CallExpression(_))
                && is_setup_call_of_wrapper(call, argument, printer)
        }
        2 | 3 => is_test_call_by_arguments(call, printer),
        _ => false,
    }
}

/// Whether `call`, of one argument, is a test framework's setup hook taking an Angular wrapper
/// (`beforeEach(waitForAsync(() => {…}))`) — a hook taking a plain callback is an ordinary call.
///
/// Out of line for the reason [`is_test_call_by_arguments`] is.
#[inline(never)]
fn is_setup_call_of_wrapper(
    call: &ast::CallExpression,
    argument: &ast::Expression,
    printer: &Printer<'_>,
) -> bool {
    angular_test_wrapper(argument, printer).is_some()
        && identifier_is_one_of(
            printer.view.expr(call.callee),
            &["beforeEach", "beforeAll", "afterEach", "afterAll"],
            printer,
        )
}

/// The call `expr` is when it is an Angular test wrapper — prettier's `isAngularTestWrapper`
/// (`utilities/test-libraries.js`), which reads the callee's name and nothing else: `inject` is
/// AngularJS 1.x's, `async`, `fakeAsync` and `waitForAsync` Angular's. An optional call is none.
pub(super) fn angular_test_wrapper<'a>(
    expr: &'a ast::Expression,
    printer: &'a Printer<'_>,
) -> Option<&'a ast::CallExpression> {
    match &expr.kind {
        ast::ExpressionKind::CallExpression(call)
            if !call.optional
                && identifier_is_one_of(
                    printer.view.expr(call.callee),
                    &["async", "inject", "fakeAsync", "waitForAsync"],
                    printer,
                ) =>
        {
            Some(call)
        }
        _ => None,
    }
}

/// Whether an Angular wrapper standing in a test or setup call takes the test-call flat layout
/// with it: its ONLY argument is a callback, and that carries no comment
/// ([`test_call_args_comment_free`]) — the wrapper arm of prettier's `isTestCall`. A wrapper it
/// refuses still makes its parent a test call, and lays out like any other call inside it.
pub(super) fn test_wrapper_flat_layout_applies(
    wrapper: &ast::CallExpression,
    span: Span,
    printer: &Printer<'_>,
) -> bool {
    matches!(
        printer.view.expr_list(wrapper.arguments),
        [argument] if matches!(
            printer.view.expr(*argument).kind,
            ast::ExpressionKind::FunctionExpression(_)
                | ast::ExpressionKind::ArrowFunctionExpression(_)
        )
    ) && test_call_args_comment_free(wrapper, span, printer)
}

/// Whether `expr` is a bare identifier spelling one of `names`, through the channel every other
/// name read uses ([`IdentName::resolve`]).
fn identifier_is_one_of(expr: &ast::Expression, names: &[&str], printer: &Printer<'_>) -> bool {
    get_identifier_name(expr).is_some_and(|(name, start, _)| {
        names.contains(&name.resolve(start, printer.source, printer.view))
    })
}

/// The rest of [`is_test_call`] for a non-optional call of two or three arguments: the
/// argument shapes, then the callee's name.
///
/// Out of line so a call site carries the tests above alone: a call they refuse costs it
/// no call.
#[inline(never)]
fn is_test_call_by_arguments(call: &ast::CallExpression, printer: &Printer<'_>) -> bool {
    let arguments = printer.view.expr_list(call.arguments);
    let arg_count = arguments.len();

    // First argument must be a string or template literal
    let first_is_string = match &printer.view.expr(arguments[0]).kind {
        ast::ExpressionKind::Literal(lit) => {
            matches!(lit.value, ast::LiteralValue::String { .. })
        }
        ast::ExpressionKind::TemplateLiteral(_) => true,
        _ => false,
    };
    if !first_is_string {
        return false;
    }

    // Third argument (if present) must be a number (timeout)
    if arg_count == 3 {
        let third_is_number = match &printer.view.expr(arguments[2]).kind {
            ast::ExpressionKind::Literal(lit) => {
                matches!(lit.value, ast::LiteralValue::Number(_))
            }
            _ => false,
        };
        if !third_is_number {
            return false;
        }
    }

    // Second argument must be the test's callback — and the two arities ask for different
    // callbacks, mirroring prettier's `isTestCall` (`utilities/test-libraries.js`). The
    // 2-argument form takes any function or arrow; the **3-argument** form additionally
    // requires a BLOCK body and at most ONE parameter (`isFunctionOrArrowExpressionWithBody`
    // + `getFunctionParameters(args[1]).length <= 1`). A function expression always has a
    // block body, so only the parameter count narrows it there.
    //
    // The narrowing is load-bearing, not decoration: without it a timeout call whose callback
    // takes two parameters, or whose arrow returns an expression, takes the flat layout and
    // runs past print width in a position where prettier breaks every argument out and holds
    // 100 — tsv over-width exactly where prettier is not. Pinned by
    // `tests/fixtures/typescript/expressions/calls/test_functions_timeout`.
    let callback_ok = match printer.view.expr(arguments[1]).kind {
        ast::ExpressionKind::FunctionExpression(func) => {
            arg_count == 2 || printer.view.fn_expr(func).params.len() <= 1
        }
        ast::ExpressionKind::ArrowFunctionExpression(arrow) => {
            let arrow = printer.view.arrow_fn(arrow);
            arg_count == 2 || (!arrow.body.is_expression() && arrow.params.len() <= 1)
        }
        // An Angular wrapper stands in for the callback at either arity, whatever it holds.
        ast::ExpressionKind::CallExpression(_) => {
            angular_test_wrapper(printer.view.expr(arguments[1]), printer).is_some()
        }
        _ => false,
    };
    if !callback_ok {
        return false;
    }

    callee_is_test_pattern(printer.view, printer.view.expr(call.callee), printer.source)
}

/// Whether `callee` is a simple identifier or a non-computed, non-optional member chain of
/// identifiers whose resolved names spell one of [`TEST_CALL_PATTERNS`].
///
/// Walks the chain leaf→root into a fixed array — no pattern is deeper than
/// [`TEST_PATTERN_MAX_DEPTH`], so a deeper chain is refused the moment it outgrows it — and
/// resolves each name through [`IdentName::resolve`], the channel every other name read uses
/// (an escaped `te\u0073t` is `test`). The same callees qualify as for the flat callee doc
/// ([`build_test_callee_flat_doc`], over [`get_member_chain_parts`]): an identifier root and
/// identifier properties only.
///
/// Out of line, and reached by a tail call: the walk keeps a name array and reads names
/// through calls, so inlined it would have [`is_test_call_by_arguments`] save registers
/// ahead of its argument tests, for the calls those tests refuse as well.
#[inline(never)]
fn callee_is_test_pattern(view: AstView<'_>, callee: &ast::Expression, source: &str) -> bool {
    let mut names = [""; TEST_PATTERN_MAX_DEPTH];
    let mut depth = 0;
    let mut expr = callee;
    loop {
        let (id, object) = match &expr.kind {
            ast::ExpressionKind::Identifier(id) => (id, None),
            ast::ExpressionKind::MemberExpression(member) => {
                if member.computed || member.optional {
                    return false;
                }
                let ast::ExpressionKind::Identifier(property) = &view.expr(member.property).kind
                else {
                    return false;
                };
                (property, Some(member.object))
            }
            _ => return false,
        };
        let Some(slot) = names.get_mut(depth) else {
            return false;
        };
        *slot = id.ident_name().resolve(id.span.start, source, view);
        depth += 1;
        match object {
            Some(object) => expr = view.expr(object),
            None => break,
        }
    }
    let names = &mut names[..depth];
    names.reverse();
    is_test_pattern(names)
}

/// The most segments any [`TEST_CALL_PATTERNS`] entry has (`test.describe.parallel.only`).
const TEST_PATTERN_MAX_DEPTH: usize = max_pattern_segments(TEST_CALL_PATTERNS);

/// The most `.`-separated segments any of `patterns` has.
const fn max_pattern_segments(patterns: &[&str]) -> usize {
    let mut max = 0;
    let mut i = 0;
    while i < patterns.len() {
        let bytes = patterns[i].as_bytes();
        let mut segments = 1;
        let mut j = 0;
        while j < bytes.len() {
            if bytes[j] == b'.' {
                segments += 1;
            }
            j += 1;
        }
        if segments > max {
            max = segments;
        }
        i += 1;
    }
    max
}

/// Whether the root→leaf names `names` spell one of [`TEST_CALL_PATTERNS`] — the list written
/// as a match, root name first, so a callee is told apart without comparing it against each
/// entry in turn. Pinned to the list by this module's tests.
fn is_test_pattern(names: &[&str]) -> bool {
    matches!(
        names,
        ["it"
            | "describe"
            | "test"
            | "skip"
            | "xit"
            | "xdescribe"
            | "xtest"
            | "fit"
            | "fdescribe"
            | "ftest"]
            | ["it" | "describe", "only" | "skip"]
            | ["test", "only" | "skip" | "fixme" | "step" | "describe"]
            | [
                "test",
                "describe",
                "only" | "skip" | "fixme" | "parallel" | "serial"
            ]
            | ["test", "describe", "parallel" | "serial", "only"]
    )
}

#[cfg(test)]
mod tests {
    use super::{TEST_CALL_PATTERNS, TEST_PATTERN_MAX_DEPTH, is_test_pattern};

    /// Every name sequence up to one segment past the deepest pattern, over the patterns'
    /// own segments plus near misses, agrees with a plain membership test of the list.
    #[test]
    fn is_test_pattern_matches_the_pattern_list() {
        let mut alphabet: Vec<&str> = TEST_CALL_PATTERNS
            .iter()
            .flat_map(|pattern| pattern.split('.'))
            .collect();
        alphabet.extend(["Test", "a"]);
        alphabet.sort_unstable();
        alphabet.dedup();
        let in_list = |names: &[&str]| {
            TEST_CALL_PATTERNS
                .iter()
                .any(|pattern| pattern.split('.').eq(names.iter().copied()))
        };
        let mut matched = 0;
        let mut frontier: Vec<Vec<&str>> = vec![Vec::new()];
        for _ in 0..TEST_PATTERN_MAX_DEPTH {
            let mut next = Vec::new();
            for names in &frontier {
                for &segment in &alphabet {
                    let mut longer = names.clone();
                    longer.push(segment);
                    let expected = in_list(&longer);
                    assert_eq!(is_test_pattern(&longer), expected, "{}", longer.join("."));
                    matched += usize::from(expected);
                    next.push(longer);
                }
            }
            frontier = next;
        }
        assert_eq!(matched, TEST_CALL_PATTERNS.len());
        // One segment past any pattern is never a test callee.
        for pattern in TEST_CALL_PATTERNS {
            for &segment in &alphabet {
                let mut longer: Vec<&str> = pattern.split('.').collect();
                longer.push(segment);
                assert_eq!(
                    is_test_pattern(&longer),
                    in_list(&longer),
                    "{}",
                    longer.join(".")
                );
            }
        }
        assert_eq!(
            TEST_CALL_PATTERNS
                .iter()
                .map(|pattern| pattern.split('.').count())
                .max(),
            Some(TEST_PATTERN_MAX_DEPTH)
        );
    }
}
