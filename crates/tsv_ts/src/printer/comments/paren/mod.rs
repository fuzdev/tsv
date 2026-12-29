// Stripped-grouping-paren comment handling.
//
// When the parser strips redundant grouping parens, comments that lived inside
// them are orphaned in the source. These helpers preserve such comments in the
// user's position — trailing the expression, promoted before `=` / an operator,
// re-added with the parens when stripping would relocate them, or prepended at a
// chain base.
//
// ## Module Organization
//
// - `mod.rs` - the shared types and the free left-spine and shell-boundary helpers
// - `left_spine.rs` - left-spine hoisting, the spine walk, and the claims over it
// - `interior.rs` - paren-interior comment runs: paren-leading values, list elements, deferred runs
// - `shells.rs` - shell docs: collapsed closes, the ASI operand shell, expanded shells, required and owned pairs
// - `value_shells.rs` - value shells: shell tails, for-clause shells, value-position parens
// - `removed.rs` - removed-pair comments: kept-pair reprints, operator promotion, removed-paren prepends

mod interior;
mod left_spine;
mod removed;
mod shells;
mod value_shells;

use super::Printer;
use crate::ast;
use crate::ast::AstView;
use crate::printer::ParenContext;
use crate::printer::chain::{chain_mid_chain_paren_gaps, child_stops_optional_chain};
use crate::printer::class_expr_has_decorators;
use crate::printer::expressions::conditional::ternary_test_needs_parens;
use crate::printer::expressions::operators::SeqLeadingEdge;
use crate::printer::needs_parens::{is_numeric_literal, needs_parens};
use smallvec::SmallVec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::{TriviaProfile, skip_trivia};

/// What follows a stripped grouping shell, and so whether a trailing block comment has a
/// statement terminator to defer past.
///
/// The distinction cannot be read off the source at the shell: both spellings put a `;`
/// there, and only the POSITION knows whether it TERMINATES a statement or SEPARATES a
/// clause. Reading the byte alone sent a `for` header's init comment past the header's
/// own separator, out of the declarator that owned it.
///
/// Two positions name the tail outright — the header's own declarator and sequence-operand
/// builders ([`Printer::build_for_init_value_doc`]) — and every other value shell asks
/// [`Printer::shell_closes_for_clause`], whose answer is a fact about the shell's own
/// BOUNDARY rather than about the value's kind or the frame it was reached through.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShellTail {
    /// A statement value position — a declarator initializer, an assignment RHS, a
    /// `return` / `throw` argument, `export default`. A following `;` ends the statement,
    /// so a trailing block defers past it (see [`Printer::build_expression_doc_with_paren_comments`]).
    StatementTerminator,
    /// A `for` header CLAUSE's own value: the init declarator, and every value whose shell
    /// closes where the clause does ([`Printer::shell_closes_for_clause`]). A following `;`
    /// separates clauses, so nothing defers.
    ForClauseSeparator,
    /// The last operand of a clause that is a sequence: [`Self::ForClauseSeparator`], plus
    /// the pair a comma-list region prints around the operand
    /// ([`Printer::relational_sibling_pair_is_kept`]), which every other value asks at its
    /// own position. It is no `position_parens` pair: a block the author wrote before its
    /// `)` prints behind it, as at every other list element.
    ForClauseOperand,
}

/// Which leading runs [`Printer::leading_run_reparses_owned`] may call owned on the reparse:
/// a lone glued block of either line count (a REQUIRED pair, whose shell prints the block
/// glued to the operand whatever its lines), or only a single-line one (the ASI operand
/// shell, which an owned multi-line block keeps).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ReparsedRun {
    SingleLine,
    AnyLines,
}

