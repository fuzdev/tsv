// TypeScript printer - converts internal AST back to formatted source code
//
// ## Architecture
//
// This module is organized by concern to support future expansion:
//
// - **mod.rs** (this file): Core Printer struct, constructors, scoped `with_*` state, and the hot
//   source/comment accessors
// - **analysis.rs**: Pure AST analysis functions (no Printer state needed)
// - **parens.rs**: Print-context paren wrappers over `needs_parens` (for-init `in`, region/clarity pairs)
// - **complexity.rs**: Assignment-layout complexity predicates
// - **comment_queries.rs**: Comment presence/placement queries over a range (the "to emit / on page /
//   in source" axis)
// - **spine.rs**: Gap starts past a node's printed right spine
// - **source.rs**: Delimiter and keyword scans, and verbatim-source and identifier-name docs
// - **comments/**: Comment handling (printing, doc building, filtering)
// - **program.rs**: Program-level printing orchestration (statements, blank lines, comments)
// - **decorators.rs**: Decorator printing (class-level and class-member)
// - **statements/**: Statement printing (declarations, control flow, modules, etc.)
// - **expressions/**: Expression printing (dispatch, literals, functions, patterns, templates,
//   objects, arrays, operators, assignment, conditionals)
// - **types/**: Type annotation printing (TypeScript-specific type syntax)
// - **calls/**: Call and `new` expression formatting (argument wrapping, expand patterns)
// - **chain/**: Member/call chain linearization, grouping, and rendering
// - **class_common.rs**: Shared class-header layout for declaration + expression printers
// - **pre_body.rs**: The head→body `{` seam every braced-body declaration crosses (class,
//   interface, enum, namespace, and every value-level function definition)
// - **needs_parens.rs**: Centralized parenthesization logic (`needs_parens(expr, ctx)`)
// - **layout.rs**: Shared hang-indent "break after operator, then indent continuation" doc shapes
//
// ## Design Principles
//
// 1. **Match Prettier**: Output matches prettier for compatibility
// 2. **Preserve Semantics**: Never change TypeScript semantics
// 3. **Modularity**: Each module has single responsibility for future maintainability

mod analysis;
#[cfg(feature = "_internal_buffer_stats")]
pub(crate) mod buffer_stats;
mod calls;
mod chain;
mod class_common;
mod comment_queries;
mod comments;
mod complexity;
mod decorators;
mod expressions;
mod ignore;
mod keyed;
mod layout;
mod needs_parens;
mod parens;
mod pre_body;
mod program;
mod relational_sibling_pairs;
mod source;
mod spine;
mod statement_tail;
mod statements;
mod trailing_as_pair;
mod types;

// Layout predicates re-exported from the crate root for embedders (tsv_svelte's
// {@const} assignment layout reuses Prettier's break-after-operator rules).
pub(crate) use analysis::conditional_should_break_after_op;
pub(crate) use analysis::object_pattern_nests;
use analysis::{
    PatternContext, StatementGap, build_entity_name_doc, is_brace_block_multiline,
    is_effectively_empty_body, is_module_path_fluid_call, is_multiline_string_literal,
    is_multiline_template_expression, is_string_literal, object_pattern_should_expand,
    template_literal_has_newlines,
};
pub(crate) use calls::arg_predicates::is_function_composition_args;
pub(crate) use calls::{call_may_print_whole, spine_first_call_within};
use comments::{
    CommentFilter, CommentSpacing, CommentVec, ContinuationValue, HeritageKeyword, LeadingGlue,
    MemberAnchor, MemberBlankScan, MemberBody, MemberFloor, MemberGap, MemberSeam, RunLeadingBlank,
    ShellLeadingRun, ShellPair, StandaloneGlue, next_significant_byte, paren_shell_close_after,
};
pub(crate) use comments::{leading_decorated_class, leading_regex_start, left_spine_has_no_shell};
use decorators::class_expr_has_decorators;
pub(crate) use decorators::decorator_takes_pair;
pub use expressions::assignment::AssignmentLayout;
use expressions::assignment::{
    arrow_chain_should_break, is_simple_value, is_type_assertion_call, should_break_after_operator,
};
pub(crate) use expressions::assignment::{
    is_curried_arrow_chain, is_curried_arrow_chain_that_breaks,
};
pub(crate) use expressions::conditional::{ternary_branch_takes_pair, ternary_test_takes_pair};
pub(crate) use needs_parens::{
    CallShape, ParenContext, binary_left_operand_reenters, ends_with_instantiation_close,
    flattened_left_operand, instantiates_optional_chain, leftmost_no_lookahead,
    new_callee_may_hold_bare_call, operator_operand_takes_no_pair, printer_adds_operand_pair,
    printer_parenthesizes_chain_base, super_class_opens_on_empty_object,
};
use needs_parens::{
    SecondTypeArgs, any_node_opening_close_operand, clarity_pairs_behind_region_close,
    instantiation_keeps_pair_before_type_args, is_called_function, is_in_binary, needs_parens,
    region_close_opens_on_angle_bracket,
};
pub(crate) use relational_sibling_pairs::comma_list_region;
pub(crate) use types::arrow_return_may_take_tight_pair;
use types::unwrap_parenthesized;

use crate::__private::PrinterInputs;
use crate::ast;
use std::cell::{Cell, RefCell};
use tsv_lang::{
    CommentFreeWindow, EmbedContext, FxHashSet, OutputBuffer, Span, TAB_WIDTH,
    doc::{
        self, ShareKey, SharedBuild,
        arena::{DocArena, DocId},
    },
    printing::{self, LineTable},
};

/// Which builder a chain-share entry belongs to — the builder half of the share key's tag,
/// sitting ABOVE the two `expandLastArg` state bits it is OR-ed with.
///
/// One node is reached by more than one builder, and their docs are NOT interchangeable: the
/// expand-last body prebuild wraps an object body in the grammar's parens, which the argument
/// builder never does. Keying them apart is what lets both cache instead of one of them
/// poisoning the other.
///
/// ⚠️ A new variant takes the next multiple of four — a value whose two low bits, the
/// [`ShareTag::SKIP_ARROW_CHAIN_BIT`] / [`ShareTag::FLAT_PARAMS_BIT`] states, are clear. A
/// collision there silently merges a builder with a state, which is a cache hit that is not
/// byte-identical to a rebuild. Two builders sharing a value cannot compile (an enum's
/// explicit discriminants must be distinct), and neither can a value past a `u8`: the
/// `#[repr(u8)]` types each discriminant, so the 64th variant's `64 * 4` overflows at
/// compile time instead of truncating through `as u8`. Written as a product rather than a
/// shift, because `64 << 2` drops its high bit to 0 unchecked.
#[derive(Clone, Copy)]
#[repr(u8)]
pub(crate) enum ShareTag {
    /// [`Printer::build_arg_expression_doc`] — a call argument.
    #[expect(
        clippy::identity_op,
        reason = "every builder is written as its multiple of four"
    )]
    ArgExpression = 1 * 4,
    /// `calls::prebuild_expand_last_obj_array_body` — an arrow's object/array terminal body,
    /// parens included, as the arrow's own body build would produce it.
    ExpandLastBody = 2 * 4,
    /// `calls::AssumedParamHug::new` — a block-bodied callback argument's body, built once
    /// for both of the callback's printings.
    AssumedHugBody = 3 * 4,
    /// `calls::AssumedParamHug::build` — the callback argument printed with its sole
    /// parameter's object type assumed expanded.
    AssumedHugArg = 4 * 4,
    /// `calls::AssumedParamHug::build` — a `function` callback argument printed with its
    /// return type's `{` assumed broken, the line its hug state's gate measures.
    AssumedHugProbe = 5 * 4,
    /// `calls::prebuild_expand_last_break_body` — an expand-last arrow's call or ternary
    /// body, as the arrow's own body build would produce it.
    ExpandLastBreakBody = 6 * 4,
    /// `chain::print_node_inner` — a chain's unparenthesized base, which every layout
    /// candidate of the chain prints.
    ChainBase = 7 * 4,
    /// `chain::builder`'s breaking-object state — the last call's single argument, built to
    /// ask whether it will break. A chain nested in that argument asks the same of its own,
    /// so unshared each level rebuilt every chain below it.
    ChainBreakProbe = 8 * 4,
    /// `calls::chain_args::chain_call_head_doc` — a chain call's type arguments, which every
    /// layout candidate of the chain prints in the call's head.
    ChainTypeArgs = 9 * 4,
    /// `expressions::functions::hug::function_signature_refuses_hug` — a `function` callback's
    /// parameter list, built only to ask whether it will break, under the asking state
    /// `Printer::ask_signature_params` sets.
    SignatureParamsProbe = 10 * 4,
    /// `chain::print_node_inner` — a chain's parenthesized base with its pair, which every
    /// layout candidate of the chain prints.
    ChainParenBase = 11 * 4,
    /// `calls::AssumedParamHug::build` — the callback argument printed with its sole
    /// parameter's expanded object type unread (`Printer::unforced_param_type_literal`), the
    /// hug its states measure flat.
    UnforcedHugArg = 12 * 4,
    /// `calls::AssumedParamHug::build` — a `function` callback argument printed with its
    /// sole parameter's expanded object type unread and its return type's `{` assumed broken.
    UnforcedHugProbe = 13 * 4,
    /// [`Printer::build_array_element_doc`] — an array element.
    ArrayElement = 14 * 4,
    /// `chain::builder`'s width-broken literal state — a chain's last group printed with a
    /// literal of its last call assumed expanded, keyed on the node that names the literal:
    /// the argument for an object, the parameter's type for a type. A chain nested in the
    /// literal has the state too, so unshared each level's literal would be rebuilt once for
    /// every level above it.
    WidthBrokenLiteral = 15 * 4,
    /// `Printer::build_shared_parameter_doc` — a callback's parameter, which every layout of
    /// the chain prints in the callback's list and the width-broken literal state measures.
    Parameter = 16 * 4,
    /// `chain::builder`'s width-broken literal state — the call holding an object, printed on
    /// its own line with the object assumed expanded, which the state's gate measures. Keyed on
    /// the argument, as the group's own build is.
    WidthBrokenLine = 17 * 4,
}

impl ShareTag {
    /// `skip_arrow_chain` was set for this build (prettier's `expandLastArg`, chain half).
    pub(crate) const SKIP_ARROW_CHAIN_BIT: u8 = 0b0000_0001;
    /// `expand_last_arg_flat_params` was set for this build (its `removeLines` half).
    pub(crate) const FLAT_PARAMS_BIT: u8 = 0b0000_0010;
    /// The two bits above, which no builder discriminant may claim.
    const STATE_BITS: u8 = Self::SKIP_ARROW_CHAIN_BIT | Self::FLAT_PARAMS_BIT;
}

// The invariant the whole share store rests on, stated where a new variant is written rather
// than only in prose: a builder that overlapped a state bit would answer a lookup made under
// different `expandLastArg` state, which is a hit that is NOT byte-identical to a rebuild.
const _: () = assert!(ShareTag::ArgExpression as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ExpandLastBody as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::AssumedHugBody as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::AssumedHugArg as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::AssumedHugProbe as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ExpandLastBreakBody as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ChainBase as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ChainBreakProbe as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ChainTypeArgs as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::SignatureParamsProbe as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ChainParenBase as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::UnforcedHugArg as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::UnforcedHugProbe as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::ArrayElement as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::WidthBrokenLiteral as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::Parameter as u8 & ShareTag::STATE_BITS == 0);
const _: () = assert!(ShareTag::WidthBrokenLine as u8 & ShareTag::STATE_BITS == 0);

