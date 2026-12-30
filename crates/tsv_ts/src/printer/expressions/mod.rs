// Expression printing for TypeScript
//
// This module coordinates expression printing and delegates to specialized submodules:
// - literals.rs: Literals, identifiers, regex, spread, normalize helper
// - functions/: Arrow functions and function expressions
// - blocks.rs: Block statements (reusable utility)
// - patterns.rs: All destructuring patterns (object, array, assignment, rest)
// - objects.rs: Object expressions and property handling
// - arrays.rs: Array expressions
// - operators/: Unary, binary, and update expressions
// - assignment.rs: Assignment layout engine (declarators, properties, returns)
// - conditional.rs: Ternary/conditional expressions
// - template_literal.rs: Template literals (both regular and tagged)
// - ../calls/: Call, new, and member-chain expressions
//
// This module handles:
// - Expression dispatch (build_root_expression_doc, build_expression_doc)

mod arrays;
pub(in crate::printer) mod assignment;
pub(in crate::printer) mod blocks;
mod compact_span;
pub(in crate::printer) mod conditional;
pub(in crate::printer) mod functions;
pub(in crate::printer) mod literals;
mod objects;
pub(in crate::printer) mod operators;
mod patterns;
mod template_literal;

/// The chain printer's one reach into this module's private `conditional`: a
/// parenthesized chain base asks what its left-spine ternary wants from the parens
/// around it. Re-exported rather than opening the module, which holds a good deal
/// more than the chain has any business seeing.
pub(in crate::printer) use self::conditional::ChainBaseTernary;

use self::operators::{ChainOperator, OperatorBuf, SeqEdgeHost, SeqLayout};
use crate::ast::{BinaryExpression, Expression, ExpressionKind, TSType};
use crate::printer::ShareTag;
use crate::printer::comments::{AsiOperandShell, AsiShellPlan, CommentFilter, CommentSpacing};
use crate::printer::ignore::FrozenOperandPair;
use crate::printer::needs_parens::instantiation_operand_is_sealed_chain;
use crate::printer::types::TrailingBlock;
use crate::printer::types::helpers::unwrap_parenthesized;
use crate::printer::{
    ParenContext, PatternContext, Printer, SecondTypeArgs, chain, class_expr_has_decorators,
};
use smallvec::{SmallVec, smallvec};
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;
use tsv_lang::{RootChain, Span};

/// One level of a commented non-null run ([`Printer::build_commented_non_null_operand_doc`]):
/// the level's expression, its non-null, and its stripped-paren leading run.
type CommentedNonNullLevel<'e> = (
    &'e Expression,
    &'e crate::ast::TSNonNullExpression,
    Option<DocId>,
);

/// What a comment-blind binary-chain layout builder gets to work with, produced by
/// `Printer::prepare_binary_chain_layout`.
enum BinaryChainLayout {
    /// A finished doc — the comment-aware twin's, or the ordinary binary doc for a chain
    /// that flattened to a single operand. Return it unchanged.
    Built(DocId),
    /// A comment-free chain of 2+ operands, flattened into operand docs plus the
    /// operators between them, ready to lay out.
    Operands(DocBuf, OperatorBuf),
}

/// [`Printer::binary_cast_shell`]'s answer.
struct BinaryCastShell {
    /// The `as` / `satisfies` keyword, when found between the operand and the type.
    keyword_pos: Option<u32>,
    /// The operand→keyword gap holds a comment to emit.
    gap_has_comments: bool,
    /// The operand's grouping-shell decision, where the cast asks one.
    plan: Option<AsiShellPlan>,
}

impl<'a> Printer<'a> {
    /// Wrap `doc` in parens when `span` is the object/function/class node that
    /// starts the enclosing expression statement
    /// ([`Self::expr_stmt_nested_paren_target`]): `(class {}).foo` wraps the class, not the
    /// whole member expression.
    pub(in crate::printer) fn maybe_wrap_expr_stmt_paren(&self, span: Span, doc: DocId) -> DocId {
        // Matched by span, not consumed: a chain may rebuild its base across
        // conditional-group variants (`({a: 1}).b().c()`), so consuming the target on
        // the first (possibly discarded) build would leave the selected variant
        // unwrapped. The target is scoped to its statement's own build
        // ([`Self::with_expr_stmt_paren_target`]).
        if self.expr_stmt_paren_target.get() == Some(span) {
            self.d().parens(doc)
        } else {
            doc
        }
    }

    /// Wrap `inner` in parens that break open and indent: `(⏎\t<inner>⏎)`. Used for a
    /// parenthesized *decorated* class expression, where the decorators force the
    /// break so prettier opens the parens — unlike an undecorated `(class {})`, which
    /// stays flat. Shared by the bare-statement form (`build_expression_statement_doc`)
    /// and the self-wrapping member/call form (`(@dec class {}).foo` / `()`, via the
    /// `ClassExpression` arm of `build_expression_doc_full_dispatch`).
    pub(in crate::printer) fn build_break_open_parens(&self, inner: DocId) -> DocId {
        let d = self.d();
        d.concat(&[
            d.text("("),
            d.indent_hardline(inner),
            d.hardline(),
            d.text(")"),
        ])
    }

    /// Build a Doc for an expression (for use in object/array contexts and statements)
    ///
    /// Every expression funnels through here, which is what lets the owned-comment seam
    /// be a single line: a comment bound to `expr`'s first token is prepended *inside*
    /// the doc, so a paren any parent synthesizes around it lands outside the pair. See
    /// `comments/owned.rs`.
    pub(in crate::printer) fn build_expression_doc(&self, expr: &Expression) -> DocId {
        let doc = self.build_expression_doc_dispatch(expr);
        self.prepend_owned_leading_comment(expr, doc)
    }

    /// The expression dispatch's front: the two leaf kinds — a literal and an
    /// identifier, more than half of all calls — are answered here, and every other
    /// kind goes on to [`Self::build_expression_doc_full_dispatch`], whose arms share
    /// one frame the size of its largest (over a kilobyte, six callee-saved registers)
    /// that a leaf arm handing off to its builder would set up and tear down for nothing.
    ///
    /// ⚠️ Out of line, and leaving by a tail call, for one reason: the dispatch IS the
    /// expression recursion, so this function must add nothing to its frames.
    /// `build_expression_doc` is inlined at most of its callers, so a leaf test placed
    /// there lands in their frames on the recursive call path (`f(f(f(1)))` then nests
    /// about 2% shallower); here the non-leaf path is a compare and a jump.
    #[inline(never)]
    fn build_expression_doc_dispatch(&self, expr: &Expression) -> DocId {
        match &expr.kind {
            // The full dispatch's take-and-clear of `is_expression_statement`, which a
            // leaf never re-sets (see the rule at the top of that function).
            ExpressionKind::Literal(lit) => {
                tsv_lang::fanout_probe::leaf(&expr.kind, || (expr.span.start, expr.span.end));
                self.is_expression_statement.set(false);
                self.build_literal_doc(lit)
            }
            ExpressionKind::Identifier(id) => {
                tsv_lang::fanout_probe::leaf(&expr.kind, || (expr.span.start, expr.span.end));
                self.is_expression_statement.set(false);
                self.build_identifier_expression_doc(id)
            }
            _ => self.build_expression_doc_full_dispatch(expr),
        }
    }

    /// An `Identifier` in expression position — the arm both dispatches share.
    ///
    /// A contextual keyword heading an `as`/`satisfies` cast at statement level wraps
    /// itself (`(type) as T;`) — see `build_expression_statement_doc`. A no-op for every
    /// other identifier (the target is None or a different span).
    // Out of line so the dispatch front stays frameless: inlined, this arm's registers
    // are saved on entry to the front, ahead of its kind test, by every kind.
    //
    // Its own hot path calls nothing that needs a frame: a plain-ASCII variable reference
    // that no statement-level paren targets is one source-span node, and every other
    // identifier leaves by a tail call to `build_identifier_expression_doc_rest`. Kept whole,
    // the rest's calls (the full identifier builder, the escaped name, the measured span,
    // the paren wrap) made every identifier save registers for them. The hot path is the
    // rest's answer for the same identifier: `ident_name_doc`'s plain arm (through
    // `identifier_name_doc`) over the same name span, and `maybe_wrap_expr_stmt_paren`'s
    // no-wrap arm, whose test is this one.
    #[inline(never)]
    fn build_identifier_expression_doc(&self, id: &crate::ast::Identifier) -> DocId {
        let name = id.ident_name();
        if id.extra.is_none()
            && !id.optional
            && name.escaped.is_none()
            && name.plain_ascii
            && self.expr_stmt_paren_target.get() != Some(id.span)
        {
            // `ident_name_doc`'s grade of the flag, for the names this path takes from it;
            // every other span-identity name reaches that function and its own two-sided assert.
            debug_assert!(
                !id.name_span()
                    .text(self.source)
                    .bytes()
                    .any(tsv_lang::printing::is_width_relevant),
                "`IdentName::plain_ascii` disagrees with the name's own bytes"
            );
            return self.d().source_span_plain(id.name_span());
        }
        self.build_identifier_expression_doc_rest(id)
    }

    /// [`Self::build_identifier_expression_doc`] past its plain-name path; total on its own.
    #[inline(never)]
    fn build_identifier_expression_doc_rest(&self, id: &crate::ast::Identifier) -> DocId {
        // A variable reference — no `?`, no binding extra — is its name alone, the
        // answer `build_identifier_doc`'s own fast path gives, taken here without paying
        // that function's frame.
        let doc = if id.extra.is_none() && !id.optional {
            self.identifier_name_doc(id)
        } else {
            self.build_identifier_doc(id)
        };
        self.maybe_wrap_expr_stmt_paren(id.span, doc)
    }

    /// Build the doc for an embedding host's expression ROOT (a Svelte `{expr}` value).
    ///
    /// The single position where the host's `LayoutMode` decides binary chain style: an
    /// Embedded root binary takes ContinuationIndent — the template `{…}` value indents
    /// continuation lines one level past the first operand (prettier reaches the same
    /// shape through its svelte expression-root wrapper) — unless the host opens parens
    /// around it (`RootChain::OpenedParens`), whose indent the chain sits flush in. Every
    /// NESTED binary inside the expression formats exactly as it would in a `<script>` — the
    /// parent position keys the style (assignment layouts flush, call args and array elements
    /// indent), mirroring prettier's parent-keyed `shouldNotIndent` chain (`print/binaryish.js`)
    /// — which is what keeps TS formatting context-free below the root. A Standalone-mode root
    /// (`{@const}`'s init, inheriting the host document's mode) takes the ordinary
    /// dispatch, where the host's assignment-value mark answers FLAT: that layout owns the
    /// indent, and a continuation indent would stack on top.
    ///
    /// Also where the embed's other build-time field lands: a host that cannot hang a
    /// leading cast (`EmbedContext::jsdoc_cast_cannot_hang` — a Svelte braced head) has
    /// the root's left-spine cast marked here, before any doc is built, so its
    /// comment→`(` break reflows in every authoring (`build_comment_bound_pair_lead_doc`).
    ///
    /// The root NAMES the style rather than leaning on that default, for one reason: it
    /// must override the assignment-value mark a host may have set on the same expression
    /// (`build_assignment_value_expression_doc`), which would otherwise answer flat.
    pub(crate) fn build_root_expression_doc(&self, expr: &Expression) -> DocId {
        if self.embed.jsdoc_cast_cannot_hang {
            self.mark_jsdoc_cast_cannot_hang_gap(expr);
        }
        if !self.embed.is_embedded() {
            return self.build_expression_doc(expr);
        }
        // Parens the host opens own the indent, so the root chain sits flush in them as the
        // test of an `if (⏎…⏎)` does.
        if self.embed.root_chain == RootChain::OpenedParens {
            return self.build_flat_chain_expression_doc(expr);
        }
        if let ExpressionKind::BinaryExpression(binary) = &expr.kind {
            // The owned-comment obligation `build_flat_chain_expression_doc` states, on the
            // other style: reaching past `build_expression_doc` means discharging it here.
            let doc = self.build_binary_chain_doc_with_continuation_indent(binary, expr.span);
            return self.prepend_owned_leading_comment(expr, doc);
        }
        // ⚠️ A SEQUENCE root does NOT join the binary above by default, though it is the
        // same shape of chain: prettier's svelte expression-root wrapper reaches the
        // continuation indent through the binaryish parent rule, which a sequence's
        // `group(join([",", line]))` never consults — so prettier breaks `{(a,⏎b)}` flush
        // and tsv matches it at every head where prettier width-wraps one. The one head
        // where it never does — a block head — asks for the indent explicitly
        // (`RootChain::BlockHead`), since there tsv's wrap is its own and
        // owes its own geometry rather than a shape inherited from a position prettier
        // answered.
        if self.embed.root_chain == RootChain::BlockHead
            && let ExpressionKind::SequenceExpression(seq) = &expr.kind
        {
            // `build_sequence_doc` is not `build_expression_doc`, so the owned leading
            // comment seam is this caller's too, exactly as in the binary arm above.
            let doc = self.build_sequence_doc(*seq, expr.span, SeqLayout::Indented);
            return self.prepend_owned_leading_comment(expr, doc);
        }
        self.build_expression_doc(expr)
    }

    /// The body of a pair of parens that **expand** onto their own lines when the
    /// content does not fit, keeping the content itself flat while it does:
    /// `(⏎\tcontent⏎)`. Prettier's `group([indent([softline, content]), softline])`.
    ///
    /// The parens themselves stay OUTSIDE this doc, so a caller that already emits its
    /// own `(` / `)` (a chain base, a cast operand) wraps this and nothing changes about
    /// where the parens come from. Written once here because three sites need the exact
    /// same shape and a hand-rolled fourth would drift.
    pub(in crate::printer) fn build_expanding_parens_body_doc(&self, content: DocId) -> DocId {
        let d = self.d();
        d.group(d.concat(&[d.indent(d.concat(&[d.softline(), content])), d.softline()]))
    }

    /// A pair of **expanding** parens whose own `(` / `)` are INSIDE the group —
    /// `group(["(", indent([softline, content]), softline, ")"])`, prettier's answer at the
    /// binaryish early return (`printBinaryishExpression`, `print/binaryish.js`: `group([indent([softline, ...parts]),
    /// softline])` with the parens supplied by `needs-parens`).
    ///
    /// The sibling of [`Self::build_expanding_parens_body_doc`], which spells the same layout
    /// with the parens *outside* the group. The two are not the same doc, but neither are
    /// they freely different: swapping the callee pair between them was measured
    /// byte-identical over the whole fixture suite and the whole gates corpus.
    ///
    /// **Which to reach for is a question about who emits the `(` / `)`, not about layout.**
    /// Use this one where the pair is the doc's own. Every caller of the other has its parens
    /// emitted by a *different* seam and so has only a body to wrap — a chain base's
    /// `build_shaped_owned_required_pair_doc` (whose bare outside parens also let the chain's
    /// `conditional_group` drive the break), a non-null's `)!` closer, a ternary operand's
    /// own pair, a sequence's own pair.
    ///
    /// The three positions prettier reaches through that early return build their operand
    /// with [`Printer::build_binary_chain_doc_ungrouped`] and wrap it here — a call callee,
    /// a `new` callee, and an uncommented unary argument. Each spelled the concat by hand
    /// before the call callee joined them, which is exactly the drift this seam exists to
    /// stop.
    pub(in crate::printer) fn build_expanding_parens_doc(&self, content: DocId) -> DocId {
        let d = self.d();
        d.group(d.concat(&[
            d.text("("),
            d.indent_softline(content),
            d.softline(),
            d.text(")"),
        ]))
    }

