// TypeScript parser - main entry point and coordination

use crate::Goal;
use crate::ast::*;
use crate::dialect::Dialect;
use crate::lexer::{Lexer, LexerCheckpoint, Token, TokenKind, is_es_line_terminator};
use std::ops::ControlFlow;
use tsv_lang::store::{IdRet, ListMark, PoolText, push_row};
use tsv_lang::{DepthBudget, Error, Span, SpineCount};

/// What the expression ladder's parse functions return: see §The expression ladder's return
/// currency in `expression.rs`.
pub(in crate::parser) type ExprRet = IdRet<Expression>;

/// What the type ladder's parse functions return: see `Parser::parse_type` in `types.rs`.
pub(in crate::parser) type TyRet = IdRet<TSType>;

// Import parsing implementations
mod context; // Grammar contexts: grouping, speculation and flag-scoped combinators
mod depth; // Depth limit: nesting, list and spine accounting
mod entry; // Entry points: whole-program parse and the driver functions
mod expression;
mod expression_arrow; // Arrow function predicate scans and builders
mod expression_assignable; // Cover-grammar expression→pattern conversion (`refine_assignable`)
mod expression_braced_operand; // Braced-operand byte-scan lookahead (`{} / 2` vs `if (c) {}⏎/re/`)
mod expression_literals; // Object and array literal parsing
mod expression_lookahead; // Arrow function and type argument disambiguation
mod expression_template; // Template literal parsing (`\`...${expr}...\``)
mod expression_type_args; // Type-argument byte-scan lookahead (`<Type, ...>` vs `<`)
mod names; // Names: position and token-text readers, identifier-name and legacy-escape checks
mod parameters; // Function/method parameter and destructuring-pattern parsing
mod peek; // Peek helpers: lookahead over the next code token
mod scan; // Low-level byte scanning utilities
mod statement; // Statement parsing (refactored into submodules)
mod tokens; // Token matching: error construction, operator reads and expectations
mod type_members; // Type-literal / interface-body member grammar (property/method/signature elements)
mod types; // TypeScript type-syntax parsing (annotations, type expressions, type parameters)
mod verbatim; // The proof that a one-line statement prints as its own source

pub(crate) use entry::{
    ProvingParse, parse_proving, parse_retrying_acorn_followers, parse_typescript_preserve_parens,
    parse_typescript_with_goal,
};
pub(crate) use expression::is_jsdoc_type_cast_comment;
pub(crate) use expression_braced_operand::{
    closes_braced_operand, closes_braced_operand_in_grammar, closes_type_arguments,
    precedes_operand,
};
pub(crate) use scan::skip_trivia_under;

/// Who owns a top-level `as` in a partial expression parse — TypeScript, or the host
/// grammar the expression is embedded in.
///
/// Svelte's block heads are the only callers, and they split on whether the head's own
/// binding separator is spelled `as`:
///
/// - [`TopLevelAs::Assertion`] — `{#await p as T then v}`. `then` / `catch` are not type
///   syntax, so an `as` in an await head is always TypeScript's; the parse ends on its
///   own at the clause keyword.
/// - [`TopLevelAs::HostSeparator`] — `{#each xs as item}`, where the separator *is* `as`.
///   The parse must leave the keyword for the block reader, which then walks the
///   assertion run itself (`tsv_svelte`'s `each_binding_separator`) and asks how far the
///   expression goes on past it ([`Parser::expression_extent`], whose probe hands every
///   `as` the walk has passed back to TypeScript).
///
/// ⚠️ The axis is `as` **alone**, which is why the name says so. `satisfies` is a type
/// assertion too, but no host separator is spelled `satisfies`, so it is never in
/// question and stays consumable under both variants: denying it in `{#each}` would
/// reject `{#each xs satisfies T as item}`, which canonical Svelte accepts.
///
/// The policy applies only at [`Parser::grouping_depth`] `0` — inside grouping,
/// `(x as T)` is unambiguously an assertion under both.
// Reached only through a `#[doc(hidden)]` re-export, so it renders nowhere public and its
// links to private items are maintainer navigation (see the hidden modules in `lib.rs`).
#[expect(rustdoc::private_intra_doc_links)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopLevelAs {
    /// Consume `as` wherever it is grammatical.
    Assertion,
    /// Stop at a top-level `as`, leaving the keyword to the host grammar.
    HostSeparator,
}

/// How far a partial expression parse reaches over top-level commas — the one
/// production a host head has to choose between.
///
/// - [`PartialLevel::Assignment`] — one `AssignmentExpression`, stopping at the first
///   top-level `,`, which is the host's: `{#each items, i}` reads `i` as the index.
/// - [`PartialLevel::Sequence`] — a whole `Expression`, a top-level `,` included:
///   `{#await a, b then v}` and `{#each a, b as item}`, whose heads canonical reads as one
///   `SequenceExpression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartialLevel {
    /// Stop at a top-level `,`.
    Assignment,
    /// Read a top-level `,` as the comma operator.
    Sequence,
}

/// Build a detached [`Comment`] from a lexed comment token's positions.
///
/// `content_start` / `token_*` are local (pre-`base_offset`) byte offsets; the
/// stored spans are shifted into host coordinates by `base_offset` so embedded
/// `<script>` / `{expr}` comments slice the host source. The content end is the
/// token end minus the closing `*/` for block comments (`//` and `#!` run to the
/// token end). Returns the comment plus whether its content holds a line
/// terminator — block comments only — which callers fold into
/// `had_line_terminator` for ASI (a multi-line comment counts as one terminator).
fn comment_from_token(
    source: &str,
    token_start: usize,
    token_end: usize,
    content_start: usize,
    is_block: bool,
    base_offset: usize,
) -> (Comment, bool) {
    let content_end = if is_block { token_end - 2 } else { token_end };
    let content = &source[content_start..content_end];
    // Ask the `\n` question first — `Comment::content_is_multiline`, which is also the
    // `is_block` gate (a `//` comment's content can hold no terminator at all). It is a
    // single-`char` pattern, so it lowers to a `memchr`, whereas the full `LineTerminator`
    // predicate is a char-at-a-time searcher over the whole comment body (a long JSDoc block
    // pays that in full). And a `\n` *is* a line terminator, so on the common multi-line block
    // comment it answers the wider question for free; only a block comment with no `\n` at all
    // — a one-liner like `/* x */` — reaches the rare-terminator scan, which is spelled as the
    // shared production minus the character already ruled out rather than as its own list, so
    // widening the class cannot leave this behind.
    let multiline = Comment::content_is_multiline(is_block, content);
    let has_line_terminator =
        is_block && (multiline || content.contains(|c| is_es_line_terminator(c) && c != '\n'));
    let comment = Comment {
        content_span: Span::new(
            (content_start + base_offset) as u32,
            (content_end + base_offset) as u32,
        ),
        is_block,
        multiline,
        span: Span::new(
            (token_start + base_offset) as u32,
            (token_end + base_offset) as u32,
        ),
        from_template_reader: false,
        // Set later by the parser: a `(` glued to this comment makes it a cast's.
        owned_by_node: false,
    };
    comment.debug_assert_span_len();
    (comment, has_line_terminator)
}

/// A `<` region: what tsc's type-argument parse may still be consuming.
///
/// It opens at a binary `<` (a `<<` opens two — tsc re-scans it to a `<` and reads the
/// second as a nested list's), and a `>` reduced while it is open may be the token that
/// recovering parse stops at — which the printer must then never let end a line, nor put
/// a pair of its own behind (`BinaryExpression::may_close_type_arguments`). A `>>` closes
/// two nested lists and a `>>>` three, so each is such a token behind that many open
/// regions ([`LtRegions`]). It is a deliberate SUPERSET — no model of which tokens the
/// recovery takes — and it ends only where the printed form provably ends it, all of them
/// tokens the type grammar cannot take at list level:
///
/// - the closer of the delimiter the `<` was written in ([`Parser::exit_grouping`], read
///   against [`LtRegion::floor`] as `no_in_depth` reads its baseline) — call arguments,
///   a parameter list, `[…]`, `{…}`, each `${…}` of a template. **A grouping paren is
///   not one**: the printer may strip it, so the region re-anchors one level out
///   instead. A comma-list owner may retain an authored comparison pair when a later
///   sibling holds a flagged closer; retention leaves this region verdict unchanged
///   ([`Parser::exit_stripped_grouping`]);
/// - a statement, module-item or class-member boundary
///   ([`Parser::lt_regions_statement_base`]), and the two places a statement's own parts
///   stand past one: a do-while's test, past its body, and a `switch` clause's test, past
///   the discriminant and past the statements of the clause before it. Two `case` tests
///   with no statement between them are NOT parted: only a `:` and a keyword stand there,
///   and tsv's own type-argument scan reads through both.
///
/// A **body** is no boundary of the region it was written in — an arrow's, a function's,
/// a class's, an object literal method's: its statements start from the open regions,
/// and the regions are still open past its `}` ([`Parser::with_lt_region_inherited`]).
///
/// Ending it EARLY is the unsound direction (a `>` the printer may then end a line on,
/// or put a pair behind); ending it late costs one operator-leading line break, or one
/// withheld clarity pair, on a shape real code does not hold.
///
/// Regions die in the reverse of the order they opened: a later one opens at the same depth
/// or deeper, so it dies no later than every one before it ([`LtRegions`]).
// TODO: a region still outlives the part of a statement it was written in at these
// places, each the late (sound) direction: a `for` head's parts across their `;`
// (`for (let i = 0; i < n; i += c > d % e + f ? 1 : 2) {}`), a class heritage's or a
// decorator's paren into the class body or the member it heads
// (`class K extends (a < b ? B : C) { q = c > d % e + f; }`), and an object literal's
// computed key into a later property (`x = { [a < b]: 1, q: c > await d };`).
#[derive(Clone, Copy, Default)]
struct LtRegion {
    /// The [`Parser::grouping_depth`] the region lives at: it is dead once the depth drops
    /// below this.
    floor: u32,
    /// Where its `<` stands (a span coordinate, as [`Parser::current_pos`] gives). A `>`
    /// whose own LEFT operand holds the `<` is not this rule's — `(x < q) > c` and
    /// `x < 1 + 2 > c` are the chain whose `<` always prints in a pair
    /// (`BinaryOperator::can_flatten_with`), which ends the region on a `)` — so the reader asks for a `<` standing
    /// AHEAD of that operand ([`Parser::lt_regions_open_before`]).
    lt_pos: usize,
}