/// How [`Printer::build_paren_leading_value_doc`] splits a `(`→value gap: the run the
/// `(` line keeps, the value with the rest of the run prepended, and whether the caller
/// must open its parens.
///
/// A struct rather than a tuple because the three travel together to two callers (the
/// dynamic-import EXPRESSION and the TS import TYPE) and two of them are trivially
/// swappable at a call site.
pub(crate) struct ParenLeadingValue {
    /// Emitted by the caller directly after its `(`, before any break. Empty unless a
    /// comment the author left on the `(` line was pulled onto it.
    pub paren_line: DocBuf,
    /// `value_doc` with the leading run that does *not* ride the `(` line prepended.
    pub value: DocId,
    /// Whether the gap ends a line unconditionally.
    pub forces_break: bool,
}

/// Whether a REQUIRED paren pair around `expr` — at a call callee or a tagged
/// template's tag — keeps a leading run INSIDE it.
///
/// A function or arrow is the one operand kind prettier prints the comments inside
/// those parens for (`isIifeCalleeOrTaggedTemplateExpressionTag` feeding its
/// `printCommentsForFunction`, `src/language-js/print/index.js`); every other
/// required pair at those positions — a ternary, a sequence, a cast, a class
/// expression, a `new` callee (whose parent is not a call at all) — takes the run
/// out in front, and tsv matches. Read by the three positions that print such a
/// pair: the bare callee, the tag, and the chain's IIFE base.
/// The expression's left-side child — prettier's `getLeftSide` over the node kinds its
/// `hasNakedLeftSide` names: the one node whose first token is also this node's first token
/// (`a.b`'s `a`, `a ? b : c`'s `a`, `a + b`'s `a`, `(a, b)`'s `a`, `f()`'s `f`, `` t`x` ``'s
/// `t`, `a = b`'s `a`, `a!`'s `a`). `None` for a leaf, and for every node whose left side
/// is not naked.
///
/// The gap between a node's own start and its left child's holds only the grouping `(`s
/// the parser stripped from that child — and any comment inside them
/// (`(⏎// c⏎a as any).b` opens the member at the `(`, the `as` at `a`). The structural
/// half of [`Printer::hoisted_left_side_child`], which is what every walk asks: whether
/// the printer HOISTS such a run ahead of the node is a fact about the pair, not the
/// kind, and lives there.
///
/// Prettier's walk also descends a cast's and a postfix update's operand
/// (`isBinaryCastExpression`, `UpdateExpression && !prefix`); this one does not, on
/// purpose. Those two positions answer a shell whose leading gap holds a comment
/// themselves ([`Printer::build_asi_operand_shell_doc`] — RETAINED, the cataloged "a
/// leading comment alone still keeps the shell that holds it", or printed inline ahead of
/// the operand, [`AsiOperandShell::Bare`]) and never hoist it, so the hoisting walk takes
/// their operand only where it prints first and bare — a question about the printed form,
/// answered by `Printer::bare_cast_operand`, not by this structural table.
fn left_side_child<'e>(
    view: AstView<'e>,
    expr: &'e ast::Expression,
) -> Option<&'e ast::Expression> {
    use ast::ExpressionKind;
    Some(match &expr.kind {
        ExpressionKind::CallExpression(call) => view.expr(call.callee),
        ExpressionKind::MemberExpression(member) => view.expr(member.object),
        ExpressionKind::TSNonNullExpression(non_null) => view.expr(non_null.expression),
        &ExpressionKind::TaggedTemplateExpression(tagged) => view.expr(view.tagged_tpl(tagged).tag),
        ExpressionKind::ConditionalExpression(cond) => view.expr(cond.test),
        ExpressionKind::BinaryExpression(binary) => view.expr(binary.left),
        ExpressionKind::AssignmentExpression(assign) => view.expr(assign.left),
        ExpressionKind::SequenceExpression(seq) => {
            view.expr(*view.expr_list(seq.expressions).first()?)
        }
        _ => return None,
    })
}