    /// `build_expression_doc` for a position whose binary chain takes **no continuation
    /// indent** — prettier's `shouldNotIndent` (`print/binaryish.js`), so the chain renders
    /// as `group(parts)` and its continuation lines sit at the first operand's own column.
    ///
    /// With [`Printer::mark_flat_chain`], the only way to reach the flat layout, which is
    /// no position's default (`Printer::build_binary_chain_doc` states the rule
    /// and both exempt buckets).
    ///
    /// **THE `shouldNotIndent` POSITION LIST LIVES HERE**, whole and count-free — every
    /// other site that needs it points at this one, because a membership copied is a
    /// membership that goes stale on its own. Each entry is a term read off binaryish.js:
    ///
    /// - an arrow function's expression body (`node === parent.body && parent.type ===
    ///   "ArrowFunctionExpression"`);
    /// - a template-literal interpolation (`parent.type === "TemplateLiteral"`);
    /// - a `return`/`throw` argument in the hanging-paren form
    ///   (`isReturnOrThrowStatement(parent)` — the ordinary form's parent owns the group,
    ///   so it takes `build_binary_chain_doc_ungrouped` instead);
    /// - a unary operand carrying a comment (`key === "argument" && parent.type ===
    ///   "UnaryExpression"`; the uncommented one takes prettier's earlier expanding-paren
    ///   return, which `build_unary_doc` spells with `build_binary_chain_doc_ungrouped`);
    /// - a ternary test whose ternary is not itself a return/throw/call/new value
    ///   (`parent.type === "ConditionalExpression"` with the grandparent exclusions).
    ///
    /// Three positions reach the same layout through [`Printer::mark_flat_chain`] instead,
    /// because they hand their value to a generic builder and cannot name one: a ternary
    /// *branch* (its value goes through the paren shell, which owns the gap after it), a
    /// C-style `for` header clause (`node !== parent.body && parent.type ===
    /// "ForStatement"`; the clause's builder belongs to its caller, and a sequence clause's
    /// ELEMENTS are deliberately not marked — their parent is the sequence), and a
    /// `Boolean()` coercion's argument (`key === "arguments" &&
    /// isBooleanTypeCoercion(parent)`, marked by `calls::mark_boolean_coercion_argument`
    /// at both call-argument entry points; every call layout — plain or member-chain,
    /// commented or not — reaches the argument through
    /// [`Printer::build_arg_expression_doc`], which reads the mark).
    ///
    /// A non-binary expression is unaffected and takes the ordinary path.
    ///
    /// ⚠️ The chain builder does **not** prepend an owned leading comment (a JSDoc cast or
    /// bundler annotation glued to the first operand) — `build_expression_doc` owns that
    /// seam — so a position that reaches past it must discharge the obligation itself, or
    /// the comment is DROPPED (`docs/comments.md` hazard 1). That is the whole reason this
    /// is a shared seam rather than one call per site: the obligation is easy to forget,
    /// and every `shouldNotIndent` position inherits it by construction.
    pub(in crate::printer) fn build_flat_chain_expression_doc(&self, expr: &Expression) -> DocId {
        if let ExpressionKind::BinaryExpression(binary) = &expr.kind {
            let doc = self.build_binary_chain_doc_flat(binary, expr.span);
            return self.prepend_owned_leading_comment(expr, doc);
        }
        self.build_expression_doc(expr)
    }

    /// Every expression kind's arm, the leaf kinds' included, so this is a total answer
    /// on its own; [`Self::build_expression_doc_dispatch`] answers the leaves before
    /// reaching it.
    // Out of line: inlined into its front, its frame would be paid by the leaf kinds the
    // front answers first.
    #[inline(never)]
    fn build_expression_doc_full_dispatch(&self, expr: &Expression) -> DocId {
        tsv_lang::fanout_probe::build(
            tsv_lang::fanout_probe::Build::Expression,
            &expr.kind,
            || (expr.span.start, expr.span.end),
        );
        let d = self.d();

        // Take and clear is_expression_statement so it doesn't leak to sub-expressions.
        // Only chain formatting needs this flag (for the isShort merge heuristic).
        // Re-set it only for expression types that enter chain formatting:
        // CallExpression, MemberExpression, TSNonNullExpression.
        let was_expr_stmt = self.is_expression_statement.replace(false);

        match &expr.kind {
            // Unreachable through the front (this function's only caller), which answers
            // both kinds first; kept so the match stays total. Leaf behavior belongs in the
            // front and the shared builders, or it never runs.
            ExpressionKind::Literal(lit) => self.build_literal_doc(lit),
            ExpressionKind::Identifier(id) => self.build_identifier_expression_doc(id),
            ExpressionKind::PrivateIdentifier(pid) => {
                self.build_private_identifier_doc(pid, expr.span)
            }
            ExpressionKind::ObjectExpression(obj) => {
                // Wrap in parens when this is the leftmost object of an arrow body
                // (`() => ({}) && a`). Matched by span (not consumed): a chain may rebuild
                // its base across conditional-group variants, and a nested call-argument
                // object has a different span so it never matches.
                let needs_arrow_parens = self.leftmost_pair_target.get() == Some(expr.span);
                let doc = self.build_object_doc(obj, expr.span);
                let doc = if needs_arrow_parens {
                    self.d().parens(doc)
                } else {
                    doc
                };
                self.maybe_wrap_expr_stmt_paren(expr.span, doc)
            }
            ExpressionKind::ArrayExpression(arr) => self.build_array_doc(arr, expr.span),
            ExpressionKind::UnaryExpression(unary) => self
                .compact_rigid_doc(expr, was_expr_stmt)
                .unwrap_or_else(|| self.build_unary_doc(unary)),
            ExpressionKind::UpdateExpression(update) => self.build_update_doc(*update, expr.span),
            ExpressionKind::BinaryExpression(binary) => {
                self.build_binary_chain_doc(binary, expr.span)
            }
            ExpressionKind::CallExpression(call) => {
                if let Some(doc) = self.compact_rigid_doc(expr, was_expr_stmt) {
                    return doc;
                }
                self.is_expression_statement.set(was_expr_stmt);
                self.build_call_doc(call, expr.span)
            }
            ExpressionKind::NewExpression(new_expr) => self
                .compact_rigid_doc(expr, was_expr_stmt)
                .unwrap_or_else(|| self.build_new_doc(new_expr, expr.span)),
            ExpressionKind::MemberExpression(member) => {
                if let Some(doc) = self.compact_rigid_doc(expr, was_expr_stmt) {
                    return doc;
                }
                self.is_expression_statement.set(was_expr_stmt);
                self.build_member_doc(member, expr.span)
            }
            ExpressionKind::ConditionalExpression(cond) => {
                self.build_conditional_doc(cond, expr.span)
            }
            // No shell in an arrow's body hands its trailing region to the enclosing
            // statement ([`Printer::without_statement_tail`]): the body takes pairs of its own
            // (a ternary's, an object's, an assignment's) that would hold it. Only an arrow
            // ending where the tail does can reach it. A body the statement's own walk reaches
            // is claimed before the build, which this leaves be.
            &ExpressionKind::ArrowFunctionExpression(arrow) => {
                let arrow = self.view.arrow_fn(arrow);
                if self.statement_tail_ends_at(expr.span.end) {
                    self.without_statement_tail(|| self.build_arrow_doc(arrow, expr.span))
                } else {
                    self.build_arrow_doc(arrow, expr.span)
                }
            }
            &ExpressionKind::FunctionExpression(func) => {
                let func = self.view.fn_expr(func);
                self.maybe_wrap_expr_stmt_paren(func.span, self.build_function_doc(func))
            }
            &ExpressionKind::ClassExpression(class_expr) => {
                let class_expr = self.view.class_expr(class_expr);
                let doc = self.build_class_expression_doc(class_expr, expr.span);
                // A DECORATED class expression at the leftmost position of an arrow body
                // takes the same pair its object twin above takes, and for the same
                // reason: `@` is not a token `ConciseBody` admits, so `() => @dec class
                // {}.k` does not reparse. The `yield` operand's kept pair is this one too
                // (`Printer::yield_operand_class_pair_target`). Only a decorated class is
                // ever the target (`leftmost_arrow_body_parens_span`,
                // `leading_decorated_class`), so the kind needs no second test here. It
                // breaks its parens open like the statement-start form below — the
                // decorator owns its own line either way.
                // A decorated class expression that self-wraps at an expression-statement
                // start (`(@dec class {}).foo`, `(@dec class {})()`) breaks its parens
                // open + indents, like the bare-statement form; an undecorated
                // `(class {}).foo` keeps the flat wrap.
                if self.leftmost_pair_target.get() == Some(expr.span)
                    || (self.expr_stmt_paren_target.get() == Some(expr.span)
                        && class_expr_has_decorators(self.view, class_expr))
                {
                    self.build_break_open_parens(doc)
                } else {
                    self.maybe_wrap_expr_stmt_paren(expr.span, doc)
                }
            }
            ExpressionKind::SpreadElement(spread) => self.build_spread_doc(spread),
            ExpressionKind::TemplateLiteral(template) => {
                self.build_template_literal_doc(template, expr.span)
            }
            &ExpressionKind::TaggedTemplateExpression(tagged) => {
                self.build_tagged_template_doc(self.view.tagged_tpl(tagged), expr.span)
            }
            ExpressionKind::AwaitExpression(await_expr) => self
                .compact_rigid_doc(expr, was_expr_stmt)
                .unwrap_or_else(|| self.build_await_doc(*await_expr, expr.span)),
            ExpressionKind::YieldExpression(yield_expr) => {
                self.build_yield_doc(*yield_expr, expr.span)
            }
            // Prettier's default layout arm. The three positions that take another
            // (`ExpressionStatement`, the `for` head, a `return`/`throw` argument or arrow
            // body) intercept their sequence before this dispatch, since the layout is the
            // parent's question and this dispatch cannot see one.
            ExpressionKind::SequenceExpression(seq) => {
                self.build_sequence_doc(*seq, expr.span, SeqLayout::Aligned)
            }
            ExpressionKind::RegexLiteral(regex) => self.build_regex_doc(regex),
            ExpressionKind::ThisExpression(_) => d.text("this"),
            ExpressionKind::Super(_) => d.text("super"),
            ExpressionKind::AssignmentExpression(assign) => {
                self.build_assignment_doc(assign, expr.span)
            }
            ExpressionKind::ObjectPattern(obj) => self.with_param_decorators(
                obj.decorators(self.view),
                self.build_object_pattern_doc(obj, expr.span),
                expr.span.start,
            ),
            ExpressionKind::ArrayPattern(arr) => self.with_param_decorators(
                arr.decorators(self.view),
                self.build_array_pattern_doc(arr, expr.span),
                expr.span.start,
            ),
            ExpressionKind::AssignmentPattern(pattern) => self.with_param_decorators(
                self.view.opt_decorators(pattern.decorators),
                self.build_assignment_pattern_doc(pattern, expr.span),
                expr.span.start,
            ),
            ExpressionKind::RestElement(rest) => self.with_param_decorators(
                rest.decorators(self.view),
                self.build_rest_element_doc(rest),
                expr.span.start,
            ),
            ExpressionKind::TSTypeAssertion(type_assert) => {
                self.build_ts_type_assertion_doc(*type_assert, expr.span)
            }
            ExpressionKind::TSAsExpression(as_expr) => self.build_binary_cast_doc(
                self.view.expr(as_expr.expression),
                self.view.ty(as_expr.type_annotation),
                "as",
                expr.span.start,
            ),
            ExpressionKind::TSSatisfiesExpression(sat_expr) => self.build_binary_cast_doc(
                self.view.expr(sat_expr.expression),
                self.view.ty(sat_expr.type_annotation),
                "satisfies",
                expr.span.start,
            ),
            ExpressionKind::TSInstantiationExpression(inst_expr) => {
                self.build_ts_instantiation_doc(inst_expr, expr.span)
            }
            ExpressionKind::TSNonNullExpression(non_null_expr) => {
                if let Some(doc) = self.compact_rigid_doc(expr, was_expr_stmt) {
                    return doc;
                }
                self.is_expression_statement.set(was_expr_stmt);
                self.build_ts_non_null_doc(*non_null_expr, expr.span)
            }
            ExpressionKind::ImportExpression(import_expr) => {
                self.build_import_expression_doc(import_expr, expr.span)
            }
            &ExpressionKind::MetaProperty(meta) => {
                self.build_meta_property_doc(self.view.meta_prop(meta))
            }
            ExpressionKind::TSParameterProperty(param_prop) => {
                self.build_ts_parameter_property_doc(*param_prop, expr.span)
            }
            &ExpressionKind::CommentBoundPair(cast) => {
                self.build_comment_bound_pair_doc(self.view.comment_pair(cast), expr.span)
            }
            // Unreachable by construction: the one parse that builds this node — a
            // `{#snippet}` head's `preserve_parens` parse — feeds the Svelte wire writer
            // alone, and the printer is handed that head's paren-free parse instead
            // (`tsv_svelte`'s `SnippetBlock::parameters`). A release build prints the inner
            // (`ParenthesizedExpression::unreachable_contents`), which is no layout, since a
            // pair printed through here drops every paren its position needed.
            ExpressionKind::ParenthesizedExpression(paren) => {
                self.is_expression_statement.set(was_expr_stmt);
                self.build_expression_doc(paren.unreachable_contents(self.view))
            }
        }
    }