/// The `<` regions open at one point of the parse, in opening order — the earliest
/// [`LtRegions::CAP`] of them, which is every count a reader asks for: a `>` closes one
/// list, a `>>` two, a `>>>` three.
///
/// Dropping the rest loses nothing. Floors never decrease along the order regions opened
/// in (a later `<` stands at the same depth or deeper, and re-anchoring a stripped paren's
/// regions lowers them only to the depth every earlier one already lives at), so the
/// regions that die at a closer are always a suffix, and an untracked one is dead before
/// any tracked one it followed.
#[derive(Clone, Copy, Default)]
struct LtRegions {
    len: u8,
    open: [LtRegion; Self::CAP],
    /// One more than the [`LtRegion::floor`] of the first open region of a `<<` whose right
    /// operand is a name alone (`a << b`), `0` where none is open. tsc's recovering parse reads
    /// that name as a type parameter and goes on past the element
    /// (`Parser::behind_named_shift`). No later one outlives it. Read off the tracked
    /// regions, one opened past [`Self::CAP`] may outlive its own bracket, the sound direction.
    named_shift: u32,
}

impl LtRegions {
    /// The most lists one token closes (`>>>`).
    const CAP: usize = 3;

    /// Record a region that just opened; past [`Self::CAP`] it is not tracked.
    #[inline]
    fn open(&mut self, region: LtRegion) {
        if let Some(slot) = self.open.get_mut(usize::from(self.len)) {
            *slot = region;
            self.len += 1;
        }
    }

    /// Drop the regions that lived deeper than `depth` — the delimiter they opened in
    /// has closed.
    #[inline]
    fn close_above(&mut self, depth: u32) {
        while self.len > 0 && self.open[usize::from(self.len) - 1].floor > depth {
            self.len -= 1;
            if self.named_shift > depth + 1 {
                self.named_shift = 0;
            }
        }
    }

    /// Re-anchor the regions that lived deeper than `depth` AT `depth` — the grouping
    /// paren they opened in is one the printer may strip.
    #[inline]
    fn reanchor_above(&mut self, depth: u32) {
        for region in &mut self.open[..usize::from(self.len)] {
            region.floor = region.floor.min(depth);
            self.named_shift = self.named_shift.min(depth + 1);
        }
    }

    /// How many open regions have their `<` ahead of `operand_start`.
    #[inline]
    fn open_before(&self, operand_start: usize) -> usize {
        self.open[..usize::from(self.len)]
            .iter()
            .take_while(|region| region.lt_pos < operand_start)
            .count()
    }
}

/// One discarded grouping paren pair ([`Parser::grouping_parens`]): the span of the
/// expression it wrapped, and where its `(` stands, which is where a refinement's error
/// points.
#[derive(Clone, Copy)]
pub(super) struct GroupingParen {
    pub(super) inner: Span,
    pub(super) open: u32,
}

/// The counts a statement list ([`Parser::statement_list`]) keeps across its statements:
/// the enclosing frame's spine count and deepest nesting, restored when the list closes,
/// and the greatest of the statements' own so far.
/// How a pair-free root's expression ends ([`Parser::pair_free_root`]) — what tells the
/// node at its start that it is the whole of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RootEnd {
    /// Anywhere: an assignment's right side, which no comma continues.
    Anywhere,
    /// At anything but a comma, which would make the expression a sequence: a statement's
    /// expression.
    BeforeAnyButComma,
    /// [`RootEnd::BeforeAnyButComma`] in a `for` header's init or update clause — the one
    /// position a bare sequence prints bare too (`for (a, b; ; c, d)`), where everywhere
    /// else it takes a pair ([`Parser::sequence_pair`]).
    ForClause,
    /// At the `)` of a grouping paren, whose pair the author wrote.
    AtParenClose,
}

pub(super) struct StatementFrame {
    /// [`Parser::grouping_parens`]' length when the list opened, which each statement cuts
    /// the record back to: no pair inside a closed statement can wrap a target refined
    /// after it, and an enclosing pattern's own entries stand below the mark
    /// (`[({ b }), a = function () { s; }] = x`).
    grouping_mark: usize,
    outer: SpineCount,
    statements: SpineCount,
    /// The statements closed so far.
    closed: usize,
    outer_peak: u32,
    peak: u32,
}

impl StatementFrame {
    /// Close the statement just parsed and open the next: once the count has run long
    /// ([`SpineCount::runs_long`]) or the list has passed its first
    /// [`ListFrame::SUMMED`] statements, it joins the list's greatest and the parser's
    /// restarts; until then the statements count together, which costs a body of short
    /// statements nothing and overcounts it by a few dozen units, or a few printer pairs,
    /// at most. Neither test reads the printer pairs, so a format's output, whose pairs are
    /// grouping parens, is framed exactly as its input was. The deepest nesting restarts at
    /// every statement ([`DepthBudget::take_peak`]), so a chain is charged its own
    /// statement's, whatever came before it.
    #[inline]
    pub(super) fn next<const V: bool>(&mut self, parser: &mut Parser<'_, V>) {
        parser.grouping_parens.truncate(self.grouping_mark);
        self.closed += 1;
        if self.closed > ListFrame::SUMMED || parser.spine_runs_long() {
            self.statements = self.statements.max(parser.spine.take());
        }
        if parser.depth.is_deep() {
            self.peak = self.peak.max(parser.depth.take_peak(parser.grouping_depth));
        }
    }
}

/// The spine frames of a list whose elements are siblings — an array's or object's
/// elements, a call's arguments, a sequence, a declarator list, a class or type body's
/// members, a union's constituents, a switch's cases, an enum's members
/// ([`Parser::list_frame`]). The first [`ListFrame::SUMMED`] elements count in the
/// enclosing frame, which costs a short list nothing and overcounts it by at most their
/// sum; past them each element counts in a frame of its own, the first of which takes what
/// came before, and the list hands up the greatest — so a long list of short chains (a
/// data table, a minified sequence) is charged one element's chains, not their total.
pub(super) struct ListFrame {
    greatest: SpineCount,
    peak: u32,
}

impl ListFrame {
    /// The elements counted together before each takes a frame of its own.
    const SUMMED: usize = 8;

    /// Open the frame of element `index` (0-based), closing the one before it — its spine
    /// count and its deepest nesting ([`DepthBudget::take_peak`]) alike.
    #[inline]
    pub(super) fn element<const V: bool>(&mut self, parser: &mut Parser<'_, V>, index: usize) {
        if index >= Self::SUMMED {
            self.greatest = self.greatest.max(parser.spine.take());
            self.peak = self.peak.max(parser.depth.take_peak(parser.grouping_depth));
        }
    }

    /// Close the list: the enclosing frame takes the greatest of the elements' frames —
    /// the first of them holding what the frame counted before the list.
    #[inline]
    pub(super) fn close<const V: bool>(self, parser: &mut Parser<'_, V>) {
        if !self.greatest.is_empty() {
            parser.spine.fold(self.greatest);
        }
        if self.peak > 0 {
            parser.depth.fold_peak(self.peak);
        }
    }
}

// The spine units a link counts ([`Parser::spine_link`]): one for a binary or logical
// operator and for a member access, call or instantiation the member-chain printer
// flattens — the cheapest links to walk, since every walk over an operator chain iterates
// it, and every walk over a member and call chain iterates it too, but for the member-chain
// linearizer and the type strip, each of which recurses through only its first few links — and, for
// the dearer ones, the stack their walks spend per link over an operator's, rounded up over every
// build the contract covers: the native optimized and debug builds, and the WASM engine's two
// stacks (its shadow stack in linear memory, and the host engine's own, cold and tiered up). The
// re-entering links', an assertion's and a type suffix's weights keep about a quarter over the
// smallest at which every leg of the gates holds its nine-tenths margin, so a printer change that
// grows one of those walks fails the gate before it eats the contract's own margin, and the WASM
// engine sets them: the re-entering links' by its shadow stack once V8 has tiered the walks up, an
// assertion's by that shadow stack in either tier, and a type suffix's by the engine's own stack
// once tiered up (the native builds hold at lower ones). A non-null's is the smallest a debug
// build's frames hold, which price it above a subscript's (a run of `!` with a comment in each gap
// nests a doc level per link).
// Whether a link re-enters is the printer's answer (`printer::binary_left_operand_reenters`,
// `printer::call_may_print_whole`); the units themselves are graded over every pair of link kinds,
// a sample of triples and the links with comments in their gaps, natively by
// `tests/depth_limit.rs` and in the WASM engine by `scripts/depth_wasm.ts`.

/// The spine units of a binary or logical operator, a postfix `++` / `--`, or a qualified
/// name's `.`.
pub(super) const LINK_OPERATOR: u32 = 1;
/// The spine units of a member access, a call or an instantiation that the member-chain
/// printer flattens into its chain.
pub(super) const LINK_SUBSCRIPT: u32 = 1;
/// The spine units of a non-null assertion the member-chain printer flattens: a run of
/// `!` with a comment in each gap is printed as a doc that nests a level per `!`
/// (`Printer::build_commented_non_null_operand_doc`), whose walks a debug build's frames
/// price above a subscript's.
pub(super) const LINK_NON_NULL: u32 = 2;
/// The spine units of a link whose walk re-enters the expression printer for its operand:
/// a call or a `!` the member-chain printer does not flatten, one on a call (a curried call,
/// `f()!()`) or on a tagged template ([`Parser::call_link_units`]); a member over a tagged
/// template; a member or `!` over a call the printer prints
/// whole, and that call itself ([`Parser::member_link_units`], [`Parser::settle_call_link`]);
/// and a binary operator whose left operand the binary-chain printer does not flatten into
/// its chain ([`Parser::binary_link_units`]).
pub(super) const LINK_REENTRY: u32 = 10;
/// The spine units of a tagged template, whose tag the printer prints by re-entering the
/// expression printer; a link over a tagged template counts as a re-entry of its own
/// ([`Parser::member_link_units`], [`Parser::call_link_units`]).
pub(super) const LINK_TAG: u32 = 14;
/// The spine units of an `as` / `satisfies` link.
pub(super) const LINK_ASSERTION: u32 = 8;
/// The spine units of a type's `[]` / `[K]` suffix link.
pub(super) const LINK_TYPE_SUFFIX: u32 = 5;

