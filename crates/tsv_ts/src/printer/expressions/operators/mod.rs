// Operator expression printing for TypeScript
//
// Handles printing of unary and binary expressions with:
// - Operator precedence and parenthesization
// - Clarity-based parens (mixing logical operators, etc.)
//
// ## Module Organization
//
// - `mod.rs` - the chain, operator-gap and sequence types the children share
// - `unary.rs` - update and unary expression docs
// - `binary_chain.rs` - binary chain layouts and operator gaps
// - `binary_operands.rs` - chain collection, operand docs, minted pairs
// - `await_yield.rs` - `await` and `yield` docs
// - `sequence.rs` - sequence expression docs

mod await_yield;
mod binary_chain;
mod binary_operands;
mod sequence;
mod unary;

use crate::ast::AstView;
use crate::ast::{self, BinaryOperator, Expression, ExpressionKind};
use crate::printer::comments::LeftSpineClaim;
use smallvec::SmallVec;
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;

/// Holds information about an operand in a binary expression chain
/// Used to track position information for comment placement
struct ChainOperand {
    doc: DocId,
    span: Span,
}

/// How a binary chain's LAST operand prints ([`Printer::build_chain_end_operand`](crate::printer::Printer::build_chain_end_operand)).
#[derive(Clone, Copy)]
enum ChainEndShape {
    /// Through the ordinary operand builder, reporting the operand's own span.
    Bare,
    /// Inside the author's pair kept for the value's end, a same-line block run inline.
    Inline { open: u32, close: u32 },
    /// Inside a required or kept pair opened around a run that would defer.
    Opened { open: u32, close: u32 },
}

/// Stack buffers for a flattened binary chain's operands / operators, collected
/// once per binary expression. The common 2–3 operand chain stays inline
/// (`ChainOperand` is 12 bytes, `BinaryOperator` 1 byte); longer chains spill.
type OperandBuf = SmallVec<[ChainOperand; 8]>;
pub(super) type OperatorBuf = SmallVec<[ChainOperator; 8]>;

/// One operator of a flattened binary chain, with the layout facts that are the
/// operator's own rather than the chain's.
#[derive(Clone, Copy)]
pub(super) struct ChainOperator {
    pub(super) op: BinaryOperator,
    /// The operator LEADS its line when the chain breaks (`aaa⏎> bbb`) rather than ending
    /// the one before — a `>` that may close a type-argument region an earlier `<`
    /// opened (or a `>>` / `>>>` behind as many nested ones), which a line break past it
    /// would commit (`BinaryExpression::may_close_type_arguments`). Every chain emitter
    /// reads it, since a `>` any one of them lets end a line is the same syntax error.
    pub(super) leads_line: bool,
    /// The operand after the operator HUGS it (`a && {⏎…⏎} && b`): a logical operator whose
    /// right operand is a non-empty object or array literal — prettier's
    /// `shouldInlineLogicalExpression` asked of this operator's link in prettier's rebalanced
    /// tree — so the chain prints a space after the operator where it would print a
    /// breakable `line`. Set by [`Self::mark_hug`] once the operand is collected — an
    /// operand a rebalanced right side contributes is that side's LEFTMOST leaf, which is
    /// the right operand of this operator's link in the rebalanced tree.
    pub(super) hugs_right: bool,
}

impl ChainOperator {
    pub(super) fn of(expr: &ast::BinaryExpression) -> Self {
        Self {
            op: expr.operator,
            leads_line: expr.may_close_type_arguments,
            hugs_right: false,
        }
    }

    /// Record whether `operand`, just collected after the last operator of `operators`,
    /// hugs that operator ([`Self::hugs_right`]). No operator yet means `operand` opens the
    /// chain, which nothing hugs.
    pub(super) fn mark_hug(operators: &mut OperatorBuf, operand: &Expression) {
        if let Some(operator) = operators.last_mut() {
            operator.hugs_right = operator.op.is_logical()
                && match &operand.kind {
                    ExpressionKind::ObjectExpression(object) => !object.properties.is_empty(),
                    ExpressionKind::ArrayExpression(array) => !array.elements.is_empty(),
                    _ => false,
                };
        }
    }

