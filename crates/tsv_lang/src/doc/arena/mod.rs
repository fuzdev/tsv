//! Arena-based document allocation for efficient Doc tree construction and rendering.
//!
//! Instead of heap-allocating each Doc node individually (`Box<Doc>`, `Vec<Doc>`),
//! all nodes are stored in a contiguous `Vec<DocNode>` and referenced by `DocId`
//! (a u32 index). Child lists are stored in a separate flat `Vec<DocId>` and
//! referenced by `ChildRange { start, len }`.
//!
//! Benefits:
//! - No recursive drop, no per-node destructors — `DocNode` carries no drop
//!   glue (dynamic text lives in the arena text pool), so clearing or dropping
//!   the arena never walks the node store
//! - No deep cloning (DocId is Copy)
//! - Cache-friendly contiguous storage
//! - Bulk deallocation
//!
//! `DocArena`'s impl blocks and the walks beneath them are split by concern: node
//! kinds and the arena itself live here; render commands in `command`, width
//! measurement and the layout cells in `measure`, the seeded statics in `prelude`,
//! the builders in `primitives` and `structural`, tree inspection in `inspect`, line
//! flattening in `flatten`, node access in `access`, and the leading-edge and
//! pending-run walks in `edge`, `suffix` and `memo`.

mod access;
mod command;
mod edge;
mod flatten;
mod inspect;
mod measure;
mod memo;
mod prelude;
mod primitives;
mod structural;
mod suffix;

pub use access::PooledDocBuf;
pub use command::{ArenaCommand, RenderIndent};
pub(in crate::doc) use command::{CmdStack, LineSuffixBuf};
pub use edge::{GapCommentLine, LeadingBreak, LeadingEdge};
pub(in crate::doc) use measure::LAYOUT_WIDTH_MAX;
use measure::{fold_cells, node_cell};
pub use primitives::PoolTextWriter;
pub use suffix::PendingRun;

use prelude::seed_prelude;

use std::cell::{Cell, RefCell};
use std::num::NonZeroU32;

use smallvec::SmallVec;

#[cfg(feature = "_internal_comment_check")]
use crate::Span;
#[cfg(feature = "_internal_comment_check")]
use crate::comment_ledger::DocumentKey;

use super::DocBuf;
use super::chain_share::ChainShareStore;

pub use super::arena_slot::{
    OneShotDocArena, parked_doc_arena_capacity, with_doc_arena, with_one_shot_doc_arena,
};
use crate::hash::FxHashMap;
use suffix::SuffixWalk;

use super::types::{DocContext, DocText, LineKind, PoolSpan};

/// Index into `DocArena.nodes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DocId(u32);

impl DocId {
    /// Get the raw index value.
    #[inline]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A keyed group's identity — prettier's per-instance group id (`Symbol("…")`): the group
/// node's own [`DocId`], so two groups built by the same printer arm are two ids, and a
/// reader keyed on one can never read the other's mode.
///
/// Minted by [`DocArena::group_with_id`] / [`DocArena::group_with_id_break`], which
/// allocate the group it names, and by the two builders of an answer that is no group's
/// ([`DocArena::embed_end`], and [`DocArena::closer_line_probe`], which returns the doc to place
/// beside the id). [`Self::doc`] is otherwise the node to place in the tree, and the readers
/// ([`DocArena::if_break_with_id`], [`DocArena::indent_if_break`]) take the id.
/// Held as the bare index — node 0 is the prelude's empty text (`seed_prelude`), never a
/// group — so `Option<GroupId>` is four bytes (a guarantee, through `#[repr(transparent)]`
/// over a `NonZeroU32`) and a keyed `IfBreak` stays within [`DocNode`]'s size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct GroupId(NonZeroU32);

const _: () = assert!(size_of::<Option<GroupId>>() == 4);

impl GroupId {
    /// The id of the group node at `doc`. Called once per keyed group, at build time — the
    /// render keys its map on the bare [`DocId`] and never mints an id.
    #[inline]
    fn of(doc: DocId) -> Self {
        // Every arena seeds its prelude before its first allocation, so a group is never
        // node 0; the check is one predictable branch per keyed group.
        #[expect(clippy::expect_used)]
        let raw =
            NonZeroU32::new(doc.0).expect("node 0 is the prelude's empty text, never a group");
        Self(raw)
    }

    /// The group node this id names — the doc to place in the tree.
    #[inline]
    pub const fn doc(self) -> DocId {
        DocId(self.0.get())
    }
}

/// Range into `DocArena.children` for multi-child nodes (Concat, Fill, expanded_states).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildRange {
    pub start: u32,
    pub len: u32,
}

impl ChildRange {
    /// An empty range (no children).
    pub const EMPTY: Self = Self { start: 0, len: 0 };

    /// Check if the range is empty.
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    /// Resolve to a slice of DocIds.
    #[inline]
    pub fn resolve(self, children: &[DocId]) -> &[DocId] {
        &children[self.start as usize..(self.start + self.len) as usize]
    }
}

/// Arena-allocated document node.
///
/// Stores children as `DocId` indices and child lists as `ChildRange` ranges.
///
/// ⚠️ **VARIANT ORDER IS LOAD-BEARING, and no test can pin it.** [`DocText`]'s
/// four sub-tags own tags 0..=3 (the niche that holds a `DocNode` at 24 B), so
/// `Text` is the fold every `match` here computes — which is why probing `Text`
/// ahead of a dispatch is free and probing a kind above the fold is not (see
/// `docs/architecture.md`). So moving a variant is a performance change with no
/// other signal. Re-measure both doc walks (render, fits) before reordering.
#[derive(Debug, Clone)]
pub enum DocNode {
    /// Text content to output (static, pooled, or source-span)
    Text(DocText),

    /// Multi-line text rendered with per-line context indent.
    ///
    /// Holds a body whose lines are `\n`-separated in the arena text pool. The
    /// first line renders at the current column; every subsequent line is
    /// preceded by a context-indented hardline (trim trailing whitespace,
    /// newline, write indentation). Output- and position-identical to
    /// `concat([text(line0), hardline, text(line1), hardline, …])`, but stores
    /// the whole body contiguously instead of one node (and one text
    /// allocation) per line.
    ///
    /// `first_width` is the precomputed visual width of the first line
    /// (clamped like every cached text width — see [`pooled_text_width`](measure::pooled_text_width)),
    /// so the fits walk measures the node without touching the pool.
    ///
    /// Used for multi-line block comments. An indentable one (JSDoc / `*`-aligned)
    /// takes the uniform hardline (context-indent) layout on every continuation
    /// line; a non-indentable one sets `literal`, and each `\n` then renders as a
    /// `literalline` instead — a bare newline, no trim and no indent — so the
    /// comment's interior columns are kept exactly as authored. Always contains a
    /// newline, so it forces enclosing groups to break (`will_break` is true)
    /// exactly like the hardlines it replaces.
    ///
    /// One node for the whole comment is what lets the renderer treat it as ONE
    /// token: a pending `line_suffix` flushes AHEAD of it rather than at an
    /// interior break, where it would land inside the comment
    /// (`arena_render::flush_suffix_ahead_of_multiline_text`). The per-line concat
    /// this replaced flushed at those breaks and welded the two comments.
    MultilineText {
        span: PoolSpan,
        first_width: u16,
        literal: bool,
    },