/// One break a doc build reads as AUTHORED although the source does not hold it — the state
/// [`Printer::assumed_break`] carries while a convergence state is built.
///
/// Prettier reaches some fixed points only on its second pass, which reads a break its first
/// pass printed for WIDTH as one the author wrote. tsv prints that settled form in one pass by
/// building it with the break assumed: each variant names one source position and the one
/// reader that answers for it, so no reader can match a position another kind recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssumedBreak {
    /// The object-type literal starting here breaks after its `{`
    /// (`type_literal_force_multiline`).
    TypeLiteral(u32),
    /// The mapped type starting here breaks after its `{` (`build_mapped_type_doc`).
    MappedType(u32),
    /// The block comment starting here reads as written on a line of its own
    /// (`is_own_line_comment`) — prettier's newline BEFORE a comment, which decides both
    /// the hard separator after it and the break ahead of it.
    OwnLineComment(u32),
    /// The object literal starting here breaks after its `{` (`build_object_doc_as`).
    ObjectLiteral(u32),
}

impl AssumedBreak {
    /// The source position the assumed break belongs to — inside every node whose doc the
    /// assumption can change, and inside no other.
    pub(crate) fn position(self) -> u32 {
        match self {
            Self::TypeLiteral(start)
            | Self::MappedType(start)
            | Self::OwnLineComment(start)
            | Self::ObjectLiteral(start) => start,
        }
    }
}

/// A set of spans marked during one document's print and never consumed — what a printer
/// cell keyed by span needs when one decision records a node for a reader that builds it
/// later (possibly more than once, across conditional-group variants), and one node can be
/// marked by several owners.
///
/// Hash-backed: a document marks and asks once per node of the kind it tracks, so a linear
/// list made both quadratic in that count.
#[derive(Default)]
pub(crate) struct SpanMarks(RefCell<FxHashSet<(u32, u32)>>);

impl SpanMarks {
    /// Mark `span` (marking it again is a no-op).
    pub(crate) fn mark(&self, span: Span) {
        self.0.borrow_mut().insert((span.start, span.end));
    }

    /// Whether `span` was marked.
    pub(crate) fn is_marked(&self, span: Span) -> bool {
        self.0.borrow().contains(&(span.start, span.end))
    }
}

/// The parent context that routes a curried arrow chain (`(a) => (b) => …`)
/// through a flattened chain layout, mirroring prettier's
/// `printArrowFunctionSignatures` parent-context branches. Set by the enclosing
/// printer (assignment chokepoint, call-argument printer, binary-operand
/// printer, callee printer) just before the chain's RHS / argument / operand is built; the
/// outermost chain arrow reads and clears it at entry (`replace(None)`) so
/// nested arrows in the chain don't inherit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ArrowChainContext {
    /// No enclosing chain site (`export default`, `return`, an array element, a ternary
    /// branch, …) — prettier's default branch, `group(indent(join(heads)))`: the heads
    /// past the first indent one level under it. Also what every arrow reads once the
    /// outermost chain arrow has consumed the context.
    #[default]
    None,
    /// Assignment RHS (`const f = (a) => (b) => …`). The heads join into one
    /// breakable group indented one level after `=` (a leading softline is the
    /// break-after-`=`); all heads share the same indent when they break.
    ///
    /// `leading_run` is the seam's operator→value comment run, handed IN so it prints
    /// after that softline — leading the first head on whichever line the heads land on.
    /// Printed ahead of the chain instead, the run stays on the operator's line while the
    /// heads break below it (`= /* c */⏎(a) =>`), and the next pass reads that as a run the
    /// author broke after. The seam hands it over through
    /// [`Printer::build_led_curried_chain_doc`], which takes it back when no chain layout
    /// consumed it.
    AssignmentRhs { leading_run: Option<DocId> },
    /// Assignment RHS whose seam has ALREADY broken after the operator and indented — a
    /// comment in the operator→value gap forced it (`const f = // c⏎(a) => (b) => …`), or
    /// the seam hangs the value itself. The [`Self::AssignmentRhs`] shape minus what the
    /// seam supplied: the heads join into one breakable group at the indent they stand
    /// at, with no leading softline and no indent of their own, so a commented chain
    /// stacks its heads exactly as the comment-free one does.
    AssignmentRhsHung,
    /// Call argument or binaryish operand (`fn((a) => (b) => …)`,
    /// `x ?? ((a) => (b) => …)`) — prettier handles both in one
    /// `printArrowFunctionSignatures` branch. Progressive indent: the first head
    /// stays on the line, the rest indent one level
    /// (`group([sig0, " =>", indent([line, join([" =>", line], rest)])])`).
    CallArgOrBinaryish,
    /// Callee of a call or `new` (`((a) => (b) => …)()`) — prettier's `isCallee` branch.
    /// The heads join at one shared indent inside the callee's own parens, which open
    /// onto their own lines when the chain breaks (`(⏎heads =>⏎body⏎)()`); a body that
    /// cannot stay on the last head's line forces that break.
    Callee,
}