/// The links a link's spine walk takes before it consults [`SpineMemo`]
/// ([`Parser::member_link_units`], [`Parser::call_link_units`]): a spine the walk ends
/// within — most of them — pays only the walk, which a bound this small keeps compact where
/// it is inlined.
const SPINE_WALK_LINKS: u32 = 4;

/// What the last walk past [`SPINE_WALK_LINKS`] found, keyed by the id of the node its
/// bounded walk stopped at (`None`: none yet). The link over a chain's operand stops one link
/// above where the link before it stopped, so its walk past the bound takes one step to a
/// key: a chain of `n` links walks `n` times the bound, not `n²` steps. Sound because a
/// stored row is never edited or truncated while the parser lives, so a node's answer is
/// fixed once it is built; a walk that meets no key (another chain's walk took the memo)
/// walks to the end of its spine — slower, never wrong.
///
/// Deliberately left out of [`Checkpoint`]: a rewind need not restore it, since an abandoned
/// branch's rows stay in the store and their ids are never reused, so a key one of them
/// left names that node alone and its answer stays true.
#[derive(Clone, Copy, Default)]
struct SpineMemo {
    /// The node [`Parser::spine_whole_past`] last stopped at.
    whole_at: Option<ExprId>,
    /// Whether the first call down that node's spine may be one the printer prints whole.
    whole: bool,
    /// The node [`Parser::call_units_past`] last stopped at.
    call_at: Option<ExprId>,
    /// [`Parser::call_link_units`] of that node.
    call_units: u32,
}

/// The first comment of a kind in a module item and how far the item's comments were read for
/// it, so that a list or a `>` that asks what stands ahead of it reads on from the last one
/// that asked (`Parser::read_item_comments`). Span coordinates.
#[derive(Clone, Copy, Default)]
struct ItemCommentScan {
    /// Where the reading stopped. One ahead of [`Parser::module_item_start`] is another item's.
    end: u32,
    /// Where the first such comment begins.
    first: Option<u32>,
}

/// One step of [`Parser::call_link_units`]' walk down a call link's operand: through a `!`'s
/// operand or an instantiation's expression, or the walk's end — [`LINK_REENTRY`] at a call
/// or a tagged template, else [`LINK_SUBSCRIPT`]. The one statement of the call rule, which
/// both the bounded walk and its continuation past the bound ([`Parser::call_units_past`])
/// take.
#[expect(clippy::inline_always)]
#[inline(always)]
fn call_spine_step(view: AstView<'_>, inner: ExprId) -> ControlFlow<u32, ExprId> {
    tsv_lang::fanout_probe::predicate();
    match &view.expr(inner).kind {
        ExpressionKind::TSNonNullExpression(n) => ControlFlow::Continue(n.expression),
        ExpressionKind::TSInstantiationExpression(i) => ControlFlow::Continue(i.expression),
        ExpressionKind::CallExpression(_) | ExpressionKind::TaggedTemplateExpression(_) => {
            ControlFlow::Break(LINK_REENTRY)
        }
        _ => ControlFlow::Break(LINK_SUBSCRIPT),
    }
}

/// The parser's one-token lookahead slot: nothing cached, the next code token, or the
/// lexer error lexing it hit — held for the next `advance` to park, so a peek never
/// swallows an error. One enum, so `advance` asks it one question.
#[derive(Clone)]
pub(super) enum PeekSlot {
    Empty,
    Token(Token),
    Error(Error),
}

impl PeekSlot {
    /// The cached token, if one is.
    #[inline]
    pub(super) fn token(&self) -> Option<&Token> {
        match self {
            Self::Token(token) => Some(token),
            Self::Empty | Self::Error(_) => None,
        }
    }
}

/// The parser state [`Parser::rewind`] restores after one of the grammar's
/// speculative parses ([`Parser::parse_arrow_or_rewind`],
/// [`Parser::parse_type_arguments_or_rewind`], [`Parser::type_arguments_follower_settled`]
/// and a parameter's decorator-list read in `parse_parameter`):
/// the lexer cursor, the
/// one-token window with its decoded values and line-terminator flags, `prev_end`,
/// a peek's stored lexer error, whether a lexer error is parked, the escaped keyword and
/// bare-head hint read so far, the grouping depth, the
/// depth-limit counts ([`Parser::depth`] — whose nesting is restored on every path anyway,
/// but whose deepest level an abandoned parse may have raised — and [`Parser::spine`]), the
/// open `<` regions that are read against it ([`Parser::lt_regions`]) and the error
/// kept from an abandoned type-argument list
/// ([`Parser::abandoned_type_arguments_error`]), and the scratch stacks' tops, the comment
/// ledger's among them.
/// Context flags (`allow_in`, `in_await`, …) are not carried — their combinators
/// restore them on every path — and neither are stored rows or pool text, which an
/// abandoned parse simply leaves unreachable (the scratch stacks' tops are carried:
/// an abandoned parse's open frames must not outlive it).
///
/// ⚠️ That first exemption is a **standing obligation**, not an observation: a
/// context flag whose save/restore is hand-rolled around a `?` leaks its value
/// out of an abandoned parse, and nothing here can see that it did. Every one
/// goes through [`Parser::with_context_flag`], or a combinator that restores on
/// success and error alike as it does ([`Parser::with_fn_context`],
/// [`Parser::with_strict_scope`]), for exactly this reason. Nothing likewise forces
/// a NEW `Parser` field into this struct — the destructuring in [`Parser::rewind`]
/// guards only the other direction — so a field added below `grouping_depth` must be classified here
/// by hand: carried, combinator-restored, or provably immutable for the parse.
/// `record_grouping_parens`, `in_for_header` and `pair_free_root` are combinator-restored. `grouping_parens`
/// is deliberately not carried: an entry an abandoned parse leaves names a `(`…`)` pair
/// that is in the source however the rest is read, so it can only ever mark a target the
/// real parse also sees wrapped. These are deliberately not carried either, each a fact about the
/// source that outlives the reading that found it:
///
/// - `abandoned_type_argument_lists` and `type_argument_lists_kept` — which `<` open no
///   type-argument list, and which open one whatever follows it, in which context.
///   Surviving the rewind is their whole purpose
///   ([`Parser::abandoned_type_argument_lists`]).
/// - `await_name_operand` — where a name `await` stood at this goal. It is read once,
///   against the position of the error the whole parse ends on, and the tokens an
///   abandoned parse read are the ones its re-read reads.
/// - `type_shell` — the pair of the parenthesized type read last. Its one reader asks about
///   the token just consumed, which the same reading consumed.
/// - `call_arguments_stop` — the token a method signature's parameter list last stopped at.
///   Its one reader asks about the token the reading that set it stopped at.
/// - `module_item_start` — where the module item being read began, which no speculation
///   leaves.
/// - `cast_comments`, `unowned_cast_comments`, `ignore_directives` — the first type-cast
///   comment or format-ignore directive of that item and how far it was looked for
///   ([`ItemCommentScan`]): facts about the comments, which a re-read finds again.
/// - `shift_operand` — where the operand of the `<<` read last begins. Its one reader asks
///   about the `<` behind that operand, which the same reading reads next.
/// - `preserved_a_paren` — set by a pair an abandoned parse wrapped; it may over-report,
///   which costs its one reader a second parse.
/// - `decorated_parameter_properties` — which decorator runs belong to a parameter
///   property, whose re-read it keeps to one ([`Parser::decorated_parameter_properties`]).
///
/// A comment's `owned_by_node` is written through the ledger rather than appended to it,
/// so truncating the ledger does not undo a claim on a comment drained AHEAD of the
/// checkpoint — one glued to the token the parser had peeked.
/// [`Parser::parse_type_arguments_or_rewind`] cannot leave such a claim from the list it
/// tries: that token opens the list's first argument, which is read as a type, and the
/// type grammar claims no comment. The comparison reading it then may try
/// (`Parser::type_arguments_follower_settled`) reads that token as an expression, which
/// can claim one, so that speculation puts back the claims it made on the comments
/// drained ahead of its checkpoint. The parameter site keeps any claim its decorator-list
/// read makes across the rewind, and that is safe: the re-read parses the same decorator
/// list the same way, so every surviving claim is one it makes again.
#[derive(Clone)]
pub(super) struct Checkpoint {
    lexer: LexerCheckpoint,
    current: Token,
    current_decoded: Option<PoolText<Text>>,
    peek: PeekSlot,
    peek_decoded: Option<PoolText<Text>>,
    lex_failed: bool,
    escaped_keyword: Option<u32>,
    had_line_terminator: bool,
    peek_had_line_terminator: bool,
    prev_end: usize,
    marks: verbatim::Marks,
    grouping_depth: u32,
    depth: DepthBudget,
    spine: SpineCount,
    lt_regions: LtRegions,
    abandoned_type_arguments_error: Option<Error>,
    bare_head_hint: Option<ExprId>,
    /// The scratch stacks' tops, the comment ledger's among them, truncated to on every
    /// rewind. The stores are not: an abandoned row stays orphaned, and the ids already
    /// handed out stay valid.
    scratch_marks: ScratchMarks,
    #[cfg(feature = "_internal_ast_census")]
    ast_census_mark: u32,
}

/// [`Parser::parse_expression_to_brace`]'s answer: the island's root, the offset of the `}` it
/// stops at, whether a `/` it read stands where the raw scans may read it the other way
/// ([`Parser::slash_unlike_scans`]), and its comments.
pub(crate) type BraceIsland = (ExprId, usize, bool, Run<Comment>);