    /// Line break - behavior depends on kind and mode
    Line(LineKind),

    /// Increase indentation level for nested content
    Indent(DocId),

    /// Decrease indentation level
    Dedent(DocId),

    /// Reset to an absolute whole-tab indentation level (the template-literal
    /// root reset — Prettier's `dedentToRoot`; the only production use is level
    /// `0`). Distinct from [`Align`](DocNode::Align), the sub-tab space offset.
    AlignRoot { n: usize, contents: DocId },

    /// Sub-tab alignment offset of `n` literal spaces — Prettier's numeric
    /// `align(n, …)` (`document/builders/align.js`). Under `useTabs` this is
    /// rendered as *spaces*, not a whole tab — so alignment stays tab-width
    /// independent — and it rounds up to a whole tab only when a further
    /// [`Indent`](DocNode::Indent) is stacked on top of it (Prettier's
    /// `generateIndent` flush). Distinct from [`AlignRoot`](DocNode::AlignRoot),
    /// which sets an absolute *tab* level.
    Align { n: u32, contents: DocId },

    /// Try to fit content on one line; if doesn't fit, break ALL lines in group.
    ///
    /// When `expanded_states` is non-empty, this is a "conditional group" that tries
    /// multiple alternative layouts. `contents` is `state[0]`, `expanded_states` contains
    /// state[1..].
    ///
    /// `keyed` marks a group some reader keys on ([`GroupId`] — the group's own node): the
    /// render records its resolved mode under that id for the readers to find.
    Group {
        contents: DocId,
        expanded_states: ChildRange,
        keyed: bool,
        should_break: bool,
    },

    /// Conditional rendering based on whether a group breaks.
    ///
    /// `group_id == None` keys on the immediately enclosing group (the common
    /// case). `group_id == Some(id)` keys on one specific group's resolved mode
    /// (like `IndentIfBreak`), so the conditional can react to a group it is not
    /// nested inside — e.g. a block-tag head's `}` dangling after its head group.
    IfBreak {
        break_doc: DocId,
        flat_doc: DocId,
        group_id: Option<GroupId>,
    },

    /// Conditionally indent based on whether one specific group broke.
    IndentIfBreak { contents: DocId, group_id: GroupId },

    /// Sequence of docs - rendered one after another
    Concat(ChildRange),

    /// Greedy line packing - fills each line with as much as fits
    Fill(ChildRange),

    /// Wrap a doc with rendering context (hints for width/punctuation)
    WithContext { doc: DocId, context: DocContext },

    /// Content to print at the end of the current line
    LineSuffix(DocId),

    /// Force any pending LineSuffix content to be flushed
    LineSuffixBoundary,

    /// The END of an embedded document: past this node the line belongs to the HOST
    /// (a Svelte template island's closer, a block head's `as`), so a
    /// [`LineSuffix`](DocNode::LineSuffix) still pending here has no line end of this
    /// document left to flush at.
    ///
    /// Render: with a suffix pending it flushes the run and, when the run ends in a `//`,
    /// ends the line at this node's indent — the host token that follows then opens the
    /// next line, shedding the one separator space it would have had after the value.
    /// With nothing pending it is inert.
    ///
    /// Fits: with a suffix pending it is the hard line the flush will render, so a group
    /// measured FLAT across it does not fit (the group enclosing the island breaks, as a
    /// `//` the author wrote there breaks it), while a group that closes BEFORE it — the
    /// value's own groups — measures to it with the pending suffix's width charged, and
    /// fits if that does: the line ends here. That second half is where it parts from
    /// [`LineSuffixBoundary`](DocNode::LineSuffixBoundary), whose look-ahead answer is
    /// "does not fit" and would break every group the deferred run sits in.
    ///
    /// The run's shape is read statically when the node is built
    /// ([`DocArena::pending_run_at_end`]), since the fits walk resolves no text:
    /// `run_width` is what the flush puts on the line it ends, and `run_breaks` whether the
    /// flush holds a `//` at all — a run of blocks alone flushes inline and ends nothing.
    ///
    /// The render records whether a run flushed here under the node's own id, which an
    /// [`DocArena::if_break_with_id`] reads ([`DocArena::embed_end`]).
    EmbedEnd {
        run_width: u16,
        run_breaks: bool,
        dedent_closer: bool,
    },

    /// Force parent group to break
    BreakParent,

    /// Flush-scoped break: force only the nearest enclosing group that can
    /// actually END THE LINE after this point — the group a deferred
    /// [`LineSuffix`](DocNode::LineSuffix) run flushes in.
    ///
    /// Emitted right after a deferred trailing comment whose construct is
    /// stripped from the output (a redundant paren shell): the comment must
    /// meet a line end, but [`BreakParent`](DocNode::BreakParent) would force
    /// *every* enclosing group — including intermediate groups with no line
    /// opportunity after the suffix, whose break the reparse cannot reproduce
    /// (the comment lands past their closer), a format∘format ≠ format class.
    ///
    /// Semantics live in `arena_fits`: walking this node sets a pending-flush
    /// state under which a *flat* breakable line — a `Line(Normal|Soft)` or an
    /// `IfBreak` whose break arm can break — does not fit, so the group owning
    /// the next line opportunity breaks and the flush lands there, while a
    /// group with no line after the suffix stays flat. Invisible to
    /// `will_break` (it forces no particular group) and a no-op at render.
    FlushBreak,

    /// Flow-probe completion sentinel. Never built by a printer: the renderer pushes it
    /// behind the subtree of a node whose context carries
    /// [`DocContext::flow_break_probe`], and when it pops the arena records whether that
    /// subtree's output contained a newline — the answer
    /// [`DocContext::hold_line_after_broken_flow`] reads at the immediately following
    /// fill. Behind a [`DocArena::closer_line_probe`] it records that probe's answer under
    /// the probe's key instead. Zero-width and skipped by every measurement walk; invisible
    /// to `will_break`.
    FlowProbeEnd,

