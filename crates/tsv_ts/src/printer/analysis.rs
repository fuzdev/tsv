// Pure AST analysis functions for TypeScript printer
//
// These functions analyze AST structures without needing Printer state.
// They determine formatting decisions like whether expressions need
// special handling, wrapping, or expansion.

use crate::ast;
use crate::ast::AstView;
use crate::printer::Printer;
use smallvec::{SmallVec, smallvec};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Skip past identifier characters (alphanumeric, `_`, `$`, non-ASCII) starting at `pos`,
/// stopping at `end`. Returns the position after the last one, or `pos` if none found.
///
/// ⚠️ Deliberately **not** the parser's lookahead class (`parser::scan`'s
/// `identifier_continues_at`), which resolves the five UTF-8 lead bytes that can begin
/// ECMAScript whitespace and so ends a name at an `<NBSP>`. This one takes every byte
/// `> 127` as part of the name, and that is sound here only because every caller uses the
/// result as the **start of a comment-gap scan** — the name's own text comes from the
/// node (`Printer::identifier_name_doc`), never from slicing to this offset. Widening or
/// narrowing a gap's start by a whitespace character can neither add nor drop a comment,
/// since whitespace ahead of a comment is inert to those scans.
///
/// A caller that wants this as a *decision* — "does the word end here?" — must ask
/// `parser::scan::is_word_at` instead; asking it here would read `[K in<NBSP>keyof T]` as
/// one identifier, which is the bug that class exists to prevent.
pub(crate) fn skip_identifier_at(bytes: &[u8], pos: usize, end: usize) -> usize {
    let mut i = pos;
    while i < end
        && (bytes[i].is_ascii_alphanumeric()
            || bytes[i] == b'_'
            || bytes[i] == b'$'
            || bytes[i] > 127)
    {
        i += 1;
    }
    i
}

/// Whether a `{ }`-delimited statement list prints no visible content.
///
/// A body containing only standalone `EmptyStatement`s (bare `;`) prints
/// nothing — Prettier's `printStatementSequence` drops them — so it's treated
/// the same as a genuinely empty body (comments attached to those statements
/// are picked up separately, by scanning the full brace range rather than the
/// statement list). Used by block-statement and namespace/module bodies to
/// decide between the empty-body and normal rendering paths.
pub(crate) fn is_effectively_empty_body(view: AstView<'_>, body: &[ast::StmtId]) -> bool {
    body.iter()
        .all(|s| matches!(&view.stmt(*s).kind, ast::StatementKind::EmptyStatement(_)))
}

/// The trailing gap of the statement at `slots[index]`, read in ONE walk over the slots
/// after it: where the next printed statement starts, and the gap's slot floor.
///
/// Both halves come from the same run of dropped standalone `EmptyStatement`s (Prettier's
/// `printStatementSequence` never prints them) between the statement and the next printed
/// one, which is why one value carries both. Each statement-list walk's printing arm (program,
/// block/namespace body, switch consequent) builds it once per statement and hands it to
/// each question it asks of that gap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StatementGap {
    /// The start of the next statement that will actually be printed, `None` when only
    /// dropped statements (or nothing) follow.
    ///
    /// It bounds the statement's trailing same-line comment scan. A comment physically
    /// trailing a dropped `;` on the statement's own line (`a();; // c`) must attach to
    /// that statement: the `;` it follows emits nothing, so bounding the scan at the `;`
    /// — rather than the next *printed* statement — would strand the comment (neither the
    /// statement's trailing scan nor the dropped `;`'s leading-comment collection claims
    /// it) and silently drop it. Callers whose behavior differs when nothing prints read
    /// the `Option` (the trailing-claim split runs only toward a printed statement — a
    /// comment hugging the body's `}` still trails).
    pub(crate) next_start: Option<u32>,
    /// The slot floor for the trailing gap: past the last dropped `EmptyStatement` between
    /// the statement and the next printed one, else the statement's own end. A comment
    /// before a dropped `;` binds inside its own slot and trails the content before it
    /// (`a(); /* c */ ; b();` — prettier reads it the same way), so the leads-next scan
    /// ([`Printer::trailing_claim_end`](super::Printer::trailing_claim_end)) must not reach
    /// back across one.
    pub(crate) floor: u32,
}