#[expect(clippy::struct_excessive_bools)]
pub(crate) struct Parser<'a, const V: bool> {
    /// The document's expression, statement, type, payload and value-run stores, its text
    /// pool and its comments, shared by every parser of the document. `'a` is the source's
    /// lifetime, which the `&mut` borrow shares.
    stores: &'a mut AstStores,
    source: &'a str,
    /// This parser's entry in the type-argument close scan's memo, for `source`'s bytes.
    _angle_close_memo: expression_lookahead::AngleCloseMemoGuard,
    lexer: Lexer<'a>,
    /// The current token's classification + span as the lexer's 12-byte POD,
    /// stored in place so `advance()` has the lexer write it directly
    /// (`self.lexer.next_token_into(&mut self.current)`) with no intermediate
    /// `Token` scattered into separate scalar fields. Every other writer assigns a
    /// whole token, except the `>>` / `>>>` / `<<` splits, which narrow it in place
    /// (`start` + `kind`).
    /// The rare decoded value rides out-of-band in `current_decoded` (escape paths
    /// only), mirroring the lexer's split.
    current: Token,
    /// Decoded string/identifier value for the current token (escape paths only),
    /// copied into the text pool at receipt so it is a `Copy` `PoolText<Text>` rather than an
    /// owned `String` — the lexer decodes into a reused scratch buffer and the parser
    /// copies it out immediately, so no per-literal `String` survives. A rewind restores
    /// it as a value; the text an abandoned token pushed stays in the pool, unnamed.
    current_decoded: Option<PoolText<Text>>,
    /// Single-token lookahead slot, stored as the 12-byte `Token` POD with its
    /// decoded value out-of-band in `peek_decoded` (mirroring the `current` /
    /// `current_decoded` split). Consuming the peek is then a direct `Token` copy
    /// into `current` with no intermediate lookahead struct to reassemble. A lexer
    /// error the peek hit waits here too, for the next `advance` to park.
    peek: PeekSlot,
    peek_decoded: Option<PoolText<Text>>,
    /// The first lexer error the token pump met, parked: `advance` cannot fail, so
    /// the error waits for the next judgment point ([`Parser::settle`]) and the
    /// current token reads `Eof` from then on.
    pub(super) lex_error: Option<Error>,
    /// The start of the earliest keyword token spelled with a unicode escape that no
    /// reading has taken as a name yet (`\u0069f`). tsc's scanner reads such a word as the
    /// keyword with an escape flag, and its parser errs exactly where the token is
    /// consumed as the keyword, never where it is read as a name — the positions where a
    /// printer's decoded reprint would read as the keyword (TS1260). The token is noted as
    /// it is lexed, off the hot pump ([`Parser::current_decoded_to_pool`]); reading it as
    /// a name clears the note ([`Parser::escaped_name`]); a note whose token has left the
    /// token window was read as the keyword, an error [`Parser::settle`] raises.
    /// A checkpoint carries it, so a speculation that read the word one way and rewinds
    /// to read it the other leaves no trace. The earliest note wins: one whose token has
    /// left is an error no later reading undoes.
    pub(super) escaped_keyword: Option<u32>,
    /// Whether a judgment point has raised the parked lexer error
    /// ([`Parser::settle`]); `rewind` asserts it, so a speculation that judges a
    /// result without settling it fails under debug.
    #[cfg(debug_assertions)]
    pub(super) lex_error_settled: std::cell::Cell<bool>,
    base_offset: usize, // Offset in full source (for embedded expressions)
    /// Where this parser's comment ledger starts on the stores' comment scratch: the
    /// comments it has drained, in source order, are the frame above it
    /// ([`Parser::comments`]), handed over as a `Run<Comment>` by `take_comments`. The
    /// scratch keeps its capacity across documents, so a warm parse never allocates for
    /// comments.
    comment_mark: ListMark<Comment>,
    /// True if a line terminator occurred between the previous token and current token.
    /// Used for ASI (Automatic Semicolon Insertion).
    had_line_terminator: bool,
    marks: verbatim::Marks,
    /// End position of the previous token (before current). Used for span calculation
    /// when ASI inserts a semicolon.
    prev_end: usize,
    /// Whether a top-level `as` is TypeScript's assertion operator. Set per partial
    /// parse from a [`TopLevelAs`] policy — false only where the host grammar spells its
    /// own separator `as` (`{#each items as pattern}`), never as a blanket
    /// "Svelte template" rule (`{#await p as T then v}` keeps it) — and only at the
    /// head's own level: a grouping delimiter (`grouping_depth`) or a body
    /// ([`Parser::with_body_frame`]) is where the separator cannot sit.
    ///
    /// `satisfies` is deliberately NOT gated by this: no host separator collides with it,
    /// so it is an assertion in every context.
    top_level_as_is_assertion: bool,
    /// Where a top-level `as` starts being the host's while
    /// [`Parser::top_level_as_is_assertion`] is false, as a local offset: one that
    /// starts before it is TypeScript's. `0` — every such `as` the host's — except in
    /// [`Parser::expression_extent`].
    host_as_from: u32,
    /// Nesting depth inside grouping delimiters (`(...)`, `[...]`, `{...}`, `${...}`),
    /// maintained by [`Parser::enter_grouping`] / [`Parser::exit_grouping`].
    /// Used to disambiguate context-sensitive keywords inside nested expressions:
    /// - `as`: always a type assertion when depth > 0, even when
    ///   `top_level_as_is_assertion` is false (Svelte `#each` partial parsing)
    /// - `in`: a binary operator once the depth rises above [`Parser::no_in_depth`],
    ///   even when `allow_in` is false (for-loop header parsing)
    ///
    /// ⚠️ A reading of this counter is meaningless without a **baseline**, and the
    /// two consumers above use different ones — a literal `0` for `as` (that region
    /// opens at the parse root, where a fresh `Parser` starts at 0) and
    /// `no_in_depth` for `in` (that region opens mid-parse, at whatever depth the
    /// enclosing expression had reached). Copying one gate's baseline to the other
    /// is the bug this split exists to prevent.
    grouping_depth: u32,
    /// The parse's nesting against `tsv_lang`'s nesting limit, in wire levels, and the
    /// deepest level reached ([`DepthBudget`]) — every level but the grouping delimiters',
    /// which [`Parser::grouping_depth`] counts and the limit is tested beside. Seeded by an
    /// embedded parse with the host markup's nesting, so a Svelte document's budget is
    /// document-wide. Every level entered is left on every path out ([`Parser::nested`]).
    pub(crate) depth: DepthBudget,
    /// The open frame's spine count against `tsv_lang`'s spine limit ([`SpineCount`]):
    /// added to by every link ([`Parser::spine_link`]), framed where siblings can run long
    /// ([`Parser::chain`], [`Parser::statement_list`]). A [`Checkpoint`] carries it, so a
    /// rewind cannot leave what an abandoned branch counted.
    spine: SpineCount,
    /// What the link pricing's spine walks found past their bound, carried from link to link
    /// ([`SpineMemo`]).
    spine_memo: SpineMemo,
    /// Which tier of the spine count the parse runs ([`Parser::spine_runs_long`]): `false`,
    /// the cheap tier every parse starts in, charges each link the printer's walks may price
    /// at [`LINK_REENTRY`] the most that link can cost, without asking the printer's predicate
    /// or walking the spine, and opens no frame a count's length decides — so its count is
    /// never below the exact tier's, and a parse it accepts is one the exact tier accepts,
    /// built the same. `true` prices every link as its walks do. Any depth refusal in the cheap
    /// tier ([`Parser::too_deep`]) sets [`Parser::depth_refused`], and the driver runs the
    /// whole parse again in the exact tier, whose verdict, tree and error are reported.
    depth_exact: bool,
    /// Whether the parse has refused a depth in the cheap tier ([`Parser::depth_exact`]),
    /// even where a speculation rewound past the refusal and the parse went on: the refusal
    /// may be one the exact tier would not make, so the parse is run again in it. Not part
    /// of a [`Checkpoint`].
    depth_refused: std::cell::Cell<bool>,
    /// When `true`, grouping parens `(expr)` are preserved as an internal
    /// `ParenthesizedExpression` node instead of being discarded. Off by default
    /// (matching acorn/Svelte, whose public AST is paren-free); enabled only for
    /// the `{#snippet}`-parameter sub-parse, where Svelte parses with acorn's
    /// `preserveParens: true` and skips `remove_parens`. Set via
    /// `crate::__private::parse_embedded_preserve_parens`.
    pub(crate) preserve_parens: bool,
    /// Set when [`Parser::preserve_parens`] wrapped at least one grouping pair in a
    /// `ParenthesizedExpression` — read by `crate::__private::parse_embedded_preserve_parens`,
    /// whose caller then owes the paren-free tree a parse of its own. Never cleared, so a pair a
    /// speculative parse built and a rewind abandoned leaves it set: an over-report costs that
    /// caller one redundant parse and is never a wrong answer.
    pub(crate) preserved_a_paren: bool,
    /// When `true`, every discarded grouping paren is recorded in
    /// [`Parser::grouping_parens`], not only one around a literal or an assignment. Set
    /// only while [`Parser::parse_binding_pattern`] reads its pattern as an array/object
    /// literal: a binding pattern admits no parenthesized target at all.
    /// A function, class or arrow block body inside the pattern clears it
    /// ([`Parser::with_body_frame`]), since no paren there can wrap one of the pattern's
    /// targets; the rest of the pattern's nesting records too — an arrow's concise body,
    /// a default's own grouping — harmlessly, as an entry matches only a target whose own
    /// span it wraps.
    record_grouping_parens: bool,
    /// The grouping parens the parse discarded where a paren the internal AST drops still
    /// decides a verdict, in parse order: every pair while
    /// [`Parser::record_grouping_parens`] is set (acorn's `parenthesizedBind`), and
    /// otherwise a pair around an object or array literal or an assignment (acorn's
    /// `parenthesizedAssign`: none of the three may be a parenthesized assignment target,
    /// `({ a }) = x`). A list because tsv refines the literal after the parse instead of
    /// threading a record through it. Read by the cover-grammar refinement
    /// (`grouping_paren_around`), cut back by [`Parser::parse_binding_pattern`] and at
    /// each statement ([`StatementFrame`]); never reaches the wire.
    grouping_parens: Vec<GroupingParen>,
    /// Where the binding pattern being refined began its entries in
    /// [`Parser::grouping_parens`]: a binding target's paren lookup reads only those, since
    /// a pair recorded before the pattern opened wraps none of its targets.
    binding_paren_mark: usize,
    /// The span of the object rest target being refined (`{ ...TARGET }`), which the
    /// parenthesized-literal target rule exempts: an object rest admits no pattern target
    /// at all, an early error tsv defers with or without a pair.
    object_rest_argument: Option<Span>,
    /// True when parsing inside `declare namespace`/`declare module` (acorn/babel
    /// `inAmbientContext`). Relaxes a few ambient-only grammar rules — notably a
    /// single trailing comma after a rest parameter is tolerated throughout the
    /// subtree (see the rest-comma checks in `parameters.rs`/`types.rs`). It does NOT
    /// force functions bodiless — a plain `function f() {}` inside a `declare
    /// namespace` is an ordinary function declaration (its ambient implementation
    /// error is deferred to diagnostics).
    in_ambient_context: bool,
    /// Whether a line terminator (including before/inside comments drained
    /// during the peek) precedes the cached peek token. Only meaningful while
    /// `peek` holds a token (`PeekSlot::Token`); consumed by `advance()`.
    peek_had_line_terminator: bool,
    /// Whether to allow `in` as a binary operator.
    /// Set to false when parsing for-loop headers to distinguish `for (x in y)` from expressions.
    allow_in: bool,
    /// The [`Parser::grouping_depth`] at which the current `[~In]` region began —
    /// the baseline the `in`-is-a-binary-operator gate compares against, so the
    /// question it asks is "has a grouping opened **since this region
    /// began**?" rather than "is any grouping open anywhere?". Only meaningful
    /// while `allow_in` is false; set (save/restore) by [`Parser::with_no_in`],
    /// which opens a region at a for header's expression head and at each of its
    /// declaration's initializers. A plain `== 0` test would read the
    /// enclosing expression's delimiters — `fn(function () { for (k in o) {} })`
    /// parses its header at depth 1 — and take the for-in separator for a
    /// relational `in`.
    no_in_depth: u32,
    /// Whether the parse is inside a `for` header's expression head or declaration
    /// initializer, nested functions included — the region over which the printer
    /// parenthesizes every `in` binary (`Printer::in_for_init`), so that each `in` link
    /// there is walked by re-entering the expression printer
    /// ([`Parser::binary_link_units`]). Set (save/restore) by [`Parser::with_no_in`].
    in_for_header: bool,
    /// Whether a `/` or `/=` token the parse read — a division, or a regular expression's
    /// opening — follows a token after which the raw byte scans may read it the other way
    /// (`scan::scans_read_slash_alike`). Sticky and not part of a checkpoint: a rewound
    /// speculation leaves it set, which only over-reports. Read once, by an island parse that
    /// found its own close ([`Parser::parse_expression_to_brace`]).
    slash_unlike_scans: bool,
    /// The innermost open position whose bare assignment prints without the pair the
    /// printer gives an assignment elsewhere ([`Parser::pair_free_root`], save/restore):
    /// where it starts, and how its expression ends.
    pair_free_root: Option<(usize, RootEnd)>,
    /// The [`Parser::grouping_depth`] at which the innermost open conditional
    /// **consequent** began, or `None` outside one — tsc's
    /// `allowReturnTypeInArrowFunction` flag, `Some` where tsc passes `false`.
    ///
    /// In a consequent a `:` after a parenthesized arrow head may be the
    /// conditional's own (`a ? (b) : c => d` is `a ? b : (c => d)`), so a
    /// parenthesized arrow there may keep a return-type annotation only when a
    /// second `:` follows the whole arrow; [`Parser::parse_arrow_or_rewind`]
    /// asks. Set by [`Parser::with_arrow_return_type_barred`] at the `?`, read
    /// through [`Parser::arrow_return_type_barred`] against the same baseline
    /// rule as `no_in_depth` — a grouping opened *since* the `?` is a fresh
    /// expression frame where tsc passes `true` again, so only the consequent's
    /// own depth is barred, and in JS a `case` clause's test
    /// ([`Parser::with_case_test_return_type`]) — and lifted by every body
    /// ([`Parser::with_body_frame`]) and, in TypeScript, every `yield` argument, the two
    /// places tsc resets the flag without opening a delimiter, plus the head it commits to a signature outright
    /// (`Parser::parse_arrow_or_rewind`). It survives into an arrow's concise
    /// body, the conditional's alternate and an assignment's right side, which
    /// inherit it exactly as tsc threads the parameter through those three.
    arrow_return_type_barred_at: Option<u32>,
    /// The OPEN `<` regions — the one input of
    /// `BinaryExpression::may_close_type_arguments`, where the hazard, tsc's recovering
    /// list parse, is stated. What a region is, and where one ends: [`LtRegion`].
    ///
    /// Carried by [`Checkpoint`], since a speculative parse may open one.
    lt_regions: LtRegions,
    /// What [`Parser::lt_regions`] is reset to where a statement (or a class member)
    /// begins: the regions a **body** inherited. A statement's own regions die with it — a
    /// head's `<` says nothing about the body (`if (x < q) a > b`) — but a body written
    /// inside an open region is still inside it, tsc reading an arrow's block as a type
    /// literal and its `return (` as a method signature
    /// (`x < (() => { return (a > b); })`). [`Parser::with_lt_region_inherited`] hands the
    /// open regions down and restores both on the way out.
    lt_regions_statement_base: LtRegions,
    /// The `<` tokens (their offsets in [`Parser::source`]) that
    /// [`Parser::parse_type_arguments_or_rewind`] tried as a type-argument list and
    /// abandoned, each with the context it was read in — asked again at one of them in
    /// that context, it hands the `<` back at once.
    ///
    /// **Why it exists.** An expression inside a type inside a tried list is read by
    /// the abandoned list and again by the operator reading that replaces it (a type
    /// literal's computed key, an import type's options). A list tried inside such an
    /// expression would then be tried once per reading of every list around it, which
    /// doubles the work at each level of nesting; remembered, it is tried once.
    ///
    /// **Its contract.** An entry says *the list at this `<` fails past its first
    /// separator when read in this context*. The tokens from a `<` on are the same on
    /// every read, so the context is all a second read can differ in — and it does
    /// differ, because the reading that replaces an abandoned one may open or close a
    /// function scope over the same tokens: an arrow head is tried under the arrow's
    /// own function context and re-read as a grouped expression under the enclosing
    /// one, and a function type's parameter annotation, read under the enclosing
    /// context, is re-read as an arrow function's. So the key holds every flag the
    /// expressions in a list inherit ([`Parser::type_arguments_context_key`]), and a
    /// read in another context tries the list again.
    ///
    /// A list is abandoned a second way, whole: where the token after its `>` is one
    /// tsc's `canFollowTypeArgumentsInExpression` refuses and acorn-typescript does not,
    /// and tsc's comparison reading parses (`Parser::type_arguments_follower_settled`).
    /// That entry says the same thing — the `<` is the operator in this context — and is
    /// a fact about the same tokens.
    abandoned_type_argument_lists: Vec<(u32, u8)>,
    /// The `<` tokens whose type-argument list was read whole, followed by a token only
    /// tsc refuses, and KEPT because tsc's comparison reading does not parse
    /// (`Parser::type_arguments_follower_settled`), each with the context it was read in
    /// — read again at one of them in that context, the list is kept without asking. The
    /// twin of [`Parser::abandoned_type_argument_lists`]'s whole-list entries, and for the
    /// same reason: the comparison reading is a parse of everything after the `<`, which
    /// holds any list nested there, so unremembered each answer would be asked once per
    /// reading of every list around it.
    type_argument_lists_kept: Vec<(u32, u8)>,
    /// Whether a whole type-argument list followed by a token only tsc refuses is put to
    /// tsc's comparison reading at all (`Parser::parse_type_arguments_or_rewind`). Off only
    /// in the re-parse [`parse_retrying_acorn_followers`] runs where tsc rejects the text,
    /// which reads every such list as acorn-typescript does.
    tsc_followers: bool,
    /// Whether this parse gave a whole list up to tsc's comparison reading
    /// ([`Parser::abandoned_type_argument_lists`]'s whole-list entries) — the reading the
    /// acorn re-parse would undo, so without one there is nothing to re-parse for.
    gave_up_list_to_tsc_follower: bool,
    /// Whether this parse KEPT a whole list past a follower only tsc refuses
    /// ([`Parser::type_argument_lists_kept`]) — tsc's comparison does not parse there, so
    /// tsc rejects the text, which earns a parse that also gave a list up the acorn
    /// re-parse even where it succeeded.
    ///
    /// Neither flag is rewound: they are facts about the tokens, as the sets are, and one
    /// set inside an abandoned speculation can only over-report.
    kept_list_past_tsc_follower: bool,
    /// The span of the parenthesized type read last, pair included: a paren shell where the
    /// tokens are an expression's. The `)` of a call in an arrow function's block body closes
    /// none, the type grammar reading it as a method signature's
    /// (`Parser::printed_tail_could_complete_type_arguments`).
    type_shell: Span,
    /// The raw start of the token the parameter list of a method signature opening on a name
    /// last failed at, inside a call's arguments where the tokens are a block body's, or the
    /// `=>` directly behind one that parsed, an arrow function's in a conditional
    /// (`Parser::printed_tail_could_complete_type_arguments`).
    call_arguments_stop: u32,
    /// Where the module item being read begins, or `0` in a parse of an expression alone.
    /// No statement around the current token begins ahead of it, a namespace's own aside.
    module_item_start: u32,
    /// The module item's type-cast comments, read up to a `>` that may close a list
    /// (`BinaryExpression::behind_shell_refusal`).
    cast_comments: ItemCommentScan,
    /// Those no token owned when read, up to a list's `<`
    /// (`Parser::cast_comment_may_strip_shell`).
    unowned_cast_comments: ItemCommentScan,
    /// Its format-ignore directives, read up to a list's `<` (`Parser::body_pair_ends_list`).
    ignore_directives: ItemCommentScan,
    /// The raw start of the token behind the `<<` read last (`Parser::behind_named_shift`), or
    /// `0` before the first: no operand of a `<<` begins the source.
    shift_operand: u32,
    /// The error of the abandoned type-argument list that reached furthest into the
    /// source, kept for the case where the operator reading fails too: the parse then
    /// reports whichever error reached further
    /// ([`Parser::prefer_abandoned_type_arguments_error`]). Carried by [`Checkpoint`],
    /// so a list abandoned inside a parse that is itself abandoned leaves nothing
    /// behind.
    abandoned_type_arguments_error: Option<Error>,
    /// Where each decorated parameter property's decorator run begins (its first `@`),
    /// once read. A parameter property's decorators sit one wire level deeper than a plain
    /// parameter's — on the binding inside the `TSParameterProperty` — and a run is parsed
    /// before the modifier that says which one it is, so the first read of a run that turns
    /// out to belong to a property is rewound and read again with that level charged
    /// ([`Parser::nested`]); read again at an offset here, the run is charged up front. A
    /// fact about the tokens, so it survives every rewind, and it keeps the re-reads to one
    /// per run however deep such parameters nest. Sorted, so a lookup is a binary search over
    /// contiguous memory; a run is first read in source order, so an insert is a push except
    /// past a rewind.
    decorated_parameter_properties: Vec<u32>,
    /// The syntactic goal symbol (`Script` vs `Module`) this parse runs against.
    /// Fixed for the whole parse — embedders (Svelte) and the standalone
    /// `parse`/`format` default to `Module`; a `Reading` that names one overrides it.
    goal: Goal,
    /// The language this parse reads its text in. Set once, at construction, so no
    /// speculation's checkpoint holds it. The [`Program`] built here records it, and the
    /// raw scans ahead of the parse read the source by it ([`Parser::operand_grammar`]).
    dialect: Dialect,
    /// The `[Await]` grammar context. `true` (`[+Await]`) inside an async
    /// function/arrow/method/generator's params or body, a class static
    /// initialization block, a `for await` head, and — by default — module top
    /// level; reset to `false` (`[~Await]`) on entering a non-async
    /// function-like scope, and at Script top level. When `false`, `await` is
    /// not an await-expression: under `Goal::Script` it is an ordinary
    /// identifier (`await_is_identifier`), under `Goal::Module` it is reserved.
    in_await: bool,
    /// The `[Await]` context this position would have under `Goal::Module`: `true` at
    /// top level, the enclosing function's own `is_async` inside one — replaced and
    /// restored beside `in_await` by [`Parser::with_fn_context`]. At `Goal::Script`,
    /// where `in_await` is `false` at top level, it is what says a name `await` stands
    /// where a module would read an await expression, and a `for await` where a module
    /// would take the loop (`parse_for_statement`'s goal gate).
    in_await_if_module: bool,
    /// Where the same-line token after the latest such name `await` starts — the
    /// operand a module would have read. A Script error reported exactly there died
    /// only because `await` is a name at this goal, so [`Parser::parse`] marks it a
    /// goal gate for the format fallback (`Error::is_goal_gated`).
    await_name_operand: Option<usize>,
    /// Whether the code being parsed is **strict**. Seeded from the goal — Module
    /// code is always strict, Script code starts sloppy — and turned on (never off)
    /// by a `"use strict"` directive prologue, by entering a class, and by
    /// inheritance into every nested scope. It is a property of the source text,
    /// not of the goal: unlike `[Await]`/`[Yield]` it is never *cleared* going
    /// inward, so its scopes save-and-restore rather than replace
    /// ([`Parser::with_strict_scope`]).
    ///
    /// It gates the strict-mode rules the parser enforces, and this is where that list
    /// is kept — every other mention names this field rather than re-spelling it. The
    /// spec words each as a Static Semantics early error (*IsStrict(this production)*;
    /// only the informative Annex C restates the two literal rules as disallowed
    /// productions), which the reject-vs-defer line would defer; they reject because
    /// tsc reports all of them wherever it reads the file: its parser rejects the two
    /// literal rules (TS1121 / TS1489, TS1487 / TS1488), and its binder reports a strict
    /// `with` (TS1101) among the grammar errors it raises even in an unchecked
    /// JS file (acorn rejects all of them too):
    ///
    /// - the **leading-zero numeric literals** (`010`, `08`), read by
    ///   `parse_number_or_bigint_literal` at the moment the token becomes a node;
    /// - the **legacy string escapes** (`'\7'`, `'\08'`, `'\8'`), read by
    ///   `Parser::extract_string_cooked` — the one seam every string literal is
    ///   consumed through — and re-read over a body's earlier prologue literals when a
    ///   `"use strict"` directive turns it strict (`Parser::note_directive`);
    /// - the **`with` statement**, read at its keyword by the statement dispatch.
    ///   `with` stays a `ReservedWord` in every mode, so only the statement moves.
    ///
    /// Each is read at consumption, so the lexer stays mode-free and a peeked token is
    /// never graded under the wrong mode. The other strict-mode **early errors**
    /// (duplicate parameters, reserved words as binding names, an assignment to `eval`)
    /// are a separate, deferred question: they parse under every mode and belong to the
    /// diagnostics layer.
    strict: bool,
    /// The `[Yield]` grammar context. `true` (`[+Yield]`) inside a generator
    /// function's params **and** body; reset to `false` (`[~Yield]`) on entering
    /// any non-generator function-like scope (a plain function, an arrow, a class
    /// static block or field initializer) and at top level. Unlike `[Await]` it
    /// is never goal-driven — a generator is marked by `*`, not by module vs
    /// script. It gates the bare-`yield`-operand guard (`is_bare_assignment_head`):
    /// a `yield` expression can only be a complete `AssignmentExpression` that no
    /// operator extends where `yield` is actually a `YieldExpression`, i.e. in
    /// `[+Yield]`. Outside a generator `yield` is a (deferred) reserved-word
    /// identifier, so the guard must not fire — see the guard in `expression.rs`.
    in_yield: bool,
    /// Whether the nearest function-like scope is a class static block, whose
    /// `ClassStaticBlockStatementList` derives no `ReturnStatement` (it is `[~Return]`, as
    /// ecma262 states the parameter). Set by the static block and cleared by every
    /// function-like scope ([`Parser::with_fn_context`]), so a function or arrow inside the
    /// block takes `return` again. Not the `[Return]` parameter itself: tsv accepts a
    /// top-level `return`, so only the static block refuses one.
    in_class_static_block: bool,
    /// Whether the type grammar disallows function/constructor types at the
    /// current position: a union/intersection constituent (after `|`/`&`,
    /// including the leading-operator forms) or a type-operator operand
    /// (`keyof`/`unique`/`readonly`). TS (and acorn-typescript) admit
    /// `FunctionType`/`ConstructorType` only at full-type positions, so at these
    /// operand positions a `(` is always a parenthesized type — a following `=>`
    /// belongs to an enclosing construct (e.g. the enclosing arrow function's own
    /// `=>` in `(): A & (B) => x`) — and `new () => T` / `<T>() => U` are syntax
    /// errors (`A & () => x` must be written `A & (() => x)`). Set by the
    /// constituent/operand parses in `types.rs`; cleared at every full-type
    /// descent (`parse_type`), so nested positions (type arguments, tuple
    /// members, object-type members, conditional branches, parenthesized inners)
    /// parse function types greedily again.
    fn_type_disallowed: bool,
    /// Whether the type grammar disallows conditional types at the current
    /// position: the extends clause of a conditional type and the constraint of
    /// a constrained `infer` (acorn-typescript's
    /// `inDisallowConditionalTypesContext`). Read by the constrained-infer
    /// parse: at a disallow position `infer U extends C ? …` keeps `C` as the
    /// constraint (the `?` belongs to the enclosing conditional); at an allow
    /// position the same tokens are a conditional whose check is the bare
    /// `infer U` (see `pending_conditional_extends`). Cleared at every
    /// full-type descent (`parse_type`), matching acorn's allow-context resets
    /// (parenthesized inners, tuple/object members, type arguments, and — via
    /// its explicit signature wrapper — function/constructor-type params and
    /// returns).
    conditional_type_disallowed: bool,
    /// Hand-off from the constrained-infer parse to `parse_type`: when
    /// `infer U extends C` at an allow-conditional position is directly
    /// followed by `?`, the already-parsed `C` re-binds as the extends clause
    /// of a conditional whose check is the bare `infer U` (acorn rolls back
    /// its constraint tryParse and re-parses `extends C` at the conditional
    /// level; this hand-off reproduces that without re-lexing). Set only when
    /// the current token is `?`; consumed by the innermost enclosing
    /// `parse_type`, which nothing can precede (every intermediate
    /// union/intersection/array/operand loop breaks on `?`).
    pending_conditional_extends: Option<TyId>,
    /// The id of the last arrow function or `yield` expression pushed on the parse that
    /// stands — the only kinds `is_bare_assignment_head` can answer `true` for. A bare head
    /// is asked about before any later arrow or `yield` push can stand (children are pushed
    /// before their parent, and a rewind restores the hint, so an abandoned speculation's
    /// arrow never displaces one the parse kept), so an id that differs is answered `false`
    /// without reading its row ([`Parser::is_bare_head`]).
    bare_head_hint: Option<ExprId>,
    /// Whether a block comment with no line terminator after it has been drained — the only
    /// comment `glued_block_comment_index` can find — or any block comment a peek drains,
    /// conservatively (the token after it is not lexed yet). Monotone (a rewind leaves it
    /// set), so a `false` proves no glued block comment precedes any token read so far.
    glued_block_seen: bool,
}