    /// A conditional-group state guarded by a probe line.
    ///
    /// Meaningful only as a state of a conditional group — a non-final one, the
    /// first included, except a [`GateAdmit::Never`] state, which is final (and so
    /// never the first). At state selection the renderer first measures `probe`
    /// flat on a hypothetical fresh line one indent level deeper than the group,
    /// completed by the group's rest commands, and `admit` reads that answer:
    ///
    /// - [`GateAdmit::ProbeOverflows`] — the member-chain flat-object hug window.
    ///   If the probe fits, the state is skipped entirely: the layout the probe
    ///   stands for (the expanded member chain keeping its last argument flat on
    ///   the continuation line) is the settled form, and admitting this state
    ///   would steal it.
    /// - [`GateAdmit::OwnLineOverflows`] — the same question on a fresh line at the
    ///   group's OWN level: the line a group's fallback closes its broken-out part on
    ///   and continues from (a signature's `): Promise<{ … }> {`).
    /// - [`GateAdmit::ProbeFits`] — a state that breaks onto that very line (a
    ///   value hung after an operator), which no fits walk can measure past the
    ///   break: the probe stands in for the line the state puts its value on.
    /// - [`GateAdmit::Never`] — no probe is measured and the state is never
    ///   selected: it is the group's FINAL state, which an enclosing look-ahead
    ///   reads (a break-mode fits walk takes a conditional group's last state)
    ///   but the render never prints — when no earlier state fits, the render
    ///   takes the state before it in break mode instead. For a group whose
    ///   look-ahead form and last-resort form differ (an unbreakable `<…>` to the
    ///   layout around it that still breaks inside past print width).
    ///
    /// A state's `contents` may itself be a gated state: the state is admitted
    /// only while every gate admits, and the innermost contents is measured.
    ///
    /// An admitted state's `contents` is measured and rendered like any other
    /// state. Everywhere else — fits walks, `will_break`, rebuilds — the node is
    /// transparent to `contents`; `probe` is measured only, never rendered. Its
    /// nodes are mostly shared with the group's other states, but a probe may
    /// hold docs built for it alone (a [`DocArena::line_probe`]'s padding and
    /// hard line, a prefix of the state's line), which no walk but the admission
    /// measure visits; a rebuild carries them along unchanged.
    ///
    /// So an enclosing look-ahead, which reads a conditional group's first state
    /// in flat mode, reads a gated first state as admitted: it can commit to a
    /// layout whose group then refuses that state at render and takes a later one.
    GatedState {
        probe: DocId,
        contents: DocId,
        admit: GateAdmit,
    },
}

/// Which answer of a [`DocNode::GatedState`]'s probe admits the state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateAdmit {
    /// Admitted only while the probe cannot fit on the fresh line.
    ProbeOverflows,
    /// Admitted only while the probe cannot fit on a fresh line at the group's own
    /// indent level.
    OwnLineOverflows,
    /// Admitted only while the probe fits on the fresh line.
    ProbeFits,
    /// Never admitted: a final state for enclosing measurement alone, whose
    /// no-fit render falls back to the state before it.
    Never,
}

// `DocNode` must stay free of drop glue: dynamically-built text lives in the
// arena text pool ([`DocText::Pooled`], `MultilineText`), never in per-node
// owned `String`s, so `DocArena::reset()`'s `clear()` and the arena's drop
// free the node store without walking every node to run destructors on the
// few that would carry a payload. A heap-owning variant would silently
// introduce that walk on every reset across all surfaces (CLI workers,
// FFI/N-API/WASM thread-local reuse) — this guard makes it a compile error;
// route the payload through the pool instead.
const _: () = assert!(!std::mem::needs_drop::<DocNode>());

// `DocNode` is an AoS node whose size the whole memory strategy is load-bearing on:
// the arena's node store is walked linearly at render, so the AoS layout's cache locality is
// the point (SoA and per-variant boxing both measured worse), and shrinking the node has been
// refuted repeatedly (a smaller node measured slower on this traversal-bound render: the extra
// hops cost more than the density buys).
// A variant that bloats it would silently regress that locality with no other signal, so pin the
// size — a change here is a deliberate decision, not an accident. The size is pointer-width
// dependent (the `AlignRoot { n: usize }` and `DocText::Static(&str)` fat-pointer payloads), so it is
// pinned per target: 24 B on 64-bit (the native flagship, here, in the test build) and 16 B on
// wasm32 (the shipped WASM bundles, where the locality/allocator budget matters most; pinned in
// `tsv_wasm`, which `build:packages` compiles for wasm32).
//
// ⚠️ The drivers are **`Text`** on 64-bit (a `DocText` is 24 B, from `Static`'s fat pointer plus
// its width slot) and **`Group`** on wasm32 (16 B). `WithContext` is *not* one on either target
// (6 B, so 18 B of slack on 64-bit and 10 B on wasm32) — but it is the variant most likely to grow,
// since it carries a `DocContext` by value and a field added there lands on *every* node in the
// store. That is why its layout flags are one packed `u16`, and why `DocContext` carries its own
// size assert with the exact threshold. Check that one first when this pin moves.
//
// ⚠️ **The packing that buys 24 B is also charged at every `match` over a `DocNode`, and that
// cost is invisible to a profile board.** `Text` is the niche-carrying variant, so `DocText`'s
// four sub-tags own `DocNode` discriminant values 0..=3 — which means a switch over the node
// kind cannot index its jump table until it has folded those four back into one arm, four ALU
// ops per visit (`lea`/`cmp`/`mov`/`cmovb`). It hides inside the one source line every board
// attributes to "the dispatch", so only a disassembly shows it. `render_doc_iterative` and
// `arena_fits_with_lookahead` both peel it off with an `if let` ahead of the dispatch, where the
// `Text` test IS the fold; see the comments there for the measurements, and for why the same
// peel was a REGRESSION in a layout walk whose commonest kind sits ABOVE the fold. The rule is
// that a peel pays only where the peeled kind is the fold's own range.
#[cfg(all(test, target_pointer_width = "64"))]
const _: () = assert!(size_of::<DocNode>() == 24);

/// The arena's nodes and, beside them, each node's **layout cell**: one `u32` packing the
/// two layout answers a subtree gives — whether it forces a break, and its flat width if it
/// has one (the encoding is on [`measure`]'s module doc). A cell is computed when its node is
/// pushed, from the cells of the children it names, and never written again: nodes are
/// append-only and every child is allocated before its parent, so it is final from the
/// start. That makes [`DocArena::will_break`] one load and the fits walk's flat-width fast
/// path a load and a compare, with no walk and no cache to fill behind either.
///
/// Both vectors sit under the arena's one `nodes` borrow. Every node a builder adds goes
/// through [`Self::push`], which writes a node and its cell together; the one exception is
/// the prelude's seed (`seed_prelude`), which extends both vectors in bulk with constant
/// leaf cells, checked against [`node_cell`] in debug builds. `Deref`s (read-only) to the
/// node `Vec`, so a reader that wants the nodes alone is unchanged.
#[derive(Debug, Default)]
pub(in crate::doc) struct NodeStore {
    nodes: Vec<DocNode>,
    /// The layout cell of each node, by `DocId` — written at the push, never after.
    pub(in crate::doc) cells: Vec<u32>,
}

impl NodeStore {
    fn with_capacity(n: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(n),
            cells: Vec::with_capacity(n),
        }
    }

    /// Append `node` with its layout cell — the caller's, computed from the children's
    /// cells — and return its id.
    #[inline]
    fn push(&mut self, node: DocNode, cell: u32) -> DocId {
        let id = DocId(self.nodes.len() as u32);
        self.nodes.push(node);
        self.cells.push(cell);
        id
    }

    fn clear(&mut self) {
        self.nodes.clear();
        self.cells.clear();
    }
}

impl std::ops::Deref for NodeStore {
    type Target = Vec<DocNode>;
    #[inline]
    fn deref(&self) -> &Vec<DocNode> {
        &self.nodes
    }
}