/// Whether the [`left_side_child`] `child` of `expr` PRINTS inside a paren pair — the
/// position half of the left-spine walk, where [`left_side_child`] is the structural half.
///
/// One table, because "which paren context does a naked left side sit in?" has one answer
/// per parent kind and two askers with opposite needs:
/// [`Printer::left_shell_paren_is_emitted`] adds a source-shell precondition and reads it as
/// "is the erased shell RE-EMITTED", while the printed-spine walk
/// ([`printed_left_spine_step`]) reads it bare, as "does the printed form open on a `(`",
/// and so must see a pair the printer SYNTHESIZES too. Split
/// into two matches, the two would answer one position two ways the first time a builder's
/// context moved.
///
/// Each arm is the context the corresponding builder passes for that child — a member's
/// object is a [`ParenContext::ChainBase`], a call's callee a [`ParenContext::Callee`], and
/// so on — except the ternary test, whose pair is its own printer's question
/// ([`ternary_test_needs_parens`], shared by the inline, line-comment and frozen layouts).
/// A sequence answers `false`: its operands ride the sequence's OWN envelope, so an operand
/// never prints a pair of its own — the sequence's envelope is the CALLER's to notice.
fn left_side_child_is_parenthesized(
    view: AstView<'_>,
    expr: &ast::Expression,
    child: &ast::Expression,
    in_for_init: bool,
) -> bool {
    use ast::ExpressionKind;
    let ctx = match &expr.kind {
        ExpressionKind::MemberExpression(_) => ParenContext::ChainBase,
        ExpressionKind::CallExpression(call) => ParenContext::callee_of(call),
        ExpressionKind::TaggedTemplateExpression(_) => ParenContext::TaggedTemplateTag,
        ExpressionKind::TSNonNullExpression(_) => ParenContext::NonNull,
        ExpressionKind::AssignmentExpression(assign) => ParenContext::AssignmentTarget {
            operator: assign.operator,
        },
        ExpressionKind::BinaryExpression(binary) => ParenContext::BinaryLeft {
            parent_op: binary.operator,
        },
        ExpressionKind::ConditionalExpression(_) => return ternary_test_needs_parens(child),
        _ => return false,
    };
    needs_parens(view, child, ctx, in_for_init)
}

/// The regex literal `expr` PRINTS FIRST, at a position that adds no pair of its own — the
/// start of the literal whose opening `/` is the expression's first printed byte, or `None`
/// when a pair the printer keeps (or any other token) comes first.
///
/// The walk descends the left spine as it will be PRINTED ([`printed_leftmost`]) and stops
/// at the first pair that stands. So `(/a/).test(s)` and `(/a/) ? b : c` reach
/// the literal — the author's pair is not printed — while `(/a/ + b).c` stops at the
/// member object's pair.
///
/// An embedder asks it where its own syntax gives a leading `/` another meaning: a Svelte
/// `{…}` tag in text position reads `{/` as a block close, so `{/a/.test(s)}` does not parse.
pub(crate) fn leading_regex_start(view: AstView<'_>, expr: &ast::Expression) -> Option<u32> {
    printed_leftmost(view, expr, |node| {
        matches!(node.kind, ast::ExpressionKind::RegexLiteral(_))
    })
    .map(|regex| regex.span().start)
}

/// The decorated class expression `expr` PRINTS FIRST, at a position that adds no pair of
/// its own — `None` when a pair the printer prints (or any other token) comes first.
///
/// [`leading_regex_start`]'s walk ([`printed_leftmost`]), stopping at the first pair that
/// stands: `@dec class {}.x` and `@dec class {} % 2` reach the class, while
/// `(@dec class {} + 1).x` stops at the member object's pair, `@dec class {} / 2` at the
/// dividend's and `(@dec class {}, 1)` at the sequence's envelope. The question a `yield`
/// operand asks of an authored pair around its leftmost class
/// ([`Printer::yield_operand_class_pair_target`]): a pair the operand prints anyway ahead of
/// the `@` already guards it, so the class takes none of its own there.
pub(in crate::printer) fn leading_decorated_class<'e>(
    view: AstView<'e>,
    expr: &'e ast::Expression,
) -> Option<&'e ast::Expression> {
    printed_leftmost(view, expr, |node| {
        matches!(node.kind, ast::ExpressionKind::ClassExpression(class)
            if class_expr_has_decorators(view, view.class_expr(class)))
    })
}