    /// The cast's owned comment plus the separator it owes its own `(`.
    ///
    /// A cast's comment is `owned_by_node`, so every gap emitter and layout predicate
    /// skips it and this is the one place it is printed — which makes this method
    /// prettier's `printLeadingComment` for it, the same three-way rule
    /// [`Printer::push_leading_comment_run`] applies to every other leading comment:
    ///
    /// - **hardline** when the author isolated the comment on a line of its own
    ///   ([`Printer::jsdoc_cast_comment_own_line`]). That predicate also drives the enclosing
    ///   assignment to hang, so the `(` lands indented under it — the two must agree.
    /// - **space** when something follows the `*/` on its line
    ///   ([`Printer::comment_hugs_next`]) — the `(` itself, or a comment before it.
    /// - **soft `line`** otherwise: the author broke after the `*/`, and whether that
    ///   break survives is the enclosing group's to decide. A call argument that fits
    ///   pulls the `(` back up (matching prettier); a STATEMENT, whose list keeps lines,
    ///   keeps the break.
    ///
    /// That last arm is what a bare space could not express, and it is why a plain glued
    /// run (`/* c1 */ /* c2 */⏎b;`) and a bundler annotation both kept the author's break
    /// at statement position while a cast — alone among owned comments — collapsed it.
    ///
    /// Two gap categories override the default with a **rule**, via span-keyed printer
    /// cells the gap sets before the value is built. Both are read HERE rather than by
    /// the caller, and the caller must therefore invoke this before it builds the inner
    /// (see [`Printer::build_comment_bound_pair_doc`]):
    ///
    /// - a **value gap** is not one of the soft `line`'s gaps: there the break is answered
    ///   by rule, not by width ([`Printer::jsdoc_cast_value_gap_target`]), so it reflows to
    ///   the space and both authorings reach the one fixed point every wide cast already
    ///   takes. Deciding it by width instead broke the gap without hanging the value,
    ///   landing the `(` at the statement's own indent.
    /// - a **cannot-hang** gap (a Svelte braced head,
    ///   [`Printer::jsdoc_cast_cannot_hang_target`]) outranks even the hardline arm: the
    ///   host has no operator line to end, so the hardline the own-line authoring earns
    ///   everywhere else would strand the `(` at the head's own column — pass 1 forces the
    ///   head open, pass 2 reads the comment as mid-line and collapses it, no fixed point.
    ///   The reflow lands both authorings on the one-line form the glued authoring already
    ///   reaches. See docs/conformance_prettier_svelte.md §Svelte: Own-line JSDoc cast at
    ///   a braced head.
    ///
    /// ⚠️ The two arms that KEEP the author's break also keep the author's **blank** below
    /// it, through the same [`Printer::push_blank_preserving_separator`] every other
    /// leading comment's separator goes through. Ownership is why that has to be said at
    /// all — no gap emitter measures this gap, so the blank has no other claimant — but
    /// ownership decides who PRINTS the comment, never whether the gap below it is
    /// authoring, and prettier's `printLeadingComment` appends its blank hardline after
    /// all three separators alike. The two REFLOW arms are the exception by construction:
    /// a reflow says the break was layout rather than authoring, so the blank inside it
    /// goes with it. Pinned by `typescript/syntax/comments/jsdoc_type_cast_leading_run_blank`.
    fn build_comment_bound_pair_lead_doc(
        &self,
        cast: &crate::ast::CommentBoundPair,
        span: Span,
    ) -> DocId {
        let d = self.d();
        let open = span.start; // the `(`
        let comment_end = cast.comment.span.end;
        // The cast scan accepts only ASCII whitespace back from the `(`
        // (`source_scan::block_comment_end_before` with `CommentGlue::AnyLine`), so this
        // gap can hold no comment for a blank scan to cross: the strict question is the
        // whole answer here, with no `blank_scan_end` ceiling to take.
        debug_assert!(
            self.comments_in_source_between(comment_end, open)
                .next()
                .is_none(),
            "a JSDoc cast's comment→`(` gap is whitespace-only by construction"
        );
        // The array's entry, not the node's copy: a nestled predecessor merges INTO the
        // cast's comment, and printing the copy would drop it
        // ([`Self::comment_bound_pair_comment`]).
        // `jsdoc_cast_comment_own_line` below resolves the same entry again rather than
        // taking this one — the resolution stays inside that predicate so its two other
        // callers, which hold only the cast, cannot reach a different answer. Deliberate:
        // one predicate is worth more than one saved lookup on a path this rare.
        let comment = self.comment_bound_pair_comment(cast, span);
        let mut parts: DocBuf = smallvec![self.build_comment_doc(&comment)];
        if self.jsdoc_cast_in_cannot_hang_gap(span) {
            parts.push(d.text(" "));
        } else if self.jsdoc_cast_comment_own_line(cast, span) {
            self.push_blank_preserving_separator(&mut parts, comment_end, open, d.hardline());
        } else if self.comment_hugs_next(&comment) || self.jsdoc_cast_in_value_gap(span) {
            parts.push(d.text(" "));
        } else {
            self.push_blank_preserving_separator(&mut parts, comment_end, open, d.line());
        }
        d.concat(&parts)
    }

    /// Build a Doc for a JSDoc type cast: `/** @type {T} */ (inner)`.
    ///
    /// The cast **owns** its leading `@type`/`@satisfies` comment (the parser sets
    /// `Comment::owned_by_node`, so every gap emitter and layout predicate skips it)
    /// and prints it here, glued to its own `(`. That gluing is the correctness
    /// property: the comment and the `(` together *are* the cast, so a paren the
    /// printer synthesizes around an *enclosing* expression — `??` clarity parens
    /// under a ternary, a member/call base, a `new` callee, a `**` operand — lands
    /// **outside** the pair instead of between them. Printed from the enclosing gap
    /// instead (prettier's model, and its bug), that paren separates the two and the
    /// cast silently re-binds to the wider expression on reparse. See
    /// `docs/conformance_prettier_ts_comments.md` §JSDoc / paren semantics.
    ///
    /// A **nested** cast's comment lands the same way — the inner `CommentBoundPair` prints
    /// its own (`/** @type {A} */ (/** @type {B} */ (expr))`) — so the interior gap
    /// below carries only ordinary comments. The inner is built bare: the cast's own
    /// parens provide grouping, so `needs_parens` must not double-wrap it.
    ///
    /// Layout follows prettier-plugin-svelte's `ParenthesizedExpression`: an
    /// object/array inner **hugs** the parens (`({…})` / `([…])`), every other
    /// inner gets a breakable group (`(inner)` flat, `(⏎\tinner⏎)` when wide). A
    /// line comment in the gap forces a hardline layout so it can't swallow the
    /// inner and the closing `)`.
    fn build_comment_bound_pair_doc(
        &self,
        cast: &crate::ast::CommentBoundPair,
        cast_span: Span,
    ) -> DocId {
        let inner = self.view.expr(cast.inner);
        let d = self.d();
        let open = cast_span.start; // the `(`
        // Built BEFORE the inner, and that ordering is the reason it is a call and not a
        // block down where its doc is used: the gap marks it reads name ONE node, and the
        // inner may hold value gaps of its own (an object property, an arrow body) whose
        // own mark overwrites them — so an answer taken after the recursion below is the
        // innermost gap's, not this cast's, and every cast wrapping such a value lost its
        // reflow.
        let lead = self.build_comment_bound_pair_lead_doc(cast, cast_span);
        // Rule A inside the cast's own parens: a directive alone on its line in the
        // `(`→inner gap freezes the INNER verbatim, with the cast's comment and parens
        // printing around the frozen slice. Freezing the paren-stripped inner rather than
        // the whole shell is the same choice the type side makes
        // (`paren_interior_routed_inner`), and it is what keeps the shell's own comments
        // with the shell's emitters below. Prettier agrees on both the scope and the
        // preserved parens here.
        let frozen_inner = self.gap_frozen_span(open + 1, inner.span());
        // A sequence inner rides this pair BARE (below), and the bare builder scans neither
        // edge of its operand run: the leading edge — the `(` the parser stripped from the
        // first operand and any comment inside it ([`Printer::sequence_leading_edge`]) — and
        // the gap past the last operand are this cast's to emit, exactly as the restricted
        // production's hanging pair emits them (`build_restricted_production_paren_doc`).
        // Scanned to the inner's own span instead, a comment in either operand shell reached
        // no emitter (`gaps:audit`).
        // ⚠️ Only for the UNFROZEN sequence: a frozen slice is the inner's whole span,
        // shells and their comments included, so the edges there are the span's own —
        // scanned from the operand run, a shell comment printed twice.
        let edge = match &inner.kind {
            ExpressionKind::SequenceExpression(seq) if frozen_inner.is_none() => {
                Some(self.sequence_leading_edge(*seq, inner.span, SeqEdgeHost::CastPair))
            }
            _ => None,
        };
        let (lead_end, trail_start) = match (&inner.kind, frozen_inner) {
            (ExpressionKind::SequenceExpression(seq), None) => {
                let (head_start, trail_start) = operators::sequence_operand_run(self.view, *seq);
                (edge.map_or(head_start, |edge| edge.end), trail_start)
            }
            // Any other unfrozen inner: the interior run opens where the inner's PRINTED
            // content ends ([`Printer::pair_trailing_gap_start`]), so a comment written last in
            // a stripped shell down its right spine prints inside this pair, ahead of a run
            // written after that shell (`(a + (b // c⏎) // d⏎)` as `(a + b // c⏎// d⏎)`), and is
            // claimed from the inner's own trailing emitters, which deferred it past the `)`.
            // The pair always prints, so a lone such comment stays inside it too — where the
            // bare spelling and prettier's own fixed point keep it.
            (_, None) => (inner.span().start, self.pair_trailing_gap_start(inner)),
            (_, Some(_)) => (inner.span().start, inner.span().end),
        };
        let inner_doc = frozen_inner.map_or_else(
            || match (&inner.kind, edge) {
                // A sequence self-parenthesizes at every other position; here the cast's
                // pair IS its required pair, so it rides that one bare — the same rule the
                // restricted productions' hanging pair takes (`build_sequence_doc_bare`).
                // Built with its own pair it printed `/** @type {A} */ ((b, c))`, and the
                // reparse then read a cast around a redundant shell
                // (`jsdoc_type_cast_sequence`).
                (ExpressionKind::SequenceExpression(seq), Some(edge)) => {
                    self.build_sequence_doc_bare(*seq, inner.span, trail_start, edge)
                }
                _ => self.with_claimed_right_spine_run(trail_start, inner.span().end, || {
                    self.build_expression_doc(inner)
                }),
            },
            // Built bare, like the ordinary arm: the cast's parens already group it. The
            // owned-comment claim still applies — a block glued before the inner rides
            // inside its doc, which the slice replaces.
            |frozen| self.build_frozen_expression_doc(inner, frozen),
        );

        let with_lead = |paren_doc: DocId| d.concat(&[lead, paren_doc]);

        // The cast synthesizes its own `(`…`)`, so the gap between the inner expression
        // and the closing `)` is ITS gap to claim — nothing outside can see between those
        // parens. Left unemitted, every comment there was silently DROPPED. Shares the
        // emitter with the stripped-paren restorer (`trailing_paren_comment_parts`).
        let (trailing_parts, trailing_needs_break) = self
            .trailing_paren_comment_parts(trail_start, cast_span.end)
            .unwrap_or_else(|| (DocBuf::new(), false));

        // A line comment on either side of the inner must force a hardline layout —
        // otherwise `(// c <inner>)` runs the inner and the `)` into the comment
        // (silent content loss). Mirrors `build_expression_doc_keep_paren_comments`.
        // A frozen inner joins the two content-loss triggers: the block spelling of an
        // honored directive would otherwise collapse onto the frozen value's line, which
        // is a glued — hence inert — placement, so the freeze would be lost on the second
        // pass. (The line spelling already lands here via the scan above.)
        if self.has_line_comments_between(open + 1, lead_end)
            || trailing_needs_break
            || frozen_inner.is_some()
        {
            // The opening-delimiter rule: a `//` the author glued to the `(` keeps its line
            // (`/** @type {T} */ ( // d`), the author blank below it riding along, and the run
            // resumes past it.
            let (glued, resume) = self.split_open_delimiter_glued_run(open + 1, lead_end);
            let mut parts: DocBuf = smallvec![d.hardline()];
            let mut run = self.comments_to_emit_between(resume, lead_end).peekable();
            while let Some(comment) = run.next() {
                parts.push(self.build_comment_doc(comment));
                // What follows this comment: the next one in the run, else the inner — or
                // a comment the inner owns ahead of its first token (a nested cast's), whose
                // bytes a blank scan must not cross.
                let next = self
                    .blank_scan_end_after(comment, run.peek().map_or(lead_end, |c| c.span.start));
                // prettier's `printLeadingComment`, as the retained pair of a `return (`
                // prints its run: a line comment runs to end-of-line, so it must break;
                // a block comment hugs the next token inline (`/** @type {B} */ (x)`)
                // unless the author broke after it, which keeps the break — or unless it
                // is an honored directive, which must keep its own line for the freeze to
                // survive the next pass. A break keeps the author's blank below it.
                if comment.is_block
                    && !self.is_honored_directive(comment)
                    && self.is_same_line(comment.span.end, next)
                {
                    parts.push(d.text(" "));
                } else {
                    self.push_blank_preserving_hardline(&mut parts, comment.span.end, next);
                }
            }
            parts.push(inner_doc);
            parts.extend(trailing_parts);
            let mut paren_parts: DocBuf = smallvec![d.text("(")];
            paren_parts.extend(glued);
            return with_lead(d.concat(&[
                d.concat(&paren_parts),
                d.indent(d.concat(&parts)),
                d.hardline(),
                d.text(")"),
            ]));
        }

        // Ordinary comments between this cast's `(` and the inner expression — all
        // block comments here, so they hug inline. A nested cast's own `@type` comment
        // is NOT among them: that cast owns it and prints it itself.
        let interior = self.build_comments_between(open + 1, lead_end, CommentSpacing::Trailing);
        let mut body_parts: DocBuf = smallvec![interior, inner_doc];
        body_parts.extend(trailing_parts);
        let body = d.concat(&body_parts);

        // Object/array literals hug the parens; the inner's own group breaks it.
        if matches!(
            inner.kind,
            ExpressionKind::ObjectExpression(_) | ExpressionKind::ArrayExpression(_)
        ) {
            with_lead(d.concat(&[d.text("("), body, d.text(")")]))
        } else {
            with_lead(d.group(d.concat(&[
                d.text("("),
                d.indent(d.concat(&[d.softline(), body])),
                d.softline(),
                d.text(")"),
            ])))
        }
    }

    /// Build doc for function parameter expression, using FunctionParameter context for patterns
    pub(super) fn build_function_parameter_doc(&self, expr: &Expression) -> DocId {
        match &expr.kind {
            ExpressionKind::ObjectPattern(obj) => self.with_param_decorators(
                obj.decorators(self.view),
                self.build_object_pattern_doc_with_context(
                    obj,
                    expr.span,
                    PatternContext::FunctionParameter,
                ),
                expr.span.start,
            ),
            // For other expressions, use normal doc building
            _ => self.build_expression_doc(expr),
        }
    }

    /// Build doc for expression in call argument context
    ///
    /// Binary/logical expressions get continuation indent when they break:
    /// ```text
    /// fn(
    ///     aaa &&
    ///         bbb,  // extra indent on continuation
    /// )
    /// ```
    ///
    /// Assignment expressions are wrapped in parens for clarity:
    /// `fn((a = b))` not `fn(a = b)`
    pub(super) fn build_arg_expression_doc(&self, expr: &Expression) -> DocId {
        self.build_list_value_doc::<false>(expr)
    }

    /// Build doc for an array element — the argument position's doc
    /// ([`Self::build_arg_expression_doc`]) but for a conditional, whose binaries the
    /// array leaves flush.
    pub(super) fn build_array_element_doc(&self, expr: &Expression) -> DocId {
        self.build_list_value_doc::<true>(expr)
    }

    /// [`Self::build_arg_expression_doc`] (`ARRAY_ELEMENT` false) and
    /// [`Self::build_array_element_doc`] (true): the comma list the value is an element of,
    /// the one axis between the two docs.
    ///
    /// A conditional's binaries read it: prettier's `shouldNotIndent` (`print/binaryish.js`)
    /// leaves a binary whose parent is a conditional flush unless the conditional's own
    /// parent is a return, a throw, a call or a `new`, so a conditional ARGUMENT indents its
    /// binaries' continuations and a conditional array ELEMENT does not.
    ///
    /// A const parameter rather than a runtime one: each list compiles its own copy of the
    /// path, so the argument path's frames — one per nesting level a deep input recurses
    /// through — stay what they are without the axis.
    fn build_list_value_doc<const ARRAY_ELEMENT: bool>(&self, expr: &Expression) -> DocId {
        // Member-chain arg-doc sharing: a chain builds the same group flat and expanded
        // across `conditional_group` candidates; reuse the one build instead of
        // re-recursing (kills the O(4^depth) rebuild — see the `chain_arg_share_active`
        // field doc). The key carries the builder and the `expandLastArg` state, so a hit
        // is byte-identical to a rebuild.
        let builder = if ARRAY_ELEMENT {
            ShareTag::ArrayElement
        } else {
            ShareTag::ArgExpression
        };
        let key = self.chain_share_key(expr, builder);
        self.chain_shared_doc(key, || {
            self.build_list_element_doc(expr.span().start, || {
                self.build_list_value_doc_uncached::<ARRAY_ELEMENT>(expr)
            })
        })
    }