/// Arena allocator for document nodes.
///
/// All doc nodes are stored contiguously in `nodes`. Multi-child nodes
/// (Concat, Fill, expanded_states) store their children in `children`
/// and reference them via `ChildRange`.
///
/// Uses `RefCell` for interior mutability - builder methods take `&self`
/// to match the existing printer pattern where methods are `&self`.
pub struct DocArena {
    /// The nodes and their layout cells, under one borrow ([`NodeStore`]).
    nodes: RefCell<NodeStore>,
    children: RefCell<Vec<DocId>>,
    /// Backing store for dynamically-built text ([`DocText::Pooled`] and
    /// [`DocNode::MultilineText`] bodies), referenced by [`PoolSpan`]. Keeping
    /// the bytes here instead of per-node `String`s leaves `DocNode` with no
    /// drop glue, so `reset()`/drop clear the node store without walking it.
    /// Pre-sized only by [`Self::with_source_size_hint`], and rewound by
    /// `reset()` like every other store.
    text_pool: RefCell<String>,
    /// Parked scratch buffer backing [`Self::pool_writer`]: taken (moved out)
    /// by each writer and returned on finish with its capacity retained, so
    /// streamed pooled-text assembly is allocation-free once warm — the same
    /// amortization as the pool itself. Logically empty whenever parked; a
    /// nested writer takes the `Cell`'s empty default and simply warms its own
    /// buffer. Survives `reset()` (always empty between uses; only capacity
    /// persists).
    pool_scratch: Cell<String>,
    /// Parked per-render output scratch backing the printers' render-and-write
    /// seams (`write_arena_doc` / `render_doc_immediate`): taken (moved out)
    /// per render via [`Self::take_render_scratch`], rendered into, copied into
    /// the printer's output buffer, and returned via
    /// [`Self::park_render_scratch`] with capacity retained — so the
    /// per-statement output `String` is allocation-free once warm, the render
    /// analog of `pool_scratch`. Logically empty whenever parked; a nested
    /// render takes the `Cell`'s empty default and simply warms its own buffer
    /// (fresh-fallback, so re-entrancy costs an alloc but stays correct).
    /// Survives `reset()` (always empty between uses; only capacity persists).
    render_scratch: Cell<String>,
    /// The top-level render's pending-command stack, borrowed for the duration of
    /// one `render_doc_iterative` so its capacity warms once per arena instead of
    /// re-allocating per rendered piece. A `RefCell` rather than a `Cell` on
    /// purpose: only the top-level render borrows it, so the held `RefMut` makes
    /// that exclusivity a checked claim — a violated nesting assumption panics
    /// loudly instead of silently handing out an empty stack. Cleared at each
    /// borrow; capacity survives `reset()`.
    top_render_stack: RefCell<CmdStack>,
    /// The nested renders' command stack — see [`Self::take_sub_render_stack`].
    ///
    /// ⚠️ **Deliberately a SECOND slot, and merging it with `top_render_stack`
    /// would undo most of the lever that created it.** A sub-render runs inside
    /// the top-level one, so with a single slot the top-level render holds it for
    /// the whole render and every sub-render grows a fresh `Vec` from nothing —
    /// which is exactly the unparked shape, measured at −0.078% against this
    /// one's −0.917% on fuz_ui. Two slots keep both warm.
    sub_render_stack: Cell<CmdStack>,
    /// The top-level render's deferred line-suffix buffer — the
    /// [`LineSuffixBuf`] companion of `top_render_stack`, on the same borrow
    /// discipline. Sub-renders take a caller-provided buffer instead.
    line_suffix_scratch: RefCell<LineSuffixBuf>,
    /// Parked line-offset scratch for the multi-line block-comment builders:
    /// one `printing::next_lf` pass per comment fills it with each body line's
    /// `(start, end)` byte range, so the classifier and builder iterate the
    /// lines slice-cheap without materializing a per-comment line buffer.
    /// Cleared at each borrow; capacity survives `reset()`.
    line_spans_scratch: RefCell<Vec<(u32, u32)>>,
    /// Parked whole-source line-break table behind each `format_ast_in`'s
    /// `printing::LineBreaks` — taken (moved out), filled only if a line question
    /// falls back to the table, and parked back cleared with capacity retained,
    /// like `render_scratch`.
    line_breaks_scratch: Cell<Vec<u32>>,
    /// Free-list of reusable [`DocBuf`] assembly buffers for the wide-list doc
    /// builders (statement lists, object/array/call-arg lists, member chains).
    /// A builder assembling a variable-length parts list `acquire`s a cleared
    /// buffer (with retained heap capacity from a prior spill) and `release`s it
    /// on scope exit via the [`PooledDocBuf`] guard. A recursion-safe
    /// pop-or-new pool, holding **only spilled buffers** — a release drops a
    /// never-spilled buffer instead of pooling it (nothing to retain, free to
    /// re-construct), so every pooled entry carries real heap capacity and the
    /// LIFO can't hand a virgin buffer to a big-need builder while a spilled
    /// one sits deeper. Self-sizes to the max concurrent-live spilled buffers,
    /// turning the per-spill `SmallVec` malloc/free churn into a handful of
    /// long-lived reused allocations. Retained across `reset()` (reused across
    /// files), like the other scratches; only ever affects allocation, never
    /// output.
    docbuf_pool: RefCell<Vec<DocBuf>>,
    /// The parked member-chain argument share ([`ChainShareStore`]: an AST-node
    /// pointer plus a consumer-owned build tag (`(usize, u8)`) → the build already
    /// recorded for it: its `DocId` and the side effect a hit replays). The tag is what lets
    /// one node hold **several** entries — the same argument built under different printer
    /// state, or by a different builder
    /// — so the consumer's "a hit is byte-identical to a rebuild" rule is carried by
    /// the key rather than by refusing to cache. Parked here — on the reused
    /// per-thread arena — so both tiers' capacity warms once instead of a fresh
    /// table per printer/file. The consumer owns the protocol: it clears the store
    /// at every share-scope entry AND exit, so between scopes it is logically empty
    /// (stale `DocId`s from a prior document are unreachable — cleared before any
    /// read) and only capacity persists across `reset()`. Only ever affects
    /// allocation, never output (a hit is byte-identical to a rebuild by
    /// construction of the consumer's key); the hashed tier's `FxHasher` is
    /// unobservable for the same reason (see `hash`'s module docs).
    chain_share_store: RefCell<ChainShareStore>,
    /// Debug builds' oracle for the layout cells: the memo of a lazy, recursive fill
    /// that computes each cell by walking the subtree on first ask, independently of the
    /// fold the push runs. Every push and every read of a cell asserts the two agree
    /// (`Self::debug_assert_layout_cell`). Lazily extended to match `nodes`.
    #[cfg(debug_assertions)]
    layout_oracle: RefCell<Vec<u32>>,
    /// One bit per `DocId`, set on every doc an [`Self::atomize`] call returned. Such a doc
    /// is a fixed point of `atomize` — it holds no line of any kind, no multi-line text, no
    /// `if_break` and no conditional state, and every node kind it can still hold atomizes to
    /// an equivalent copy of itself — so a later `atomize` over a doc holding it
    /// takes it as it stands rather than copying it again: atomizing each level of a nest
    /// whose inner levels were atomized first (`${`${`${…}`}`}`, one `atomize` per
    /// interpolation) walks and copies each node once, not once per enclosing level.
    ///
    /// Only the returned root is marked, which is where a walk enters the subtree; a walk
    /// reaching one of its interior nodes some other way copies it, which prints the same.
    /// Only `atomize` reads it. A [`Self::remove_lines`] copy keeps its hard lines, so it is
    /// no fixed point of `atomize` and is never marked. Empty until the first `atomize`;
    /// cleared by `reset()`.
    atomized: RefCell<Vec<u64>>,
    /// Where the suffix walk ended on each doc asked about ([`Self::pending_run_at_end`],
    /// [`Self::may_hold_run_at_end`]), for a later walk over a doc holding that one to take as
    /// read: asked of each level of a nest whose inner levels were asked first, it reads each
    /// node once, not once per enclosing level.
    ///
    /// Only the asked root is recorded, which is where a later walk enters the subtree. The
    /// walk is a function of the doc and of the state it starts from, so an entry answers only
    /// a walk with nothing queued ahead of the doc. Empty until the first ask; cleared by
    /// `reset()`.
    run_ends: RefCell<FxHashMap<DocId, SuffixWalk>>,
    /// Direct-mapped cache for [`Self::text`] statics, carrying two halves per
    /// slot with different lifetimes:
    ///
    /// - **Width half** (`ptr`/`len` → `width`): a static string's precomputed
    ///   visual width, so `Static` nodes carry a real cached width (fits
    ///   answers from the node, `render_text` skips its column byte-scan)
    ///   while the width is *measured* only once per unique string per arena —
    ///   never per node (the per-node eager measure was a measured loss).
    ///   Entries are `'static`-valid, so this half survives `reset()` and
    ///   warms once per arena lifetime.
    /// - **Node half** (`node_gen` → `node_id`): the interned `Static` node
    ///   for the *current document*, valid only while `node_gen` matches
    ///   [`Self::format_gen`] — repeated `text(",")` calls within one format
    ///   return one shared node instead of allocating per call (statics are
    ///   position-free at render and nodes are append-only/immutable, so
    ///   sharing is output-identical; `join_doc` shares separator ids the same
    ///   way). `reset()` invalidates every node half in O(1) by bumping the
    ///   generation; the width half deliberately survives.
    ///
    /// A collision evict just re-measures and re-allocs, and the eviction
    /// *rate* is small — but the rate is the wrong statistic and the slot count
    /// is sized against the *draw* instead: see [`STATIC_CACHE_SLOTS`], which
    /// records what a bad draw costs and why the index is re-rolled on every
    /// exec. `Cell` (no borrow flag) —
    /// probes never alias the `RefCell` stores. **Boxed**, not inline: inline,
    /// its 48 KB sat in the frame of whatever held the arena — a one-shot
    /// `format` paid it as a fixed stack floor beneath the whole recursive
    /// descent, and the constructor's by-value return paid it again in its own
    /// frame. Behind the box the probe pays one dependent load (the pointer,
    /// beside the rest of `self`).
    static_cache: Box<[StaticSlot; STATIC_CACHE_SLOTS]>,
    /// The current document's format generation, keying the validity of the
    /// interned node halves in `static_cache`. Starts
    /// at 1 (0 marks a never-stamped slot) and is bumped by `reset()`, so a
    /// prior document's `node_id`s — invalidated by the reset — can never be
    /// returned for the new document.
    format_gen: Cell<u32>,
    /// Flow-probe render state: the output-length snapshots of the probes currently open
    /// (a stack — probed subtrees nest), plus the most recently completed probe's answer.
    /// Written only by the render loop (probe begin at a flagged node, finish at its
    /// [`DocNode::FlowProbeEnd`] sentinel), read by
    /// [`DocContext::hold_line_after_broken_flow`]'s fill hook. Positional freshness: the
    /// sentinel completes immediately before the paired fill's command, so the answer the
    /// fill reads is always its own predecessor's. Measurement walks never touch it —
    /// `arena_fits` skips the sentinel — so a nested measure render cannot corrupt an open
    /// probe (a measure render that *contains* a probed node balances its own begin/finish
    /// before the enclosing render continues).
    flow_probe: RefCell<FlowProbeState>,
    /// The most recently completed flow probe's answer — split out of `flow_probe` so the
    /// per-fill read is a `Cell` load, not a `RefCell` borrow.
    flow_probe_broke: Cell<bool>,
    /// Debug-only tripwire on the flow probe's POSITIONAL-PAIRING invariant: set by
    /// [`Self::flow_probe_finish`], cleared by [`Self::flow_probe_consume`]. A hold-flagged
    /// fill must render immediately after its paired probe's sentinel; a consume finding no
    /// fresh answer means a builder flagged a fill without pairing it (or its probe was
    /// skipped), and the hook would otherwise act silently on a stale answer. One-directional
    /// by design — a probe whose paired fill never consumes leaves a stale-true flag the next
    /// legitimate pair overwrites, so only the hold-without-probe miswire is caught.
    #[cfg(debug_assertions)]
    flow_probe_fresh: Cell<bool>,
    /// The mode each keyed group resolved to, per group INSTANCE ([`GroupId`], the group's
    /// own node) — prettier's `groupModeMap`, one map for the whole render. Recorded in
    /// resolution order as `(group, broke)`, keyed on the group's bare [`DocId`]; a reader
    /// searches from the newest entry. An id with no entry (a group not yet resolved in
    /// this render) reads flat — prettier's `fits` default (`groupModeMap[id] ||
    /// MODE_FLAT`); prettier's printer instead prints NEITHER arm of an `ifBreak` for an
    /// unresolved id and drops an `indentIfBreak`'s contents. No real input reaches a miss:
    /// every reader renders after the group it keys on.
    ///
    /// Per instance, not per kind: a reader keyed on one group must not take the mode of
    /// another group of the same shape resolved between them — a curried chain nested in
    /// an outer chain's parameter default or body resolves after the outer chain's heads
    /// and before the outer's body indent / callee `)` reads them. The newest-first search
    /// finds its group at or next to the newest entry on real code, because a reader sits
    /// close behind its group (the fluid assignment marker's `indent_if_break` is the next
    /// keyed read after it — only a `line_suffix_boundary` sits between), and a group
    /// rendered twice in one render reads its latest resolution, as prettier's map does.
    ///
    /// It lives on the arena, not on a render's policy, because a render is not one loop:
    /// every fill item and every line-suffix flush renders through a nested sub-render,
    /// and a keyed `if_break` / `indent_if_break` inside a fill item must read the group
    /// its item resolved (a Svelte block head's `}` dangle, a TS curried chain's body
    /// indent). A map scoped to one loop would read every keyed group in a sub-render as flat.
    ///
    /// Owned by the top-level render, which clears it on entry
    /// ([`Self::clear_keyed_groups`]). Written only by the render loop when it resolves a
    /// keyed group; `arena_fits` never reads or writes it (a fits walk measures a keyed
    /// conditional as flat).
    keyed_group_modes: RefCell<Vec<(DocId, bool)>>,
    /// Diagnostic side-set: indices of text nodes that are line comments,
    /// recorded by `line_comment_source_span` only while the swallow check is
    /// enabled (empty and untouched otherwise). Appended in `alloc` order, so
    /// the vec is sorted ascending — the renderer membership-tests via binary
    /// search. See [`super::swallow`]. Compiled in only under the `_internal_swallow_check`
    /// feature, so production builds carry no diagnostic state.
    #[cfg(feature = "_internal_swallow_check")]
    line_comment_ids: RefCell<Vec<u32>>,
    /// Diagnostic side-set: the doc nodes that *are* a comment, recorded by
    /// [`Self::tag_comment_doc`] only while the comment ledger is enabled (empty and
    /// untouched otherwise). Each entry pairs the node with the comment's span and the
    /// document it was parsed from, because the renderer — which records the emit when it
    /// reaches the node — holds no `source`. Appended in `alloc` order, so the vec is
    /// sorted ascending on the id and the renderer looks up by binary search. See
    /// [`crate::comment_ledger`]. Compiled in only under the `_internal_comment_check` feature.
    #[cfg(feature = "_internal_comment_check")]
    comment_docs: RefCell<Vec<(u32, Span, DocumentKey)>>,
}