    /// Whether EVERY operator of a collected chain hugs its right operand — prettier's
    /// `isInlineLogicalExpression`, under which the chain takes no continuation indent
    /// (`a ?? [1] ?? [⏎…⏎]`). The last operator's answer is `hugs_last`, the root's own
    /// `should_inline_logical_expression`, which the chain's other layout decisions read.
    pub(super) fn every_hugs(operators: &[Self], hugs_last: bool) -> bool {
        hugs_last
            && operators
                .split_last()
                .is_some_and(|(_, earlier)| earlier.iter().all(|operator| operator.hugs_right))
    }

    pub(super) fn as_str(self) -> &'static str {
        self.op.as_str()
    }
}

/// Where [`Printer::push_operand_operator_gap`](crate::printer::Printer::push_operand_operator_gap) left a chain's operator relative to the
/// line break between its two operands. Anything but [`Self::EndsLine`] means the operator
/// leads the next operand's line, so that operand hugs it with a space.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OperatorGap {
    /// `a +⏎b` — emitted, closing the operand's line; the breakable `line` follows it.
    EndsLine,
    /// `a // c⏎+ b` — emitted below a line comment that would otherwise swallow it.
    ForcedDown,
    /// `a⏎> b` — NOT emitted: the caller places it behind a breakable `line`
    /// ([`ChainOperator::leads_line`]).
    LeadsLine,
}

/// Style for building binary expression chain docs.
///
/// One variant per answer prettier's `printBinaryishExpression` can give
/// (`shouldNotIndent`, `print/binaryish.js`). **Every variant is named at a call site** — there is no
/// fall-through style, which is the whole point of the split: prettier's own rule is a
/// fall-through *to indent*, so the only safe default is [`Self::ContinuationIndent`]
/// (`Printer::build_binary_chain_doc`), and a position that wants anything else says so.
#[derive(Clone, Copy)]
enum BinaryChainStyle {
    /// `group(parts)` — continuation lines land at the first operand's own column.
    /// Prettier's `shouldNotIndent` answer; the positions are listed on
    /// [`Printer::build_flat_chain_expression_doc`](crate::printer::Printer::build_flat_chain_expression_doc).
    ///
    /// ⚠️ This is an OPT-OUT, never a default. The flat answer was tsv's fall-through
    /// once, and every position that inherited it silently was wrong.
    Flat,
    /// The assignment-value layout — prettier's `shouldIndentIfInlining` set (a
    /// declarator's initializer, an assignment's RHS, an object property's value, a
    /// class property's initializer), which the printer identifies by the
    /// `assignment_value_target` mark rather than by a parent pointer.
    ///
    /// Resolves to [`Self::Flat`], except for an inlining chain with earlier operators —
    /// prettier's `samePrecedenceSubExpression` arm — which takes
    /// [`Self::ContinuationIndent`]. Resolved in `build_binary_chain_doc_core`, so no
    /// layout builder ever sees this variant.
    AssignmentValue,
    /// No group wrapper, flat structure (for contexts where parent controls breaking)
    Ungrouped,
    /// Like Ungrouped, but also suppresses shouldGroup for logical operators.
    /// Used only for condition parentheses (if/while/for/do-while/switch) where
    /// Prettier's `isInsideParenthesis` is true. In these contexts, logical chain
    /// breaks must be controlled by the parent condition group, not a sub-group.
    UngroupedCondition,
    /// First operand at base indent, continuation lines indented — every position where
    /// prettier's `shouldNotIndent` chain yields false, which is to say **the default**
    /// ([`Printer::build_binary_chain_doc`](crate::printer::Printer::build_binary_chain_doc)). No enumeration belongs here: the positions
    /// that do NOT take it are the ones worth naming, and they are named on
    /// [`Printer::build_flat_chain_expression_doc`](crate::printer::Printer::build_flat_chain_expression_doc).
    ContinuationIndent,
}