/// Printer state for building output
#[expect(clippy::struct_excessive_bools)] // independent document-level flags, not a state machine
pub(crate) struct Printer<'a> {
    /// Output buffer
    buffer: OutputBuffer,
    /// Current indentation level
    pub(crate) indent_level: usize,
    /// Embedding context: the build-time layout axes (`EmbedContext`).
    pub(crate) embed: EmbedContext,
    /// Arena allocator for doc nodes (borrowed from caller or locally owned)
    pub(crate) arena: &'a DocArena,
    /// Original source code (for extracting raw values, preserving escape sequences, etc.)
    pub(crate) source: &'a str,
    /// Comments from the program (for printing leading/trailing comments)
    pub(crate) comments: &'a [ast::Comment],
    /// Resolves the tree's ids, runs and pool text.
    pub(crate) view: ast::AstView<'a>,
    /// The language the printed nodes were parsed in (`PrinterInputs::dialect`), which the
    /// paren scan reads the source by ([`Self::find_closing_paren`]).
    pub(crate) dialect: crate::dialect::Dialect,
    /// Whether every string keeps its quotes
    /// (`PrinterInputs::keeps_string_spelling`).
    pub(crate) keeps_string_spelling: bool,
    /// Whether any comment in this document is owned by a node (`owned_by_node`).
    /// Document-level presence flag (from `PrinterInputs`), computed once per document
    /// — never here, per that field's doc (the `.svelte` per-`{expr}` trap). Gates the
    /// owned-leading-comment path so a document with no owned comment (~all of them)
    /// skips its per-expression byte gate entirely.
    pub(crate) has_owned_comments: bool,
    /// Whether any comment in this document is a `format-ignore` directive.
    /// Document-level presence flag (from `PrinterInputs`), computed once per document —
    /// never here (the `.svelte` per-`{expr}` trap). Gates every entry of the
    /// format-ignore seam (`printer/ignore.rs`) so a document with no format-ignore
    /// directive (~all of them) skips the per-node range scan + directive-string match
    /// entirely — each entry reads this flag before any span arithmetic behind it.
    pub(crate) has_format_ignore: bool,
    /// Where the document this printer prints begins: 0 for a whole file, the island's
    /// first byte for a `<script>` body embedded in a Svelte host and spanned against it
    /// (the program's own span start, set by the program builders in `lib.rs`). The one
    /// reader is the format-ignore placement floor (`tsv_lang::directive_alone_on_line`):
    /// the island is its own document there, so a directive with nothing but whitespace
    /// between it and this position opens a line, whatever the host has before it on the
    /// physical one. Every other printer (a template `{…}` island) keeps 0.
    pub(crate) program_start: u32,
    /// The document's line table (`tsv_lang::printing::LineTable` — a bounded scan of
    /// the source, its on-demand table as the fallback) — the *layout* table.
    ///
    /// Backs the newline-derived **layout** reads: expansion intent
    /// (`has_newline_between`), and blank-line preservation (`has_blank_line_between`)
    /// for a gap that its own scan of the source leaves open. Every such read goes
    /// through a wrapper, nothing reads the table directly.
    /// The canonical reprint path (`crate::__private::format_canonical`) erases this table via
    /// [`Self::set_canonical`] so those reads collapse (nothing is "on a new line", no
    /// blank lines), erasing authoring intent.
    ///
    /// **Never read this for comment classification** — use `comment_line_breaks`.
    /// Under `set_canonical` this table is erased, so a comment-adjacency read
    /// against it reports "same line" for every comment: a `//` comment stops
    /// being followed by a break and the next token is glued onto its line,
    /// swallowing content. The name is qualified precisely so the choice has to
    /// be conscious at every call site.
    pub(crate) layout_line_breaks: LineTable<'a>,
    /// Line breaks used exclusively for *comment* position classification
    /// (`is_same_line`, `ClassifiedComments`, `PartitionedComments`), kept
    /// real even in the canonical path so a comment's trailing/leading/own-line
    /// role stays correct and consecutive line comments never merge onto one
    /// output line. In the normal path this is the same table as
    /// `layout_line_breaks`; they diverge only under [`Self::set_canonical`].
    pub(crate) comment_line_breaks: LineTable<'a>,
    /// Whether this printer is producing the intent-erased *canonical* reprint
    /// (see `crate::__private::format_canonical`).
    ///
    /// Gates the direct source-newline scans — the ones that read `self.source`
    /// instead of a line-break table (`has_blank_line_between`, type-literal brace +
    /// first member, own-line decorators). Those need an explicit flag because, unlike a table read, they
    /// are **not** self-stabilizing across canonical passes: emptying the table
    /// makes every table read return the same answer for any input, but a raw
    /// source scan sees a newline in pass 1 (the original source) and none in
    /// pass 2 (the collapsed canonical output), so an ungated scan silently breaks
    /// idempotence. Any *new* direct source-newline scan in the printer must be
    /// gated here — or deliberately paired and left un-erased, as the mapped-type
    /// residual is (see `types::composite::build_mapped_type_doc`).
    pub(crate) canonical: bool,
    /// Whether we're currently inside an expression statement (for chain merging decisions)
    /// Uses Cell for interior mutability so doc builders (&self) can set this
    ///
    /// Cleared rather than restored: the expression dispatch takes it on entry and hands it
    /// to a chain alone, which reads it ahead of building anything, so a statement nested in
    /// that chain finds no answer left to overwrite.
    pub(crate) is_expression_statement: Cell<bool>,
    /// Whether we're inside a curried arrow chain that `arrow_chain_should_break` forced
    /// open, on the DEFAULT arrow path (the flattened `build_arrow_chain_doc` never sets it —
    /// it stacks the heads itself). When true, every nested arrow breaks after its `=>`
    /// whether or not it is the head that carried the trigger: `const f = (x: T): H => (y) =>
    /// expr` stacks BOTH heads, not just the annotated one, which is the whole reason the
    /// answer has to travel down rather than be re-asked per arrow.
    pub(crate) in_stacked_arrow_chain: Cell<bool>,
    /// tsv's spelling of prettier's `expandLastArg` — the argument is being printed for an
    /// expand-last **hug** state, so it must render as prettier's `lastArg` rather than as
    /// its `printedArguments` (the counterpart is
    /// `calls::build_printed_argument_doc`, which every broken-out argument goes through).
    ///
    /// ⚠️ **Its live job is the nested-arrow break, not the chain-layout bail.** Two readers
    /// name it: `should_use_arrow_chain_layout`, where it is redundant only because the two
    /// sites that set it (`build_block_arrow_hug_states` and its `new` twin) build the
    /// argument WITHOUT going through `calls::build_printed_argument_doc`, so no
    /// `ArrowChainContext` is in scope and that predicate declines on the context alone — and
    /// `build_arrow_expression_body`'s `chain_should_break`, where it suppresses the break so
    /// the hugged body stays on the `=>` line. That second reader is the whole reason the flag
    /// still exists; deleting it as "the chain bail, already covered" would silently unhug every
    /// typed curried callback (`calls/curried_arrow_chain` is the fixture that says so).
    /// ⚠️ The first reader's redundancy is a fact about those two CALL SITES, not about the
    /// predicate: `should_use_arrow_chain_layout` does not refuse a `shouldBreakChain`
    /// chain outright (it is a break, in every context but the assignment RHS), so the
    /// redundancy is not guaranteed by the predicate. A third setter that ran under a chain context
    /// would make this term load-bearing.
    ///
    /// ⚠️ **Ambient, where prettier's is per-`print()`.** It therefore has to be CLEARED on
    /// the way into anything nested, which `build_printed_argument_doc` does — without that
    /// it reached an unrelated chain inside the hugged body and suppressed its layout too.
    pub(crate) skip_arrow_chain: Cell<bool>,
    /// Whether to render arrow parameters flat (no break points) — mirrors
    /// prettier's `expandLastArg`/`expandFirstArg` path, which prints the
    /// signature with `removeLines` so an expanded last-arg arrow keeps its
    /// params on one line and only the body breaks. Without this, a force-broken
    /// arrow could shatter a destructuring param (`([a, b])`) instead of falling
    /// through to the all-args-broken-out layout. Set around the arrow-doc build
    /// in the expand-last-arg call-argument states.
    pub(crate) expand_last_arg_flat_params: Cell<bool>,
    /// Whether the next parameter list built belongs to a **test call's callback**, and so
    /// renders flat at any width — prettier's `isParametersInTestCall`
    /// (`print/function-parameters.js`, and `print/type-parameters.js`'s
    /// `isParameterInTestCall` for the type parameters), which both ask `isTestCall` of the
    /// function's *parent*. tsv's printer has no parent link, so the call sets this on the way
    /// down instead; the test-call flat layout in `calls/call_formatting.rs` is the sole
    /// `.set` site, and it re-sets per argument so the flag cannot outlive one it never spent.
    ///
    /// ⚠️ **Two readers, and only one of them spends it.** The type-parameter builder PEEKS
    /// (`.get()`) — `build_type_parameter_declaration_doc_wrapping`, the one declaration
    /// printer an arrow and a function expression share — because a signature builds `<…>`
    /// before `(…)`, so consuming there would starve the value parameters.
    /// [`Self::build_params_doc_with_comments`] CONSUMES (`.replace(false)`)
    /// at its top, before any child doc exists, which is what bounds the flag to the
    /// callback's own list: a function in the body, or in a parameter default, is built after
    /// the spend and keeps ordinary width-driven params. Left set for the whole argument
    /// build, it would flatten those too.
    ///
    /// It is the *list* that goes flat, never a parameter's own doc — a destructured pattern
    /// still expands on its own, which is why this is not a `remove_lines` over the signature.
    pub(crate) test_call_flat_params: Cell<bool>,
    /// The span start of one object-type literal whose **authored** expansion is not read —
    /// set only while the arrow-hug signature policy asks whether a hugged sole parameter
    /// will break (`expressions/functions/hug.rs`, `sole_param_object_type_start`), and while a
    /// hug ladder prints the hug states of a callback whose expanded literal holds a nested
    /// brace type (`calls::AssumedParamHug`, [`Self::with_unforced_param_type_literal`]).
    ///
    /// Prettier's `printObject` returns a hugged sole parameter's top-level object type
    /// without a group, so the author's expansion of that one literal never reaches
    /// `willBreak` and never bails the hug out; tsv prints it expanded all the same (the
    /// cataloged divergence). Every other break the parameter carries is still read. Keyed
    /// by the literal's own position, so a nested literal built under the question keeps
    /// its authored expansion — and refuses the hug, as prettier's does.
    pub(crate) unforced_param_type_literal: Cell<Option<u32>>,
    /// The span start of one sole-parameter object type whose nested shape
    /// (`expressions::functions::SoleParamForm::Nested`) has no hug states — set only while
    /// a member chain builds the states it takes where its expanded form's broken-out argument
    /// would break the literal's nested type (`chain::builder`,
    /// [`Self::with_nested_hug_refused`]). Those states print the callback as a literal
    /// without the shape does, which keeps the chain flat around the authored hug.
    pub(crate) nested_hug_refused: Cell<Option<u32>>,
    /// The one break the doc being built reads as authored ([`AssumedBreak`]), or `None`.
    ///
    /// Set only around the build of a convergence state's contents
    /// ([`Self::with_assumed_break`]) and read by the one predicate each variant names, so a
    /// build outside that scope never sees it. A doc that depends on it is a doc of a node
    /// whose span holds the assumed position, which is what keeps the chain share sound under
    /// it ([`Self::chain_share_key`]).
    pub(crate) assumed_break: Cell<Option<AssumedBreak>>,
    /// Set while the lines a signature's return type is measured on are built
    /// (`types/return_brace.rs`): a signature inside one is measured flat, so it takes its
    /// plain layout alone. A doc built under it is never shared
    /// ([`Self::chain_share_key_of`]).
    pub(crate) measuring_return_brace: Cell<bool>,
    /// The callback argument (by span start) whose member-chain call must print one of its
    /// `calls::AssumedParamHug` hug states outright, and which one — set by the chain printer
    /// while it builds the chain's own convergence states, and CONSUMED (cleared) by the
    /// argument printer that takes it, which is how the chain learns the state exists.
    pub(in crate::printer) force_assumed_param_hug: Cell<Option<(u32, calls::AssumedHugKind)>>,
    /// How many trailing runs [`Self::append_trailing_paren_comments`] has DEFERRED out of a
    /// grouping pair the printer strips (`x + (y * z // c⏎)`): a `line_suffix` that no
    /// break inside the operand ends, so it rides to wherever the enclosing line ends.
    ///
    /// A comma list reads it around each element's build ([`Self::build_list_element_doc`])
    /// and breaks when the element deferred, so the run flushes at that element's comma —
    /// prettier's mechanism, whose trailing line comment carries its `breakParent` to the
    /// list. Only a list asks: a statement ends the line on its own and discards what its
    /// build added ([`Self::with_line_ending_construct`]), and every other construct leaves
    /// the run to its enclosing list or statement. A counter rather than a flag so a list
    /// can tell ITS elements' runs from those built before it.
    pub(crate) deferred_paren_runs: Cell<u32>,
    /// The start of every list element whose build deferred such a run, so the list
    /// breaks around it ([`Self::build_list_element_doc`]) — the element's own record of
    /// the fact, which a doc built once and SHARED across layout states cannot re-report
    /// through the counter. Read by [`Self::span_holds_forced_list_break`]; empty in almost
    /// every document.
    pub(crate) forced_list_elements: RefCell<Vec<u32>>,
    /// Every nullable-union `<…>` built so far, as `(list start, conditional doc, broken
    /// doc)` — [`Self::build_nullable_union_type_args_doc`] records each build, and
    /// [`Self::value_with_nullable_union_broken`] swaps the conditional for the broken form
    /// inside an enclosing value's doc, the one piece an after-operator fallback state
    /// needs in its other form. Empty in almost every document.
    pub(crate) nullable_union_type_args: RefCell<Vec<(u32, DocId, DocId)>>,
    /// The start of the one type-argument list prettier's `isArrowFunctionVariable`
    /// opts out of the inline and nullable-union layouts — the top-level `<…>` of a
    /// declarator binding's annotation when the initializer is an arrow function
    /// ([`Self::arrow_variable_type_args_start`]); it takes the ordinary group. Set only
    /// while that binding builds.
    pub(crate) arrow_variable_type_args: Cell<Option<u32>>,
    /// Span of the node at the leftmost position of an operand that takes a pair of its
    /// own there. Two positions set it:
    ///
    /// - an **arrow body**, whose concise form cannot start with the node's first token —
    ///   an object's `{` (read as a block body) or a decorated class's `@`:
    ///   `() => ({}) as Logger`, `() => ({}).prop`, `() => ({}) && a`, `() => ({}).b++`,
    ///   `() => (@dec class {}).k`. Matches prettier's `startsWithNoLookaheadToken`
    ///   traversal;
    /// - a plain **`yield` operand** whose leftmost decorated class the author wrote in a
    ///   pair (`yield (@dec class {}).x`), which is KEPT, never added
    ///   ([`Self::yield_operand_class_pair_target`]).
    ///
    /// Keyed by span (not consumed) so a chain rebuilding its base across conditional-group
    /// variants wraps consistently, and a same-shaped node nested deeper (a call argument)
    /// never matches.
    pub(crate) leftmost_pair_target: Cell<Option<Span>>,
    /// Span of the object/function/class node that starts an expression statement
    /// and must be wrapped in parens, even when nested as the leftmost token of a
    /// member/binary/etc. chain: `(class {}).foo`, `({}).foo`, `(class {}) + 1`,
    /// `({a: 1}).b().c()`. Matches prettier's `startsWithNoLookaheadToken` traversal.
    /// Keyed by span (not consumed, like `leftmost_pair_target`) so a chain
    /// rebuilding its base across conditional-group variants wraps consistently; set and
    /// restored around each statement-head build ([`Self::with_expr_stmt_paren_target`]),
    /// since the target node's own body can hold statements.
    pub(crate) expr_stmt_paren_target: Cell<Option<Span>>,
    /// Spans of the ternaries whose enclosing parens must **expand** onto their own lines
    /// (`(⏎\tcond ? a : b⏎) as T`) instead of hanging — prettier's
    /// `shouldExtraIndentForConditionalExpression`. Recorded by
    /// `Printer::mark_ternary_extra_indent` at the value positions prettier's
    /// `ancestorNameMap` lists, and read where the parens are supplied (a binary cast's
    /// operand, a non-null assertion's operand, a call or `new` callee, a chain base).
    pub(crate) ternary_hang_targets: SpanMarks,
    /// Span of the value an ASSIGNMENT position is building — a declarator's
    /// initializer, an assignment's RHS, an object property's value, a class property's
    /// initializer: the parents prettier's binaryish `shouldIndentIfInlining` names.
    /// Recorded by `Printer::mark_assignment_value`, read by `Printer::build_binary_chain_doc`
    /// — where it carries the WHOLE `shouldIndentIfInlining` exemption, since the chain's
    /// default is continuation indent and this mark is what makes such a value flat. (The
    /// one arm keyed on more than the mark is an inlining chain with earlier operators,
    /// which indents; `build_binary_chain_doc_core` resolves it.) Keyed by span and not
    /// consumed, like the targets above.
    pub(crate) assignment_value_target: Cell<Option<Span>>,
    /// Span of a binary chain whose position is one of prettier's `shouldNotIndent`
    /// parents (`shouldNotIndent`, `print/binaryish.js`), so the chain takes the FLAT layout instead of the
    /// continuation-indent default.
    ///
    /// The other half of the rule `assignment_value_target` carries, and recorded the same
    /// way ([`Printer::mark_flat_chain`]) for the same reason: tsv has no parent pointer.
    /// Only for a position that hands its value to a **generic value builder** and so
    /// cannot name the style at the build site; a position that builds the expression
    /// itself says so directly instead. Both the setters and the full `shouldNotIndent`
    /// position list are on [`Printer::build_flat_chain_expression_doc`]. Keyed by span and
    /// not consumed, like the targets above.
    pub(crate) flat_chain_target: Cell<Option<Span>>,
    /// Span of a call printed as the CALLEE of a call taking fewer arguments (at least one) —
    /// prettier's `isLongCurriedCallExpression`, which leaves that callee's argument list
    /// without a group. Set by the outer call's head around its callee build alone
    /// (`calls::call_formatting::build_call_head`), the one printer that builds a call's
    /// callee whole; the callee reads it on entry — the member chain for its last link
    /// ([`Printer::build_call_doc`]), the plain call for its own default tail. Keyed by span
    /// and restored after the build, like the targets above.
    pub(crate) long_curried_target: Cell<Option<Span>>,
    /// Span of the call (or `new`) that is a decorator's whole expression (`@dec(a, b)`,
    /// `@(new Dec(a, b))`), whose argument list never takes the function-composition layout —
    /// prettier's `printCallArguments` asks `isFunctionCompositionArguments` only when
    /// `path.parent.type !== "Decorator"`. Set by
    /// `Printer::build_decorator_expression_doc` around the expression build, read by
    /// `calls::arg_predicates::is_function_composition_call`. Keyed by span, so a call
    /// nested inside the decorator's expression still composes; restored after the build,
    /// like the targets above.
    pub(crate) decorator_call_target: Cell<Option<Span>>,
    /// Span of a JSDoc cast sitting directly in a **value gap**, whose comment→`(`
    /// separator therefore reflows to a space instead of taking the soft `line`
    /// ([`Printer::build_comment_bound_pair_lead_doc`]).
    ///
    /// The gap the cast's comment sits in is a value gap or it isn't, and only the
    /// enclosing printer knows which — the byte before the comment cannot tell an object
    /// value's `key:` from a `label:`. So the value gaps record their cast here
    /// ([`Printer::mark_jsdoc_cast_value_gap`]) and the cast reads it, exactly as the three
    /// targets above route a parent's fact into a child. Keyed by span and not consumed,
    /// like them: a cast rebuilt across conditional-group variants must answer the same way
    /// every time, and a cast nested deeper (a call argument inside the value) has a
    /// different span and so is left alone — which is the point, since only the direct
    /// value's break is the one `docs/conformance_prettier.md` §Authored breaks in value
    /// position reflows.
    pub(crate) jsdoc_cast_value_gap_target: Cell<Option<Span>>,
    /// Span of the JSDoc cast **leading** an embedded value whose gap CANNOT hang — the
    /// braced-head category (`EmbedContext::jsdoc_cast_cannot_hang`): the comment→`(`
    /// separator reflows to a space in **every** authoring, the own-line hardline arm
    /// included, because the host has no operator line to end and the hardline would
    /// strand the `(` at the head's own column ([`Printer::build_comment_bound_pair_lead_doc`]).
    ///
    /// Set once per expression entry (`tsv_ts::__private::build_expression_doc` →
    /// [`Printer::mark_jsdoc_cast_cannot_hang_gap`]) on the value's **left-spine** cast —
    /// the one whose comment leads the value, the same `leading_comment_bound_pair` walk the TS
    /// hang predicates use — and never touched during the walk, unlike
    /// [`Self::jsdoc_cast_value_gap_target`], whose per-gap marks overwrite each other.
    /// Span-keyed like it: a cast nested off the spine keeps its width-decided layout.
    pub(crate) jsdoc_cast_cannot_hang_target: Cell<Option<Span>>,
    /// Span of the member chain whose EVERY `.prop` lookup carries no break point —
    /// prettier's `printMemberExpression` `shouldInline` (member.js), in the two clauses
    /// a chain's PARENT supplies: the assignment **target**
    /// (`firstNonMemberParent.type === "AssignmentExpression" &&
    /// firstNonMemberParent.left.type !== "Identifier"`) and the `new` **callee**
    /// (`shouldInlineNewExpressionCallee`).
    ///
    /// Either way the chain is one unbreakable unit, so the width falls to what the chain
    /// is built FROM — an over-width assignment breaks after the operator instead of
    /// splitting the thing being assigned to, and an over-width `new` sheds into its
    /// argument list. When nothing else can break the line overflows: an unbreakable value
    /// stays welded to the operator (`chooseLayout`'s `!canBreakLeftDoc` gate, which the
    /// per-lookup groups were falsifying), and an argument-less `new` runs long.
    ///
    /// Marked by [`Printer::mark_assignment_target_member_lookups`] /
    /// [`Printer::mark_new_callee_member_lookups`] and read once at the chain root
    /// (`chain::resolve_inline_lookups`, which also states the optional-chain decline).
    /// Keyed by span and not consumed, like the four targets above: a chain rebuilt across
    /// `conditional_group` variants must answer the same way every time, and a same-shaped
    /// chain nested deeper — in a computed index, or in the assignment's VALUE — has a
    /// different span and keeps its width-driven break points. That last one is deliberate:
    /// prettier's `findAncestor` walk is position-blind and inlines the value's chain too
    /// (`a.b = <long chain>` overflows there), which is an artifact of the walk rather than
    /// the rule, and against tsv's print-width stance — see
    /// `docs/conformance_prettier_ts.md` §Assignment target member chains. The `new`
    /// callee's walk carries no such artifact: it identity-checks every link
    /// (`ancestor.object === child`, `ancestor.callee === child`), so tsv adopts it whole.
    ///
    /// A **computed** lookup is unaffected: its brackets are built by `computed_lookup_doc`,
    /// which prettier also leaves breakable (`shouldInline` includes `node.computed` for the
    /// break point *before* the `[`, never for the brackets themselves). That is what keeps
    /// `canBreakLeftDoc` true for `params['key'] = …`.
    pub(crate) inline_every_member_lookup: Cell<Option<Span>>,
    /// Span of the member chain sitting DIRECTLY under an assignment or a variable
    /// declarator — prettier's `shouldInline` call-object clause,
    /// `(firstNonChainElementWrapperParent.type === "AssignmentExpression" ||
    /// "VariableDeclarator") && isCallExpressionWithArguments(node.object)`.
    ///
    /// Unlike the mark above this one names only a POSITION: the shape half — the tail
    /// being a lone `.prop` off a call that has arguments — is the chain's own to check, at
    /// the peel. The effect is correspondingly narrow: that one lookup loses its break
    /// point, so `const x = fn(a).prop` sheds width into `fn`'s arguments rather than
    /// dropping `.prop` to a line of its own.
    ///
    /// Marked by [`Printer::mark_member_call_tail_operand`], read beside the mark above at
    /// the chain root. Prettier's second disjunct there, `objectDoc.label?.memberChain`,
    /// needs no mark: the label exists only when `printMemberChain` gets past its
    /// `groups.length <= cutoff` early return (which returns `group(oneLine)` UNLABELLED),
    /// and a chain long enough for that is never the bare-base call the peel gives a break
    /// point to — so tsv already glues that tail, by a different route.
    pub(crate) inline_member_call_tail: Cell<Option<Span>>,
    /// Start of an owned leading comment an **enclosing** node already claims, so the node
    /// beginning there must not claim it a second time
    /// ([`Printer::prepend_owned_leading_comment`]).
    ///
    /// One shape needs it: a **paren-less** arrow, whose span starts at its own sole
    /// parameter (`x => x`, `params_start: None`). Both nodes begin at the comment's token,
    /// so the position-keyed lookup answers for both and the comment printed TWICE
    /// (`/* c */ (/* c */ x) => x`). The claim stays on the ARROW, and the parameter declines
    /// through this mark. Handing the claim DOWN — the `left_spine_child` repair every other
    /// same-start pair takes, `[/* c */ a = 1]`'s `AssignmentPattern` among them — is not
    /// available here: those parents print nothing before their left child, so the innermost
    /// node still prints first, while this one emits a *synthesized* `(` that would land the
    /// comment inside a paren the author never wrote.
    ///
    /// Set by [`Printer::build_arrow_params_doc_ungrouped`], the one spelling of an arrow's
    /// parameter list, and save/restored around that build like
    /// [`Printer::with_jsdoc_cast_cannot_hang_gap`]: nothing may leak into the body, where a
    /// nested arrow's own comment sits. Every path that reaches it already claims at
    /// `arrow.span.start` — `build_expression_doc`'s seam for a plain arrow and a chain
    /// head, `prepend_owned_leading_comment_at` for the `build_arrow_sig_doc` reassembly and
    /// a chain's inner arrows — which is what makes the suppression a de-duplication rather
    /// than a DROP (`docs/comments.md` hazard 1).
    pub(crate) claimed_owned_comment_start: Cell<Option<u32>>,
    /// Span of the innermost statement being built — set by
    /// [`Printer::build_statement_doc`] and save/restored around it, so a builder nested in
    /// a function or class body reads its own statement, never an enclosing one's.
    ///
    /// The bound of a read that must see everything the statement can print on one output
    /// line after a position inside it ([`Printer::comment_reaches_line_end_after`]): the
    /// statement ends its own line, so nothing past it but its own trailer can reach a line
    /// end that a construct inside it defers to.
    pub(crate) enclosing_statement: Cell<Option<Span>>,
    /// End of the innermost template tag being built, set by
    /// [`Printer::build_tagged_template_doc`] around the tag and restored after it.
    ///
    /// A member chain that ends there has the template behind it on its last line, inside a
    /// pair the tag prints or outside one, which the source at the chain's end cannot say: a
    /// `)` there closes the tag's pair or an argument list alike.
    pub(crate) template_tag_end: Cell<Option<u32>>,
    /// The span of a redundant paren shell whose LEADING run an enclosing keyword→value
    /// gap already claims, so the shell's own emitter
    /// ([`Printer::build_parenthesized_type_unwrap_doc`]) must not print it a second time.
    ///
    /// Set only where the shell sits at the value's leading EDGE rather than being the
    /// value — `: (⏎// c⏎A)[]` and its indexed-access / conditional-check siblings — since
    /// there the seam has no node to substitute and the shell is still built
    /// ([`types::StrippedParenHang::claimed_shell`]). Where the shell IS the value it is
    /// substituted away and never reached, so no mark is needed.
    ///
    /// A **span**, not a position, because `unwrap_parenthesized` peels every layer: the
    /// claim covers `((⏎// c⏎A))`'s inner shell too, which holds the comment while the
    /// outer holds nothing. Save/restored around the build like
    /// [`Printer::claimed_owned_comment_start`] — a mark that outlived its emitter would
    /// suppress a run nothing else prints, which is a DROP
    /// ([`comments.md`](../../../../docs/comments.md) hazard 1).
    pub(crate) claimed_shell_leading_run: Cell<Option<Span>>,
    /// The leading-edge descent's per-call memo ([`types::HeadMemo`]), empty between calls.
    pub(in crate::printer) head_memo: types::HeadMemo,
    /// The left-spine shell REGION one expression claims for every node below it
    /// ([`comments::LeftSpineClaim`]): the stripped grouping shells from the
    /// claimer's own start down to its left spine's leaf, set where a printed pair on
    /// that spine holds a comment below it. The claimer prints the whole region's run
    /// ahead of its doc, and every hoist site below it declines the part of its gap the
    /// region covers ([`Printer::removed_paren_comments_opt`]).
    ///
    /// Save/restored around the claimer's build like
    /// [`Printer::claimed_shell_leading_run`], and keyed on the claimer's span rather
    /// than consumed on read, so a conditional group that builds the claimer more than
    /// once prints the run in every candidate.
    pub(crate) claimed_left_spine_run: Cell<Option<comments::LeftSpineClaim>>,
    /// The stripped trailing shell REGION a chain's first member gap claims from its
    /// parenthesized base ([`Printer::member_gap_start`]): from the base's printed end to
    /// its span's end. The base's own trailing emitters decline it
    /// ([`Printer::wrap_chain_with_paren_comments`]) and the gap prints it after the `)`.
    /// A pair the printer adds around a binary or cast operand claims the same region the
    /// same way ([`Printer::minted_pair_trailing_region`]). Save/restored around the
    /// claimer's build.
    pub(crate) claimed_right_spine_run: Cell<Option<Span>>,
    /// The pair the arrow return type being built keeps around a comment ahead of its `=>`
    /// ([`Printer::arrow_tail_shell`]). Save/restored around the return type's build.
    pub(crate) arrow_tail_shell: Cell<Option<types::ArrowTailShell>>,
    /// The stripped trailing shell REGION an arrow return type's kept pair claims from the
    /// shells down its inner's right spine ([`Self::arrow_tail_shell`]): those shells strip
    /// and decline the region, and the kept pair's trailing emitter prints it before its `)`.
    /// Save/restored around the claimer's build.
    pub(crate) claimed_type_trailing_run: Cell<Option<Span>>,
    /// The operand of the parent being built when that parent prints, behind the operand
    /// (and behind any pair it adds around it), a token that must share the line of what
    /// precedes it: a non-null `!`, an `as` / `satisfies` keyword, a postfix `++` / `--`
    /// (`[no LineTerminator here]` in each) ([`Printer::with_tight_follower_operand`]).
    /// Keyed on the operand's span; its readers (a sequence, a unary's bare operand) share
    /// no span with a node below them. Save/restored around the parent's build.
    pub(in crate::printer) tight_follower_operand: Cell<Option<Span>>,
    /// The statement whose value is being built, when its terminator gap may take over the
    /// value's TRAILING region ([`Printer::with_statement_tail`]): where the value ends, and
    /// where the region handed to the terminator so far begins. Save/restored around the
    /// value's build, so a statement nested inside the value states its own.
    pub(in crate::printer) statement_tail: Cell<Option<statement_tail::StatementTail>>,
    /// Whether any comment in the document is followed, past whitespace, by a `)` — the one
    /// shape a statement tail can take over ([`Printer::with_statement_tail`]); `None` until a
    /// statement first asks. A document without one arms no tail at all. A fact about
    /// `comments`, so it is handed between printers over the same array the way
    /// [`Self::comment_free_gap`] is: an island printer starts from its embedding printer's
    /// (`PrinterInputs::has_paren_closing_comment`) and hands its own back.
    pub(crate) has_paren_closing_comment: Cell<Option<bool>>,
    /// The end of the last statement whose terminator printed a handed-over run ending in a
    /// `//`, which ends its output line ([`Printer::handed_tail_closes_line`]).
    pub(in crate::printer) handed_tail_closed: Cell<Option<u32>>,
    /// The end of the value a position is wrapping in a pair of its own
    /// ([`Printer::with_position_pair`]): a stripped shell closing there keeps its trailing
    /// comments inside that pair, never deferring them past the statement's `;`.
    /// Save/restored around the value's build.
    pub(in crate::printer) position_pair_close: Cell<Option<u32>>,
    /// Where the last frozen statement slice printed without a `;` ends, when a `(` printed
    /// after it would continue it ([`Printer::build_frozen_statement_doc`]). A statement list
    /// compares it to the end of the statement it just printed, whose tail the slice then is —
    /// the statement itself, or the body of its header or label — and gives that statement its
    /// `;` back if the next one opens on a `(` ([`Printer::ends_in_open_frozen_slice`]). Only
    /// written under a freeze.
    pub(in crate::printer) open_frozen_end: Cell<Option<u32>>,
    /// The span a linearized chain's BASE freezes — an alone-on-line format-ignore directive
    /// in the grouping parens the parser erased ahead of it
    /// ([`Printer::left_spine_operand_frozen_span`]).
    ///
    /// A cell because the base's doc is built deep inside the chain's layout selection
    /// (`chain::printing::print_node_inner`), which the chain's own seam
    /// (`chain::analysis::build_linearized_chain_doc`) is the only place that knows the
    /// chain's leading region. **Span-keyed and NOT consumed on read**: a conditional group
    /// builds the same chain doc more than once, and a freeze that fired only on the first
    /// build would make the candidates disagree about the base's bytes. Save/restored around
    /// the build like [`Printer::claimed_shell_leading_run`].
    pub(crate) frozen_chain_base: Cell<Option<Span>>,
    /// The parent context for a curried arrow-chain value, set by the enclosing
    /// printer (assignment chokepoint, call-argument printer, binary-operand
    /// printer) just before the chain is built. The arrow printer reads and
    /// clears it at entry so the outermost chain arrow picks the right flattened
    /// layout (assignment-RHS vs progressive call-arg/binaryish) while nested
    /// arrows don't inherit it. Mirrors prettier routing the parent context
    /// (`args.assignmentLayout`, `isCallLikeExpression(parent)`,
    /// `isBinaryish(parent)`) into `printArrowFunctionSignatures`.
    pub(crate) arrow_chain_context: Cell<ArrowChainContext>,
    /// Whether we're building the **init** clause of a C-style `for` header.
    /// In that clause an `in` binary expression must be parenthesized to keep it
    /// distinct from the `for (x in y)` separator — prettier parenthesizes every
    /// `in` anywhere lexically under the init (not just where strictly required),
    /// so this flag is set while building the init subtree and propagates through
    /// it (including nested function/class bodies). Read by `needs_parens` and the
    /// surgical `in`-wrap at positions that build an expression without a
    /// `needs_parens` check (assignment RHS, ternary branches/test).
    /// Uses Cell for interior mutability so doc builders (&self) can set this.
    pub(crate) in_for_init: Cell<bool>,
    /// Where the `for` header CLAUSE now being built ENDS — the position its own `;`
    /// separator (or, for the update clause, the header's `)`) follows.
    ///
    /// A value shell whose trailing gap closes exactly there is the clause-TERMINAL one, so
    /// the `;` behind it separates clauses rather than terminating a statement and a
    /// trailing block must not defer past it ([`Printer::shell_closes_for_clause`], which is
    /// the one predicate this cell is read through).
    ///
    /// A position rather than a flag, because the ambient [`Printer::in_for_init`] cannot
    /// answer this: it spans nested function and class bodies, where a real statement
    /// terminator does exist and the deferral is correct
    /// (`for (a = function () { x = (b /* c */); }; ;)`). Every node whose span ends at the
    /// clause's end is on the clause's own right spine — a chain's inner `=`, an arrow's
    /// concise body — which is exactly the set that meets the separator with no `;` of its
    /// own in between; a nested statement's value always ends before its enclosing `}`.
    ///
    /// Save/restored around each clause, so a nested header's clause cannot answer for the
    /// outer one.
    pub(crate) for_clause_end: Cell<Option<u32>>,
    /// Whether the scoped argument share for member-chain building is active: an AST node's
    /// address in its store **plus a build tag** ([`ShareTag`]) → the `DocId` already built
    /// for it. A member chain renders the same group **flat** (`print_group`) and
    /// **expanded** (`print_group_expanded`) across `conditional_group` candidates; without
    /// sharing, each recursive build runs once per candidate and a nested chain in a call
    /// arg compounds to O(4^depth) — the member-chain rebuild blowup.
    ///
    /// **The tag is what makes a hit byte-identical.** A given node is reached under
    /// identical Printer state in both candidates *except* for `skip_arrow_chain` /
    /// `expand_last_arg_flat_params` (prettier's `expandLastArg`, which
    /// `calls/chain_args.rs` sets to build the hugged printing of an argument beside its
    /// `printedArguments` one), and except for which *builder* is asking — the chain-share
    /// builders [`ShareTag`] names, whose docs for one node are not interchangeable (the
    /// expand-last object/array body prebuild wraps an object body in the grammar's parens,
    /// which the argument builder never does). Both distinctions ride in the tag, so each
    /// variant caches separately instead of the cache being refused for the whole node.
    /// Every other flag is statement-constant during a chain or set identically by the
    /// shared AST traversal.
    ///
    /// **A hit must leave the printer as a rebuild would**, so every entry records, beside
    /// its doc, the side effects of its build that skipping the build would lose, and
    /// [`Self::chain_shared_doc`] replays them on a hit. The rule, per piece of state a
    /// build touches:
    ///
    /// - [`Self::deferred_paren_runs`] — **replayed.** A build that defers a run out of a
    ///   stripped pair raises the count and leaves the run for the ENCLOSING list element
    ///   to flush ([`Self::build_list_element_doc`]). That element — a parameter default,
    ///   an array or object pattern element — may be rebuilt in another state while the
    ///   entry inside it hits, and without the replay it would see no run, print flat, and
    ///   carry the comment out of its own construct. An argument entry records its doc
    ///   with its own list-element wrapping included (`build_list_element_doc` runs inside
    ///   the share), which restores the count, so its replay adds nothing; an entry whose
    ///   build ends unwrapped is the one that needs it. A chain base, bare
    ///   ([`ShareTag::ChainBase`]) or parenthesized ([`ShareTag::ChainParenBase`]), is one:
    ///   a base is no list element, so a run its build defers is the enclosing element's to
    ///   flush, on every build of that element.
    /// - [`Self::forced_list_elements`] / [`Self::nullable_union_type_args`] — **not
    ///   replayed.** Both are append-only for the whole document and only searched: the
    ///   first build's entries stay, naming the very element starts and docs a hit returns,
    ///   and a rebuild would only push duplicates.
    /// - [`Self::force_assumed_param_hug`] — **not replayed.** The chain learns that a hug
    ///   state exists BY its request being consumed, so a hit that skipped a consumption
    ///   would drop the state. None can: the chain sets the request around its own last
    ///   group and the call printer consumes it with no shared build between the two, a
    ///   shared node never enclosing the call it names — `chain_shared_doc` asserts in debug
    ///   builds that no recorded build changed the request.
    /// - `computed_index_breaks` (debug-only) — **not replayed.** The assignment's assert
    ///   window ORs it across nested builds, and the first build of a shared node sets it
    ///   inside the same window a hit reads.
    ///
    /// Active only between `enter_chain_arg_share`/`exit_chain_arg_share` (the outermost
    /// `build_chain_doc`); the pointer is stable, the stores being immutable during
    /// formatting. The store itself is the doc arena's parked
    /// [`DocArena::chain_share_store`] — a linear tier for the common chain of a few
    /// entries, a hashed tier for the rare deep one — cleared at both enter and exit, so
    /// between chains (and across printers sharing one arena) it is logically empty and
    /// only its capacity persists.
    pub(crate) chain_arg_share_active: Cell<bool>,
    /// Expand-last-arg body reuse: `(body-expr span start, pre-built body DocId)`.
    /// The call/new expand-last paths build an arrow's call body **once** up front
    /// and set this before building the whole-arrow argument doc via
    /// `build_args_split_last`; [`Self::build_arrow_body_doc`] then returns the
    /// pre-built DocId for that exact node instead of rebuilding it. Building the
    /// body twice — inside the whole arrow *and* separately for the break-body
    /// state — recurses into itself for a call-bodied arrow whose body is another
    /// such call (`f(lead, x => f(lead, y => …))`), making the doc-node count
    /// O(2^depth). Reusing the one build keeps it linear and is byte-identical (the
    /// injected DocId is exactly what the arrow's own body build would produce for a
    /// call body — `build_arrow_body_doc` returns `build_expression_doc` there).
    /// Keyed by span (unique per source position); nested expand-last calls
    /// save/restore, so only the node currently being reused ever matches. A
    /// `function` callback's block body is injected through the same slot
    /// (`append_body_with_sig_comments`).
    pub(crate) arrow_body_inject: Cell<Option<(u32, DocId)>>,
    /// Whether the member chain currently being built has any comment anywhere in its
    /// span. Set once per `build_chain_doc` (save/restore, so a nested chain in a call
    /// arg / base restores the parent's value on exit — re-entrancy-safe like
    /// [`Self::chain_arg_share_active`]). The chain print path reads it to skip per-member
    /// comment classification when the whole chain is comment-free (the common case).
    /// Safe by construction: the flag only *enables* a skip whose soundness is
    /// span-containment (a member's comment gap ⊆ the chain span), so a stale value can
    /// only cause more work, never a dropped comment. Defaults `true` (do the full
    /// classify) so any member print reached without a preceding set is fail-safe.
    pub(crate) chain_has_comments: Cell<bool>,
    /// Whether the member chain currently being built holds a call that prints its argument
    /// list without a group (`chain::ChainCall::ungroup_args`) and is followed by another
    /// call of the chain. Set once per `chain::build_linearized_chain_doc` (save/restore,
    /// like [`Self::chain_has_comments`]) and read by the group printer, which then scans the
    /// group for the calls that close a group around a curried prefix — a scan every other
    /// chain skips. Defaults `true` for the same fail-safe reason: a group printed without a
    /// preceding set only scans.
    pub(crate) chain_ungroups_args: Cell<bool>,
    /// Whether a computed member's index doc built since the assignment builder last cleared
    /// this will break — a break that originates inside the `[…]`. Debug-only: the one
    /// reader is the `is_poorly_breakable_chain` assert in `expressions/assignment.rs`,
    /// which clears it around the value's build (save/restore, so a nested assignment's
    /// value folds into the enclosing one's answer) and exempts a forced break only when
    /// it is set. The classifier never reads a computed property — prettier's
    /// `isPoorlyBreakableMemberOrCallChain` descends a member's object alone — so a break
    /// the index forces is the index's own, not a chain break point the static walk
    /// missed. Set by the chain printer's computed-member arm (`chain/printing.rs`), the
    /// one builder of a computed lookup's brackets. The witness is value-wide: once any
    /// index in the value breaks, it exempts every other forced break in that value too.
    #[cfg(debug_assertions)]
    pub(crate) computed_index_breaks: Cell<bool>,
    /// Debug-only: a curried-chain argument's `printedArguments` printing is under way, so a
    /// chain nested in it skips the injected-body check its outermost one already makes
    /// (`calls::build_block_chain_printed`).
    #[cfg(debug_assertions)]
    pub(crate) block_chain_shadow_armed: Cell<bool>,
    /// Spans of the bare negative literals an array type's element run of indexed accesses
    /// leads (`-1[K][]`), which the indexed-access object rule prints with a pair
    /// (`(-1)[K][]`; `array_run_negative_literal`). Recorded by the array
    /// builder ahead of its element, read by the object rule, which cannot see the `[]`
    /// further out. Keyed by span and never consumed, so a node rebuilt across
    /// conditional-group variants answers the same way every time. Sound because a recorded
    /// span only ever adds a pair: every reader that can run BEFORE the array records it (the `=` hug
    /// gate, the head-shell and open-pair gates) acts only on a paren SHELL, and the bare
    /// literal a span names has none, so an early reader's unrecorded answer is the answer
    /// it would give anyway.
    pub(crate) negative_literal_pair_targets: SpanMarks,
    /// Spans of the function and class expressions a division's left operand ENDS on from
    /// inside it — under a prefix operator, as the right operand of an operator that binds
    /// at least as tightly, under an angle-bracket assertion (`!function () {} / 2`) —
    /// which take a pair so no body's `}` prints directly before the `/`
    /// ([`Self::mark_dividend_tail`]). Recorded by the binary chain collectors ahead of
    /// the operand's build, read by [`Self::needs_parens_at_operand_end`], which the
    /// position that prints the node asks and cannot see the `/` further out. Keyed by span
    /// and never consumed,
    /// like [`Self::negative_literal_pair_targets`]. Sound because a recorded span only
    /// ever adds a pair, and only the node's own position asks about it — which is built
    /// inside the operand the collector records ahead of.
    pub(crate) dividend_tail_targets: SpanMarks,
    /// Spans of the nodes whose CLARITY pair is withheld: the ones that would print a
    /// `(` of the printer's own directly behind a `>` / `>>` / `>>>` that may close a
    /// type-argument region, where that `(` commits the list
    /// ([`Self::withhold_clarity_pairs_behind_region_close`]). Recorded by the binary
    /// chain collectors ahead of the operand's build, read by [`Self::needs_parens`] at a
    /// binary operand's position, a callee's and a tag's, and by the chain linearizer for a
    /// callee that is a chain's base ([`Self::linearize_input`]). A number that heads a chain
    /// is recorded too, there and behind a region's `<<` ([`Self::withhold_number_pair`]).
    /// Keyed by span and never consumed, like [`Self::dividend_tail_targets`]. Sound because a
    /// recorded span only ever removes a pair the tree does not need, and only the node's own
    /// position asks about it — one built inside the comparison the collector records ahead of,
    /// or the list the region's marks are set ahead of; an operand and the node it leads share
    /// a start, never a span.
    pub(crate) withheld_clarity_pair_targets: SpanMarks,
    /// Authored pairs around a node holding a `<` / `<<` or a possible closer inside a
    /// comma-list region ([`Self::mark_region_source_pairs`]), marked ahead of the element
    /// builds and read wherever the printer decides that node's pair: [`Self::needs_parens`]
    /// at every position, a conditional's test and branches, an assignment's value, and the
    /// carriers that print their elements themselves. Keyed by span and never consumed so
    /// conditional-group candidates share the same answer.
    pub(crate) relational_sibling_pair_targets: SpanMarks,
    /// Fast gate for the rare document carrying a retained comma-sibling pair.
    pub(crate) has_relational_sibling_pairs: Cell<bool>,
    /// Spans a comma-list region prints without a pair ([`Self::mark_region_source_pairs`]).
    /// Some would take a style pair the author did not write: an assignment at a style
    /// position, an arrow function's conditional body, and an arrow function whose lone
    /// parameter is bare. The others are heads whose authored pair the region would otherwise
    /// keep: a member's object directly behind the closer
    /// ([`Self::withhold_member_shells_behind_close`]), and one in two pairs behind a `<<`
    /// ([`Self::mark_pairs_opening_type_parameters`]). Each reader asks about its own kind of
    /// node, so the kinds share one set. Keyed by span and never consumed, like
    /// [`Self::relational_sibling_pair_targets`].
    pub(crate) region_bare_targets: SpanMarks,
    /// Spans that keep the pair the author wrote directly behind a `typeof` or a unary `-`,
    /// around an assignment's target or around a member's object inside a comma-list region
    /// ([`Self::mark_region_source_pairs`]), read by the unary printer, by
    /// [`Self::needs_parens`] at an assignment target, a callee, a tag and a non-null
    /// operand and, for a member's object and the head of a longer operand, by the chain
    /// linearizer. Holds the comments ahead of such a pair's comma too, where one would make it
    /// a cast ([`Self::region_binds_comment_behind`]).
    pub(crate) region_kept_shell_targets: SpanMarks,
    /// Fast gate for the rare document carrying either region mark set.
    pub(crate) has_region_source_marks: Cell<bool>,
    /// List elements a region walk ([`Self::mark_region_source_pairs`]) has already
    /// covered, subtree and all. Every mark the walk sets is a fact about the node alone,
    /// so a nested list's owner, or the same owner re-entered by another layout
    /// candidate, skips an element already walked instead of walking its subtree again.
    pub(crate) region_walked_elements: SpanMarks,
    /// The comments a region's walk last read back over
    /// (`Printer::last_comment_ahead_is_cast`).
    region_last_comment: Cell<relational_sibling_pairs::LastComment>,
    /// The comparison-chain links a region walk has already covered, subtree and all: the
    /// link that walked ([`Self::mark_relational_chain_region`]) and every `<` a walk
    /// visited ([`Self::mark_region_source_pairs`]), so neither the same chain re-entered by
    /// another layout candidate nor a chain nested in a walked region walks its subtree
    /// again.
    pub(crate) relational_chain_walked_links: SpanMarks,
    /// Fast gate for the rare document holding a walked chain link.
    pub(crate) has_relational_chain_walks: Cell<bool>,
    /// The comment-free window the last comment search on this printer established
    /// ([`CommentFreeWindow`]: the mechanism, its soundness argument, and the gate's
    /// inline/outlined shape live there).
    ///
    /// Every existence wrapper's outlined half reads it *ahead* of the search — the
    /// on-page wrapper, the one the layout gates ask about whole node spans, reads it at
    /// the site ahead of the call — and so does every range walk (the
    /// `comments_*_between` iterator wrappers, through [`Self::first_index_between`]): an
    /// ask lying wholly inside the window is `false` / an empty walk with no load through
    /// the comment array. Every search refreshes it, whatever it answered
    /// ([`Self::search_comments_from`]). A window is a fact about `comments`, so it is
    /// handed between printers over the same array — an island printer starts from its
    /// embedding printer's (`PrinterInputs::comment_free_window`) and hands its own back —
    /// and never read against another; a document's own printer starts with the empty one.
    pub(crate) comment_free_gap: CommentFreeWindow<'a>,
    /// The last glue chain [`Self::comment_leads_next_item`] walked and its answer — every
    /// comment inside a walked chain has the same answer, so a run of `n` glued comments
    /// asked one by one walks it once rather than `n` times (quadratic in the run).
    pub(in crate::printer) leads_memo: Cell<Option<comments::LeadsMemo>>,
    /// How far [`Self::comment_on_comma_line`] has walked behind the last comma it was asked
    /// about, for the same reason.
    pub(in crate::printer) comma_line_memo: Cell<Option<comments::CommaLineMemo>>,
    /// The last run of dropped `;`s [`Self::statement_gap`] walked
    /// ([`analysis::StatementGapMemo`]).
    pub(in crate::printer) statement_gap_memo: Cell<Option<analysis::StatementGapMemo>>,
}