    fn build_list_value_doc_uncached<const ARRAY_ELEMENT: bool>(&self, expr: &Expression) -> DocId {
        // An assignment takes clarity parens here (`fn((a = b))`), and the claim goes
        // BENEATH them: a multi-line block glued to the assignment prints inside the pair,
        // as at every other position that parenthesizes one. Claimed around the pair, the
        // comment sat in front of the `(`, where a `/** @type {T} */` is a JSDoc cast the
        // author never wrote.
        if self.needs_parens(expr, ParenContext::Argument) {
            return self.build_list_value_pair_doc(expr);
        }
        self.build_value_with_outermost_owned_comment(expr, || {
            self.build_list_value_doc_body::<ARRAY_ELEMENT>(expr)
        })
    }

    /// A list element inside the pair it prints ([`Self::build_list_value_doc_uncached`]).
    ///
    /// A comment the author wrote in a stripped shell at either edge of the element prints
    /// outside a pair a region keeps, where the reparse reads it
    /// ([`Printer::build_around_relational_sibling_pair`]:
    /// `fn(a < b, (y && (c > d /* c */)))`). Left inside, it takes one pass per pair to come
    /// out.
    #[inline(never)]
    fn build_list_value_pair_doc(&self, expr: &Expression) -> DocId {
        self.build_around_relational_sibling_pair(expr, || {
            self.d()
                .parens(self.build_pair_interior(expr, || self.build_expression_doc(expr)))
        })
    }

    /// [`Self::build_list_value_doc_uncached`] under the seam's owned-comment claim.
    ///
    /// ⚠️ **The two binaryish arms below REASSEMBLE the chain** — they reach past
    /// `build_expression_doc`, so the owned-comment seam never runs for the argument node
    /// itself and the comment is claimed by the chain's leftmost LEAF instead, *inside* the
    /// chain's group. A multi-line one then force-breaks a chain prettier keeps flat
    /// (`calls/arg_multiline_block_comment_flat`,
    /// `expressions/arrays/element_multiline_block_comment_flat` — array elements share this
    /// builder). The wrapper above is the claim those arms owe, stated once here rather than
    /// per arm.
    fn build_list_value_doc_body<const ARRAY_ELEMENT: bool>(&self, expr: &Expression) -> DocId {
        match &expr.kind {
            // A `Boolean()` coercion's lone argument — the one argument position in
            // prettier's `shouldNotIndent` — arrives marked by its call printer
            // (`Printer::mark_flat_chain`, set at both call-argument entry points), and
            // takes the flat layout through the seam that owns the owned-comment prepend.
            // Read here, at the builder every argument layout shares, rather than at each
            // layout arm: the arms that named a flat builder themselves covered one layout
            // in six.
            ExpressionKind::BinaryExpression(binary)
                if self.flat_chain_target.get() == Some(expr.span) =>
            {
                self.build_flat_chain_expression_doc(expr)
            }
            ExpressionKind::BinaryExpression(binary) => {
                // NOT an opt-in to continuation indent — that is the default now
                // ([`Printer::build_binary_chain_doc`]). This builder differs in GROUP
                // STRUCTURE: it puts each continuation directly in the outer group, so a
                // break forced there breaks every operand, where the default's sub-group
                // lets the continuation re-evaluate and stay flat.
                // TODO: fold into `Printer::build_binary_chain_doc`. A comment-free chain
                // prints the same through either, here and in the `(expr)!` caller
                // (`build_expression_doc_with_indent_on_break`); what is left is the
                // commented chain, whose group this builder closes before the chain hoists
                // a stripped shell's leading run, so an own-line block there
                // (`f((/* c */⏎a || b) && c)`) joins the chain's line where the shared
                // builder keeps the break.
                self.build_binary_chain_doc_indented(binary, expr.span)
            }
            ExpressionKind::ConditionalExpression(cond) if !ARRAY_ELEMENT => {
                // Ternary in call/new args: binary expressions in branches use
                // continuation indent. Matches Prettier's shouldNotIndent = false
                // when grandparent is CallExpression/NewExpression (`shouldNotIndent`, `print/binaryish.js`).
                // An array element is no such grandparent, so its conditional takes the
                // ordinary dispatch below, the binaries flush.
                self.build_conditional_doc_with_binary_test_indent(cond, expr.span)
            }
            // For other expressions, use normal doc building
            _ => self.build_expression_doc(expr),
        }
    }

    /// Build a Doc for an expression with forced expansion (hardlines).
    ///
    /// Used by chain arg formatting when we need the object/array to expand
    /// internally with hardlines so fits() can correctly measure the first line.
    /// For example, `.fn({prop})` should become `.fn({\n  prop,\n})` when expanded.
    ///
    /// ⚠️ The two literal arms reach their builders directly rather than through
    /// [`Self::build_expression_doc`], so the owned-comment seam is theirs to discharge
    /// (`docs/comments.md` hazard 1): a block glued to the `{`/`[` is bound to that node and
    /// printed by its doc, and `build_object_doc_expanded`'s own comment gate asks only about
    /// the object's INTERIOR — a comment one byte before `span.start` is outside every window
    /// it consults, so without the prepend it is DROPPED. The `_` arm needs none:
    /// `build_arg_expression_doc` routes there.
    pub(super) fn build_arg_expression_doc_expanded(&self, expr: &Expression) -> DocId {
        match &expr.kind {
            ExpressionKind::ObjectExpression(obj) => self.prepend_owned_leading_comment(
                expr,
                self.build_object_doc_expanded(obj, expr.span),
            ),
            ExpressionKind::ArrayExpression(arr) => self
                .prepend_owned_leading_comment(expr, self.build_array_doc_expanded(arr, expr.span)),
            // For other expressions, use normal doc building
            _ => self.build_arg_expression_doc(expr),
        }
    }

    //
    // TypeScript Type Assertions
    //

    /// Build a Doc for a TypeScript angle-bracket type assertion: `<Type>expr`
    fn build_ts_type_assertion_doc(
        &self,
        type_assert: crate::ast::TSTypeAssertion,
        type_assert_span: Span,
    ) -> DocId {
        let expression = self.view.expr(type_assert.expression);
        let d = self.d();
        let expr_needs_parens =
            self.needs_parens_at_operand_end(expression, ParenContext::AngleBracketAssertion);
        // Cast boundary positions: `<` … type … `>` … expression. The `>` is found
        // past any comment that itself contains a `>` (`<T /* > */>`).
        let open_pos = type_assert_span.start; // the `<`
        let angle_end = open_pos + 1; // after `<`
        // The `<`→type gap is a keyword→value head like `as`'s, resolved by the same seam
        // ([`Printer::keyword_value_head`]): a transparent one-member composite is its
        // member (the `|` dropped, its head gap folded into this one), a redundant shell
        // holding a breaking leading run strips with its run handed to this gap — window
        // and claim together — and an alone-on-line format-ignore directive freezes the
        // type verbatim. The broken-cast path below keeps a run own-line
        // (`build_leading_comments_multiline`), so each answer slots in as the type doc.
        // Without it the cast built the composite by its own leading-pipe rule, which
        // under a surviving `|` strips a function-type member's shell and does not
        // reparse. `build_type_doc`, not the annotation's value builder: a union cast
        // type prints flat (see below).
        let head = self.keyword_value_head(angle_end, self.view.ty(type_assert.type_annotation));
        let type_start = head.value_start;
        let type_end = self.view.ty(type_assert.type_annotation).span().end;
        let expr_start = expression.span().start;
        let close_angle = self.find_assertion_close_angle(type_end, expr_start);
        let type_doc = self.build_keyword_value_doc_with(&head, TrailingBlock::Inline, |value| {
            self.build_type_doc(value)
        });

        // Comments in the cast stay where the author wrote them. Block comments hug
        // inline (`</* c */ T>`, `<T /* c */>`, `<T>/* c */ expr`); a `//` runs to
        // end-of-line, so it forces the cast to break — and where prettier relocates
        // it across the `<`/`>` boundary, tsv preserves position. See
        // conformance_prettier_ts_comments.md §Comment relocation (Angle-bracket type assertion)
        // and the `type_assertion_line_comment` /
        // `type_assertion_close_own_line_comment` divergence fixtures.
        let cast_doc = if self.has_line_comments_between(angle_end, type_start)
            || self.has_line_comments_between(type_end, close_angle)
        {
            self.build_assertion_broken_cast(open_pos, type_start, type_end, close_angle, type_doc)
        } else {
            // Mirror Prettier's `printTypeAssertion`: the cast `<Type>` is its own
            // group, breaking after `<` with the type on an indented line and `>`
            // back at the outer indent. Crucially, a union cast type prints *flat* on
            // that line — Prettier's `shouldIndentUnionType` returns false for
            // `TSTypeAssertion`, so it never gets the leading-`|` hanging indent that
            // `as`/`satisfies` casts use (see `build_union_hanging_indent_doc`).
            // The `<`→type gap takes the RUN-level reading a keyword→value gap takes: a
            // broke-after run holding a multi-line block
            // ([`Printer::broke_after_run_holds_multiline_block`]) cannot print flat, so
            // every separator the author broke opens and the type drops below the run —
            // which is prettier's own form here, at the bare authoring too. The
            // per-comment `Trailing` spacing below answers with a space for both halves of
            // `/* a⏎b */ /* c */⏎T` (the first is glued, the second single-line) and welded
            // the type onto the run's closing line; the shelled twin, whose stripped shell
            // hands this gap the same run, then converged only on its second pass.
            let comments_doc = if self.broke_after_run_holds_multiline_block(angle_end, type_start)
            {
                self.build_trailing_comments_hang_next(angle_end, type_start)
            } else {
                self.build_comments_between(angle_end, type_start, CommentSpacing::Trailing)
            };
            let before_close_doc = self.build_comments_between_filtered(
                type_end,
                close_angle,
                CommentSpacing::Leading,
                CommentFilter::BlockOnly,
            );
            // tsc never splits a `<<` token at an assertion, so an asserted type that opens
            // with its own `<` (a generic function type) takes a SPACE after the cast's `<`
            // while the two share a line; broken, it is the same line break
            // ([`Printer::angle_open_meets_angle`]).
            let open_gap = if self.angle_open_meets_angle(angle_end, head.value_type) {
                d.line()
            } else {
                d.softline()
            };
            d.group(d.concat(&[
                d.text("<"),
                d.indent(d.concat(&[open_gap, comments_doc, type_doc, before_close_doc])),
                d.softline(),
                d.text(">"),
            ]))
        };

        // A comment in a shell below a pair the operand prints in leads the whole operand
        // from the `>`→operand gap, ahead of that pair, which is where the reparse reads it
        // (`Printer::left_spine_run_claim`): the gap runs to the claimed region's end. So
        // does a run the operand's doc would OPEN with on a line of its own, pair or no pair:
        // printed by the operand, it lands glued to the `>`, where the reparse reads it as
        // this gap's — the `await`→operand rule (`Printer::build_await_doc`).
        let claim =
            self.left_spine_run_claim(type_assert_span, close_angle + 1, expression, || {
                expr_needs_parens || self.left_spine_shell_has_own_line_comment(expression)
            });
        let gap_end = claim.map_or(expr_start, |claim| claim.region.end.max(expr_start));
        // A run the claim declines ([`Printer::left_spine_declined_run_leads`]: an honored
        // directive stays with the construct that freezes) still opens the operand's doc on
        // its own line, so the operand drops to the continuation line a claimed run takes.
        let unclaimed_run_hangs = claim.is_none() && self.left_spine_declined_run_leads(expression);
        // The `>`→operand value head ([`Printer::value_head_frozen_span`]): an own-line
        // directive in the gap freezes the whole operand, as at `await`→operand. The pair the
        // operand needs is the PRINTER's and stays outside the slice.
        let frozen = self.value_head_frozen_span(close_angle + 1, expression.span());
        self.with_left_spine_claim(claim, || {
            // The operand→`)` gap: what the author wrote inside the operand's grouping
            // shell, before the assertion's own end (`<T>(x /* c */)`). The parser strips
            // such a shell, and the assertion's span is what ends at that `)` — so no
            // enclosing gap can reach these comments and nothing printed them. tsv RETAINS
            // the shell for them, on the criterion the `as`/`satisfies` operand shell
            // already uses: a shell is redundant only when the stripped form can still
            // express the comment's position, and here it cannot — stripping hands the
            // comment to the statement's terminator gap, which puts it after the `;`
            // (`<T>x; /* c */`), no longer trailing the operand it was written against, and
            // not even a fixed point on the way there. An empty gap still strips, so the
            // retention is the comment's doing (`build_paren_operand_comment_doc` → `None`).
            // See conformance_prettier_ts_comments.md §Comment relocation
            // (Angle-bracket assertion operand shell).
            let operand_gap_start = expression.span().end;
            let operand_gap_end = type_assert_span.end;
            let retains_shell =
                self.has_comments_to_emit_between(operand_gap_start, operand_gap_end);

            // A retained shell is a *breaking* paren, so its operand takes the continuation
            // indent one gives — the non-null operand's rule. Without it a binary operand's
            // continuation lines snap back to the enclosing indent, outside the `(` that is
            // now being printed around them.
            let build_inner = || {
                if let Some(frozen) = frozen {
                    self.build_frozen_expression_doc(expression, frozen)
                } else if retains_shell {
                    self.build_expression_doc_with_indent_on_break(expression)
                } else {
                    self.build_expression_doc(expression)
                }
            };
            // A MULTI-LINE block the operand OWNS prints just inside the `(`, outside the
            // operand's own group ([`Printer::build_value_with_outermost_owned_comment`]).
            // BOTH pairs count: the precedence one below and the shell the operand→`)` gap
            // retains — either encloses the comment, and the shell's body is the one the
            // `retains_shell` branch prints, so a claim taken only for `expr_needs_parens`
            // would miss `<T>(/* c⏎d */ b + c + d /* t */)`.
            let inner_expr = if retains_shell || expr_needs_parens {
                self.build_value_with_outermost_owned_comment(expression, build_inner)
            } else {
                build_inner()
            };
            let expr_doc = if expr_needs_parens {
                self.build_operand_pair_doc(expression, inner_expr)
            } else {
                inner_expr
            };

            // A line comment after `>` drops the expression to a continuation line one
            // indent in (prettier instead relocates it into the cast — a divergence).
            // Each comment holds its position: a same-line `<T> // c` trails the `>`,
            // an own-line comment keeps its own line leading the expression
            // (`build_trailing_gap_comments`). A block comment in the gap stays
            // inline ahead of the expression.
            //
            // TODO: a binary-expression operand that *breaks across lines* misaligns — its
            // first operand sits at this `indent` level but the chain's continuation `line`s
            // snap back to the enclosing assignment-level indent (binary chains take their
            // continuation indent from the parent context, not a nested `indent`), so
            // `aaaa ||` lands one level deeper than `bbbb ||`. Idempotent and lossless, and
            // only reachable via cast + after-`>` line comment + a wrapping binary operand
            // (absent from any real corpus). A real fix means threading parent-indent context
            // into the chain printer — out of scope here. No fixture guards it on purpose:
            // `input.svelte` must be idempotent, so it could only bake the misaligned output
            // in as canonical, sanctioning a known imperfection as a deliberate divergence —
            // which the fixture rules forbid. The fix is to align it, after which an ordinary
            // fixture follows.
            // A resolved freeze always takes this arm, a block directive too: the inline arms
            // below glue the run to the `>`, where a directive is inert and the freeze would be
            // lost on the next pass.
            if self.has_line_comments_between(close_angle + 1, gap_end)
                || unclaimed_run_hangs
                || frozen.is_some()
            {
                let trailing = self.build_trailing_gap_comments(close_angle + 1, gap_end);
                // The retained shell supplies the operand's pair, so its body is the bare
                // expression — `expr_needs_parens` would make it a second one. The
                // `>`→operand comments are already in `trailing`, so they stay out of it.
                let operand_doc = self
                    .build_paren_operand_comment_doc(
                        operand_gap_start,
                        operand_gap_end,
                        inner_expr,
                        ")",
                    )
                    .unwrap_or(expr_doc);
                return d.concat(&[
                    cast_doc,
                    d.indent(d.concat(&[d.concat(&trailing), d.hardline(), operand_doc])),
                ]);
            }

            // A block comment after `>` leads the expression in every layout branch
            // below, so fold it onto the cast once rather than into each branch.
            let after_close_doc = self.build_comments_between_filtered(
                close_angle + 1,
                gap_end,
                CommentSpacing::Trailing,
                CommentFilter::BlockOnly,
            );

            // A retained shell carries its own parens, so it bypasses the cast's break
            // shell below rather than nesting inside it. The `>`→operand comments go
            // INSIDE it, where the author wrote them (`<T>(/* c */ x /* d */)`) — emitting
            // them onto the cast would move them out of the very parens being kept.
            // `None` falls THROUGH to the layouts below rather than defaulting to the body:
            // it means the gap had nothing to emit, and the body alone would have skipped
            // both `expr_needs_parens` and the cast's break shell.
            if retains_shell {
                // The operand has one rendering here, so both layouts take the same body.
                let body = d.concat(&[after_close_doc, inner_expr]);
                if let Some(shell) = self.build_paren_operand_comment_doc(
                    operand_gap_start,
                    operand_gap_end,
                    body,
                    ")",
                ) {
                    return d.concat(&[cast_doc, shell]);
                }
            }

            let cast_group = d.concat(&[cast_doc, after_close_doc]);

            // `shouldBreakAfterCast`: object/array-literal expressions hug the cast
            // (they expand themselves), everything else may break the expression into
            // its own parenthesized block before the cast group itself breaks.
            let should_break_after_cast = !matches!(
                expression.kind,
                ExpressionKind::ArrayExpression(_) | ExpressionKind::ObjectExpression(_)
            );

            if should_break_after_cast {
                // The `>`→operand block leads the OPERAND, so when the operand breaks into its
                // own parens the comment goes inside them, ahead of the operand on its line
                // (`<T>(⏎\t/* c */ a⏎)`), as prettier prints it. Welded onto the cast instead,
                // it would sit outside the parens it leads into and the conditional group would
                // measure `<T>/* c */ (` as the broken form's first line.
                // That pair is a region's too, so its operand takes no second one inside it.
                let broken_operand = if self
                    .operand_pair_is_the_regions(expression, ParenContext::AngleBracketAssertion)
                {
                    inner_expr
                } else {
                    expr_doc
                };
                let expr_contents = d.group_break(d.concat(&[
                    d.if_break(d.text("("), d.empty()),
                    d.indent(d.concat(&[d.softline(), after_close_doc, broken_operand])),
                    d.softline(),
                    d.if_break(d.text(")"), d.empty()),
                ]));
                d.conditional_group(&[
                    d.concat(&[cast_group, expr_doc]),
                    d.concat(&[cast_doc, expr_contents]),
                    d.concat(&[cast_group, expr_doc]),
                ])
            } else {
                d.group(d.concat(&[cast_group, expr_doc]))
            }
        })
    }