/// Flow-probe render state — see the `flow_probe` field's doc on [`DocArena`].
/// The answer bit lives beside it as a plain `Cell` ([`DocArena::flow_probe_broke`]'s read
/// takes no `RefCell` borrow).
#[derive(Default)]
struct FlowProbeState {
    /// The probes currently open, innermost last: the output length at the probed subtree's
    /// start and, for a [`DocArena::closer_line_probe`], the node its answer is recorded
    /// under.
    open: SmallVec<[(usize, Option<DocId>); 4]>,
}

/// One `static_cache` slot: a static string's identity (`ptr`+`len`)
/// mapped to its precomputed width, plus the per-document interned node
/// (`node_id`, valid iff `node_gen` matches the arena's `format_gen`). The
/// `len` compare is load-bearing, not belt-and-braces: linker
/// constant-merging can make one static share another's *start* pointer
/// (prefix overlap), so `ptr` alone is not identity — `ptr`+`len` is (same
/// address + same length ⇒ same bytes). That same identity argument covers
/// the node half: identical `ptr`+`len` ⇒ the same `&'static str`, so the
/// interned node's stored text is indistinguishable from the caller's.
///
/// A struct of `Cell`s, not a `Cell` of a struct: the hit path in [`DocArena::text`]
/// reads the three fields it compares and the one it returns straight from the
/// slot. As one `Cell<StaticSlot>`, `get()` copied all 24 bytes to a stack
/// temporary that the compares then re-read — two stores and a store-forward
/// round trip on every probe, at every inlined site — because the by-value
/// `slot` argument to the cold miss kept the copy live on the hot path. The
/// miss re-reads the slot it is handed the index of.
#[derive(Debug)]
struct StaticSlot {
    ptr: Cell<usize>,
    len: Cell<u32>,
    width: Cell<u16>,
    /// Format generation that stamped `node_id`; 0 = never stamped.
    node_gen: Cell<u32>,
    /// The interned node for the generation in `node_gen`.
    node_id: Cell<DocId>,
}