impl<'a> Printer<'a> {
    /// Create a new printer borrowing the given arena, `PrinterInputs`, and
    /// embedding context.
    ///
    /// `buffer_capacity` pre-sizes the output buffer: the source length for the
    /// rendering path, or `0` for doc-only embedding builds that never write
    /// output (see `make_printer` / `make_doc_printer` in `lib.rs`).
    pub(crate) fn with_context(
        arena: &'a DocArena,
        inputs: &PrinterInputs<'a>,
        embed: EmbedContext,
        buffer_capacity: usize,
    ) -> Self {
        // An island printer starts from the embedding printer's window
        // (`PrinterInputs::comment_free_window`); a document's own starts empty.
        let comment_free_gap = CommentFreeWindow::new(inputs.comments);
        if let Some(window) = inputs.comment_free_window {
            comment_free_gap.take_from(window);
        }
        debug_assert!(
            inputs.has_paren_closing_comment.is_none()
                || inputs
                    .comment_free_window
                    .is_some_and(|window| core::ptr::eq(window.comments(), inputs.comments)),
            "a statement-tail comment answer handed in without the comment-free window over its array"
        );
        Self {
            buffer: OutputBuffer::with_capacity(buffer_capacity),
            indent_level: 0,
            embed,
            arena,
            source: inputs.source,
            comments: inputs.comments,
            view: inputs.view,
            dialect: inputs.dialect,
            keeps_string_spelling: inputs.keeps_string_spelling,
            has_owned_comments: inputs.has_owned_comments,
            has_format_ignore: inputs.has_format_ignore,
            program_start: 0,
            layout_line_breaks: inputs.line_table,
            // Normal path: comment classification shares the one real table. The
            // canonical path re-points `layout_line_breaks` at an empty table but
            // leaves this one real (see `set_canonical`).
            comment_line_breaks: inputs.line_table,
            canonical: false,
            is_expression_statement: Cell::new(false),
            in_stacked_arrow_chain: Cell::new(false),
            skip_arrow_chain: Cell::new(false),
            expand_last_arg_flat_params: Cell::new(false),
            test_call_flat_params: Cell::new(false),
            unforced_param_type_literal: Cell::new(None),
            nested_hug_refused: Cell::new(None),
            assumed_break: Cell::new(None),
            measuring_return_brace: Cell::new(false),
            force_assumed_param_hug: Cell::new(None),
            deferred_paren_runs: Cell::new(0),
            forced_list_elements: RefCell::new(Vec::new()),
            nullable_union_type_args: RefCell::new(Vec::new()),
            arrow_variable_type_args: Cell::new(None),
            leftmost_pair_target: Cell::new(None),
            expr_stmt_paren_target: Cell::new(None),
            ternary_hang_targets: SpanMarks::default(),
            assignment_value_target: Cell::new(None),
            flat_chain_target: Cell::new(None),
            long_curried_target: Cell::new(None),
            decorator_call_target: Cell::new(None),
            jsdoc_cast_value_gap_target: Cell::new(None),
            jsdoc_cast_cannot_hang_target: Cell::new(None),
            inline_every_member_lookup: Cell::new(None),
            inline_member_call_tail: Cell::new(None),
            claimed_owned_comment_start: Cell::new(None),
            enclosing_statement: Cell::new(None),
            template_tag_end: Cell::new(None),
            claimed_shell_leading_run: Cell::new(None),
            head_memo: types::HeadMemo::default(),
            claimed_left_spine_run: Cell::new(None),
            claimed_right_spine_run: Cell::new(None),
            arrow_tail_shell: Cell::new(None),
            claimed_type_trailing_run: Cell::new(None),
            tight_follower_operand: Cell::new(None),
            statement_tail: Cell::new(None),
            // An island printer starts from the embedding printer's answer
            // (`PrinterInputs::has_paren_closing_comment`); a document's own asks afresh.
            has_paren_closing_comment: Cell::new(
                inputs.has_paren_closing_comment.and_then(Cell::get),
            ),
            handed_tail_closed: Cell::new(None),
            position_pair_close: Cell::new(None),
            open_frozen_end: Cell::new(None),
            frozen_chain_base: Cell::new(None),
            arrow_chain_context: Cell::new(ArrowChainContext::None),
            in_for_init: Cell::new(false),
            for_clause_end: Cell::new(None),
            chain_arg_share_active: Cell::new(false),
            arrow_body_inject: Cell::new(None),
            chain_has_comments: Cell::new(true),
            chain_ungroups_args: Cell::new(true),
            #[cfg(debug_assertions)]
            computed_index_breaks: Cell::new(false),
            #[cfg(debug_assertions)]
            block_chain_shadow_armed: Cell::new(false),
            negative_literal_pair_targets: SpanMarks::default(),
            dividend_tail_targets: SpanMarks::default(),
            withheld_clarity_pair_targets: SpanMarks::default(),
            relational_sibling_pair_targets: SpanMarks::default(),
            has_relational_sibling_pairs: Cell::new(false),
            region_bare_targets: SpanMarks::default(),
            region_kept_shell_targets: SpanMarks::default(),
            has_region_source_marks: Cell::new(false),
            region_walked_elements: SpanMarks::default(),
            region_last_comment: Cell::default(),
            relational_chain_walked_links: SpanMarks::default(),
            has_relational_chain_walks: Cell::new(false),
            comment_free_gap,
            leads_memo: Cell::new(None),
            comma_line_memo: Cell::new(None),
            statement_gap_memo: Cell::new(None),
        }
    }