/// Whether a decorated class heads `expr`'s printed left spine, through any pair printed on
/// the way ([`leading_decorated_class`] stops at the first one): a `(` printed ahead of the
/// whole of `expr` would then stand before the `@` or before a pair holding it.
pub(in crate::printer) fn left_spine_holds_decorated_class(
    view: AstView<'_>,
    expr: &ast::Expression,
) -> bool {
    let mut node = expr;
    loop {
        if let ast::ExpressionKind::ClassExpression(class) = node.kind
            && class_expr_has_decorators(view, view.class_expr(class))
        {
            return true;
        }
        if let ast::ExpressionKind::SequenceExpression(_) = node.kind {
            return false;
        }
        // `in_for_init` feeds only the step's pair answer, which this walk reads through, so
        // `false` cannot change the child it reaches.
        let Some((child, _)) = printed_left_spine_step(view, node, false) else {
            return false;
        };
        node = child;
    }
}

/// The first node `hit` answers for down `expr`'s left spine as it will be PRINTED
/// ([`printed_left_spine_step`]), `expr` at a position that adds no pair of its own — `None`
/// when a pair the printer prints (or any other token) comes first.
fn printed_leftmost<'e>(
    view: AstView<'e>,
    expr: &'e ast::Expression,
    hit: impl Fn(&ast::Expression) -> bool,
) -> Option<&'e ast::Expression> {
    let mut node = expr;
    loop {
        if hit(node) {
            return Some(node);
        }
        // A sequence at a value position prints its own envelope (`build_sequence_doc`'s
        // default layout), so its `(` comes first.
        if let ast::ExpressionKind::SequenceExpression(_) = node.kind {
            return None;
        }
        let (child, parenthesized) = printed_left_spine_step(view, node, false)?;
        if parenthesized {
            return None;
        }
        node = child;
    }
}

/// One step down `node`'s left spine as it will be PRINTED: the child whose printed form
/// opens `node`'s own, and whether that child prints inside a paren pair there — the
/// builder's own pair question for it ([`left_side_child_is_parenthesized`]; for a cast, an
/// instantiation and a postfix update, whose left side [`left_side_child`] leaves out, the
/// context their builders pass). `None` where `node` prints a token of its own first, or
/// has no children. A pair printed around a head past the child is answered for with that
/// head ([`chain_head_in_own_pair`]).
///
/// An instantiation is asked as if its operand's pair were not the author's: a pair it
/// keeps anyway only makes an asker's own wrap redundant, never wrong.
///
/// The walk every "what does this expression print FIRST" question makes —
/// [`printed_leftmost`], and the walks behind a region's close
/// (`needs_parens`'s `clarity_pairs_behind_region_close`).
pub(in crate::printer) fn printed_left_spine_step<'e>(
    view: AstView<'e>,
    node: &'e ast::Expression,
    in_for_init: bool,
) -> Option<(&'e ast::Expression, bool)> {
    use ast::ExpressionKind;
    if let Some(head) = chain_head_in_own_pair(view, node) {
        return Some((head, true));
    }
    Some(match &node.kind {
        ExpressionKind::TSAsExpression(cast) => (
            view.expr(cast.expression),
            needs_parens(
                view,
                view.expr(cast.expression),
                ParenContext::TypeAssertion,
                in_for_init,
            ),
        ),
        ExpressionKind::TSSatisfiesExpression(cast) => (
            view.expr(cast.expression),
            needs_parens(
                view,
                view.expr(cast.expression),
                ParenContext::TypeAssertion,
                in_for_init,
            ),
        ),
        ExpressionKind::TSInstantiationExpression(inst) => (
            view.expr(inst.expression),
            needs_parens(
                view,
                view.expr(inst.expression),
                ParenContext::InstantiationExpression { source_pair: false },
                in_for_init,
            ),
        ),
        ExpressionKind::UpdateExpression(update) if !update.prefix => (
            view.expr(update.argument),
            needs_parens(
                view,
                view.expr(update.argument),
                ParenContext::UpdateArgument { postfix: true },
                in_for_init,
            ),
        ),
        _ => {
            let child = left_side_child(view, node)?;
            (
                child,
                left_side_child_is_parenthesized(view, node, child, in_for_init),
            )
        }
    })
}