    /// Build a forced-break cast `<Type>` that preserves line comments in place.
    ///
    /// Used when a `//` sits between `<` and the type, or between the type and `>`
    /// — it runs to end-of-line, so the cast can't stay inline. Each comment holds
    /// the position the author gave it: a same-line `< // c` is pulled onto the `<`
    /// line (`delimiter_line_comment_prefix`, the open-delimiter family — prettier
    /// relocates it to its own line); own-line comments after `<` sit on their own
    /// lines; a trailing-type `T // c` stays on the type line and an own-line
    /// comment before `>` keeps its own line (`build_trailing_gap_comments`).
    /// See conformance_prettier_ts_comments.md §Comment relocation (Angle-bracket type assertion).
    ///
    /// Positions are the caller's already-computed cast boundaries, in source order:
    /// `open_pos` is the `<`, `type_start`/`type_end` bound the type, `close_angle`
    /// is the `>`. Taking them explicitly keeps this a pure doc assembler with no
    /// `TSTypeAssertion` dependency or re-derivation.
    fn build_assertion_broken_cast(
        &self,
        open_pos: u32,
        type_start: u32,
        type_end: u32,
        close_angle: u32,
        type_doc: DocId,
    ) -> DocId {
        let d = self.d();
        let angle_end = open_pos + 1; // after `<`
        let (angle_prefix, angle_pull_pos) =
            self.delimiter_line_comment_prefix(open_pos, type_start);
        let leading = self.build_leading_comments_multiline(angle_end, type_start, angle_pull_pos);
        let trailing = self.build_trailing_gap_comments(type_end, close_angle);
        // `group_break`, not a bare concat: this is the already-broken form, and saying
        // so contains the leading run's soft `line` (prettier's `printLeadingComment`)
        // here rather than letting it escape to the enclosing assignment group — which
        // would measure it against that group and wrongly pull the type up onto the
        // comment's line. Prettier gives the cast no per-element group, so the `line`
        // rides the broken group and breaks. The sibling angle/paren lists
        // (type params, type args, function-type params) are already grouped by their
        // own callers, which is why they land on the break without this.
        d.group_break(self.build_delimited_doc(
            d.text("<"),
            angle_prefix,
            d.indent(d.concat(&[
                d.hardline(),
                d.concat(&leading),
                type_doc,
                d.concat(&trailing),
            ])),
            d.hardline(),
            d.text(">"),
        ))
    }

    /// Whether an `as` / `satisfies` operand printed without its grouping shell takes a pair
    /// of its own ahead of it.
    ///
    /// An `async` operand keeps its pair at every position: bare, `async as T` /
    /// `async satisfies T` puts a same-line word after `async`, which acorn reads as an async
    /// arrow head (`async as => …`) and then rejects — tsc and tsv read the cast. A name
    /// question, so it lives here rather than in `needs_parens`, which sees no source.
    fn binary_cast_operand_needs_parens(&self, expression: &Expression) -> bool {
        self.needs_parens(expression, ParenContext::TypeAssertion)
            || matches!(
                &expression.kind,
                ExpressionKind::Identifier(id)
                    if self.with_ident_name(id, |name| name == "async")
            )
    }

    /// [`Self::build_binary_cast_doc`]'s reading of its operand→keyword gap and its operand's
    /// grouping shell, decided without building — the one reading the builder and the hug
    /// gate ([`Self::cast_shell_run_leads`]) both take, so neither the keyword search nor the
    /// shell decision can drift between them.
    ///
    /// The operand→keyword gap is ASI-sensitive — `as`/`satisfies` may not start a line — so
    /// a comment that spans lines keeps the operand's grouping parens rather than being
    /// inlined (`asi_gap_needs_parens`), and the shell's own `(`→operand gap is emitted with
    /// it (nothing else emits it). One gap scan serves both arms: a cast is
    /// ubiquitous, and the shell question and the builder's inline emission would otherwise
    /// each open with the same binary search over `[expr_end, kw)`. The shell's two triggers
    /// are each implied by a term of the plan's guard: its trailing trigger needs a comment
    /// IN that gap, and its leading trigger needs a `(` BEFORE the operand, which needs room
    /// for one.
    ///
    /// `type_annotation` is the cast's type as the builder prints it
    /// ([`Printer::transparent_value`]).
    fn binary_cast_shell(
        &self,
        cast_start: u32,
        expression: &Expression,
        type_annotation: &TSType,
        keyword: &'static str,
    ) -> BinaryCastShell {
        let expr_end = expression.span().end;
        let keyword_pos =
            self.find_keyword_in_range(expr_end, type_annotation.span().start, keyword);
        let gap_has_comments =
            keyword_pos.is_some_and(|kw| self.has_comments_to_emit_between(expr_end, kw));
        let plan = keyword_pos
            .filter(|_| gap_has_comments || cast_start < expression.span().start)
            .map(|kw| {
                self.asi_operand_shell_plan(cast_start, expression, kw, ParenContext::TypeAssertion)
            });
        BinaryCastShell {
            keyword_pos,
            gap_has_comments,
            plan,
        }
    }