impl StatementGap {
    /// The gap after `stmt`, which is `slots[index]`, and the index of the next printed
    /// statement (`slots.len()` when none follows) — every slot strictly between the two is a
    /// dropped `;` whose own gap is this one ([`StatementGapMemo`]).
    fn walk(
        view: AstView<'_>,
        stmt: &ast::Statement,
        slots: &[ast::StmtId],
        index: usize,
    ) -> (Self, usize) {
        let mut floor = stmt.span().end;
        for (next_index, slot) in slots.iter().enumerate().skip(index + 1) {
            tsv_lang::fanout_probe::predicate();
            let next = view.stmt(*slot);
            if !matches!(&next.kind, ast::StatementKind::EmptyStatement(_)) {
                let gap = Self {
                    next_start: Some(next.span().start),
                    floor,
                };
                return (gap, next_index);
            }
            floor = next.span().end;
        }
        let gap = Self {
            next_start: None,
            floor,
        };
        (gap, slots.len())
    }

    /// [`Self::next_start`], falling back to `list_end` when nothing printed follows.
    pub(crate) fn next_start_or(self, list_end: u32) -> u32 {
        self.next_start.unwrap_or(list_end)
    }
}

/// The last run of dropped `;`s [`Printer::statement_gap`] walked: every statement in
/// `slots[from..next)` has the same gap, because each one's walk is a suffix of the first
/// one's and stops at the same printed statement `slots[next]` — so a run of `n` dropped `;`s
/// asked one by one (the switch consequent asks for every one, a block's orphan arm for each
/// that carries a comment) walks it once rather than `n` times (quadratic in the run).
///
/// Keyed by the list's address and length: a printer's statement lists are disjoint runs of
/// one store.
#[derive(Clone, Copy)]
pub(crate) struct StatementGapMemo {
    slots: *const ast::StmtId,
    len: usize,
    from: usize,
    next: usize,
    gap: StatementGap,
}

impl Printer<'_> {
    /// [`StatementGap`] of `stmt`, which is `slots[index]` — the one spelling for every
    /// statement-list walk, memoized by run ([`StatementGapMemo`]).
    pub(crate) fn statement_gap(
        &self,
        stmt: &ast::Statement,
        slots: &[ast::StmtId],
        index: usize,
    ) -> StatementGap {
        // Nearly every statement is followed by a printed one or by nothing: a one-step
        // answer, which neither reads nor records the memo.
        let floor = stmt.span().end;
        match slots.get(index + 1) {
            None => {
                return StatementGap {
                    next_start: None,
                    floor,
                };
            }
            Some(slot) => {
                let next = self.view.stmt(*slot);
                if !matches!(&next.kind, ast::StatementKind::EmptyStatement(_)) {
                    return StatementGap {
                        next_start: Some(next.span().start),
                        floor,
                    };
                }
            }
        }
        if let Some(memo) = self.statement_gap_memo.get()
            && core::ptr::eq(memo.slots, slots.as_ptr())
            && memo.len == slots.len()
            && memo.from <= index
            && index < memo.next
        {
            #[cfg(debug_assertions)]
            {
                let (walked, next) = StatementGap::walk(self.view, stmt, slots, index);
                debug_assert!(
                    next == memo.next
                        && walked.next_start == memo.gap.next_start
                        && walked.floor == memo.gap.floor,
                    "statement gap memo disagrees with the walk at slot {index}"
                );
            }
            return memo.gap;
        }
        let (gap, next) = StatementGap::walk(self.view, stmt, slots, index);
        self.statement_gap_memo.set(Some(StatementGapMemo {
            slots: slots.as_ptr(),
            len: slots.len(),
            from: index,
            next,
            gap,
        }));
        gap
    }
}