/// The head `node` opens on in a pair its position alone does not tell
/// ([`left_side_child_is_parenthesized`]), a `!` or more between the two or none:
///
/// - an optional chain an authored pair ends, whatever `node` puts behind it (`(a?.b).c`,
///   `(a?.b)()`, `(a?.b)!.c`, `(a?.b)<T>`) but an optional link, which the chain runs on into;
/// - a number a `!` follows ahead of a member or a call, the base of that chain (`(1)!.d`),
///   whether or not a comma-list region leaves the pair out
///   (`Printer::withheld_clarity_pair_targets`).
fn chain_head_in_own_pair<'e>(
    view: AstView<'e>,
    node: &'e ast::Expression,
) -> Option<&'e ast::Expression> {
    use ast::ExpressionKind;
    let (child, optional, is_link) = match &node.kind {
        ExpressionKind::MemberExpression(member) => (member.object, member.optional, true),
        ExpressionKind::CallExpression(call) => (call.callee, call.optional, true),
        &ExpressionKind::TaggedTemplateExpression(tagged) => {
            (view.tagged_tpl(tagged).tag, false, false)
        }
        ExpressionKind::TSInstantiationExpression(inst) => (inst.expression, false, false),
        _ => return None,
    };
    let mut head = view.expr(child);
    if child_stops_optional_chain(view, node.span().start, optional, head) {
        return Some(head);
    }
    let mut behind_non_null = false;
    while let ExpressionKind::TSNonNullExpression(non_null) = &head.kind {
        let operand = view.expr(non_null.expression);
        if non_null.seals_optional_chain(view, head.span()) {
            return Some(operand);
        }
        head = operand;
        behind_non_null = true;
    }
    (is_link && behind_non_null && is_numeric_literal(head)).then_some(head)
}

/// Where a `SequenceExpression`'s OPERANDS stop — its last operand's end, which its span
/// overshoots by the grouping shell the parser erased from that operand.
///
/// The trailing-side twin of the FIRST OPERAND's start, which the same emitters already
/// take for the leading edge: both edges lie inside the sequence's own span, so no
/// enclosing gap can see them and whoever prints the operands owes them.
///
/// ⚠️ **Not [`crate::ast::Expression::printed_end`], and the two are not
/// interchangeable.** That one answers the same shape of question — where does this node's
/// doc stop printing — over a DISJOINT node set (an `AssignmentPattern`, whose span
/// swallows the shell erased from its VALUE) and for a different consumer: it is the anchor
/// every list element's trailing-comment seam takes, so widening it with this case would
/// move that anchor at every one of them. The rule for choosing: ask `printed_end` where the
/// question is "how far did this ELEMENT print?" and this where it is "where do the OPERANDS
/// of a sequence end?". The value shell's trailing gap
/// ([`Printer::shell_trailing_gap_start`]) asks the deeper question instead — where the
/// operands' printed content ends ([`Printer::sequence_printed_end`]) — since a comment in a
/// shell down the last operand's right spine is the pair's to keep inside too.
///
/// Not widening `printed_end` has its own cost, paid at the list families: an array element,
/// an object value or a call argument whose value is a sequence has no emitter for the shell
/// erased from its LAST operand, so the comment written there floats out of the pair
/// (`[(x, (y /* t */))]` → `[(x, y) /* t */]`).
fn shell_content_end(view: AstView<'_>, expr: &ast::Expression) -> u32 {
    match &expr.kind {
        ast::ExpressionKind::SequenceExpression(seq) => view
            .expr_list(seq.expressions)
            .last()
            .map_or_else(|| expr.span().end, |last| view.expr(*last).span().end),
        _ => expr.span().end,
    }
}

pub(crate) fn paren_pair_keeps_leading_run(expr: &ast::Expression) -> bool {
    matches!(
        expr.kind,
        ast::ExpressionKind::ArrowFunctionExpression(_)
            | ast::ExpressionKind::FunctionExpression(_)
    )
}