impl StaticSlot {
    /// An empty slot: `ptr == 0` is never a real entry (references are never
    /// null — even `""` has a non-null dangling address).
    const fn empty() -> Self {
        Self {
            ptr: Cell::new(0),
            len: Cell::new(0),
            width: Cell::new(0),
            node_gen: Cell::new(0),
            node_id: Cell::new(DocId(0)),
        }
    }
}

/// 2048 slots (× 24 B on 64-bit = 48 KB, boxed). Kept in lockstep with the
/// slot-hash shift — see the assert below.
///
/// **Sized against the collision draw, not against the population.** The
/// unique-static population is ~165–190 across real corpora and the *per
/// document* working set is ~55 (before [`PRELUDE`](prelude::PRELUDE) took the hottest 46 — and
/// three quarters of the calls — out of the cache entirely; what reaches it now
/// is the long tail, keywords mostly), so a 512-slot table looks like ten times the
/// room it needs — and the eviction rate it produces is genuinely small
/// (≤0.7% of `text()` calls). That framing is what made 512 look sufficient,
/// and it measures the wrong thing: the cost is not the *rate*, it is **which
/// pair collides**. Two hot statics landing in one slot thrash — every call to
/// either one misses, re-measures the width and allocates a fresh node — and a
/// single such pair moves the whole run.
///
/// The index is a hash of the string's **runtime address**, so the draw is
/// re-rolled by any change to the link layout (a one-line edit anywhere, a
/// linker flag) and, under PIE + ASLR, **again on every exec**: whether two
/// statics collide is decided by their offset *difference* — a link-time
/// constant — but the pairs sitting near the hash's wraparound flip with the
/// image base. Measured at 512 slots, one binary (`tsv_debug`) ran a 0.53%
/// spread in `instructions:u` across 14 execs of the *same binary on the same
/// input*, bimodal, and its `DocArena` node population moved with it
/// (`arena_stats` over 341 files: 18,669 `Static` nodes at the floor, up to
/// 30,994 on a bad draw). At 2048 the same binary spreads 0.013% and the
/// population is within 1.2% of the floor. The medians move
/// **−0.36…−0.63%** (`profile` over fuz_app / zzz / gro / fuz_ui) against
/// parse-only boards — which build no docs — at +0.000%.
///
/// So the array is sized to make the draw stop mattering: 1024 already
/// recovers the medians (−0.50…−0.62%) but keeps a 0.15% tail; 2048 removes
/// the tail; 4096 is worth a further −0.01% and is not worth 96 KB. The 48 KB
/// is one heap allocation per arena (the `static_cache` field's box), which a
/// multi-file driver and a binding's per-thread arena make once.
const STATIC_CACHE_SLOTS: usize = 2048;

// The slot index is the TOP 11 BITS of the 64-bit multiplicative hash
// (`>> 53` in `text`), which is provably `< 2048` — that both elides
// the array bounds check and hard-couples the shift to the slot count. This
// assert makes changing one without the other a compile error.
const _: () = assert!(STATIC_CACHE_SLOTS == 1 << 11);

/// A fresh [`DocArena::static_cache`]: every slot empty, written straight into its heap
/// allocation. `Box::new` of the array literal would build it on the stack first (48 KB of
/// frame, then a copy), the floor the box exists to remove.
fn empty_static_cache() -> Box<[StaticSlot; STATIC_CACHE_SLOTS]> {
    let mut slots = Vec::with_capacity(STATIC_CACHE_SLOTS);
    slots.resize_with(STATIC_CACHE_SLOTS, StaticSlot::empty);
    // the vector holds exactly `STATIC_CACHE_SLOTS` slots, so the conversion cannot fail
    #[expect(clippy::unreachable)]
    let cache = slots
        .into_boxed_slice()
        .try_into()
        .unwrap_or_else(|_| unreachable!());
    cache
}

/// How one render-stack entry classifies for the flow-boundary look-ahead's welded-unit walk
/// ([`DocArena::welded_entry`]; consumed by `flow_lookahead` in `arena_render_fill`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum WeldedEntry {
    /// Not byte-glued to what precedes it on the render stack — the welded unit ended before this
    /// entry, and the walk stops.
    NotGlued,
    /// A glued text **run**: its head alone is pinned, its internal whitespace boundaries are
    /// ordinary break points. It rides in its own inherited mode and the walk continues past it.
    TextRun,
    /// A glued breakable **atom** (the payload is the doc to measure — a bare glued element or
    /// a glued element run): measured **flat**, and the walk continues past it while the next
    /// entry is still glued.
    Atom(DocId),
}