    /// The search behind every window-reading lookup on this printer: the first comment
    /// starting at or after `start`, with the comment-free window
    /// ([`Self::comment_free_gap`]) refreshed from where it landed
    /// ([`CommentFreeWindow::search_from`]).
    #[inline]
    fn search_comments_from(&self, start: u32) -> usize {
        self.comment_free_gap.search_from(start)
    }

    /// Whether `[start, end)` is known to hold no comment of any kind **without a search**
    /// ([`CommentFreeWindow::known_comment_free`] over [`Self::comment_free_gap`]). The
    /// inline head of [`Self::first_index_between`], and the gate a builder puts ahead of
    /// work whose only product on a comment-free gap is "nothing".
    #[inline]
    pub(crate) fn gap_known_comment_free(&self, start: u32, end: u32) -> bool {
        self.comment_free_gap.known_comment_free(start, end)
    }

    /// The index a range walk over `[start, end)` on this printer starts at: `len` (an
    /// empty walk) for a gap too narrow to hold a comment or lying inside the comment-free
    /// window ([`Self::gap_known_comment_free`]), else the outlined search — the windowed
    /// form of tsv_lang's `first_index_in_range`. The range walks ask about the same nested
    /// spans the existence gates do, so the window answers most of them the same way (four
    /// range walks in five on a real corpus); a builder that classifies a gap itself
    /// (`ClassifiedComments::from_index`) asks this and hands the index on.
    #[inline]
    pub(crate) fn first_index_between(&self, start: u32, end: u32) -> usize {
        if self.gap_known_comment_free(start, end) {
            self.comment_free_gap.comments().len()
        } else {
            self.first_index_between_wide(start)
        }
    }