impl<'a, const V: bool> Parser<'a, V> {
    /// Push a finished expression and mint its id — the tail of every node builder on the
    /// expression ladder (see §The expression ladder's return currency in `expression.rs`).
    #[inline]
    pub(in crate::parser) fn push_expr(&mut self, expr: Expression) -> ExprId {
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<Expression>(1);
        self.stores.exprs.push(expr)
    }

    /// [`Parser::push_expr`] in the ladder's return currency.
    #[inline]
    pub(in crate::parser) fn push_ret(&mut self, expr: Expression) -> ExprRet {
        ExprRet::wrap(self.push_expr(expr))
    }

    /// [`Parser::push_ret`] for an arrow function or `yield` expression: records the id as
    /// the bare-head hint.
    #[inline]
    pub(in crate::parser) fn push_head_ret(&mut self, expr: Expression) -> ExprRet {
        let id = self.push_expr(expr);
        self.bare_head_hint = Some(id);
        ExprRet::wrap(id)
    }

    /// `is_bare_assignment_head` over `id`, answered `false` without a row read unless
    /// `id` is the last arrow / `yield` pushed ([`Parser::bare_head_hint`]). Debug builds
    /// read the row every time and check the answer agrees.
    #[inline]
    pub(in crate::parser) fn is_bare_head(&self, id: ExprId, start: usize, in_yield: bool) -> bool {
        let head = self.bare_head_hint == Some(id)
            && expression::is_bare_assignment_head(self.expr(id), start, in_yield);
        #[cfg(debug_assertions)]
        assert_eq!(
            head,
            expression::is_bare_assignment_head(self.expr(id), start, in_yield),
            "the bare-head hint missed an arrow or yield head"
        );
        head
    }