/// The index of the next byte in `source` that is neither whitespace nor a comment, at
/// or after `start` and before `end`; `None` when the range holds nothing else.
///
/// The "what actually comes next in the source?" step every shell question asks. A
/// comment occupies bytes even where nothing emits it, so a walk that stepped over
/// whitespace alone would stop on the `/` and answer about the wrong token.
///
/// A string or template literal is a TOKEN, not trivia: the walk stops on its opening
/// quote. Stepping over it answers about whatever follows the literal instead — a tag's
/// own template read as nothing, so the `)` of an enclosing call's argument list after
/// `` f<T><U>(x)`t` `` passed for a pair the author wrote around the tag
/// ([`paren_shell_close_after`]) — and a run of literals is walked again for every
/// operand that ends ahead of it.
///
/// A free function over the source because the chain LINEARIZER asks it too, before any
/// `Printer` method is reached — [`paren_shell_close_after`].
pub(crate) fn next_significant_byte(source: &str, start: u32, end: u32) -> Option<usize> {
    let bytes = source.as_bytes();
    let end = end as usize;
    let mut i = start as usize;
    while i < end {
        if let Some(next) = skip_trivia(bytes, i, end, TriviaProfile::COMMENTS) {
            i = next;
        } else if let Some(ws) = js_whitespace_at(source, i) {
            i += ws;
        } else {
            return Some(i);
        }
    }
    None
}

/// The byte length of the JavaScript whitespace code point at `i` — the lexer's class
/// ([`tsv_lang::is_js_whitespace`]: a no-break space, a byte-order mark, a line or paragraph
/// separator step over like a space) — or `None` where `i` holds anything else. `i` sits on
/// a char boundary.
pub(crate) fn js_whitespace_at(source: &str, i: usize) -> Option<usize> {
    let byte = *source.as_bytes().get(i)?;
    if byte < 0x80 {
        return tsv_lang::is_js_whitespace(char::from(byte)).then_some(1);
    }
    let c = source.get(i..)?.chars().next()?;
    tsv_lang::is_js_whitespace(c).then(|| c.len_utf8())
}

/// The index just past the `)` that closes a REQUIRED pair around an operand ending at
/// `operand_end`, when the author wrote that pair — `None` when the next thing in the
/// source is something else (a `(` of an argument list, a `` ` ``, a `.`), which means
/// the pair this position prints is tsv's own and the source has no trailing gap inside
/// it.
///
/// The distinction is load-bearing: `(fn /* t */)()` writes the pair around the callee
/// and the comment is INSIDE it, while `(/* t */ fn())` writes it around the whole call
/// and the comment belongs to the call, not to a pair the callee prints.
pub(crate) fn paren_shell_close_after(source: &str, operand_end: u32) -> Option<u32> {
    let bytes = source.as_bytes();
    let pos = next_significant_byte(source, operand_end, bytes.len() as u32)?;
    (bytes[pos] == b')').then_some(pos as u32 + 1)
}

/// Whether the left-spine shell region opening at `start` holds no comment, read off the
/// source bytes rather than the spine: the region runs to the leftmost leaf and holds
/// nothing but stripped grouping `(`s, whitespace and the comments among them, so past the
/// whitespace and `(`s at `start` the first other byte is a comment's `/` or the leaf's own.
/// `false` at a `/` (a comment, or a regex leaf) and at a non-ASCII byte (whitespace this
/// step does not read), so `true` is exact and `false` only sends the asker to its walk.
///
/// The zero-comment gate ahead of every left-spine walk that asks about a shell's comments
/// ([`Printer::left_spine_shell_has_own_line_comment`], [`Printer::left_spine_run_claim`]),
/// and ahead of the leading-edge reads of a built doc at a restricted production and at
/// `export default` (`DocArena::leading_comment_break`): almost every expression opens on
/// its leaf, so the walk is skipped after one byte. A SOURCE reading on purpose — a comment
/// the leaf owns is invisible to the gaps' emit axis and still prints ahead of it.
pub(crate) fn left_spine_shell_is_comment_free(source: &str, start: u32) -> bool {
    let bytes = source.as_bytes();
    let mut i = start as usize;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b'(' | b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C => i += 1,
            _ => return byte != b'/' && byte.is_ascii(),
        }
    }
    true
}