/// How a `SequenceExpression`'s own grouping parens are emitted. One 3-valued mode
/// rather than two independent bools — the fourth combination (bare *and*
/// keep-trailing-inside) is impossible (a bare sequence has no `)` to keep a comment
/// before), so an enum makes it unrepresentable.
#[derive(Clone, Copy)]
enum SeqParens {
    /// Self-parenthesize; the last operand's trailing comment floats OUT after `)`
    /// (statement / throw / call-argument position).
    FloatOut {
        /// The run an enclosing sequence hands down to print inside this one's pair, against
        /// the first operand ([`SeqLeadingEdge::held`]).
        held: Option<Span>,
    },
    /// Self-parenthesize; the last operand's trailing comment stays INSIDE before `)`
    /// (value position — return arg / var init / assignment RHS; prettier #19263).
    KeepInside,
    /// No parens — bare comma-joined operands; an enclosing construct supplies the
    /// grouping and owns the edge-comment gaps (a leading-comment-forced hanging paren). The
    /// edge says how far the construct printed.
    Bare(SeqLeadingEdge),
}

impl SeqParens {
    /// The run the first operand prints against itself ([`SeqLeadingEdge::held`]).
    fn held(self) -> Option<Span> {
        match self {
            Self::FloatOut { held } => held,
            Self::KeepInside => None,
            Self::Bare(edge) => edge.held,
        }
    }
}

/// Where a construct that prints a sequence BARE puts the comments on the sequence's leading
/// edge, and so what a type cast's comment among them would lead
/// ([`Printer::sequence_leading_edge`](crate::printer::Printer::sequence_leading_edge)).
///
/// TypeScript reads a `/** @type {T} */` directly ahead of a `(` as a cast of that pair. The
/// author's comment stood ahead of the operand, in a pair the printer drops, and cast
/// nothing: printed ahead of any pair, it would.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum SeqEdgeHost {
    /// Ahead of the pair the construct prints: a value shell a `for` header keeps open. A
    /// cast's comment stays behind, inside the pair.
    AheadOfPair,
    /// Inside an ASI-sensitive operand's shell, the pair around the sequence, where the first
    /// operand follows the run. A cast's comment stays behind only where that operand prints a
    /// pair of its own.
    OperandShell,
    /// Inside a restricted production's hanging pair, which opens for the run's own line
    /// breaks: a cast's comment with the rest.
    // TODO: ahead of a first operand that prints a pair, a cast's comment casts that pair here
    // and in the pair below: `return (// c⏎(/** @type {T} */⏎a = b), c)`.
    HangingPair,
    /// Inside a cast's own pair, which prints the sequence's edge, a cast's comment with the
    /// rest. A shell below the first operand stays with the operand's own sites.
    // TODO: a `//` in such a shell takes two passes: `/** @type {T} */ (((// c⏎a).b), c)`.
    CastPair,
}

/// The leading edge of a sequence printed BARE
/// ([`Printer::sequence_leading_edge`](crate::printer::Printer::sequence_leading_edge)): the
/// comments between the sequence's start and its first operand's text, split between the
/// construct around the sequence and the sequence's own builder.
///
/// A required argument of [`Printer::build_sequence_doc_bare`](crate::printer::Printer::build_sequence_doc_bare),
/// which prints nothing ahead of the first operand's text but `held`: a construct that has not
/// asked for the edge cannot build the sequence, and one that has knows how far its own
/// leading gap reaches.
#[derive(Clone, Copy)]
pub(in crate::printer) struct SeqLeadingEdge {
    /// Where the construct's leading gap ENDS. It prints every comment up to here, on the
    /// to-emit axis.
    pub(in crate::printer) end: u32,
    /// The rest of the edge, from a type cast's comment on, which the sequence prints glued to
    /// its first operand, inside the pair that operand prints.
    held: Option<Span>,
    /// The part of `[.., end)` in a shell BELOW the first operand (`((/* c */⏎a).b, c)`),
    /// which that operand's own hoist sites must decline.
    claim: Option<LeftSpineClaim>,
}

/// A trailing run the float-out envelope CLAIMED ([`Printer::build_sequence_doc_claimed`](crate::printer::Printer::build_sequence_doc_claimed)).
#[derive(Clone, Copy)]
enum SeqEnvelopeRun {
    /// Printed after the envelope's `)` ([`Printer::sequence_float_run`](crate::printer::Printer::sequence_float_run)).
    Float(Span),
    /// Printed after the envelope's `)` inside a shell the envelope adds around itself: a
    /// multi-line block ahead of a token that must share the `)`'s line
    /// ([`Printer::sequence_tight_run`](crate::printer::Printer::sequence_tight_run)).
    Shell(Span),
}