impl DocArena {
    /// Create a new empty arena.
    pub fn new() -> Self {
        let mut arena = Self {
            nodes: RefCell::new(NodeStore::default()),
            children: RefCell::new(Vec::new()),
            text_pool: RefCell::new(String::new()),
            pool_scratch: Cell::new(String::new()),
            render_scratch: Cell::new(String::new()),
            top_render_stack: RefCell::new(Vec::new()),
            sub_render_stack: Cell::new(Vec::new()),
            line_suffix_scratch: RefCell::new(SmallVec::new()),
            line_spans_scratch: RefCell::new(Vec::new()),
            line_breaks_scratch: Cell::new(Vec::new()),
            docbuf_pool: RefCell::new(Vec::new()),
            chain_share_store: RefCell::new(ChainShareStore::default()),
            #[cfg(debug_assertions)]
            layout_oracle: RefCell::new(Vec::new()),
            atomized: RefCell::new(Vec::new()),
            run_ends: RefCell::new(FxHashMap::default()),
            static_cache: empty_static_cache(),
            format_gen: Cell::new(1),
            flow_probe: RefCell::new(FlowProbeState::default()),
            flow_probe_broke: Cell::new(false),
            #[cfg(debug_assertions)]
            flow_probe_fresh: Cell::new(false),
            keyed_group_modes: RefCell::new(Vec::new()),
            #[cfg(feature = "_internal_swallow_check")]
            line_comment_ids: RefCell::new(Vec::new()),
            #[cfg(feature = "_internal_comment_check")]
            comment_docs: RefCell::new(Vec::new()),
        };
        seed_prelude(arena.nodes.get_mut());
        arena
    }

    /// Create an arena with pre-allocated capacity based on source size.
    ///
    /// Heuristic: **~2 doc nodes per source byte**. Node interning (static
    /// text, then the Line/boundary singletons) cut real node density to
    /// roughly half the pre-interning level (measured on the anchor corpora:
    /// ~0.25–0.26 nodes/byte mean, p99 ~0.6–1.0, max ~1.2), so 2/byte clears
    /// the densest file outright. It is deliberately NOT
    /// lowered to match: `estimated_children = nodes/2` ⇒ ~1/byte, and the
    /// children population is untouched by interning (shared nodes still
    /// appear once per use in child lists — children/byte p99 ~0.90), so
    /// halving the node hint would drag the children hint below real demand.
    /// The pre-size only ever sets `Vec` capacity — never output — so tuning it
    /// is byte-identical; the win is the fresh-arena / first-file / WASM
    /// reservation, and the multi-file `reset()` reuse high-water is bounded by
    /// actual usage, so it can only drop.
    pub fn with_source_size_hint(source_len: usize) -> Self {
        let estimated_nodes = source_len * 2;
        let estimated_children = estimated_nodes / 2;
        let mut arena = Self {
            nodes: RefCell::new(NodeStore::with_capacity(estimated_nodes)),
            children: RefCell::new(Vec::with_capacity(estimated_children)),
            // Pooled text is rare (~1.4% of Text nodes) but its bytes are not
            // negligible: measured per-file pool demand is p50 ≈ 0.17× source /
            // p90 ≈ 0.57× (MultilineText comment bodies dominate). A `len/8`
            // floor absorbs the growth chain's first ~7 doublings on fresh
            // arenas without inflating the reuse high-water (reset() retains
            // organic capacity, bounded by the largest file's demand).
            text_pool: RefCell::new(String::with_capacity(source_len / 8)),
            pool_scratch: Cell::new(String::new()),
            render_scratch: Cell::new(String::new()),
            top_render_stack: RefCell::new(Vec::new()),
            sub_render_stack: Cell::new(Vec::new()),
            line_suffix_scratch: RefCell::new(SmallVec::new()),
            line_spans_scratch: RefCell::new(Vec::new()),
            line_breaks_scratch: Cell::new(Vec::new()),
            docbuf_pool: RefCell::new(Vec::new()),
            chain_share_store: RefCell::new(ChainShareStore::default()),
            #[cfg(debug_assertions)]
            layout_oracle: RefCell::new(Vec::new()),
            atomized: RefCell::new(Vec::new()),
            run_ends: RefCell::new(FxHashMap::default()),
            static_cache: empty_static_cache(),
            format_gen: Cell::new(1),
            flow_probe: RefCell::new(FlowProbeState::default()),
            flow_probe_broke: Cell::new(false),
            #[cfg(debug_assertions)]
            flow_probe_fresh: Cell::new(false),
            keyed_group_modes: RefCell::new(Vec::new()),
            #[cfg(feature = "_internal_swallow_check")]
            line_comment_ids: RefCell::new(Vec::new()),
            #[cfg(feature = "_internal_comment_check")]
            comment_docs: RefCell::new(Vec::new()),
        };
        seed_prelude(arena.nodes.get_mut());
        arena
    }

    /// Create an arena sized for `source`.
    ///
    /// Equivalent to `with_source_size_hint(source.len())`.
    pub fn for_source(source: &str) -> Self {
        Self::with_source_size_hint(source.len())
    }

    /// The heap bytes the arena's buffers hold — what parking it retains, and what a free
    /// format function's park reads against `store::ONE_SHOT_PARK_CAP_BYTES`
    /// (`doc::arena::with_one_shot_doc_arena`). Every buffer a [`Self::reset`] keeps is
    /// counted, the static cache's fixed box and the pooled doc buffers' spills included; a
    /// `SmallVec` still inline counts nothing, and the chain-share table's hashed tier and
    /// the run-end table count their buckets, a floor on their allocation. `&mut`, so no borrow flag is read.
    pub(crate) fn capacity_bytes(&mut self) -> usize {
        fn bytes<T>(buf: &Vec<T>) -> usize {
            buf.capacity() * size_of::<T>()
        }
        let docbufs = self.docbuf_pool.get_mut();
        let docbuf_spills: usize = docbufs
            .iter()
            .filter(|buf| buf.spilled())
            .map(|buf| buf.capacity() * size_of::<DocId>())
            .sum();
        let line_suffix = self.line_suffix_scratch.get_mut();
        let line_suffix_spill = if line_suffix.spilled() {
            line_suffix.capacity() * size_of::<ArenaCommand>()
        } else {
            0
        };
        bytes(&self.nodes.get_mut().nodes)
            + bytes(&self.nodes.get_mut().cells)
            + bytes(self.children.get_mut())
            + self.text_pool.get_mut().capacity()
            + self.pool_scratch.get_mut().capacity()
            + self.render_scratch.get_mut().capacity()
            + bytes(self.top_render_stack.get_mut())
            + bytes(self.sub_render_stack.get_mut())
            + line_suffix_spill
            + bytes(self.line_spans_scratch.get_mut())
            + bytes(self.line_breaks_scratch.get_mut())
            + bytes(docbufs)
            + docbuf_spills
            + self.chain_share_store.get_mut().capacity_bytes()
            + bytes(self.atomized.get_mut())
            + self.run_ends.get_mut().capacity() * size_of::<(DocId, SuffixWalk)>()
            + bytes(self.keyed_group_modes.get_mut())
            + size_of_val(&*self.static_cache)
    }