/// Whether `expr`'s left spine has no stripped shell at all: its first byte is not a `(`,
/// so every node down the spine starts where `expr` does and the leaf is the first thing
/// printed. Exact — a span opens on a token — so the structural left-spine walks skip
/// themselves on it ([`Printer::left_spine_printed_start`],
/// [`Printer::build_value_with_left_spine_owned_comment`]).
pub(crate) fn left_spine_has_no_shell(source: &str, expr: &ast::Expression) -> bool {
    source.as_bytes().get(expr.span().start as usize) != Some(&b'(')
}

/// A left-spine shell region one expression CLAIMS for every node below it — the claim
/// [`Printer::left_spine_run_claim`] makes and [`Printer::with_left_spine_claim`] arms.
///
/// `claimer` is the span of the node whose hoist site prints the whole region's run;
/// `region` runs from that node's start to the start of the leaf its hoisted left spine
/// reaches, and holds nothing but stripped grouping `(`s and the comments among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeftSpineClaim {
    pub(crate) claimer: Span,
    pub(crate) region: Span,
}

/// The steps down an expression's left spine whose shell runs the printer HOISTS
/// ([`Printer::hoisted_left_spine`]): each a `(node, child)` pair of
/// [`Printer::hoisted_left_side_child`], ending where that does — or at a step whose shell
/// the chain the walk is inside prints MID-CHAIN ([`LeftSpineStep::mid_chain`]), since no
/// run is hoisted out of such a shell: its comment prints after the chain's first link
/// (`(/*c*/ (a).b).m()` prints `a /*c*/.b.m()`).
pub(crate) struct HoistedLeftSpine<'p, 'a, 'e>(Option<LeftSpineSteps<'p, 'a, 'e>>);

impl<'a: 'e, 'e> Iterator for HoistedLeftSpine<'_, 'a, 'e> {
    type Item = (&'e ast::Expression, &'e ast::Expression);

    fn next(&mut self) -> Option<Self::Item> {
        let step = self.0.as_mut()?.next();
        match step {
            Some(step) if !step.mid_chain => Some((step.node, step.child)),
            _ => {
                self.0 = None;
                None
            }
        }
    }
}

/// One step of [`LeftSpineSteps`]: `node`, its [`Printer::hoisted_left_side_child`], and
/// whether the chain the step sits in prints the shell between them MID-CHAIN
/// ([`chain_mid_chain_paren_gaps`], the linearizer's own answer) rather than hoisting
/// its run ahead of the chain's head.
#[derive(Clone, Copy)]
pub(crate) struct LeftSpineStep<'e> {
    pub(crate) node: &'e ast::Expression,
    pub(crate) child: &'e ast::Expression,
    pub(crate) mid_chain: bool,
}

/// Every step down an expression's left spine through [`Printer::hoisted_left_side_child`],
/// each flagged with whether its shell prints mid-chain ([`LeftSpineStep`]) — the walk
/// [`HoistedLeftSpine`] ends at the first such step, and the readers that ask what the
/// chain's HEAD prints step over it ([`Printer::left_spine_steps`]).
///
/// A chain is linearized at most once per run of member / call steps, rooted at the first
/// of the run (a non-chain step, a non-null link included, ends the run), and only when a
/// step inside it has a comment in its shell to ask about.
pub(crate) struct LeftSpineSteps<'p, 'a, 'e> {
    printer: &'p Printer<'a>,
    node: Option<&'e ast::Expression>,
    chain_root: Option<&'e ast::Expression>,
    mid_chain_gaps: Option<SmallVec<[(u32, u32); 2]>>,
}