impl SeqEnvelopeRun {
    fn span(self) -> Span {
        match self {
            Self::Float(span) | Self::Shell(span) => span,
        }
    }
}

/// What the line-comment twin hands its envelope and its run about the last operand's
/// trailing shells ([`Printer::build_sequence_doc_claimed`](crate::printer::Printer::build_sequence_doc_claimed) decides both).
#[derive(Clone, Copy)]
struct SeqTrailing {
    /// The run the float-out envelope claimed and prints after its `)`.
    float_run: Option<SeqEnvelopeRun>,
    /// Where the operands' own content ends for the keep-inside trailing gap.
    run_end: u32,
}

/// Where a `SequenceExpression`'s operands sit once the list breaks — prettier's
/// `printSequenceExpression` (`print/sequence-expression.js`), whose three arms are keyed on
/// the sequence's PARENT.
///
/// Orthogonal to [`SeqParens`]: that names what the parens do with an edge comment, this names
/// the geometry between them. tsv has no parent pointer, so each caller names the layout its
/// position takes — the same way it already names the paren mode.
#[derive(Clone, Copy)]
pub(in crate::printer) enum SeqLayout {
    /// `group(join([",", line]))` — every operand at the caller's own indent. Prettier's
    /// default arm, and so the common one: a call argument, a variable init, an assignment
    /// RHS, a `yield` argument, a nested operand.
    Aligned,
    /// `group([first, ",", indent([line, rest…])])` — operands after the first take one
    /// indent level, prettier's `ExpressionStatement` / `ForStatement` arm (the two positions
    /// where a sequence appears unparenthesized in source). ⚠️ The indent starts AFTER the
    /// first operand and not around the whole run: an operand that breaks internally keeps
    /// its own lines at the base column.
    Indented,
    /// `group(indent(softline + join) + softline)` — the whole list hangs inside the parens,
    /// `)` on its own line. Prettier's `shouldIndentSequenceExpression`: a `return`/`throw`
    /// argument and an arrow-function body. (Prettier writes it as an `ifBreak` whose flat arm
    /// is the bare join; the softlines already collapse flat, so the arms coincide.)
    Hanging,
}

/// The sequence's OPERAND RUN — `[first operand start, last operand end)`.
///
/// The window every comment question in this family is measured against, and **neither end is
/// `seq.span`'s**. Ahead of the run sits the grouping `(` the parser stripped from the first
/// operand, whose comments some *other* emitter owns in every paren mode
/// ([`Printer::build_sequence_doc_inner`](crate::printer::Printer::build_sequence_doc_inner) carries that argument); past it, in the value
/// positions, sits a trailing gap that runs beyond `seq.span.end` to the caller's
/// `trailing_end`, because the grouping parens are not part of the node.
///
/// Both ends were re-derived at three sites apiece, in two parallel builders and their shared
/// envelope. That is the shape such a pair drifts through, so the ends are named here once.
pub(super) fn sequence_operand_run(view: AstView<'_>, seq: ast::SequenceExpression) -> (u32, u32) {
    let operands = view.expr_list(seq.expressions);
    (
        view.expr(operands[0]).span().start,
        view.expr(operands[operands.len() - 1]).span().end,
    )
}

/// Operator position in source, used for comment splitting
#[derive(Clone, Copy)]
struct OperatorPosition {
    /// Start position of operator in source
    start: u32,
    /// End position of operator in source (start + operator length)
    end: u32,
}

/// What follows the `)` of a pair the printer mints around an operand
/// ([`Printer::minted_pair_trailing_region`](crate::printer::Printer::minted_pair_trailing_region)).
#[derive(Clone, Copy)]
pub(in crate::printer) enum MintedPairFollower {
    /// A binary operator, which a line break ahead of it leaves in place.
    Operator,
    /// An `as` / `satisfies` keyword, which must share the `)`'s line: a line break ahead
    /// of it, a multi-line block's included, ends the expression there.
    Keyword,
}
