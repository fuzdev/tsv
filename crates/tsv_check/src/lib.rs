//! `tsv_check` — experimental TypeScript type-checking for tsv.
//!
//! The checker consumes the `tsv_ts` internal AST and produces TypeScript
//! diagnostics. It is a **consumer crate** of `tsv_ts`'s concrete types (the
//! `tsv_svelte` precedent) — no `Language` trait, no registry, no dyn dispatch.
//!
//! ## Zero-cost invariant
//!
//! `tsv_check` is referenced only by the dev harness (`tsv_debug`); no
//! `tsv_ffi`/`tsv_wasm`/`tsv_napi`/`tsv_cli` format-or-parse artifact links it.
//! That exclusion is a crate boundary, not a cfg — stronger than a feature gate.
//!
//! ## Pipeline
//!
//! ```text
//! source units
//!   -> parse (goal rule: Module first, Script retry)       [program]
//!   -> lower+bind: SoA node-identity walk + symbol bind     [binder/mod,sym]
//!   -> flow: per-file control-flow graph (third walk)       [binder/flow]
//!   -> merge (single-threaded global-scope fold)            [merge]
//!   -> check: syntactic per-node checks + the TS7027/7028
//!            unreachable/unused-label flow shim             [check]
//!   -> sort + dedup (tsgo's comparer)                       [diag]
//!   -> owned diagnostics (+ a separate suggestion sink)
//! ```
//!
//! [`check_program`] is the one-shot entry point, and [`check_program_with_lib`] the same
//! against a lib base. A caller with several option sets or lib sets splits it:
//! [`bind_program`] once, then [`check_bound`] for each. Each unit parses into stores of its
//! own, which live through its bind, flow, unreachable candidates and member check;
//! the returned [`CheckResult`] borrows nothing.
//!
//! ## Modules
//!
//! - [`ids`] — `NodeId` / `FileId` dense-integer identities.
//! - [`diag`] — the `Diagnostic` shape and the canonical sort/dedup kernel.
//! - `span_scan` (private) — the bracket-inclusive computed-key scan the binder
//!   and check pass share, so their spans agree by construction.
//! - `binder` (private) — the two cooperating walks (pre-order SoA lowering +
//!   functions-first symbol bind) plus the third flow-construction walk.
//! - `check` (private) — the syntactic per-node check pass ([`check_file_members`]:
//!   duplicate member declarations today; a general walk for future per-node
//!   checks) plus `unreachable` — the TS7027/TS7028 flow shim over the binder's
//!   flow product.
//! - [`merge`] — the single-threaded global-scope fold (cross-declaration-space
//!   conflicts, `globalThis`/`undefined`, module augmentations).
//! - `program` (private) — pipeline assembly: the unconditional per-unit
//!   bind+check concat (the baseline-oracle parity path — a parse-rejected unit
//!   contributes nothing, but never suppresses its siblings; the product-mode
//!   short-circuit is deliberately not modelled here).
//!
//! ## Reference-anchor convention
//!
//! Semantic-core functions carry a `// tsgo: <file> <fn>` pointer to their
//! typescript-go counterpart (the lexer's ECMA-262-citation convention applied
//! to the checker), so the port stays diffable against the oracle.

mod binder;
mod check;
mod options;
mod program;
mod span_scan;

pub mod diag;
pub mod ids;
pub mod merge;

pub use binder::flow::{FlowFlags, FlowGraph, FlowProduct, FlowStats, build_flow, render_flow_dot};
pub use binder::{
    BoundFile, FileFacts, ModuleNess, NODE_FLAGS_UNREACHABLE, NodeKind, bind_file, module_ness,
};
pub use check::check_file_members;
pub use check::unreachable::ModuleInstanceState;
pub use diag::{Category, Diagnostic};
pub use ids::{FileId, FlowNodeId, NodeId};
pub use merge::{LibBase, LibFile};
pub use options::{CheckOptions, Tristate};
pub use program::{
    BoundProgram, CheckResult, FileReport, ParseReport, ParsedFacts, SourceUnit, bind_lib,
    bind_program, check_bound, check_program, check_program_with_lib,
};

// Re-exported so consumers can name the parse goal a `ParsedFacts` reports
// without a separate `tsv_ts` import.
pub use tsv_ts::Goal;