impl<'a: 'e, 'e> Iterator for LeftSpineSteps<'_, 'a, 'e> {
    type Item = LeftSpineStep<'e>;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.node.take()?;
        let child = self.printer.hoisted_left_side_child(node)?;
        let mut mid_chain = false;
        if matches!(
            node.kind,
            ast::ExpressionKind::MemberExpression(_) | ast::ExpressionKind::CallExpression(_)
        ) {
            let root = *self.chain_root.get_or_insert(node);
            let (shell_start, child_start) = (node.span().start, child.span().start);
            mid_chain = shell_start < child_start
                && self
                    .printer
                    .comments_in_source_between(shell_start, child_start)
                    .next()
                    .is_some()
                && self
                    .mid_chain_gaps
                    .get_or_insert_with(|| {
                        chain_mid_chain_paren_gaps(root, self.printer.linearize_input())
                    })
                    .contains(&(shell_start, child_start));
        } else if !(self.chain_root.is_some()
            && matches!(node.kind, ast::ExpressionKind::TSNonNullExpression(_)))
        {
            // A `!` under a member or call is a link of the same chain (the linearizer
            // takes it as a `ChainNode::NonNull`), so the links below it are still read
            // against that chain's root: re-rooting at the next member linearized a
            // sub-chain without the calls above the `!`, whose scope decides what the
            // chain prints mid-chain (`(((// c⏎a[x])?.r!?.u() < p))[x]`).
            self.chain_root = None;
            self.mid_chain_gaps = None;
        }
        self.node = Some(child);
        Some(LeftSpineStep {
            node,
            child,
            mid_chain,
        })
    }
}

/// Which of [`AsiOperandShell`]'s answers [`Printer::asi_operand_shell_plan`] decides on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum AsiShellKind {
    /// No shell, and no run in its leading gap to place.
    Bare,
    /// No shell: the leading gap's single-line block, glued through the stripped `(`s,
    /// prints ahead of the operand — the run [`AsiOperandShell::Bare`] carries.
    BareRun,
    /// [`Self::BareRun`] for a SEQUENCE operand: the builder composes the sequence's own
    /// pair around the run, so the pair's `(` prints first.
    SequencePair,
    /// The shell is kept, so its `(` prints first.
    Shell,
}

impl AsiShellKind {
    /// Whether the builder prints a pair ahead of the operand — the kept shell, or a
    /// sequence's own pair around the run — so nothing in the shell's leading gap prints
    /// ahead of that `(`.
    pub(crate) fn prints_pair(self) -> bool {
        matches!(self, Self::Shell | Self::SequencePair)
    }
}

/// [`Printer::asi_operand_shell_plan`]'s answer, with the positions the builder goes on
/// to use.
#[derive(Clone, Copy)]
pub(crate) struct AsiShellPlan {
    pub(crate) kind: AsiShellKind,
    /// Where the shell's leading gap opens: past its `(`, or the node's own start.
    pub(crate) leading_start: u32,
    /// The shell's `(`, when the source has one before the operand.
    pub(crate) open: Option<u32>,
    /// Where the operand's doc stops printing ([`shell_content_end`], or a frozen operand's
    /// own end).
    pub(crate) expr_end: u32,
    /// The leading gap holds a run the shell keeps for.
    pub(crate) has_leading: bool,
    /// A sequence operand's leading edge, which the shell prints with its own leading gap.
    /// `None` for any other operand, for a shell with no run of its own in that gap
    /// (`has_leading`), and for a sequence a directive there freezes.
    pub(in crate::printer) edge: Option<SeqLeadingEdge>,
}

/// What an ASI-sensitive operand's grouping-paren shell comes to
/// ([`Printer::build_asi_operand_shell_doc`]).
pub(crate) enum AsiOperandShell {
    /// The shell is kept: the operand rendered inside it, both of its gaps emitted. It
    /// supplies whatever parens the operand needs, so the caller adds none.
    Shell(DocId),
    /// No shell: the caller takes its ordinary inline path. The run is the shell's
    /// leading gap when it holds a comment the bare form can still place — the caller
    /// prints it ahead of the operand, inside any pair it adds, and owes it: no other
    /// emitter covers that gap.
    Bare(Option<DocId>),
}