    /// Flush the id list opened at `mark` (`ListBuf::flush_copy`).
    #[inline]
    pub(in crate::parser) fn flush_expr_list(&mut self, mark: ListMark<ExprId>) -> Run<ExprId> {
        let run = self
            .stores
            .expr_list_scratch
            .flush_copy(mark, &mut self.stores.expr_lists);
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<ExprId>(run.len());
        run
    }

    /// Flush the list with holes opened at `mark`.
    #[inline]
    pub(in crate::parser) fn flush_opt_expr_list(
        &mut self,
        mark: ListMark<Option<ExprId>>,
    ) -> Run<Option<ExprId>> {
        let run = self
            .stores
            .expr_opt_scratch
            .flush_copy(mark, &mut self.stores.expr_opt_lists);
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<Option<ExprId>>(run.len());
        run
    }

    /// Flush the value run opened at `mark` into the expression store (`ListBuf::flush_copy`).
    #[inline]
    pub(in crate::parser) fn flush_expr_run(
        &mut self,
        mark: ListMark<Expression>,
    ) -> Run<Expression> {
        let run = self
            .stores
            .expr_scratch
            .flush_copy(mark, &mut self.stores.exprs);
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<Expression>(run.len());
        run
    }

    /// Push a finished statement and mint its id: where a statement becomes a row, at a
    /// single edge or as a list element. Statements return by value, so the caller pushes
    /// once it has read what it needs of the value.
    #[inline]
    pub(in crate::parser) fn push_stmt(&mut self, stmt: Statement) -> StmtId {
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<Statement>(1);
        self.stores.stmts.push(stmt)
    }