    /// Whether a comment prints ahead of a cast's first printed token from INSIDE the cast's
    /// span: the leading run of a stripped grouping shell around an `as` / `satisfies`
    /// operand that prints bare, which [`Self::build_binary_cast_doc`] places ahead of the
    /// operand (`(/* c */ function () {}) as T` prints `/* c */ function () {} as T`), and
    /// the operand's own leading run under a nested cast the same way.
    ///
    /// The **on-page** half of a hug gate's leading-comment question that a gap scan bounded
    /// at the argument's span start cannot see (`docs/comments.md` hazard 2): prettier's
    /// `shouldExpandLastArg` refuses an argument with a leading comment, and on the reparse
    /// the printed run IS one — so a gate that read only the `(`→argument gap would hug on
    /// the first pass and break out on the second. Nothing prints ahead of the run when the
    /// operand takes a pair of its own (a required arrow shell — `(/* c */ (e) => {})
    /// as T`), when the cast keeps the shell or composes a sequence's pair around the run
    /// ([`AsiShellPlan`]'s `kind`), or ahead of a `<T>` assertion's `<`: each prints a token
    /// first, and the comment follows it.
    ///
    /// Inlined to its kind test, so every argument that is no `as` / `satisfies` — nearly
    /// all of them, at every hug gate — pays no call.
    #[expect(
        clippy::inline_always,
        reason = "a kind test: a call would only wrap it"
    )]
    #[inline(always)]
    pub(in crate::printer) fn cast_shell_run_leads(&self, arg: &Expression) -> bool {
        matches!(
            arg.kind,
            ExpressionKind::TSAsExpression(_) | ExpressionKind::TSSatisfiesExpression(_)
        ) && self.cast_shell_run_leads_walk(arg)
    }

    /// [`Self::cast_shell_run_leads`] past its kind test: the walk down the cast chain.
    #[inline(never)]
    fn cast_shell_run_leads_walk(&self, arg: &Expression) -> bool {
        let mut node = arg;
        loop {
            let (operand, type_annotation, keyword) = match &node.kind {
                ExpressionKind::TSAsExpression(cast) => {
                    (cast.expression, cast.type_annotation, "as")
                }
                ExpressionKind::TSSatisfiesExpression(cast) => {
                    (cast.expression, cast.type_annotation, "satisfies")
                }
                _ => return false,
            };
            let operand = self.view.expr(operand);
            let cast_start = node.span().start;
            if cast_start == operand.span().start {
                node = operand;
                continue;
            }
            if self.binary_cast_operand_needs_parens(operand) {
                return false;
            }
            let shell = self.binary_cast_shell(
                cast_start,
                operand,
                self.transparent_value(self.view.ty(type_annotation)),
                keyword,
            );
            if shell.plan.is_some_and(|plan| plan.kind.prints_pair()) {
                return false;
            }
            if self.has_comments_on_page_between(cast_start, operand.span().start) {
                return true;
            }
            node = operand;
        }
    }

    /// Build a Doc for a TypeScript binary cast expression — `expr as Type` or
    /// `expr satisfies Type`. Mirrors Prettier's `printBinaryCastExpression`,
    /// which prints both with one function (`isSatisfiesExpression ? "satisfies" : "as"`).
    ///
    /// `keyword` is the bare keyword (`"as"` / `"satisfies"`).
    ///
    /// Comments are preserved where the author wrote them — between the
    /// expression and the keyword, and between the keyword and the type. `as
    /// const` is no exception: its `const` is treated like any other cast type.
    /// (Prettier relocates an `as const` inner comment before the whole
    /// expression; tsv keeps it in place — a documented divergence.)
    fn build_binary_cast_doc(
        &self,
        expression: &Expression,
        type_annotation: &TSType,
        keyword: &'static str,
        cast_start: u32,
    ) -> DocId {
        let d = self.d();
        let mut parts = d.pooled_docbuf();

        // A transparent one-member composite is its member here, the `|` dropped and its
        // head gap folded into the keyword→type gap ([`Printer::transparent_value`]).
        let type_annotation = self.transparent_value(type_annotation);
        let expr_end = expression.span().end;
        let type_start = type_annotation.span().start;
        let BinaryCastShell {
            keyword_pos,
            gap_has_comments,
            plan,
        } = self.binary_cast_shell(cast_start, expression, type_annotation, keyword);
        // The paren frame supplies whatever parens the cast itself needs, so a kept shell
        // emits no second pair.
        let shell = match (keyword_pos, plan) {
            (Some(kw), Some(plan)) => {
                self.build_planned_asi_operand_shell_doc(plan, expression, kw)
            }
            _ => AsiOperandShell::Bare(None),
        };

        match shell {
            AsiOperandShell::Shell(shell) => parts.push(shell),
            AsiOperandShell::Bare(shell_run) => {
                let needs_parens = self.binary_cast_operand_needs_parens(expression);
                if needs_parens {
                    parts.push(d.text("("));
                }
                // The stripped shell's glued block leads the operand inside whatever pair the
                // operand keeps — where the reparse, which owns it, prints it too.
                if let Some(run) = shell_run {
                    parts.push(run);
                }
                // A ternary operand reached from one of prettier's `ancestorNameMap` value
                // positions expands its parens instead of hanging the `?`/`:` arms — the
                // shape a member base already takes. See `mark_ternary_extra_indent`.
                let expands = needs_parens && self.ternary_takes_extra_indent(expression);
                // A pair the printer adds here prints the operand's trailing stripped-shell
                // blocks after its `)`, where the reparse reads them
                // ([`Printer::minted_pair_trailing_region`]); the claim keeps the operand's own
                // trailing emitters from printing them inside.
                let minted_region = needs_parens
                    .then(|| {
                        self.minted_pair_trailing_region(
                            expression,
                            operators::MintedPairFollower::Keyword,
                        )
                    })
                    .flatten();
                let outer_claim =
                    minted_region.map(|r| self.claimed_right_spine_run.replace(Some(r)));
                // A MULTI-LINE block the operand OWNS prints just inside the `(`, outside the
                // operand's own group ([`Printer::build_value_with_outermost_owned_comment`]);
                // left inside, its body's forced break explodes an operand prettier keeps flat.
                // Asked only where the pair is KEPT — see that seam's ⚠️.
                // The cast's own erased-paren freeze: `cast_start` opens at the grouping `(`
                // the parser dropped, so an alone-on-line directive inside it is the cast's to
                // honor ([`Printer::build_left_spine_operand_doc`]).
                // The keyword follows the operand, pair or not
                // ([`Printer::with_tight_follower_operand`]).
                let operand = self.build_left_spine_operand_doc(
                    cast_start,
                    expression,
                    FrozenOperandPair::Emitted,
                    || {
                        self.with_tight_follower_operand(expression.span(), || {
                            if needs_parens {
                                self.build_expression_doc_claiming_outermost(expression)
                            } else {
                                self.build_expression_doc(expression)
                            }
                        })
                    },
                );
                if let Some(outer) = outer_claim {
                    self.claimed_right_spine_run.set(outer);
                }
                parts.push(if expands {
                    self.build_expanding_parens_body_doc(operand)
                } else {
                    operand
                });
                if needs_parens {
                    parts.push(d.text(")"));
                }
                if let Some(region) = minted_region {
                    self.append_trailing_paren_comments(&mut parts, region.start, region.end);
                }

                // Comments between expression and keyword → place before the keyword. Skip the
                // `empty()` child on the comment-free `expr as` gap (ubiquitous). Byte-identical.
                if gap_has_comments && let Some(kw_pos) = keyword_pos {
                    parts.push(self.build_inline_comments_between_doc(expr_end, kw_pos));
                }
            }
        }

        // A comment between the keyword and the type that can't be inlined forces the
        // type onto the next line, keeping the comment with the cast: a line comment
        // (inlining would let `//` swallow the type — `x as // c A`), or a multiline
        // block comment. A single-line block comment (own-line, trailing, or glued)
        // collapses inline (`x as /* c */ A`). Applies uniformly, including `as const`.
        // See as_satisfies_value_line_comment / as_satisfies_value_own_line_block_comment.
        if let Some(kw_pos) = keyword_pos {
            let kw_end = kw_pos + keyword.len() as u32;
            // An alone-on-line format-ignore directive in the keyword→type gap freezes
            // a non-composite cast type verbatim (`single_child_frozen`; a
            // union/intersection type declines and freezes via its own leading-run
            // walk). The frozen path keeps the UNWIDENED window — an in-shell
            // directive stays on the ordinary paths — and the directive keeps its own
            // line (`append_keyword_value_line_comments` preserves own-line comments;
            // a keyword-trailing placement is inert, so the relocated form would lose
            // the freeze on the second pass). `head.frozen` joins the routing below so
            // a block-spelling alone-on-line directive takes the own-line branch too.
            // A redundant paren shell holding a leading line-comment run (`x as (// c\n A)`,
            // and the double-nested form) strips to the same hang the bare `x as // c\n A`
            // settles on — the shared keyword→value seam routes it so the paren form is
            // idempotent. Without this the gate below measures the OUTER paren and the
            // comment inside it is invisible, so the inline path relocates it at a differing
            // indent (a non-idempotency). A mixed (leading block) or trailing shell hoists
            // losslessly too — the leading run below, the trailing comment via
            // `with_stripped_paren_trailing`.
            let head = self.keyword_value_head(kw_end, type_annotation);
            // A line comment or multiline block hangs the type on its own line; a
            // single-line block comment collapses inline (the fall-through below).
            // Prettier relocates the collapsed comment before the keyword instead.
            //
            // The gate is the shared keyword→value one ([`Printer::keyword_value_hang_doc`]),
            // as at the annotation `:` and the function type's `=>`: a comment that forces
            // its own line, OR a block run the author BROKE AFTER whose break is forced
            // ([`Printer::breaking_value_leading_run`] — a multi-line block anywhere in the
            // run, or a type that breaks on its own). Asking only the first left the run
            // whose multi-line block is glued ahead of a single-line one
            // (`as /* a⏎b */ /* c */⏎T`) to the flat fall-through, which welded the type onto
            // the block's closing line — and once the shell claim widened to that run, the
            // shelled authoring took the hang on pass 1 and the weld on pass 2 (F1).
            // A cast is a value position: a trailing block lifted from the shell defers past
            // the statement `;` (`x as // c\n\tA; /* t */`), matching the declarator's own
            // value→`;` trailing handling.
            let hang_type_doc = if head.frozen {
                Some(self.build_keyword_value_doc(&head, TrailingBlock::Deferred))
            } else {
                self.keyword_value_hang_doc(kw_end, head.value_start, || {
                    self.build_keyword_value_doc(&head, TrailingBlock::Deferred)
                })
            };
            if let Some(type_doc) = hang_type_doc {
                parts.push(d.text(" "));
                parts.push(d.text(keyword));
                self.append_keyword_value_line_comments(
                    &mut parts,
                    kw_end,
                    head.value_start,
                    type_doc,
                );
                return d.concat(&parts);
            }
        }

        // Strip redundant comment-free parens so `(A | B)` / `(A & B)` cast types
        // get the same hanging layout as the bare form (prettier strips them too).
        let value_type = self.unwrap_redundant_parens(type_annotation);

        // Union cast types break after the keyword with a hanging indent.
        if let Some(tail) =
            self.cast_union_hanging_tail(keyword, keyword_pos, value_type, type_start)
        {
            parts.push(tail);
            return d.concat(&parts);
        }

        // Intersection cast types: the first member hugs the keyword, continuations
        // wrap with a hanging indent (mirrors the type-alias / annotation layout).
        if let Some(tail) =
            self.cast_intersection_hanging_tail(keyword, keyword_pos, value_type, type_start)
        {
            parts.push(tail);
            return d.concat(&parts);
        }

        parts.push(d.text(" "));
        parts.push(d.text(keyword));
        parts.push(d.text(" "));

        // Comments between keyword and type → kept in place, trailing the keyword
        // (uniform for every cast type, including `as const`).
        if let Some(kw_pos) = keyword_pos {
            let kw_end = kw_pos + keyword.len() as u32;
            // A cast is a value position. When the type is a redundant paren shell whose
            // trailing gap holds a block comment (`as (Z /* t */)`, `as (/* b */ Z /* t */)`,
            // and the double-nested forms — but no leading *line* comment, which hangs via
            // the branch above), strip the shell and defer that trailing block past the
            // statement `;` (`as Z; /* t */`) via `with_stripped_paren_trailing`, matching
            // the declarator's own value→`;` handling so the paren form is idempotent in one
            // pass. A leading block still trails the keyword inline. Without the defer the
            // cast emits the block before the `;` and the next pass relocates it.
            //
            // ⚠️ A trailing **line** comment declines the strip entirely
            // (`paren_retains_for_trailing_run`): a `//` deferred past the `;` lands on the
            // statement's own trailing line, welding with a comment authored in the
            // declarator's gap (`as (F // c4⏎) // c5` → `as F; // c4 // c5`, the second
            // `//` becoming text of the first). This is the cast's own second path to the
            // strip — the hang seam above is the first — and the retain rule has to be
            // asked at both. The two are genuinely different rules (that one hangs on a
            // leading `//`, this one defers a trailing block past the `;`) sharing one
            // precondition, not a duplicate.
            //
            // The cast peels a shell in a THIRD place — `unwrap_redundant_parens` above,
            // feeding the union / intersection hanging tails — and that one needs no ask:
            // it peels only a shell with no comments in either gap
            // (`paren_inner_comment_flags == (false, false)`), so it can never reach one
            // the retain rule retains. Satisfying the precondition structurally is the
            // stronger form; a fourth path that peels a COMMENTED shell has to ask.
            let inner = unwrap_parenthesized(self.view, type_annotation);
            if inner.span() != type_annotation.span()
                && !self.paren_retains_for_trailing_run(type_annotation)
                && self.has_comments_to_emit_between(inner.span().end, type_annotation.span().end)
            {
                for comment in self.comments_to_emit_between(kw_end, inner.span().start) {
                    parts.push(self.build_comment_doc(comment));
                    parts.push(d.text(" "));
                }
                parts.push(self.build_hang_value_doc(
                    type_annotation,
                    inner,
                    TrailingBlock::Deferred,
                ));
            } else {
                // Skip the `empty()` child on the comment-free `as Type` gap. Byte-identical.
                if self.has_comments_to_emit_between(kw_end, type_start) {
                    parts.push(self.build_comments_between(
                        kw_end,
                        type_start,
                        CommentSpacing::Trailing,
                    ));
                }
                parts.push(self.build_type_doc(type_annotation));
            }
        } else {
            parts.push(self.build_type_doc(type_annotation));
        }

        d.concat(&parts)
    }

    /// The keyword-plus-type tail for an `as`/`satisfies` cast when the cast type
    /// is a non-hugging union: it breaks after the keyword with a hanging indent
    /// (Prettier's `shouldIndentUnionType`). `keyword` is the bare keyword
    /// (`"as"` / `"satisfies"`).
    ///
    /// Returns `None` to fall through to the caller's inline layout — for
    /// non-union or hugging types. A block comment between the keyword and the
    /// union rides inside the hang (`build_union_hanging_indent_doc`): glued to the
    /// first member it declines the hug and lands after the pipe (`x as⏎\t| /* c */
    /// {…}⏎\t| null`, `union_hug_gap_block_comment_cast`), otherwise it leads the union
    /// on its own line. Prettier relocates a block the author broke after across the
    /// keyword (`x /* c */ as {`) — a comment-position divergence tsv keeps.
    fn cast_union_hanging_tail(
        &self,
        keyword: &'static str,
        keyword_pos: Option<u32>,
        type_annotation: &TSType,
        type_start: u32,
    ) -> Option<DocId> {
        // The discriminant first: it is free, and the overwhelmingly common cast
        // (`x as Foo`) is not a union — it paid a binary search only to learn that.
        // Deliberately a guard here rather than moving the gap search below
        // `build_union_hanging_indent_doc`: that function BUILDS the union doc before
        // it can return, so a reorder would build-then-discard on a commented gap.
        // This mirrors its own first check exactly (a bare match on the type, no paren
        // unwrapping), so it only ever retires work the callee would redo.
        if !matches!(type_annotation, TSType::Union(_)) {
            return None;
        }
        let keyword_len = keyword.len() as u32;
        // The seam's gap opens at the keyword's end; with no keyword position on hand
        // the gap is empty by construction and opens at the type itself.
        let gap_start = keyword_pos.map_or(type_start, |pos| pos + keyword_len);
        let hanging = self.build_union_hanging_indent_doc(gap_start, type_annotation)?;
        let d = self.d();
        Some(d.concat(&[d.text(" "), d.text(keyword), hanging]))
    }

    /// The keyword-plus-type tail for an `as`/`satisfies` cast when the cast type
    /// is an intersection: the first member hugs the keyword, continuation members
    /// wrap with a hanging indent (via the shared `intersection_hanging_with_indent`,
    /// the same layout the type-alias RHS arm uses).
    ///
    /// Returns `None` to fall through to the caller's inline layout — for
    /// non-intersection types, or when a comment sits between the keyword and the
    /// type.
    fn cast_intersection_hanging_tail(
        &self,
        keyword: &'static str,
        keyword_pos: Option<u32>,
        type_annotation: &TSType,
        type_start: u32,
    ) -> Option<DocId> {
        // Discriminant before the gap search: it is free, and both checks only ever
        // `return None`, so the order is unobservable. The overwhelmingly common cast
        // (`x as Foo`) is not an intersection, and paid a binary search to learn it.
        let TSType::Intersection(i) = type_annotation else {
            return None;
        };
        let keyword_len = keyword.len() as u32;
        if keyword_pos
            .is_some_and(|pos| self.has_comments_to_emit_between(pos + keyword_len, type_start))
        {
            return None;
        }
        let d = self.d();
        let body = self.intersection_hanging_with_indent(i);
        Some(d.concat(&[d.text(" "), d.text(keyword), d.text(" "), body]))
    }

    /// Build a Doc for a TypeScript instantiation expression
    fn build_ts_instantiation_doc(
        &self,
        inst_expr: &crate::ast::TSInstantiationExpression,
        span: Span,
    ) -> DocId {
        let expression = self.view.expr(inst_expr.expression);
        let d = self.d();
        let mut parts: DocBuf = DocBuf::new();
        // The shared operand-shell seam also emits the `^`→expression gap — the
        // authored `(`'s interior, which no other emitter reaches. The `!` spelling of a
        // sealed chain (`(a?.b)!<T>`) is the sealed shell's own builder; every other
        // operand asks the position, through the context the left-spine walk reads too
        // ([`Self::instantiation_operand_prints_pair`]).
        let operand_doc = match self.build_sealed_non_null_paren_doc(expression) {
            Some(sealed_doc) => sealed_doc,
            None => self.build_shell_operand_doc(
                span.start,
                expression,
                self.instantiation_operand_context(inst_expr, span),
            ),
        };
        parts.push(operand_doc);
        // Preserve comments between expression and type args: `fn/* c */ <string>`
        let expr_end = expression.span().end;
        let ta_start = inst_expr.type_arguments.span.start;
        if let Some(doc) = self.build_name_to_type_params_comments_opt(
            expr_end,
            ta_start,
            CommentSpacing::Trailing,
        ) {
            parts.push(doc);
        }
        parts.push(self.build_type_parameter_instantiation_doc(&inst_expr.type_arguments));
        d.concat(&parts)
    }

    /// Whether an instantiation's operand prints inside a pair — the one its position asks
    /// for ([`Self::instantiation_operand_context`]), whose `source_pair` already names a
    /// sealed chain, the `!` spelling the builder routes to
    /// [`Self::build_sealed_non_null_paren_doc`] included. Where none stands, the builder
    /// strips the operand's grouping shell and prints its run AHEAD of the operand, which is
    /// what makes the instantiation a step of the left-spine walk
    /// ([`Printer::hoisted_left_side_child`]); where one does, the run stays inside it.
    /// The builder and this read the same context, so they cannot part on the pair.
    pub(in crate::printer) fn instantiation_operand_prints_pair(
        &self,
        inst_expr: &crate::ast::TSInstantiationExpression,
        span: Span,
    ) -> bool {
        self.needs_parens(
            self.view.expr(inst_expr.expression),
            self.instantiation_operand_context(inst_expr, span),
        )
    }

    /// The paren context an instantiation's operand prints in
    /// ([`Self::build_ts_instantiation_doc`]). An instantiation head keeps the pair a second
    /// list asks for, and an optional chain the author sealed keeps its pair
    /// ([`instantiation_operand_is_sealed_chain`]): bare, the list and whatever follows it
    /// join the chain.
    fn instantiation_operand_context(
        &self,
        inst_expr: &crate::ast::TSInstantiationExpression,
        span: Span,
    ) -> ParenContext {
        let second_list_pair = self.instantiation_keeps_pair(
            self.view.expr(inst_expr.expression),
            SecondTypeArgs::Expression,
        );
        let sealed = instantiation_operand_is_sealed_chain(
            self.view,
            span.start,
            self.view.expr(inst_expr.expression),
        );
        ParenContext::InstantiationExpression {
            source_pair: second_list_pair || sealed,
        }
    }

    /// Build a Doc for a TypeScript non-null assertion expression
    ///
    /// When wrapping certain expressions in parens (binary, ternary, etc.),
    /// prettier indents continuations when the expression breaks:
    /// ```text
    /// (veryLongExpr ||
    ///     continuation)!
    /// ```
    fn build_ts_non_null_doc(
        &self,
        non_null_expr: crate::ast::TSNonNullExpression,
        span: Span,
    ) -> DocId {
        let expression = self.view.expr(non_null_expr.expression);
        let d = self.d();
        // A comment that SPANS A LINE in the operand→`!` gap RETAINS the shell, even where
        // the parens are otherwise redundant. A `//` deferred instead is carried out of its
        // own statement (`(x + y // c1⏎)!; // c2` → `(x + y)!; // c1 // c2`), where it
        // MERGES with whatever already trails that line and the second comment stops
        // existing — the information-losing relocation §Comment Position Philosophy names
        // as its deciding test, and one the comment census measures directly. A
        // multi-line block inlined puts a real line break before the `!`, which is
        // `[no LineTerminator here]` (`(x /* a⏎b */)!` → `x /* a⏎b */!`, output that
        // does not reparse — the same dead form prettier emits, cataloged). Only a
        // single-line block needs no shell: it trails inline without ending the line.
        let needs_parens = self.needs_parens(expression, ParenContext::NonNull)
            || self.has_line_spanning_comments_to_emit_between(expression.span().end, span.end);

        // The leading run from the operand's authored grouping parens. Where the
        // parens are STRIPPED (`(/* b */ x)!`) it is prepended before the operand,
        // matching prettier (`/* b */ x!`); where they are KEPT, the compact
        // fallback folds it inside the pair (`(/* b */ x + y)!`, where prettier
        // relocates it out front — a cataloged divergence). The expanded arm below
        // re-emits the range itself, with the `(`-glued split, and reads only this
        // doc's presence.
        //
        // A hoist site like every other on the left spine: under a left-spine claim it
        // declines the claimed region ([`Printer::removed_paren_comments_opt`]), which the
        // claimer prints ahead of the pair it found the run below
        // (`((/* c */ (x).a())! + 1).b` prints `/* c */ (x.a()! + 1).b`).
        let argument_start = expression.span().start;
        let leading = self.removed_paren_comments_opt(span, span.start, argument_start);

        let core = if needs_parens {
            // For expressions that need parens, use a special doc structure
            // that indents continuations when breaking
            // Same rule as the cast operand: a ternary reached from an `ancestorNameMap`
            // value position expands these parens rather than hanging its arms. Without
            // it `(t)!` and `(t)!.prop` disagree about the very same base.
            let expands = self.ternary_takes_extra_indent(expression);
            // The pair's trailing run opens where the operand's PRINTED content ends when the
            // gap past the operand holds a comment ([`Printer::pair_trailing_gap_start_guarded`]):
            // a comment written last in a stripped shell down its right spine then prints
            // inside the pair ahead of the run written after that shell, in source order —
            // left to the operand, a `//` there deferred behind a same-line block of that run
            // and welded onto its line. A lone such comment keeps trailing the statement. A
            // FROZEN operand's slice prints its shells and their comments verbatim, so it
            // widens nothing: claimed, the comment printed twice.
            let argument_end = if self
                .left_spine_operand_frozen_span(span.start, expression)
                .is_some()
            {
                expression.span().end
            } else {
                self.pair_trailing_gap_start_guarded(expression, span.end)
            };
            // A MULTI-LINE block the operand OWNS prints just inside the `(`, outside the
            // operand's own group ([`Printer::build_value_with_outermost_owned_comment`]).
            // The operand's erased-paren freeze on the RETAINED-pair path too: the pair
            // survives, so the directive keeps its own line inside it and the reparse reads
            // it in the same place ([`Printer::build_left_spine_operand_doc`]).
            let build_operand = || {
                self.build_left_spine_operand_doc(
                    span.start,
                    expression,
                    FrozenOperandPair::Emitted,
                    || {
                        self.build_value_with_outermost_owned_comment(expression, || {
                            // The `!` follows the operand inside the pair too, unless the pair
                            // holds a comment behind the operand, which follows it instead
                            // ([`Printer::with_tight_follower_operand`]).
                            let build =
                                || self.build_expression_doc_with_indent_on_break(expression);
                            if self.has_comments_to_emit_between(expression.span().end, span.end) {
                                build()
                            } else {
                                self.with_tight_follower_operand(expression.span(), build)
                            }
                        })
                    },
                )
            };
            let inner_doc = self.with_claimed_right_spine_run(
                argument_end,
                expression.span().end,
                build_operand,
            );
            // A leading run that occupies a line — a `//`, an own-line block — takes
            // the family's expanded shell: `( // c` glue, the operand one indent in,
            // the `)!` back out (prettier glues the comment to the `(` and keeps the
            // continuation flush — a rendering-only divergence, the run stays inside
            // the pair in both); a commented TRAILING gap rides the same shell. The shells
            // are hard-expanded, so the ternary's width-driven expanding parens have
            // nothing left to decide and stay out of their body; the fold keeps them,
            // outside both runs.
            // Comments from the stripped grouping parens stay INSIDE them, where the
            // author wrote them — leading before the operand (`(/* b */ x + y)!`),
            // trailing before the `)` (`(x + y /* c */)!`). Prettier relocates them
            // outside (before `(` / between `)` and `!`); tsv preserves the position.
            self.build_shaped_owned_required_pair_doc(
                (span.start, argument_start),
                Some((argument_end, span.end)),
                || inner_doc,
                |lead, trailing| {
                    let folded = self.concat_pair_runs(lead, inner_doc, trailing);
                    if expands {
                        self.build_expanding_parens_body_doc(folded)
                    } else {
                        folded
                    }
                },
                ")!",
            )
        } else if self.has_comments_to_emit_between(expression.span().end, span.end) {
            // A comment between the operand and `!` (`p?.q /* c */!`, or from stripped
            // grouping parens `(x /* c */)!`) trails the operand — preserve it rather
            // than dropping it. The redundant grouping parens are stripped per tsv's
            // non-null seal canonicalization (`(p?.q)!` → `p?.q!`); prettier keeps them
            // when the source had them.
            //
            // Only a single-line block comment reaches this branch — a `//` or a
            // multi-line block in the gap makes `needs_parens` true above.
            // `ChainNode::NonNull` prints the same gap now, so a block comment would come
            // out identically there; a line-spanning comment in a MID-chain spelling of
            // this gap (`(x // c⏎)!.foo`) is the linearizer's to catch — it
            // retains the shell as a parenthesized base (the same multiline operand
            // layout the required-paren case above uses) rather than flattening the
            // operand into a region whose emitter is block-only.
            let inner_doc = self.build_commented_non_null_operand_doc(expression);
            self.close_commented_non_null_doc(inner_doc, non_null_expr, span)
        } else if let Some(operand_doc) =
            self.build_with_inline_member_call_tail_forwarded(span, expression, || {
                self.build_whole_call_operand_doc(expression, span, false)
            })
        {
            // Over a call prettier prints whole, its `[print(expression), "!"]` rather than a
            // linearized chain (`Printer::spine_first_call_prints_whole`). The
            // declaration / assignment mark on this `!` belongs to the member under it
            // (`Printer::build_with_inline_member_call_tail_forwarded`).
            d.concat(&[operand_doc, d.text("!")])
        } else if Self::is_chain_expression(expression) {
            // When inner expression is a chain (member or call), use chain architecture
            // to properly handle breaking. This ensures the outer `!` is included
            // in the linearized chain for proper segment grouping.
            let mut nodes = chain::ChainNodeVec::new();
            let long_curried = chain::linearize_chain_from_non_null_into(
                non_null_expr,
                span,
                self.linearize_input(),
                &mut nodes,
            );
            // The third chain ENTRY POINT, and the seam is what carries the head claim
            // every one of them owes ([`chain::build_linearized_chain_doc`]): the base's
            // stripped grouping parens are erased here and the run the author wrote inside
            // them has no other emitter. Reassembled by hand this arm omitted the claim and
            // DROPPED the whole run, and only for a `!` at the chain's OUTERMOST position —
            // every other spelling routes through the member or call door.
            //
            // The window opens at the OPERAND's start, not the non-null's: the region
            // between the two is `leading`'s above (the extra shell of `(( // c⏎a).b())!`),
            // so the two claims partition the head rather than both taking it
            // (`docs/comments.md` hazard 3).
            chain::build_linearized_chain_doc(
                &mut nodes,
                long_curried,
                expression,
                argument_start,
                span,
                self,
            )
        } else {
            // The OPERAND's erased-paren freeze, over the same region `leading` above emits
            // ([`Printer::build_left_spine_operand_doc`]): with the parens stripped the
            // directive hangs ahead of the operand, which is where the reparse reads it, so
            // the first pass must freeze what the second one would.
            // The `!` follows the operand ([`Printer::with_tight_follower_operand`]).
            let inner_doc = self.build_left_spine_operand_doc(
                span.start,
                expression,
                FrozenOperandPair::position(ParenContext::NonNull),
                || {
                    self.with_tight_follower_operand(expression.span(), || {
                        self.build_expression_doc(expression)
                    })
                },
            );
            d.concat(&[inner_doc, d.text("!")])
        };

        // For paren-stripped branches the leading comment goes before the operand
        // (parens are gone, matching prettier); the needs_parens branch above already
        // placed it inside the kept parens.
        match leading {
            Some(lead) if !needs_parens => d.concat(&[lead, core]),
            _ => core,
        }
    }

    /// The operand doc of a non-null whose operand→`!` gap takes the trailing-comment
    /// branch of [`Printer::build_ts_non_null_doc`] — exactly what
    /// `self.build_expression_doc(operand)` returns, built without recursing per link.
    ///
    /// A run of such non-nulls (`a!/*c*/!/*c*/!`, each `!` with a single-line block in
    /// its gap) would otherwise re-enter the expression printer once per `!`, a frame of
    /// the whole dispatch per link — the one chain the parser prices as a member-chain
    /// link while its print recursed like a re-entry. So the run is peeled iteratively:
    /// every level that would take the same branch (no required pair, no line-spanning
    /// comment, a comment to emit in its gap) is collected on the way down, the first
    /// operand that would not is built once, and the levels close over it on the way up,
    /// each as [`Printer::build_ts_non_null_doc`] would close it — its stripped-paren
    /// leading run, its trailing comments and `!` ([`Printer::close_commented_non_null_doc`])
    /// and the owned leading comment [`Printer::build_expression_doc`] prepends. The
    /// expression-statement flag needs no restating: every non-null level of the dispatch
    /// hands it on unchanged.
    fn build_commented_non_null_operand_doc(&self, operand: &Expression) -> DocId {
        let mut levels: SmallVec<[CommentedNonNullLevel<'_>; 4]> = SmallVec::new();
        let mut inner = operand;
        while let ExpressionKind::TSNonNullExpression(non_null) = &inner.kind {
            let argument_end = self.view.expr(non_null.expression).span().end;
            if self.needs_parens(self.view.expr(non_null.expression), ParenContext::NonNull)
                || self.has_line_spanning_comments_to_emit_between(argument_end, inner.span.end)
                || !self.has_comments_to_emit_between(argument_end, inner.span.end)
            {
                break;
            }
            let leading = self.removed_paren_comments_opt(
                inner.span,
                inner.span.start,
                self.view.expr(non_null.expression).span().start,
            );
            levels.push((inner, non_null, leading));
            inner = self.view.expr(non_null.expression);
        }
        // The innermost operand's last token is a `!`'s neighbor, a single-line block between
        // them at most ([`Printer::with_tight_follower_operand`]).
        let doc =
            self.with_tight_follower_operand(inner.span(), || self.build_expression_doc(inner));
        if levels.is_empty() {
            return doc;
        }
        self.lay_commented_non_null_levels(doc, &levels)
    }

    /// The levels [`Self::build_commented_non_null_operand_doc`] collected, closed over the
    /// innermost operand's `doc` — out of line, so the buffers stay off the frame that
    /// recursion through the operand's own build passes.
    #[inline(never)]
    fn lay_commented_non_null_levels(
        &self,
        doc: DocId,
        levels: &[CommentedNonNullLevel<'_>],
    ) -> DocId {
        // The levels print into ONE flat concat rather than a doc level apiece — the run's
        // length is bounded only by `SPINE_LIMIT`, and every later walk of a doc nested a
        // level per `!` would recurse once per link. Each level adds a suffix (its gap's
        // comments and `!`) after everything inside it and a prefix (its stripped-paren
        // leading run, then the owned comment ahead of that) before everything inside it:
        // `prefix` holds the prefixes innermost first, so it is laid down reversed.
        let mut prefix: SmallVec<[DocId; 4]> = SmallVec::new();
        let mut parts: DocBuf = smallvec![doc];
        for &(level, non_null, leading) in levels.iter().rev() {
            self.push_commented_non_null_suffix(&mut parts, *non_null, level.span.end);
            if let Some(lead) = leading {
                prefix.push(lead);
            }
            // No level the parser builds today owns a comment here — a level's operand starts
            // at the level unless a grouping paren was dropped, and a comment glued to a
            // dropped `(` is never owned — but the level is built in place of
            // `build_expression_doc`, so it asks as that does: an owned comment nothing asks
            // for is a dropped comment.
            if let Some([comment, separator]) = self.owned_leading_comment_prefix(level) {
                prefix.extend([separator, comment]);
            }
        }
        if !prefix.is_empty() {
            prefix.reverse();
            parts.insert_many(0, prefix);
        }
        self.d().concat(&parts)
    }

    /// The comments of a non-null's operand→`!` gap, then `!`, pushed onto `parts` — the
    /// suffix [`Printer::close_commented_non_null_doc`] closes an operand doc with. `end` is
    /// the non-null expression's own end, where its gap stops.
    fn push_commented_non_null_suffix(
        &self,
        parts: &mut DocBuf,
        non_null: crate::ast::TSNonNullExpression,
        end: u32,
    ) {
        self.append_trailing_paren_comments(
            parts,
            self.view.expr(non_null.expression).span().end,
            end,
        );
        parts.push(self.d().text("!"));
    }

    /// Close a non-null's operand doc in the trailing-comment branch of
    /// [`Printer::build_ts_non_null_doc`]: the comments of the operand→`!` gap, then `!`.
    fn close_commented_non_null_doc(
        &self,
        operand_doc: DocId,
        non_null: crate::ast::TSNonNullExpression,
        span: Span,
    ) -> DocId {
        let mut parts: DocBuf = smallvec![operand_doc];
        self.push_commented_non_null_suffix(&mut parts, non_null, span.end);
        self.d().concat(&parts)
    }

    /// When `expr` is a non-null assertion sealing a parenthesized optional chain
    /// (`(a?.b)!` / `(a?.())!` — the `!` outside the source parens, detected via the
    /// span gap), render it as `(chain)!` with the parens kept. Returns `None` for
    /// any other expression.
    ///
    /// Used where the parens are required: a `new` callee and a tagged-template tag, where
    /// an optional chain may not appear unsealed (`` a?.b!`x` `` / `new a?.b!()` are
    /// syntax errors), a call's callee, whose call would otherwise continue the chain and
    /// short-circuit with it (`(a?.b())!()` is not `a?.b()!()`), and an instantiation's
    /// operand. The standalone non-null path strips the now-redundant parens
    /// (`(a?.b)!` → `a?.b!`), so they are restored per-context here. Normalizes to the
    /// `!`-outside form, matching the sealed-base rendering (`push_sealed_chain_base` / the
    /// chain linearizer's non-null arm).
    pub(in crate::printer) fn build_sealed_non_null_paren_doc(
        &self,
        expr: &Expression,
    ) -> Option<DocId> {
        let ExpressionKind::TSNonNullExpression(non_null) = &expr.kind else {
            return None;
        };
        if non_null.seals_optional_chain(self.view, expr.span) {
            let inner_doc =
                self.build_expression_doc_with_indent_on_break(self.view.expr(non_null.expression));
            let expr_start = self.view.expr(non_null.expression).span().start;
            let inner_start = self.view.expr(non_null.expression).span().end;
            // The shell's LEADING gap — the seal's span covers the `(`, so the
            // comments between it and the chain (`new ( // c⏎a?.b)!()`) are this
            // doc's to print too; nothing else can reach them. A run that occupies
            // a line takes the family's expanded shell — the `( // c` glue, the
            // chain one indent in, the `)!` back out — where prettier glues the
            // comment to the `(` and keeps the continuation flush: both keep the
            // run inside the pair, so the divergence is the rendering alone. An
            // inline block run leads the chain flat, matching prettier. A shell
            // whose TRAILING gap also holds comments keeps the anchored-run layout
            // below, the run folded above the chain.
            // These positions never enter a chain, so nothing else scans either gap —
            // the comments the author wrote inside the parens (`new ( // c⏎a?.b)!()`,
            // `new (a?.b /* c */)!()`) are this doc's to print, on the same seam the
            // chain's parenthesized base uses.
            Some(self.build_owned_required_pair_doc(
                (expr.span.start, expr_start),
                Some((inner_start, expr.span.end)),
                inner_doc,
                ")!",
            ))
        } else {
            None
        }
    }

    /// Check if an expression is part of a chain (member, call, or non-null)
    fn is_chain_expression(expr: &Expression) -> bool {
        matches!(
            expr.kind,
            ExpressionKind::MemberExpression(_)
                | ExpressionKind::CallExpression(_)
                | ExpressionKind::TSNonNullExpression(_)
        )
    }

    /// Build expression doc with indentation added to line breaks
    /// Used when expression is inside inline parens like `(expr)!`
    fn build_expression_doc_with_indent_on_break(&self, expr: &Expression) -> DocId {
        match &expr.kind {
            ExpressionKind::BinaryExpression(binary) => {
                // Build binary chain with indented continuations
                self.build_binary_chain_doc_indented(binary, expr.span)
            }
            _ => self.build_expression_doc(expr),
        }
    }

    /// Build binary chain doc with indented continuations
    /// Used when the binary expression is inside inline parens
    fn build_binary_chain_doc_indented(&self, binary: &BinaryExpression, span: Span) -> DocId {
        let d = self.d();
        // The comment-aware twin keeps comments and their line breaks: `fn(a && // c\n b)`.
        // Continuation-indent style, matching this builder's own, and grouped BEFORE the
        // chain hoists its stripped shells' leading run, so that run prints outside the
        // chain's group (`docs/comments.md` §The left-spine shell run): a `//` there breaks
        // only its own line, never the chain (`f((// c⏎a || b) && c)` keeps `(a || b) && c`
        // whole, the line its reparse reads with the comment ahead of the chain). The run and
        // the chain still share one group of their own, so a block run's line breaks only
        // when the two do not fit together, never because the argument list broke
        // (`h((/* c */⏎a || b) && c, …)` keeps `/* c */ (a || b) && c` on one line).
        let (operands, operators) = match self.prepare_binary_chain_layout(binary, span, |p| {
            p.d()
                .group(p.build_binary_chain_doc_with_continuation_indent(binary, span))
        }) {
            BinaryChainLayout::Built(doc) => return doc,
            BinaryChainLayout::Operands(operands, operators) => (operands, operators),
        };

        // Build with indented continuations for chains:
        // "first +
        //     second -
        //     third"
        //
        // When shouldGroup is true (operand types differ from current node type,
        // e.g., `(LogicalExpr) + (ConditionalExpr)`), wrap each continuation in
        // its own sub-group so it can independently evaluate whether it fits on
        // the current line when the outer group breaks. This matches Prettier's
        // binaryish.js where shouldGroup controls whether `right` gets a group.
        //
        // When shouldGroup is false (operands are same AST type category, e.g.,
        // `(BinaryExpr) * 100`), all continuations break together with the outer
        // group. This matches Prettier's behavior for same-type chains.
        let should_group = Self::should_group_binary_continuation(self.view, binary);
        // shouldInlineLogicalExpression: when the outermost logical has a non-empty
        // object/array on the right, keep operator and RHS on the same line.
        // Prettier ref: `printBinaryishExpressions` + `shouldInlineLogicalExpression` (`print/binaryish.js`)
        let should_inline_last = self.should_inline_logical_expression(binary);
        // isInlineLogicalExpression: every operator hugs, so prettier returns
        // group(parts) with no indent ([`ChainOperator::every_hugs`]).
        let every_hugs = ChainOperator::every_hugs(&operators, should_inline_last);
        let mut parts = d.pooled_docbuf();

        for (i, operand) in operands.iter().enumerate() {
            if i == 0 {
                parts.push(*operand);
                continue;
            }
            let hugs = if i == operands.len() - 1 {
                should_inline_last
            } else {
                operators[i - 1].hugs_right
            };
            if hugs {
                // shouldInlineLogicalExpression, asked of each link: keep operator and
                // object/array on the same line — a space (no line break) instead of
                // indent_line. When every operator hugs, prettier returns group(parts) with
                // no indent, so we skip it; otherwise prettier's indent(rest) applies to every
                // continuation operand, hugged ones included, and we need it to match the
                // level. Prettier ref: `printBinaryishExpressionPart` +
                // `printBinaryishExpression` (`print/binaryish.js`)
                let op_and_operand = if !every_hugs {
                    // In a chain, use indent (matches other continuations' indent level)
                    // but space instead of line (keeps operator and object on same line)
                    d.concat(&[
                        d.text(" "),
                        d.text(operators[i - 1].as_str()),
                        d.indent(d.concat(&[d.text(" "), *operand])),
                    ])
                } else {
                    // Every operator hugs: flat, no indent (prettier returns group(parts))
                    d.concat(&[
                        d.text(" "),
                        d.text(operators[i - 1].as_str()),
                        d.text(" "),
                        *operand,
                    ])
                };
                if should_group {
                    parts.push(d.group(op_and_operand));
                } else {
                    parts.push(op_and_operand);
                }
            } else if operators[i - 1].leads_line {
                // The operator leads the continuation line instead of ending the one
                // before ([`ChainOperator::leads_line`]).
                let continuation = d.indent_line(d.concat(&[
                    d.text(operators[i - 1].as_str()),
                    d.text(" "),
                    *operand,
                ]));
                parts.push(if should_group {
                    d.group(continuation)
                } else {
                    continuation
                });
            } else if should_group {
                // Sub-group for independent fitting
                parts.push(d.group(d.concat(&[
                    d.text(" "),
                    d.text(operators[i - 1].as_str()),
                    d.indent_line(*operand),
                ])));
            } else {
                parts.push(d.text(" "));
                parts.push(d.text(operators[i - 1].as_str()));
                parts.push(d.indent_line(*operand));
            }
        }

        d.group(d.concat(&parts))
    }

    /// Prepare a binary chain for one of the two comment-blind layout builders
    /// (`build_binary_chain_doc_indented`, `build_binary_chain_for_parens`).
    ///
    /// Both lay a chain out as operand docs plus raw operator text, with nothing emitted
    /// in the operand→operator gaps — so a comment anywhere in the chain would be dropped
    /// (the comment-blind container builder, `docs/comments.md` hazard 4). Routing both
    /// through this preparation makes the hand-off unskippable: neither can reach an
    /// operand list without having first answered the comment question. `build_commented`
    /// names which comment-aware twin this builder's layout wants — they differ in
    /// indent style, which is the only thing the two callers disagree on.
    fn prepare_binary_chain_layout(
        &self,
        binary: &BinaryExpression,
        span: Span,
        build_commented: impl FnOnce(&Self) -> DocId,
    ) -> BinaryChainLayout {
        // The trailing shells a member gap claims print after the chain base's `)`
        // ([`Printer::member_gap_start`]), so they leave the chain comment-free.
        let end = self
            .claimed_right_spine_run
            .get()
            .filter(|claim| span.start <= claim.start && span.end <= claim.end)
            .map_or(span.end, |claim| claim.start);
        if self.has_comments_to_emit_between(span.start, end) {
            return BinaryChainLayout::Built(build_commented(self));
        }

        let mut operands = DocBuf::new();
        let mut operators = OperatorBuf::new();
        self.collect_binary_operands_for_indent(binary, &mut operands, &mut operators);

        if operands.len() <= 1 {
            // Nothing chained after flattening — the ordinary binary doc says it better.
            return BinaryChainLayout::Built(self.build_binary_chain_doc(binary, span));
        }

        BinaryChainLayout::Operands(operands, operators)
    }

    /// Collect operands and operators from a binary chain (helper for indented version)
    ///
    /// Uses `can_flatten_with()` to determine which operators can be chained together.
    /// Flattens both left and right sides when operators are compatible.
    ///
    /// The result carries no spans, so a caller laying it out **cannot** emit comments in
    /// the gaps between operands — reach it only through `prepare_binary_chain_layout`,
    /// which answers the comment question first.
    fn collect_binary_operands_for_indent(
        &self,
        expr: &BinaryExpression,
        operands: &mut DocBuf,
        operators: &mut OperatorBuf,
    ) {
        // Down the left side while it flattens; otherwise the left operand is built with
        // parens if needed.
        let (spine, node) = self.binary_left_spine(expr);
        let left = self.view.expr(node.left);
        operands.push(self.build_binary_operand_doc(left, node.operator, false));
        // Beneath a rebalanced right side this leaf is the right operand of the operator
        // pushed ahead of it; at the chain's root there is none.
        ChainOperator::mark_hug(operators, left);
        for &expr in spine.iter().rev() {
            // Add current operator
            operators.push(ChainOperator::of(expr));

            // Also flatten the right side where prettier rebalances it. No pair is kept here
            // for the value's end, the one answer `ends_chain` adds: that pair holds a comment,
            // and the only commented chain that reaches this collector is one whose trailing
            // comments an enclosing gap has claimed.
            if let Some(right_binary) = self.flattenable_right(expr, false) {
                self.collect_binary_operands_for_indent(right_binary, operands, operators);
                continue;
            }

            // Right operand can't be flattened - add as-is
            let right = self.view.expr(expr.right);
            ChainOperator::mark_hug(operators, right);
            operands.push(self.build_binary_operand_doc(right, expr.operator, true));
        }
    }

    /// Build binary chain specifically for parenthesized context in chain printing
    ///
    /// Structure: operand1 " /", line, operand2 " /", line, operand3
    /// In flat: `a / b / c`
    /// In break: `a /\nb /\nc` (with outer indent providing indentation)
    pub(in crate::printer) fn build_binary_chain_for_parens(
        &self,
        binary: &BinaryExpression,
        span: Span,
    ) -> DocId {
        let d = self.d();
        // The *ungrouped* comment-aware twin, not the continuation-indent one: this
        // builder's caller wraps the result in `group(indent([softline, …]), softline)`,
        // which already supplies the one indent level the broken parens want. A
        // continuation indent on top of it would indent every operand after the first a
        // second time.
        let (operands, operators) = match self.prepare_binary_chain_layout(binary, span, |p| {
            p.build_binary_chain_doc_ungrouped(binary, span)
        }) {
            BinaryChainLayout::Built(doc) => return doc,
            BinaryChainLayout::Operands(operands, operators) => (operands, operators),
        };

        // `operand1 " /", line, operand2 " /", line, operand3` — or, for an operator that
        // leads its line ([`ChainOperator::leads_line`]), `operand1, line, "> " operand2`,
        // and for one its object/array operand hugs, `operand1 " && " operand2`
        // (shouldInlineLogicalExpression of each link, `printBinaryishExpressionPart`).
        let should_inline_last = self.should_inline_logical_expression(binary);
        let mut parts: DocBuf = DocBuf::new();

        for (i, operand) in operands.iter().enumerate() {
            if i == 0 {
                // First operand
                parts.push(*operand);
            } else {
                let operator = operators[i - 1];
                let hugs = if i == operands.len() - 1 {
                    should_inline_last
                } else {
                    operator.hugs_right
                };
                if hugs {
                    parts.push(d.text(" "));
                    parts.push(d.text(operator.as_str()));
                    parts.push(d.text(" "));
                } else if operator.leads_line {
                    parts.push(d.line());
                    parts.push(d.text(operator.as_str()));
                    parts.push(d.text(" "));
                } else {
                    parts.push(d.text(" "));
                    parts.push(d.text(operator.as_str()));
                    parts.push(d.line()); // space in flat, newline in break
                }
                parts.push(*operand);
            }
        }

        // A 2-operand chain takes a group of its own, so the binary can independently
        // decide whether to break at the operator. The group stays flat when the operands
        // fit; when they don't, its `line` fires and breaks at the operator (e.g.
        // `left +\nright`), preventing the operands' internal break points (like member
        // chain dots) from firing instead.
        //
        // Applies to every operator family. Excluding a logical operator here would
        // leave a parenthesized logical base breaking its operands where the
        // arithmetic one holds them together — see conformance_prettier_ts.md §TypeScript
        // (Parenthesized binary member base).
        if operands.len() == 2 {
            return d.group(d.concat(&parts));
        }

        d.concat(&parts)
    }

    /// Build a Doc for a TypeScript parameter property
    fn build_ts_parameter_property_doc(
        &self,
        param_prop: crate::ast::TSParameterProperty,
        param_prop_span: Span,
    ) -> DocId {
        let mut parts: DocBuf = DocBuf::new();

        // The binding name (past any decorators — acorn stores those on the inner
        // binding, and its span starts at the name). Bounds the modifier scans.
        let name_start = self.view.expr(param_prop.parameter).span().start;

        // Print modifiers in canonical TS order (accessibility → override →
        // readonly), preserving comments between them and before the binding name
        // (`readonly /* c */ x`) — the same cursor-based scan the class-body
        // `PropertyDefinition` printer uses. The property span starts at the first
        // modifier (decorators precede it in source but render separately below),
        // so the cursor begins there.
        let mut cursor = param_prop_span.start;
        if let Some(acc) = param_prop.accessibility {
            self.push_member_keyword_doc(&mut parts, acc.as_keyword(), &mut cursor, name_start);
        }
        if param_prop.r#override {
            self.push_member_keyword_doc(&mut parts, "override ", &mut cursor, name_start);
        }
        if param_prop.readonly {
            self.push_member_keyword_doc(&mut parts, "readonly ", &mut cursor, name_start);
        }
        // Comments between the last modifier and the binding name.
        self.push_pre_name_comments_doc(&mut parts, cursor, name_start);

        // Print the parameter. acorn stores a decorated property's decorators on
        // the inner binding (`@dec private a` → decorators on the Identifier),
        // but the source order is `@dec` before the modifiers — so render the
        // inner binding WITHOUT its decorators here, then prefix the whole
        // property with them below.
        let parameter = self.view.expr(param_prop.parameter);
        let (inner_doc, decorators) = match &parameter.kind {
            ExpressionKind::Identifier(id) => (
                self.build_identifier_doc_no_decorators(id),
                id.decorators(self.view),
            ),
            ExpressionKind::AssignmentPattern(ap) => (
                self.build_assignment_pattern_doc(ap, parameter.span),
                self.view.opt_decorators(ap.decorators),
            ),
            _ => (self.build_expression_doc(parameter), None),
        };
        parts.push(inner_doc);

        // `param_prop_span.start` is the first modifier (decorators render before it
        // but sit earlier in source) — the boundary for a `@dec /* c */ readonly x`
        // comment between the decorator and the modifier.
        self.with_param_decorators(decorators, self.d().concat(&parts), param_prop_span.start)
    }
}