/// Check if an expression is a module path call that should use fluid assignment wrapping
/// (break after `=` if too long, keeping the call together).
///
/// Patterns:
/// - `require.resolve(stringLiteral)`
/// - `await import(stringLiteral)`
///
/// A comment beside the path, on either side of it, is a break point inside the parentheses,
/// so such a call lays out as any other (prettier's `isSimpleModuleImport` refuses it too).
/// So does one a comment ahead of the parentheses breaks: any in `require.resolve`, whose
/// member chain breaks at it (`require /* c */.resolve('x')`), and a `//` behind the `await`.
/// A block there (`await /* c */ import('x')`) adds no break point, and the call still keeps
/// together.
pub(crate) fn is_module_path_fluid_call(expr: &ast::Expression, printer: &Printer<'_>) -> bool {
    let view = printer.view;
    let source = printer.source;
    // Check for `await import(string)` — single-arg only (no options)
    if let ast::ExpressionKind::AwaitExpression(await_expr) = &expr.kind
        && let ast::ExpressionKind::ImportExpression(import_expr) =
            &view.expr(await_expr.argument).kind
        && import_expr.options.is_none()
    {
        let import_span = view.expr(await_expr.argument).span;
        return is_string_literal(view.expr(import_expr.source))
            && !printer.has_line_comments_between(expr.span.start, import_span.start)
            && !printer.has_comments_on_page_between(import_span.start, import_span.end);
    }

    let ast::ExpressionKind::CallExpression(call) = &expr.kind else {
        return false;
    };

    // Must have exactly 1 argument that is a string literal
    if call.arguments.len() != 1 || !is_string_literal(view.expr(view.expr_list(call.arguments)[0]))
    {
        return false;
    }

    // Check for `require.resolve()`
    if let ast::ExpressionKind::MemberExpression(member) = &view.expr(call.callee).kind
        && !member.computed
        && !member.optional
        && let ast::ExpressionKind::Identifier(resolve_id) = &view.expr(member.property).kind
        && resolve_id.name(source, view) == "resolve"
        && let ast::ExpressionKind::Identifier(require_id) = &view.expr(member.object).kind
        && require_id.name(source, view) == "require"
    {
        return !printer.has_comments_on_page_between(expr.span.start, expr.span.end);
    }

    false
}

/// Check if an expression is a string literal
pub(crate) fn is_string_literal(expr: &ast::Expression) -> bool {
    matches!(
        &expr.kind,
        ast::ExpressionKind::Literal(lit) if matches!(lit.value, ast::LiteralValue::String { .. })
    )
}

/// Check if a ConditionalExpression needs break-after-operator layout.
///
/// Prettier uses "break-after-operator" when the ternary's test expression
/// is binaryish (BinaryExpression or LogicalExpression). This causes the pattern:
/// ```typescript
/// const value =
///     condition === 'value'
///         ? consequent
///         : alternate;
/// ```
///
/// Prettier ref: `shouldBreakAfterOperator` (`print/assignment.js`)
#[inline]
pub(crate) fn conditional_should_break_after_op(
    printer: &Printer<'_>,
    expr: &ast::Expression,
) -> bool {
    if let ast::ExpressionKind::ConditionalExpression(cond) = &expr.kind {
        // Check if test is binaryish (BinaryExpression includes logical operators like &&, ||),
        // but exclude logical expressions with inline-able RHS (non-empty object/array).
        // Prettier ref: `shouldBreakAfterOperator` (`print/assignment.js`)
        // `isBinaryish(test) && !shouldInlineLogicalExpression(test)`
        if let ast::ExpressionKind::BinaryExpression(binary) = &printer.view.expr(cond.test).kind {
            !printer.should_inline_logical_expression(binary)
        } else {
            false
        }
    } else {
        false
    }
}