    /// Reset the arena for reuse on the next document, retaining capacity.
    ///
    /// Clears every backing store (nodes with their layout cells, children, the text
    /// pool, the atomize marks and the run ends) but keeps each `Vec`'s allocated capacity, so a
    /// driver that formats many files allocates the buffers once and rewinds between
    /// files — the doc-IR analogue of the stores' reuse in the FFI/CLI bindings. Only
    /// the first file (and any that grow past the high-water mark) pays a
    /// (re)allocation; the rest reuse the retained buffers.
    ///
    /// Sound to call only between documents: every `DocId` handed out for the
    /// previous document is invalidated (ids restart at 0), so no `DocId` from a
    /// prior render may be read after a reset. `&mut self` enforces this — no
    /// borrow of the arena's contents can be live across the call.
    ///
    /// The static cache's *width* halves are deliberately NOT cleared:
    /// they key on `'static` string addresses, so they stay valid for the
    /// arena's whole lifetime and the cache warms once across documents. The
    /// interned *node* halves are invalidated in O(1) by bumping `format_gen` —
    /// their `DocId`s point into the node store this method just cleared — and
    /// the prelude is re-seeded at its fixed ids.
    pub fn reset(&mut self) {
        let next = self.format_gen.get().wrapping_add(1);
        if next == 0 {
            // u32 generation wrap (~4.3 B resets in one process): a slot last
            // stamped in the ancient generation with this same value would
            // false-hit and return a dangling id, so hard-clear every node
            // half once per wrap. The width halves stay valid ('static-keyed).
            for slot in self.static_cache.iter() {
                slot.node_gen.set(0);
            }
            self.format_gen.set(1);
        } else {
            self.format_gen.set(next);
        }
        self.nodes.get_mut().clear();
        seed_prelude(self.nodes.get_mut());
        self.children.get_mut().clear();
        self.text_pool.get_mut().clear();
        #[cfg(debug_assertions)]
        self.layout_oracle.get_mut().clear();
        self.atomized.get_mut().clear();
        self.run_ends.get_mut().clear();
        #[cfg(feature = "_internal_swallow_check")]
        self.line_comment_ids.get_mut().clear();
        #[cfg(feature = "_internal_comment_check")]
        self.comment_docs.get_mut().clear();
    }

    //
    // Internal helpers
    //

    /// Allocate a node and return its DocId, with its layout cell computed from the
    /// cells of the children it names.
    ///
    /// `inline(always)` because the cell's kind `match` is resolved per constructor only
    /// where this body is inlined into it: each builder passes a node whose kind it
    /// spells, so the match folds to that kind's arm. Outlined, which plain `#[inline]`
    /// lets LLVM choose, every builder calls one copy that dispatches on the kind at run
    /// time through a jump table.
    #[expect(
        clippy::inline_always,
        reason = "the layout cell's kind match folds per constructor only when inlined"
    )]
    #[inline(always)]
    fn alloc(&self, node: DocNode) -> DocId {
        // the allocation site every builder but `source_span_plain` (which counts its own
        // node) goes through, so the fanout budget bounds every printer's doc
        crate::fanout_probe::node();
        let mut store = self.nodes.borrow_mut();
        let cell = match &node {
            DocNode::Concat(range) | DocNode::Fill(range) => {
                fold_cells(range.resolve(&self.children.borrow()), &store.cells)
            }
            other => node_cell(other, &store.cells),
        };
        let id = store.push(node, cell);
        drop(store);
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(id);
        id
    }

    /// [`Self::alloc`] for a `Concat` or `Fill` whose child ids the caller already holds:
    /// the cell folds over `ids`, with no `children` borrow to read them back. `ids` must
    /// be the ids `node`'s range names (debug builds check the cell against the oracle,
    /// which reads the range). `inline(always)` for the same reason as [`Self::alloc`],
    /// and so a fixed-length `ids` (`concat_pair`'s two) folds unrolled.
    #[expect(
        clippy::inline_always,
        reason = "folds a fixed-length `ids` unrolled at its few outlined callers"
    )]
    #[inline(always)]
    fn alloc_ranged(&self, node: DocNode, ids: &[DocId]) -> DocId {
        crate::fanout_probe::node();
        let mut store = self.nodes.borrow_mut();
        let cell = fold_cells(ids, &store.cells);
        let id = store.push(node, cell);
        drop(store);
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(id);
        id
    }

    /// Append `s` to the arena text pool and return its span.
    #[inline]
    fn pool_push(&self, s: &str) -> PoolSpan {
        let mut pool = self.text_pool.borrow_mut();
        let start = pool.len() as u32;
        pool.push_str(s);
        PoolSpan {
            start,
            len: s.len() as u32,
        }
    }

    /// Allocate a child range from a slice of DocIds.
    ///
    /// ⚠️ **The append is deliberately NOT `specialize_short_len!`-specialized
    /// here, and the reason is a caller, not a length distribution.** A census
    /// says a child range holds exactly two ids in 65% of calls, which reads as
    /// a case for a `[2]` arm or a `[2, 3]` one. It does not bear on this
    /// `match`: [`Self::concat`] routes every two-child range to
    /// [`Self::concat_pair`], which calls this function with the **literal**
    /// `&[a, b]`, so at the site that owns the 65% the length is a compile-time
    /// constant and the arm folds away whether or not it is written. What is left
    /// matching at run time is
    /// [`Self::concat_other`] — reached only with **zero or three-plus**
    /// children, so a `2` arm there can never fire — plus [`Self::fill`],
    /// `conditional_group`'s expanded states and the line-removal rebuild.
    /// With `concat` split, the population a ladder would serve never reaches it.
    ///
    /// Measured with a `[2, 3]` ladder here against none, four builds a side
    /// sampling **code layout**
    /// (see `specialize_short_len!`'s ladder note for why that and not a hash
    /// constant): dropping `3` is `instructions:u` **−0.25…−0.31%** on four real
    /// corpora, dropping both is **−0.43…−0.52%**, each against a parse+bind
    /// null control at −0.001% and a within-group spread of 0.000–0.003%. On
    /// `cycles:u` the ladder never paid: every rung reads neutral-to-favourable
    /// on removal (−0.01…−0.53%, four corpora, against a same-source null of
    /// +0.17%), and wall agrees at −0.29%. So the arms were not buying the
    /// memory behaviour they were credited with. `.text` **−5,648 B**; the
    /// `format` WASM bundle moves the other way by **+143 B**, and `parse` is
    /// byte-identical, as it must be — it links no doc builder.
    #[inline]
    fn alloc_children(&self, ids: &[DocId]) -> ChildRange {
        if ids.is_empty() {
            return ChildRange::EMPTY;
        }
        let mut children = self.children.borrow_mut();
        let start = children.len() as u32;
        let len = ids.len() as u32;
        children.extend_from_slice(ids);
        ChildRange { start, len }
    }
}

impl Default for DocArena {
    fn default() -> Self {
        Self::new()
    }
}