#[cfg(test)]
mod tests {
    //! The commented non-null run ([`super::Printer::build_commented_non_null_operand_doc`])
    //! lays its levels into one flat concat, each level's prefix ahead of everything inside
    //! it — so the leading runs of several stripped pairs, nested one in the next, print
    //! outermost first. The run's own levels start below the outermost `!`, which the
    //! dispatch prints, so the inputs nest enough pairs for the run to hold several.

    /// `source` formats to `expected`, which is its own format.
    fn assert_formats(source: &str, expected: &str) {
        let out = crate::format(source).expect("formats");
        assert_eq!(out, expected, "{source:?}");
        assert_eq!(crate::format(&out).expect("formats"), out, "{source:?}");
    }

    #[test]
    fn nested_stripped_pairs_keep_their_leading_runs_in_order() {
        assert_formats(
            "y = (/*a*/ (/*b*/ (/*c*/ (/*d*/ x)/*1*/!)/*2*/!)/*3*/!)/*4*/!;\n",
            "y = /*a*/ /*b*/ /*c*/ /*d*/ x /*1*/! /*2*/! /*3*/! /*4*/!;\n",
        );
        assert_formats(
            "f((/*a*/ (/*b*/ (/*c*/ x)/*1*/!)/*2*/!)/*3*/!/*4*/!, z);\n",
            "f(/*a*/ /*b*/ /*c*/ x /*1*/! /*2*/! /*3*/! /*4*/!, z);\n",
        );
    }
}