    /// The search half of [`Self::first_index_between`] — one outlined copy, so the gate
    /// ahead of it sits inline at every walk's site while the search stays one body. Takes
    /// the printer, which every site already holds; a body taking the window's address
    /// instead kept that derived value in a register across the call and grew two
    /// recursive builders' frames (`CommentFreeWindow`'s doc has the measure).
    #[inline(never)]
    fn first_index_between_wide(&self, start: u32) -> usize {
        self.search_comments_from(start)
    }

    /// Arm expand-last-arg body reuse for the node at `span`: the next
    /// [`Self::build_arrow_body_doc`] for that exact node returns `doc` instead of
    /// rebuilding it. Returns the previous injection (nested expand-last calls each
    /// arm their own, restoring the outer one after). See the `arrow_body_inject` field.
    pub(crate) fn inject_arrow_body(&self, span: u32, doc: DocId) -> Option<(u32, DocId)> {
        self.arrow_body_inject.replace(Some((span, doc)))
    }

    /// Restore the previous expand-last-arg body injection (from `inject_arrow_body`).
    pub(crate) fn restore_arrow_body_inject(&self, prev: Option<(u32, DocId)>) {
        self.arrow_body_inject.set(prev);
    }

    /// Run `build` with `inject` armed ([`Self::inject_arrow_body`]), restoring the previous
    /// injection after. `None` arms nothing and just runs `build`.
    ///
    /// The scoped form, because the injection is a single slot on the printer and every arm
    /// that arms one must hand it back — a call/`new` expand-last path re-arms the SAME
    /// injection around each printing of its argument, so the pairs interleave and a
    /// hand-rolled `if let Some(prev)` per site is where one goes missing.
    pub(crate) fn with_arrow_body_inject<R>(
        &self,
        inject: Option<(u32, DocId)>,
        build: impl FnOnce() -> R,
    ) -> R {
        let Some((span, doc)) = inject else {
            return build();
        };
        let prev = self.inject_arrow_body(span, doc);
        let out = build();
        self.restore_arrow_body_inject(prev);
        out
    }