    /// Flush the statement id list opened at `mark` (`ListBuf::flush_copy`).
    #[inline]
    pub(in crate::parser) fn flush_stmt_list(&mut self, mark: ListMark<StmtId>) -> Run<StmtId> {
        let run = self
            .stores
            .stmt_list_scratch
            .flush_copy(mark, &mut self.stores.stmt_lists);
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<StmtId>(run.len());
        run
    }

    /// The row `id` names, as the parser reads a node it has built.
    #[inline]
    pub(in crate::parser) fn expr(&self, id: ExprId) -> &Expression {
        self.stores.exprs.get(id)
    }

    /// Push a finished type and mint its id: the tail of every node builder on the type
    /// ladder (see `Parser::parse_type`).
    #[inline]
    pub(in crate::parser) fn push_ty(&mut self, ty: TSType) -> TyId {
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<TSType>(1);
        self.stores.tys.push(ty)
    }

    /// [`Parser::push_ty`] in the type ladder's return currency.
    #[inline]
    pub(in crate::parser) fn push_ty_ret(&mut self, ty: TSType) -> TyRet {
        TyRet::wrap(self.push_ty(ty))
    }

    /// Flush the type id list opened at `mark` (`ListBuf::flush_copy`).
    #[inline]
    pub(in crate::parser) fn flush_ty_list(&mut self, mark: ListMark<TyId>) -> Run<TyId> {
        let run = self
            .stores
            .ty_list_scratch
            .flush_copy(mark, &mut self.stores.ty_lists);
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::mint::<TyId>(run.len());
        run
    }

    /// The type row `id` names, as the parser reads a type it has built.
    #[inline]
    pub(in crate::parser) fn ty(&self, id: TyId) -> &TSType {
        self.stores.tys.get(id)
    }

    /// Copy the lexer's just-produced decoded value (escape paths only) into the
    /// text pool, yielding a `Copy` `PoolText<Text>`, for the token just lexed into the
    /// current slot. The lexer decodes into a reused scratch that the next lex
    /// overwrites, so this runs immediately after each lex; `None` for the common
    /// escape-free token. One copy into the pool, the only one on the escape path. The
    /// cold arm also notes an escaped keyword ([`Parser::escaped_keyword`]), so the hot
    /// pump asks nothing more of a plain token.
    ///
    /// Only the test inlines; the copy and the note are ONE out-of-line call
    /// ([`Parser::copy_current_decoded_to_pool`]), whose answer returns in a register.
    /// Inlined, the pool push and its `memcpy` call kept two callee-saved registers live
    /// in [`Parser::advance`], which then saved and restored them on every token; two
    /// calls, the copy's answer held across the note's, do the same.
    #[inline]
    fn current_decoded_to_pool(&mut self) -> Option<PoolText<Text>> {
        if self.lexer.decoded_str().is_some() {
            self.copy_current_decoded_to_pool()
        } else {
            None
        }
    }

    /// [`Parser::current_decoded_to_pool`] for the token being lexed into the peek slot.
    /// The note is taken here rather than as the peek becomes current, which keeps the
    /// peek's consumption a plain copy; [`Parser::settle`] reads a noted token still in
    /// the peek slot as not yet read.
    #[inline]
    pub(super) fn peek_decoded_to_pool(&mut self) -> Option<PoolText<Text>> {
        if self.lexer.decoded_str().is_some() {
            self.copy_peek_decoded_to_pool()
        } else {
            None
        }
    }

    /// [`Parser::current_decoded_to_pool`]'s cold arm, for the rare token that decoded an
    /// escape: the copy into the pool, and the note of the current token when it is a
    /// keyword and no earlier note stands ([`Parser::escaped_keyword`]).
    #[cold]
    #[inline(never)]
    fn copy_current_decoded_to_pool(&mut self) -> Option<PoolText<Text>> {
        let decoded = self.lexer.decoded_str()?;
        let text = self.stores.text.push(decoded);
        if self.escaped_keyword.is_none() && matches!(self.current.kind, TokenKind::Keyword(_)) {
            self.escaped_keyword = Some(self.current.start);
        }
        Some(text)
    }

    /// [`Parser::copy_current_decoded_to_pool`] for the token just lexed into the peek slot.
    #[cold]
    #[inline(never)]
    fn copy_peek_decoded_to_pool(&mut self) -> Option<PoolText<Text>> {
        let decoded = self.lexer.decoded_str()?;
        let text = self.stores.text.push(decoded);
        if self.escaped_keyword.is_none()
            && let PeekSlot::Token(peek) = &self.peek
            && matches!(peek.kind, TokenKind::Keyword(_))
        {
            self.escaped_keyword = Some(peek.start);
        }
        Some(text)
    }

    /// Whether the noted escaped keyword at `start` has left the token window — read
    /// as the keyword, since reading it as a name clears the note. A noted token in the
    /// current or the peek slot is not read yet.
    #[cold]
    #[inline(never)]
    fn escaped_keyword_left(&self, start: u32) -> bool {
        start != self.current.start && !matches!(&self.peek, PeekSlot::Token(t) if t.start == start)
    }

    /// The comments this parser has drained so far, in source order: its ledger.
    #[inline]
    pub(super) fn comments(&self) -> &[Comment] {
        self.stores.comment_scratch.frame(self.comment_mark)
    }

    /// [`Parser::comments`], to set a comment's `owned_by_node` in place.
    #[inline]
    pub(super) fn comments_mut(&mut self) -> &mut [Comment] {
        self.stores.comment_scratch.frame_mut(self.comment_mark)
    }

    /// Push a fresh binding `extra` carrying `ta`: a type annotation and no decorators, for
    /// a binding built with its annotation in hand — a typed identifier or a typed rest
    /// element. Callers thread the optionality
    /// (`type_annotation.map(|ta| self.typed_extra(ta))`). A binding whose extras may
    /// already hold something re-binds them through [`extra_with_type_annotation`] or
    /// [`extra_with_decorators`] instead — the parameter-list caller's decorators
    /// (`attach_param_decorators`), a binding pattern's later `: T`.
    #[inline]
    pub(super) fn typed_extra(&mut self, ta: TSTypeAnnotation) -> BindingExtraId {
        push_row(
            &mut self.stores.payloads.binding_extras,
            BindingExtra {
                type_annotation: Some(ta),
                decorators: None,
            },
        )
    }

    /// Push a call's or `new`'s type arguments to the type-argument store.
    #[inline]
    pub(super) fn push_type_args(
        &mut self,
        type_arguments: TSTypeParameterInstantiation,
    ) -> TypeArgsId {
        push_row(&mut self.stores.payloads.type_args, type_arguments)
    }