/// Check if an expression is a multiline string literal (contains line continuations).
///
/// Strings with `\<newline>` need fluid layout because:
/// 1. They span multiple lines in source
/// 2. Prettier always wraps the declaration for these
pub(crate) fn is_multiline_string_literal(expr: &ast::Expression, source: &str) -> bool {
    if let ast::ExpressionKind::Literal(lit) = &expr.kind
        && let ast::LiteralValue::String { .. } = &lit.value
    {
        let raw = lit.span.text(source);
        // Check for line continuation: backslash followed by newline
        raw.contains("\\\n") || raw.contains("\\\r")
    } else {
        false
    }
}

/// Check if a brace-delimited block was written as multiline in source
///
/// Detects newline immediately after opening brace: `{\n  ...}` vs `{ ... }`
/// Used for type literals, mapped types, and other brace-delimited constructs.
pub(crate) fn is_brace_block_multiline(source: &str, span: Span) -> bool {
    let source_text = span.text(source);
    let after_brace = source_text.strip_prefix('{').unwrap_or("");
    after_brace.starts_with('\n')
        || after_brace.starts_with("\r\n")
        || after_brace.trim_start_matches(' ').starts_with('\n')
}

/// Context for object pattern expansion decisions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PatternContext {
    /// Pattern in function parameter position
    FunctionParameter,
    /// Pattern in standalone context (variable declaration, assignment)
    Standalone,
    /// The left of a destructuring default (`{ a } = …`). Prettier's `shouldBreak`
    /// excludes an `AssignmentPattern` parent (object.js), so such a pattern never
    /// expands on nesting — `{ a: { b } = {} }` stays inline (width-based breaking
    /// still applies elsewhere).
    AssignmentDefault,
}

/// Check if an object pattern should expand (print across multiple lines).
///
/// Prettier expands object patterns when any property has a nested pattern
/// (ObjectPattern or ArrayPattern) as its value. The object EXPRESSION has no
/// counterpart — it expands on its own authored newline and on whatever its
/// contents force, never on a nesting count.
///
/// Prettier expands based on nesting depth and context:
/// - In function parameters: depth 3+ expands (e.g., {a: {b}} stays, {a: {b: {c}}} expands)
/// - In standalone contexts: depth 2+ expands (e.g., {a: {b}} expands)
pub(crate) fn object_pattern_should_expand(
    view: AstView<'_>,
    obj: &ast::ObjectPattern,
    context: PatternContext,
) -> bool {
    let depth = pattern_nesting_depth(view, obj);
    match context {
        PatternContext::FunctionParameter => depth >= 3,
        PatternContext::Standalone => depth >= 2,
        // A destructuring default's left never expands on nesting (prettier
        // excludes AssignmentPattern parents from shouldBreak).
        PatternContext::AssignmentDefault => false,
    }
}

/// Whether `properties` hold a nested pattern.
pub(crate) fn object_pattern_nests(view: AstView<'_>, obj: &ast::ObjectPattern) -> bool {
    pattern_nesting_depth(view, obj) >= 2
}

/// Calculate the maximum nesting depth of an object pattern
/// Depth 1 = simple pattern like {a}
/// Depth 2 = one level of nesting like {a: {b}}
/// Depth 3 = two levels of nesting like {a: {b: {c}}}
fn pattern_nesting_depth(view: AstView<'_>, obj: &ast::ObjectPattern) -> usize {
    let mut max_depth = 1;

    for prop in view.pat_props(obj.properties) {
        match prop {
            ast::ObjectPatternProperty::Property(p) => {
                max_depth = max_depth.max(pattern_member_depth(view, view.expr(p.value)));
            }
            ast::ObjectPatternProperty::RestElement(_) => {}
        }
    }

    max_depth
}

/// Calculate the maximum nesting depth of an array pattern
fn array_pattern_nesting_depth(view: AstView<'_>, arr: &ast::ArrayPattern) -> usize {
    let mut max_depth = 1;

    for elem in view.expr_opt_list(arr.elements).iter().flatten() {
        max_depth = max_depth.max(pattern_member_depth(view, view.expr(*elem)));
    }

    max_depth
}