    /// Run `build` with `literal` (a span start) as the
    /// [unforced literal](Self::unforced_param_type_literal), restoring the previous one
    /// after — the scope a hug state that does not read that literal's authored expansion is
    /// printed in (`calls::AssumedParamHug`).
    pub(crate) fn with_unforced_param_type_literal<R>(
        &self,
        literal: u32,
        build: impl FnOnce() -> R,
    ) -> R {
        let prev = self.unforced_param_type_literal.replace(Some(literal));
        let out = build();
        self.unforced_param_type_literal.set(prev);
        out
    }

    /// Run `build` with `literal` (a span start) as the
    /// [refused nested literal](Self::nested_hug_refused), restoring the previous one after.
    pub(crate) fn with_nested_hug_refused<R>(&self, literal: u32, build: impl FnOnce() -> R) -> R {
        let prev = self.nested_hug_refused.replace(Some(literal));
        let out = build();
        self.nested_hug_refused.set(prev);
        out
    }

    /// Run `build` with `assumed` as the [assumed break](Self::assumed_break), restoring the
    /// previous one after — the scope a convergence state's contents is built in.
    pub(crate) fn with_assumed_break<R>(
        &self,
        assumed: AssumedBreak,
        build: impl FnOnce() -> R,
    ) -> R {
        let prev = self.assumed_break.replace(Some(assumed));
        let out = build();
        self.assumed_break.set(prev);
        out
    }

    /// Build one `for` header clause with its END recorded, restoring the previous
    /// clause's ([`Printer::for_clause_end`]).
    ///
    /// Scoped rather than set-and-forget: the header builds three clauses in a row and then
    /// the loop BODY, and a stale end left behind would answer for whatever a nested
    /// statement's value shell happens to close at.
    pub(crate) fn with_for_clause_end<R>(&self, end: Option<u32>, build: impl FnOnce() -> R) -> R {
        let saved = self.for_clause_end.replace(end);
        let out = build();
        self.for_clause_end.set(saved);
        out
    }

    /// Get a reference to the doc arena.
    #[inline]
    pub(crate) fn d(&self) -> &DocArena {
        self.arena
    }

    /// Write a string to the buffer
    pub(crate) fn write(&mut self, s: &str) {
        self.buffer.write(s);
    }

    /// Write a DocId to the buffer, accounting for current column and indent level
    ///
    /// This handles the common pattern of:
    /// 1. Take the current column
    /// 2. Print doc with indent-aware width calculations
    /// 3. Write the result to the buffer — in place when the buffer is empty
    ///    (`print_program`, the whole-file render), otherwise through the
    ///    arena-parked scratch, since the renderer's trims read backwards with
    ///    no floor. See the two arms below.
    pub(crate) fn write_arena_doc(&mut self, d: DocId) {
        let current_col = self.current_column();
        // An empty buffer *is* the render target, and `as_empty_render_target`
        // hands it over only while it is one. The renderer's trim
        // (`trim_line_end` at every non-literal break, `trim_trailing_whitespace`
        // once more at the end) is the only thing that reads back past what the
        // doc wrote, and with nothing in front of the doc's first byte it cannot
        // reach text this render did not produce — every other `output.len()` the render
        // loop takes is a marker captured mid-render, so it is already relative.
        // Rendering in place is therefore byte-identical to rendering into the
        // scratch and copying, and it retires the copy: `print_program` — today
        // the sole caller, and always on a fresh printer — was moving one copy of
        // every formatted byte of the file (637 calls / 5.6 MB on a fuz_app pass).
        if let Some(output) = self.buffer.as_empty_render_target() {
            doc::arena_print_doc_with_indent_resolved_into(
                self.arena,
                d,
                current_col,
                self.indent_level,
                self.source,
                output,
            );
            return;
        }
        // Render into the arena-parked scratch: one warm buffer across the
        // file's renders (one per template expression when Svelte-embedded)
        // instead of an alloc/free per call.
        let mut output = self.arena.take_render_scratch();
        // Pass the document source so `DocText::SourceSpan` nodes (verbatim
        // comment/literal slices) resolve at render without a `DocArena` lifetime.
        doc::arena_print_doc_with_indent_resolved_into(
            self.arena,
            d,
            current_col,
            self.indent_level,
            self.source,
            &mut output,
        );
        self.write(&output);
        self.arena.park_render_scratch(output);
    }