    /// Create a parser of `source`, written in `dialect`, at `base_offset` against `goal`, not yet
    /// [primed](Parser::prime) — the one constructor, which every parse reaches through
    /// [`parse_retrying_acorn_followers`]. `base_offset` is where `source` sits in the
    /// document it was cut from (a Svelte `<script>` or template expression; `0`
    /// standalone), added to every span. Embedded parses are always `Goal::Module` (a
    /// Svelte `<script>` is a module); only the standalone entry points name `Script`.
    ///
    /// Infallible, and the first token is not lexed here: `current` holds an empty `Eof`
    /// placeholder until [`Parser::prime`] replaces it. The split is what lets the state be
    /// built where it lives. A constructor that lexes has to return `Result<Self, _>`, which
    /// comes back through a temporary its caller then copies whole into its own local, and
    /// the lexer it advances is built in a stack temporary of its own and copied in once the
    /// token is read. Returned as a plain `Self`, every field is written straight into the
    /// caller's local, and `prime` lexes into the parser's own lexer and `current`, as
    /// [`Parser::advance`] does.
    ///
    /// `#[inline(never)]`: out of line it is a run of stores through the caller's pointer
    /// and no frame of its own, where each monomorphized copy of the driver it would inline
    /// into — one per parse entry point, each calling it twice — carries its own copy of
    /// those stores.
    #[inline(never)]
    fn new(
        source: &'a str,
        base_offset: usize,
        goal: Goal,
        dialect: Dialect,
        stores: &'a mut AstStores,
    ) -> Self {
        let comment_mark = stores.comment_scratch.mark();
        Self {
            stores,
            source,
            _angle_close_memo: expression_lookahead::AngleCloseMemoGuard::open(source.as_bytes()),
            // The lexer scans `source` (the island) but reports errors against the document
            // it sits in, so it carries the same `base_offset` the spans are shifted by.
            lexer: Lexer::at_offset(source, base_offset),
            current: Token {
                kind: TokenKind::Eof,
                start: 0,
                end: 0,
            },
            current_decoded: None,
            peek: PeekSlot::Empty,
            peek_decoded: None,
            lex_error: None,
            escaped_keyword: None,
            #[cfg(debug_assertions)]
            lex_error_settled: std::cell::Cell::new(false),
            base_offset,
            comment_mark,
            had_line_terminator: false, // No line terminator before first token
            prev_end: 0,
            marks: verbatim::Marks::default(),
            top_level_as_is_assertion: true, // Enable by default (TypeScript context)
            host_as_from: 0,                 // Every host-owned `as` the host's
            grouping_depth: 0,               // Not inside any grouping delimiters
            depth: DepthBudget::at(0),       // An embedded parse seeds the host's nesting
            spine: SpineCount::default(),    // No link counted yet
            spine_memo: SpineMemo::default(), // No long walk taken yet
            depth_exact: false,              // The cheap tier; the driver re-runs exact
            depth_refused: std::cell::Cell::new(false), // Nothing refused yet
            preserve_parens: false,          // Discard grouping parens (paren-free public AST)
            preserved_a_paren: false,        // No pair wrapped yet
            record_grouping_parens: false,   // Only while a binding pattern is read
            grouping_parens: Vec::new(),     // Pairs a pattern's refinement may read
            binding_paren_mark: 0,           // Set by each binding pattern
            object_rest_argument: None,      // Set while an object rest's target is refined
            in_ambient_context: false,       // Not in declare namespace/module
            peek_had_line_terminator: false, // No peek cached yet
            allow_in: true,                  // Allow `in` binary operator by default
            in_for_header: false,
            slash_unlike_scans: false,
            pair_free_root: None,
            no_in_depth: 0,                    // Only read while `allow_in` is false
            arrow_return_type_barred_at: None, // Not inside a conditional consequent
            lt_regions: LtRegions::default(),  // No `<` region open
            lt_regions_statement_base: LtRegions::default(), // The top level inherits none
            abandoned_type_argument_lists: Vec::new(), // No list tried yet
            type_argument_lists_kept: Vec::new(), // Nor kept past a follower
            tsc_followers: true,               // tsc's reading, until a failure retries
            gave_up_list_to_tsc_follower: false, // Nothing given up yet
            kept_list_past_tsc_follower: false, // Nor kept
            type_shell: Span::new(0, 0),       // No parenthesized type read yet
            call_arguments_stop: 0,            // Nor a signature's parameters
            module_item_start: 0,              // No module item begun yet
            cast_comments: ItemCommentScan::default(), // Nor its comments read
            unowned_cast_comments: ItemCommentScan::default(),
            ignore_directives: ItemCommentScan::default(),
            shift_operand: 0, // No `<<` read yet
            abandoned_type_arguments_error: None,
            decorated_parameter_properties: Vec::new(), // No property read yet
            goal,
            dialect,
            // Module top level is `[+Await]` (`ModuleItem[+Await]`); Script top
            // level is `[~Await]` (`ScriptBody[~Await]`).
            in_await: matches!(goal, Goal::Module),
            // what `in_await` would be under `Goal::Module`, whose top level is `[+Await]`
            in_await_if_module: true,
            await_name_operand: None,
            // Module code is strict by definition (ecma262 sec-strict-mode-code);
            // Script code is strict only once a `"use strict"` prologue says so.
            strict: matches!(goal, Goal::Module),
            // Top level is `[~Yield]` in both goals — a generator scope is entered
            // only via `*` on a function/method (see `with_fn_context`).
            in_yield: false,
            in_class_static_block: false,
            fn_type_disallowed: false, // Top level is a full-type position
            conditional_type_disallowed: false, // Top level allows conditional types
            pending_conditional_extends: None,
            bare_head_hint: None,
            glued_block_seen: false,
        }
    }

    /// Lex the first token into `current`, collecting the comments ahead of it — the step
    /// the constructor leaves to its caller ([`Parser::new`] says why), owed exactly once
    /// before anything reads a token.
    ///
    /// The comment drain records a line terminator it crosses, as it does between two
    /// tokens; ahead of the first token there is no previous token for one to separate
    /// it from, so the flag is cleared again.
    pub(crate) fn prime(&mut self) {
        if let Err(err) = self.lexer.next_token_into(&mut self.current) {
            self.park_lex_error(err);
            return;
        }
        self.current_decoded = self.current_decoded_to_pool();
        self.collect_comments();
        self.mark_token();
        self.had_line_terminator = false;
    }

    /// Park a lexer error (the first one wins) and pin the cursor at end of input, so
    /// every later token reads `Eof` and every loop over tokens ends. Raised at the next
    /// judgment point by [`Parser::settle`].
    #[cold]
    #[inline(never)]
    pub(super) fn park_lex_error(&mut self, err: Error) {
        if self.lex_error.is_none() {
            self.lex_error = Some(err);
            #[cfg(debug_assertions)]
            self.lex_error_settled.set(false);
        }
        let end = self.source.len();
        self.peek = PeekSlot::Empty;
        self.peek_decoded = None;
        self.current_decoded = None;
        self.current = match self.lexer.seek_and_next_token(end) {
            Ok(token) => token,
            Err(_) => Token {
                kind: TokenKind::Eof,
                start: end as u32,
                end: end as u32,
            },
        };
    }

    /// The judgment point for a parked lexer error: a result read while one is parked
    /// is that error. A parse that only propagates needs none — the error surfaces
    /// when the parse returns — but a speculation that decides by its result (rewind
    /// or keep) must settle it first, or it decides on a parse that ran into a
    /// fabricated `Eof`; `rewind` asserts that under debug.
    ///
    /// An escaped keyword the parse read as the keyword is judged here too: once its
    /// token is no longer current, nothing can read it as a name any more
    /// ([`Parser::escaped_keyword`]).
    #[inline]
    pub(super) fn settle<T>(&self, result: Result<T, Error>) -> Result<T, Error> {
        match &self.lex_error {
            None => match self.escaped_keyword {
                Some(start) if self.escaped_keyword_left(start) => {
                    Err(self.escaped_keyword_error(start))
                }
                _ => result,
            },
            Some(err) => {
                #[cfg(debug_assertions)]
                self.lex_error_settled.set(true);
                Err(err.clone())
            }
        }
    }

    /// The refusal of an escaped keyword read as the keyword (tsc's TS1260).
    #[cold]
    #[inline(never)]
    fn escaped_keyword_error(&self, start: u32) -> Error {
        Error::invalid_syntax(
            "Keywords cannot contain escape characters".to_string(),
            start as usize + self.base_offset,
        )
    }

    pub(super) fn advance(&mut self) {
        // One question of the lookahead slot: a lexer error a peek held back is parked
        // now, a cached token becomes current, and an empty slot lexes the next token.
        match std::mem::replace(&mut self.peek, PeekSlot::Empty) {
            PeekSlot::Empty => {
                // Save previous token's end position for ASI span calculation
                self.prev_end = self.current.end as usize;
                // Write the lexed token straight into the current slot — `next_token_into`
                // writes through `&mut self.current` (disjoint from `&mut self.lexer`), so no
                // intermediate `Token` is returned through a stack slot, reloaded and
                // re-scattered here.
                if let Err(err) = self.lexer.next_token_into(&mut self.current) {
                    self.park_lex_error(err);
                    return;
                }
                self.current_decoded = self.current_decoded_to_pool();
                self.had_line_terminator = self.lexer.had_line_terminator();
            }
            PeekSlot::Token(peek) => {
                self.prev_end = self.current.end as usize;
                // Direct 12-byte copy of the cached token POD — no field-by-field
                // reassembly or `usize`→`u32` conversion.
                self.current = peek;
                self.current_decoded = self.peek_decoded.take();
                // Recorded while populating the peek cache — includes line
                // terminators before/inside comments drained during the peek.
                self.had_line_terminator = self.peek_had_line_terminator;
            }
            PeekSlot::Error(err) => {
                self.park_lex_error(err);
                return;
            }
        }

        self.collect_comments();
        self.mark_token();
    }

    /// Drain any `Comment` tokens at the current position into the ledger, leaving the current
    /// token at the first non-comment token. Shared by `advance` and the regex relex path
    /// (`parse_primary_expression`), both of which land on a fresh token and must absorb any
    /// comments before the next consumer reads the current token.
    ///
    /// The common case — the current token is *not* a comment — is a single discriminant check that
    /// inlines into the hot `advance` pump; the drain loop itself is cold-outlined into
    /// `drain_comments` so it never bloats the inlined fast path.
    #[inline]
    pub(super) fn collect_comments(&mut self) {
        if self.current.kind.is_comment() {
            self.drain_comments();
        }
    }

    /// The cold half of `collect_comments`: the current token is known to be a `Comment` on entry;
    /// drain it and any consecutive comments. `#[cold]` + `#[inline(never)]` keep it off the hot pump.
    #[cold]
    #[inline(never)]
    fn drain_comments(&mut self) {
        while self.current.kind.is_comment() {
            let is_block = matches!(self.current.kind, TokenKind::BlockComment);
            let content_start =
                crate::lexer::comment_content_start(self.source, self.current.start as usize);
            // ECMAScript spec: if a MultiLineComment contains one or more line terminators,
            // then it is replaced by a single line terminator for ASI purposes.
            // So block comments with newlines should set had_line_terminator.
            let (comment, has_line_terminator) = comment_from_token(
                self.source,
                self.current.start as usize,
                self.current.end as usize,
                content_start,
                is_block,
                self.base_offset,
            );
            if has_line_terminator {
                self.had_line_terminator = true;
            }
            self.stores.comment_scratch.push(comment);
            self.mark_comment();
            let token = match self.lexer.next_token() {
                Ok(token) => token,
                Err(err) => {
                    self.park_lex_error(err);
                    return;
                }
            };
            self.update_current(token);
            // Also check line terminator in whitespace after comment
            if self.lexer.had_line_terminator() {
                self.had_line_terminator = true;
            } else if is_block {
                self.glued_block_seen = true;
            }
        }
    }

    // Helper methods for extract-then-advance pattern

    #[inline]
    pub(super) fn current_kind(&self) -> &TokenKind {
        &self.current.kind
    }

    /// Overwrite the current token's kind/start/end/decoded from a freshly lexed token, without
    /// the surrounding bookkeeping (`prev_end`, the line-terminator flag, comment collection).
    /// Used by `collect_comments` and by callers that resync the lexer themselves before reading —
    /// template continuation and the regex relex.
    #[inline]
    pub(super) fn update_current(&mut self, token: Token) {
        self.current = token;
        // `decoded` rides out-of-band on the lexer; the caller lexed `token` from
        // `self.lexer` immediately before this call, so drain it here.
        self.current_decoded = self.current_decoded_to_pool();
    }

    #[inline]
    pub(super) fn current_pos(&self) -> (usize, usize) {
        (
            self.current.start as usize + self.base_offset,
            self.current.end as usize + self.base_offset,
        )
    }
}