/// The nesting depth `member` (an object pattern's property value or an array pattern's
/// element) gives the pattern holding it: 1 for a plain binding, one more than its own
/// depth for a nested pattern.
///
/// A member with a DEFAULT (`x: { y } = …`, `[{ y } = …]`) does NOT count its nested
/// pattern — prettier's `shouldBreak` fires only on a value that is *directly* an
/// object or array pattern and excludes an `AssignmentPattern` parent (`object.js`), so
/// `{ a: { b } = {} }` stays inline. It is depth 1, as a plain binding is.
fn pattern_member_depth(view: AstView<'_>, member: &ast::Expression) -> usize {
    match &member.kind {
        ast::ExpressionKind::ObjectPattern(obj) => 1 + pattern_nesting_depth(view, obj),
        ast::ExpressionKind::ArrayPattern(arr) => 1 + array_pattern_nesting_depth(view, arr),
        _ => 1,
    }
}

/// Check if a template literal contains newlines in its content
///
/// Matches Prettier's `templateLiteralHasNewLines` function
pub(crate) fn template_literal_has_newlines(
    view: AstView<'_>,
    template: &ast::TemplateLiteral,
) -> bool {
    view.quasis(template.quasis).iter().any(|q| q.has_newline)
}

/// Check if an expression is a template literal (or tagged template) with embedded newlines.
///
/// Combines the TemplateLiteral/TaggedTemplateExpression dispatch with the newline check.
/// Used by call_formatting, new_expression, and arrow body formatting.
///
/// Inlined at each ask: for an expression that is no template the answer is the kind test
/// alone, which a call would only wrap.
#[expect(
    clippy::inline_always,
    reason = "a kind test unless the expression is a template: a call would only wrap it"
)]
#[inline(always)]
pub(crate) fn is_multiline_template_expression(view: AstView<'_>, expr: &ast::Expression) -> bool {
    match &expr.kind {
        ast::ExpressionKind::TemplateLiteral(t) => template_literal_has_newlines(view, t),
        &ast::ExpressionKind::TaggedTemplateExpression(t) => {
            template_literal_has_newlines(view, &view.tagged_tpl(t).quasi)
        }
        _ => false,
    }
}

/// Build doc for TSEntityName (qualified names like `A.B.C`)
///
/// Needs the printer for the name-emission seam (span-identity source slices,
/// pool-text escaped names).
///
/// A qualified name nests down its `left` side, one level per `.`, and its length is
/// bounded only by `SPINE_LIMIT` — so the names are collected iteratively and the pairs
/// print into one flat concat, leftmost name first, each `.right` (with whatever its two
/// gaps hold) after the names to its left: neither this builder nor any later walk of its
/// doc spends a frame per link.
#[inline(never)]
pub(crate) fn build_entity_name_doc(printer: &Printer<'_>, name: &ast::TSEntityName) -> DocId {
    let qn = match name {
        ast::TSEntityName::Identifier(id) => return printer.identifier_name_doc(id),
        &ast::TSEntityName::QualifiedName(_, qn) => qn,
    };
    let mut spine: SmallVec<[&ast::TSQualifiedName; 8]> = SmallVec::new();
    let mut node: &ast::TSQualifiedName = printer.view.qual_name(qn);
    let base = loop {
        spine.push(node);
        match &node.left {
            &ast::TSEntityName::QualifiedName(_, left) => node = printer.view.qual_name(left),
            ast::TSEntityName::Identifier(id) => break id,
        }
    };
    // A qualified name is a dotted pair, so both gaps around the `.` are positions an
    // author can comment in (`ns /* c */.Type`, `ns./* c */ Type`). The shared printer
    // emits them; concatenating the three pieces scans neither and drops what's there.
    // One printer serves every qualified name, so this reaches type references,
    // interface heritage, and import-equals module references alike.
    let mut parts: DocBuf = smallvec![printer.identifier_name_doc(base)];
    for qn in spine.iter().rev() {
        let right = printer.identifier_name_doc(&qn.right);
        printer.push_dotted_pair_tail(&mut parts, right, qn.left.span().end, qn.right.span.start);
    }
    printer.d().concat(&parts)
}