    /// Render an arena DocId to a flat string with effectively infinite width.
    pub(crate) fn render_arena_doc_flat(&self, d: DocId) -> String {
        doc::arena_measure_doc_flat_resolved(self.arena, d, self.source)
    }

    /// Get the formatted output
    pub(crate) fn into_string(self) -> String {
        self.buffer.into_string()
    }

    /// Get the current column position (for doc-builder width calculations)
    pub(crate) fn current_column(&self) -> usize {
        self.buffer.current_column(TAB_WIDTH)
    }

    /// Check if two positions are on the same line.
    ///
    /// Reads `comment_line_breaks` (not `line_breaks`) so comment position
    /// classification stays correct even when the canonical path has emptied the
    /// layout table. In the normal path the two tables are identical.
    ///
    /// Answered by a bounded scan of the source bytes with the table's binary search
    /// as the fallback (`printing::is_same_line_scan`, gated on the table's `lf_only`
    /// verdict): the first `\n` after `prev_end` is nearly always the
    /// end of the line the question was asked on, a handful of bytes away, where the
    /// search is `log2(lines)` dependent steps.
    #[inline]
    pub(crate) fn is_same_line(&self, prev_end: u32, curr_start: u32) -> bool {
        printing::is_same_line_scan(
            self.source.as_bytes(),
            self.comment_line_breaks,
            prev_end,
            curr_start,
        )
    }

    /// Switch this printer into the intent-erased *canonical* reprint mode.
    ///
    /// Empties the layout line-break table (so `has_newline_between` and every direct
    /// `*_fast` reader collapse — nothing forced multiline by a source newline) and sets
    /// the `canonical` flag that gates the direct source-newline scans
    /// (`has_blank_line_between` is one — no blank lines). Comment
    /// classification keeps the real `comment_line_breaks` table, so comments are
    /// preserved losslessly (merely re-placed deterministically). Cold path:
    /// called once, right after construction, before any doc is built.
    ///
    /// Erasing intent takes two mechanisms because there are two kinds of read, and
    /// only one of them is self-stabilizing:
    ///
    /// - **Table reads** (this empty table) erase automatically, and stay idempotent
    ///   for free: an empty table answers "no newline anywhere" regardless of what
    ///   the source said, so pass 1 and pass 2 agree by construction. A future
    ///   layout read routed through `layout_line_breaks` needs no further thought.
    /// - **Direct source scans** (`self.source[..].contains('\n')`) bypass the table
    ///   entirely, so they see the original source in pass 1 and the collapsed
    ///   output in pass 2 and *disagree*. Each one must be gated on `canonical`.
    ///
    /// That asymmetry is the rule for new code: route a layout read through the
    /// table and it is handled; scan the source directly and you must gate it.
    pub(crate) fn set_canonical(&mut self) {
        self.canonical = true;
        // `LineTable::EMPTY` is `'static`, which coerces to the field's `'a`; the scan
        // forms treat an empty table as authoritative under either verdict.
        self.layout_line_breaks = LineTable::EMPTY;
    }

    /// Check if there's any newline between two positions.
    ///
    /// A *layout* read: erased in the canonical reprint (see [`Self::set_canonical`];
    /// the scan form honors the emptied table). For comment adjacency use
    /// [`Self::comment_has_newline_between`] instead — this one reports "no newline"
    /// for everything under `set_canonical`. See [`Self::is_same_line`] for the shape.
    #[inline]
    pub(crate) fn has_newline_between(&self, start: u32, end: u32) -> bool {
        printing::has_newline_between_scan(
            self.source.as_bytes(),
            self.layout_line_breaks,
            start,
            end,
        )
    }

    /// [`Self::has_newline_between`] against the *comment* line-break table.
    ///
    /// For comment-adjacency classification — is a comment on its neighbor's
    /// source line? — which must stay real in canonical mode ([`Self::set_canonical`])
    /// just like [`Self::is_same_line`]: these reads decide whether a `//` line
    /// comment's emission is followed by a break, and erasing them lets content
    /// trail onto a line-comment's output line (swallow / merge — content loss).
    /// In the normal path the two tables are identical, so this is byte-identical
    /// to `has_newline_between` there.
    #[inline]
    pub(crate) fn comment_has_newline_between(&self, start: u32, end: u32) -> bool {
        printing::has_newline_between_scan(
            self.source.as_bytes(),
            self.comment_line_breaks,
            start,
            end,
        )
    }

    /// The share-map key for `node` under `builder`, or `None` when no member chain is
    /// building and there is nothing to share with.
    ///
    /// The key carries the builder AND the two `expandLastArg` flags, which are the only
    /// Printer state a chain's flat and expanded candidates reach a given node under
    /// differently — so a hit is byte-identical to a rebuild by construction rather than
    /// by the caller having checked. See the `chain_arg_share_active` field doc. A builder
    /// whose doc reads one more such state must key it in its tag.
    ///
    /// An [assumed break](Self::assumed_break) is the one other state, and it changes the doc
    /// of exactly the nodes whose span holds its position: those are built fresh (`None`),
    /// every other node keeps its key, so the subtrees a convergence state rebuilds beside the
    /// assumption still share. A tag bit could not stand in for it — two assumptions at two
    /// positions would read each other's entries.
    /// The [unforced literal](Self::unforced_param_type_literal) and the
    /// [refused nested literal](Self::nested_hug_refused) are keyed out the same way. The
    /// refused literal's key-out is defensive: no build under its scope reads an entry whose
    /// span holds the literal today, and the key-out keeps that true.
    pub(crate) fn chain_share_key(
        &self,
        node: &ast::Expression,
        builder: ShareTag,
    ) -> Option<ShareKey> {
        self.chain_share_key_of(node, node.span(), builder)
    }

    /// [`Self::chain_share_key`] for an AST node of any kind, `span` being the source its doc
    /// prints — the range an [assumed break](Self::assumed_break) is checked against.
    ///
    /// The key is the node's address in its store ([`keyed::NodeAddr`]): pass a reference into
    /// the store — one an accessor returned, or a field of it — never a copy, whose stack slot
    /// another node can reuse. `T: Keyed` refuses a reference or an id at compile time; a debug
    /// build asserts the address lies in a store row once a window is open.
    pub(crate) fn chain_share_key_of<T: keyed::Keyed>(
        &self,
        node: &T,
        span: Span,
        builder: ShareTag,
    ) -> Option<ShareKey> {
        if !self.chain_arg_share_active.get() || self.measuring_return_brace.get() {
            return None;
        }
        // A doc printed under one of the scoped readings keys out where its span holds the
        // reading's position.
        let holds =
            |position: Option<u32>| position.is_some_and(|p| span.start <= p && p < span.end);
        if holds(self.assumed_break.get().map(AssumedBreak::position))
            || holds(self.unforced_param_type_literal.get())
            || holds(self.nested_hug_refused.get())
        {
            return None;
        }
        let mut tag = builder as u8;
        if self.skip_arrow_chain.get() {
            tag |= ShareTag::SKIP_ARROW_CHAIN_BIT;
        }
        if self.expand_last_arg_flat_params.get() {
            tag |= ShareTag::FLAT_PARAMS_BIT;
        }
        Some((keyed::NodeAddr::of(self.view, node).share_bits(), tag))
    }

    /// Look up `key` in the chain share store, or build and record it.
    ///
    /// A hit replays what the recorded build did to the deferred-run count, so the
    /// enclosing list element sees the run whether its doc was built or found (see the
    /// `chain_arg_share_active` field doc for the replay rule).
    pub(crate) fn chain_shared_doc(
        &self,
        key: Option<ShareKey>,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        let Some(key) = key else {
            return build();
        };
        let store = self.arena.chain_share_store();
        if let Some(shared) = store.borrow().get(key) {
            self.deferred_paren_runs
                .set(self.deferred_paren_runs.get() + u32::from(shared.deferred_runs));
            return shared.doc;
        }
        let runs_before = self.deferred_paren_runs.get();
        #[cfg(debug_assertions)]
        let hug_request = self.force_assumed_param_hug.get();
        let doc = build();
        #[cfg(debug_assertions)]
        debug_assert!(
            self.force_assumed_param_hug.get() == hug_request,
            "a shared build neither consumes nor leaves a hug request, so a hit needs no replay of one"
        );
        let runs_after = self.deferred_paren_runs.get();
        debug_assert!(
            runs_after >= runs_before,
            "a build only restores the count it found"
        );
        let added = runs_after.saturating_sub(runs_before);
        store.borrow_mut().insert(
            key,
            SharedBuild {
                doc,
                deferred_runs: u16::try_from(added).unwrap_or(u16::MAX),
            },
        );
        doc
    }

    /// Activate the chain-arg share for the outermost `build_chain_doc` only. Returns the
    /// prior active state; nested chains observe `true` and become no-ops (the store
    /// persists across the whole top-level chain so every nesting level shares).
    pub(crate) fn enter_chain_arg_share(&self) -> bool {
        let was_active = self.chain_arg_share_active.get();
        if !was_active {
            self.chain_arg_share_active.set(true);
            self.arena.chain_share_store().borrow_mut().clear();
        }
        was_active
    }

    /// Deactivate + clear the chain-arg share when leaving the outermost `build_chain_doc`
    /// (`was_active` false). Nested exits are no-ops.
    pub(crate) fn exit_chain_arg_share(&self, was_active: bool) {
        if !was_active {
            self.chain_arg_share_active.set(false);
            self.arena.chain_share_store().borrow_mut().clear();
        }
    }
}

/// Whether `expr` is a head of the right-spine walk ([`Printer::right_spine_printed_end`]) — the
/// only values whose printed content can end ahead of stripped grouping shells; the walk returns
/// any other value's span end.
#[inline]
pub(crate) fn right_spine_may_end_in_shells(expr: &ast::Expression) -> bool {
    use ast::ExpressionKind as K;
    matches!(
        expr.kind,
        K::BinaryExpression(_)
            | K::ArrowFunctionExpression(_)
            | K::ConditionalExpression(_)
            | K::AssignmentExpression(_)
            | K::YieldExpression(_)
    )
}

#[cfg(test)]
mod tests {
    /// A chain base that defers a trailing run out of a stripped pair, inside a parameter
    /// default the arrow prints in more than one state: the base's shared doc is found, not
    /// built, on the later builds, and the hit must still report the run
    /// ([`super::Printer::chain_shared_doc`]'s replay), or the parameter list prints flat
    /// and the comment rides into the body. The input is not one a fixture can carry: its
    /// first pass is not its own format.
    #[test]
    fn a_shared_chain_base_reports_its_deferred_run_to_the_parameter_list() {
        for base in ["new a[x + (y\n/* c */\n)]()", "import(x + (y\n/* c */\n))"] {
            let source = format!("o.aaaa().bbbb(new A((p = {base}.b().c(), q) => {{ z(); }}));\n");
            let once = crate::format(&source).expect("formats");
            let comment = once.find("/* c */").expect("the comment prints");
            let params_end = once.find(") => {").expect("the arrow prints");
            assert!(
                comment < params_end,
                "the comment left the parameter list for {base:?}:\n{once}"
            );
        }
    }
}
