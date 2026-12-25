// Chain formatting module for TypeScript member chains
//
// This module implements prettier-compatible member chain formatting following
// prettier's linearize→group→conditionalGroup model from member-chain.js.
//
// ## Architecture
//
// 1. **Linearization** (analysis.rs): Flatten nested AST into a flat list of ChainNodes
//    `a().b().c!.d` → [Base(a), Call(), Member(.b), Call(), NonNull(!), Member(.d)]
//
// 2. **Grouping** (analysis.rs): Group nodes by natural break points
//    - First group: base + calls + non-null + numeric accessors, then — unless the head
//      is a call — consecutive members but the last
//    - Remaining groups: members* + calls*, break at memberish after call
//    - A member whose gap holds a LINE comment always starts a group (prettier's
//      trailing-comment group split; the factory merge is refused for one too):
//      only a group's first member reaches the chain-level gap emitters, a member
//      printed inside a group can only defer the `//` to the line end
//
// 3. **Doc Building** (builder/): Build conditional docs with various break strategies
//    - Member-only chains: use fill() for greedy packing
//    - Chains with calls: use conditionalGroup([oneLine, expanded])
//
// ## Module Organization
//
// - **analysis.rs**: Linearization, grouping, merge decisions
// - **types.rs**: Core data structures (ChainNode, ChainGroup)
// - **inline_lookups.rs**: which lookups carry a break point, as marked by the chain's
//   PARENT (prettier's `shouldInline` clauses a chain cannot answer for itself)
// - **printing.rs**: Node/group rendering
// - **adapter.rs**: chain-helper methods on the main Printer
// - **builder/**: Doc building logic split into focused submodules
//   - mod.rs: Main build_chain_doc entry point
//   - member_only.rs: Member-only chains using fill()
//   - expansion.rs: Chain expansion analysis helpers
//   - helpers.rs: Shared utilities and ChainPartsBuilder
//
// ## References
// - prettier/src/language-js/print/member-chain.js

mod adapter;
mod analysis;
mod builder;
mod inline_lookups;
mod printing;
mod types;

// Re-export public API
// `group_chain_nodes` and `build_chain_doc` are deliberately NOT re-exported: they are two
// of the steps `build_linearized_chain_doc` performs, and handing them out separately is
// what let a caller assemble some of them and drop the head claim.
pub(super) use analysis::{
    LinearizeInput, build_linearized_chain_doc, chain_paren_leading_gap,
    linearize_chain_from_call_into, linearize_chain_from_member_into,
    linearize_chain_from_non_null_into,
};
pub(super) use analysis::{
    call_callee_paren_leading_start_of, chain_mid_chain_paren_gaps, child_stops_optional_chain,
    tag_paren_leading_start, transparent_callee_sealed_chain, transparent_instantiation_callee,
};
pub(super) use builder::call_prints_as_member_chain;
pub(super) use inline_lookups::build_lookup_after_operand_doc;
pub(super) use printing::{computed_gap_has_own_line_block, find_bracket_position};
#[cfg(feature = "_internal_buffer_stats")]
pub(super) use types::ChainGroupVec;
pub(super) use types::{ChainCall, ChainNode, ChainNodeVec};
