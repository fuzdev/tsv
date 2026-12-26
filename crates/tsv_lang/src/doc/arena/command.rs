//! The render command stack: `RenderIndent`, `ArenaCommand`, and the buffers the renderer reuses.

use super::DocId;
use crate::doc::types::Mode;
use smallvec::SmallVec;

/// The render-time indentation state of a command — Prettier's `Indent`
/// (`document/printer/indent.js`) specialized to tsv's usage.
///
/// Under `useTabs`, a whole indent level is a tab, while a sub-tab `align(n)`
/// offset is `n` literal spaces — so alignment stays tab-width independent (a
/// closing delimiter sits under its opener at *any* tab width). The one subtlety
/// Prettier's `generateIndent` encodes: an `align(n)` that has a further
/// [`Indent`](super::DocNode::Indent) stacked on top of it rounds up to a whole tab
/// (its spaces are discarded, one tab takes their place); only a *trailing*
/// align run — the state at a line that ends the aligned region, i.e. a closing
/// delimiter — renders as literal spaces. `pending_aligns` tracks that pending
/// run so the round-up is exact.
///
/// The three counts are packed into **one `u32`, using 31 of its bits** — 12 for
/// the tab depth, 7 for the pending-align count, 12 for the align columns — and
/// every update saturates at its field's width rather than wrapping, so the cap
/// fails safe exactly as the previous all-`u16` spelling did. The caps
/// (4095 / 127 / 4095) sit orders of magnitude above anything a document can
/// reach: the print width is 100 columns and the recursion-depth guard caps
/// nesting far below 4095.
///
/// The packing is what holds [`ArenaCommand`] at **8 bytes**, and that size is
/// the point. `Mode` is one bit and `DocId` is a `u32`, so a 6-byte indent plus
/// a mode byte padded out to a 12-byte command — a third of it alignment, and
/// most of the rest counts that never leave two digits. With the three counts in
/// a `u32` the spare 32nd bit takes the mode and a command is exactly two words,
/// so the render loop's command stack writes ONE 8-byte store per push instead
/// of four stores and a shift, reads ONE load per pop instead of four loads and
/// two stack spills, and scales its index in the addressing mode instead of a
/// `lea ×3`. `instructions:u` **−2.377 / −2.519 / −2.418 / −2.313%** on fuz_app /
/// gro / zzz / fuz_ui, **−2.215%** on pure `.svelte`, **−1.111%** on pure `.css`
/// and **−2.336%** at the product entry point (`tsv format --check --jobs 1`);
/// per-side spread ≤0.022%, min ≈ mean ≈ max throughout, against a
/// `profile --bind` structural control (parse + lower/bind, no doc arena) of
/// **−0.004%**. On the twelve-binary layout group with three pooled replicates:
/// cycles **−1.038%** and wall **−0.987%** against a second-draw null of
/// **+0.104% / +0.183%**. `.text` **−1,968 B**.
///
/// ⚠️ The cycles win is under half the instruction win, which is the shape to
/// expect from a **density** lever and the mirror image of the niche peel above
/// it: what comes off here is retired stores and loads that were mostly L1 hits,
/// not a dependency chain. Grade a density change on `instructions:u` — its
/// cycles number follows, at its own rate.
///
/// The representation is fully encapsulated — the render emitter reads it through
/// [`tabs`](RenderIndent::tabs) / [`trailing_align_spaces`](RenderIndent::trailing_align_spaces)
/// / [`column`](RenderIndent::column), never the raw bits.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderIndent(u32);

/// Width of [`RenderIndent`]'s committed-tab-depth field, in bits.
const INDENT_TABS_BITS: u32 = 12;
/// Width of [`RenderIndent`]'s pending-align-count field, in bits.
const INDENT_ALIGNS_BITS: u32 = 7;
/// Width of [`RenderIndent`]'s align-columns field, in bits.
const INDENT_SPACES_BITS: u32 = 12;
// The shifts and saturation caps the three widths above imply.
const INDENT_TABS_MAX: u32 = (1 << INDENT_TABS_BITS) - 1;
const INDENT_ALIGNS_SHIFT: u32 = INDENT_TABS_BITS;
const INDENT_ALIGNS_MAX: u32 = (1 << INDENT_ALIGNS_BITS) - 1;
const INDENT_SPACES_SHIFT: u32 = INDENT_TABS_BITS + INDENT_ALIGNS_BITS;
const INDENT_SPACES_MAX: u32 = (1 << INDENT_SPACES_BITS) - 1;

// The three fields must leave the top bit free: [`ArenaCommand`] stores its
// `Mode` there, which is what makes the command 8 bytes rather than 12.
const _: () = assert!(INDENT_TABS_BITS + INDENT_ALIGNS_BITS + INDENT_SPACES_BITS == 31);

impl std::fmt::Debug for RenderIndent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RenderIndent")
            .field("tabs", &self.raw_tabs())
            .field("pending_aligns", &self.raw_pending_aligns())
            .field("align_spaces", &self.raw_align_spaces())
            .finish()
    }
}

impl RenderIndent {
    /// The committed tab depth, unwidened.
    #[inline]
    fn raw_tabs(self) -> u32 {
        self.0 & INDENT_TABS_MAX
    }

    /// The pending-align count, unwidened.
    #[inline]
    fn raw_pending_aligns(self) -> u32 {
        (self.0 >> INDENT_ALIGNS_SHIFT) & INDENT_ALIGNS_MAX
    }

    /// The trailing align run's column sum, unwidened.
    #[inline]
    fn raw_align_spaces(self) -> u32 {
        (self.0 >> INDENT_SPACES_SHIFT) & INDENT_SPACES_MAX
    }

    /// Pack three already-capped field values into the bit layout.
    #[inline]
    fn pack(tabs: u32, pending_aligns: u32, align_spaces: u32) -> Self {
        debug_assert!(tabs <= INDENT_TABS_MAX);
        debug_assert!(pending_aligns <= INDENT_ALIGNS_MAX);
        debug_assert!(align_spaces <= INDENT_SPACES_MAX);
        Self(tabs | (pending_aligns << INDENT_ALIGNS_SHIFT) | (align_spaces << INDENT_SPACES_SHIFT))
    }

    /// A pure whole-tab indent at `level`, with no pending sub-tab alignment.
    #[inline]
    pub fn level(level: usize) -> Self {
        Self::pack(level.min(INDENT_TABS_MAX as usize) as u32, 0, 0)
    }

    /// Push one indent level (Prettier's `makeIndent`). Any pending align run is
    /// flushed to whole tabs first — one tab per `align` in the run, its spaces
    /// discarded — then this level adds its own tab.
    #[inline]
    pub(in crate::doc) fn indented(self) -> Self {
        Self::pack(
            (self.raw_tabs() + self.raw_pending_aligns() + 1).min(INDENT_TABS_MAX),
            0,
            0,
        )
    }

    /// Pop one indent level, purely on whole tabs.
    ///
    /// tsv never dedents across a pending align run, so `pending_aligns` is
    /// always 0 here and the debug assert is a tripwire, not a live branch. This
    /// is **structural, not incidental**: [`Align`](DocNode::Align) offsets are
    /// emitted only by the TS union/intersection member printers, [`Dedent`]
    /// nodes only by the Svelte element printers, the CSS value fills and a TS
    /// clause's tail comment (never in a type), and embedded TS renders under a
    /// fresh command context — so the two node kinds never share a render stack.
    /// (A Prettier-faithful dedent would be `queue.slice(0, -1)`; while the
    /// invariant holds, popping a whole tab is exactly that.)
    ///
    /// [`Dedent`]: DocNode::Dedent
    #[inline]
    pub(in crate::doc) fn dedented(self) -> Self {
        debug_assert_eq!(
            self.raw_pending_aligns(),
            0,
            "dedent across a sub-tab align run is unsupported"
        );
        Self::pack(
            self.raw_tabs().saturating_sub(1),
            self.raw_pending_aligns(),
            self.raw_align_spaces(),
        )
    }

    /// Add a sub-tab `align(n)` offset (Prettier's numeric `makeAlign`): extend
    /// the trailing align run by `n` columns of spaces.
    #[inline]
    pub(in crate::doc) fn aligned(self, n: u32) -> Self {
        // The count increments from a value the layout already caps, so a plain
        // `+ 1` cannot overflow; `n` is caller-supplied and unbounded, so the
        // column sum needs `saturating_add` BEFORE the cap or it would wrap past
        // it. The asymmetry is load-bearing — do not unify the two spellings.
        Self::pack(
            self.raw_tabs(),
            (self.raw_pending_aligns() + 1).min(INDENT_ALIGNS_MAX),
            self.raw_align_spaces()
                .saturating_add(n)
                .min(INDENT_SPACES_MAX),
        )
    }

    /// Set an absolute whole-tab level (Prettier's `align` root reset — tsv's
    /// [`AlignRoot`](DocNode::AlignRoot) node, used only as level 0 in template
    /// literals), clearing any pending align run.
    #[inline]
    pub(in crate::doc) fn reset_to_level(self, level: usize) -> Self {
        Self::level(level)
    }

    /// Committed whole indent levels (each one tab wide).
    #[inline]
    pub fn tabs(self) -> usize {
        self.raw_tabs() as usize
    }

    /// Visual column at the start of a line at this indent (tabs at `tab_width`
    /// columns each, plus the trailing align spaces).
    #[inline]
    pub fn column(self, tab_width: usize) -> usize {
        self.raw_tabs() as usize * tab_width + self.raw_align_spaces() as usize
    }

    /// The trailing sub-tab alignment, in literal spaces (written after the
    /// whole tabs by the render indentation emitter).
    #[inline]
    pub(crate) fn trailing_align_spaces(self) -> usize {
        self.raw_align_spaces() as usize
    }
}

/// A command in the printer's command stack.
///
/// Holds a `DocId` index, making it `Copy` with no lifetime parameter.
///
/// **Two words, and deliberately so.** The indent's three counts occupy 31 bits
/// of [`RenderIndent`] (see its doc), leaving the 32nd for the one bit a [`Mode`]
/// carries — so a command is `{u32, u32}` and the hot stack moves it with a
/// single load or store. The mode and indent are read back through
/// [`mode`](Self::mode) and [`indent`](Self::indent); only `doc`, which every
/// dispatch reads first, stays a plain field.
#[derive(Clone, Copy)]
pub struct ArenaCommand {
    /// [`RenderIndent`]'s 31 packed bits, with `Mode::Break` in bit 31.
    indent_mode: u32,
    pub doc: DocId,
}

/// Bit 31 of [`ArenaCommand::indent_mode`]: set for [`Mode::Break`].
const COMMAND_MODE_BREAK: u32 = 1 << 31;

// The hot [`CmdStack`] is pushed and popped around once per rendered doc node —
// millions of times per corpus — so the per-command size is the render loop's
// memory traffic, one load and one store each. Eight bytes is a single aligned
// word: widen it and every push, pop and look-ahead read costs two. All fields
// are fixed-width (no pointers), so the size is target-independent, and the
// packed [`RenderIndent`] plus the mode bit holds to 8 on native and wasm32.
#[cfg(test)]
const _: () = assert!(size_of::<ArenaCommand>() == 8);

// `indent_mode` is printed as the two logical values it packs, so the derived
// lint's "field is unused" is exactly wrong here: nothing about the value is hidden.
#[expect(clippy::missing_fields_in_debug)]
impl std::fmt::Debug for ArenaCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArenaCommand")
            .field("indent", &self.indent())
            .field("mode", &self.mode())
            .field("doc", &self.doc)
            .finish()
    }
}

impl ArenaCommand {
    /// Assemble a command from its three logical parts.
    #[inline]
    pub fn new(indent: RenderIndent, mode: Mode, doc: DocId) -> Self {
        Self {
            indent_mode: indent.0 | Self::mode_bit(mode),
            doc,
        }
    }

    /// The mode's packed bit.
    #[inline]
    fn mode_bit(mode: Mode) -> u32 {
        match mode {
            Mode::Flat => 0,
            Mode::Break => COMMAND_MODE_BREAK,
        }
    }

    /// This command's render indentation state.
    #[inline]
    pub fn indent(&self) -> RenderIndent {
        RenderIndent(self.indent_mode & !COMMAND_MODE_BREAK)
    }

    /// This command's layout mode.
    #[inline]
    pub fn mode(&self) -> Mode {
        if self.indent_mode & COMMAND_MODE_BREAK == 0 {
            Mode::Flat
        } else {
            Mode::Break
        }
    }

    /// Create a command with the same context but a different doc.
    #[inline]
    pub fn with_doc(&self, doc: DocId) -> Self {
        Self { doc, ..*self }
    }

    /// Replace the indent, keeping the mode.
    #[inline]
    fn with_indent(self, indent: RenderIndent, doc: DocId) -> Self {
        Self {
            indent_mode: indent.0 | (self.indent_mode & COMMAND_MODE_BREAK),
            doc,
        }
    }

    /// Create a command with one more indent level.
    #[inline]
    pub fn indented(&self, doc: DocId) -> Self {
        self.with_indent(self.indent().indented(), doc)
    }

    /// Create a command with one fewer indent level.
    #[inline]
    pub fn dedented(&self, doc: DocId) -> Self {
        self.with_indent(self.indent().dedented(), doc)
    }

    /// Create a command with an added sub-tab `align(n)` offset.
    #[inline]
    pub fn aligned(&self, n: u32, doc: DocId) -> Self {
        self.with_indent(self.indent().aligned(n), doc)
    }

    /// Create a command with the indent reset to an absolute whole-tab level
    /// (Prettier's align root reset), clearing any sub-tab alignment. Mirrors
    /// [`RenderIndent::reset_to_level`].
    #[inline]
    pub fn reset_to_level(&self, level: usize, doc: DocId) -> Self {
        self.with_indent(self.indent().reset_to_level(level), doc)
    }

    /// Create a command with a specific mode.
    #[inline]
    pub fn with_mode(&self, mode: Mode, doc: DocId) -> Self {
        Self {
            indent_mode: (self.indent_mode & !COMMAND_MODE_BREAK) | Self::mode_bit(mode),
            doc,
        }
    }
}

/// Render work-list — a plain `Vec`, and the parked-allocation policy that is
/// what makes a plain `Vec` affordable.
///
/// ⭐ **A `SmallVec` here cost ~1% of a format run.** Its inline-or-spilled union
/// is re-selected on every `push` and every `pop` — a capacity load, a spill
/// test, a second data-pointer source — and this stack is pushed and popped
/// around once per rendered doc node, millions of times per corpus. The
/// top-level stack is always spilled after warmup, so that test never once
/// answered "inline" there. Dropping to a `Vec` measured `instructions:u`
/// **−0.917 / −0.973 / −0.980 / −1.041%** on four app corpora, **−0.925%** on
/// pure Svelte, **−0.598%** on pure CSS and **−0.955%** at the product entry
/// point.
///
/// What the `SmallVec` bought was the *sub*-renders: the renderers run many
/// times per file (CSS per declaration/value, Svelte per template expression),
/// each from empty, and the inline capacity kept those off the heap. A `Vec`
/// grown from nothing at each of them hands most of the win straight back — a
/// fuz_ui pass reads **−0.078%** unparked against **−0.917%** parked — so every
/// render takes a warm allocation instead of building one: the top-level render
/// borrows [`DocArena::borrow_top_render_stack`](super::DocArena::borrow_top_render_stack), and the nested renders
/// take [`DocArena::take_sub_render_stack`](super::DocArena::take_sub_render_stack).
///
/// The fits walk's own `SmallVec<[(DocId, Mode); 16]>` is deliberately NOT the
/// same call: it is spun up per *call* rather than per node, never spills, and
/// parking it the same way measured **+0.12 / +0.27%**.
pub(in crate::doc) type CmdStack = Vec<ArenaCommand>;

/// Inline-backed pending `line_suffix` buffer. Line suffixes are sparse — a flush
/// carries one in the overwhelming majority of cases, and two where a construct's
/// deferred comment meets a statement trailer (the run
/// `doc::arena_render::flush_line_suffix` must separate) — so `N = 4` is generous
/// headroom at a 64-byte inline footprint, keeping even the rare suffix push off the heap.
pub(in crate::doc) type LineSuffixBuf = SmallVec<[ArenaCommand; 4]>;

#[cfg(test)]
mod render_indent_tests {
    //! Equivalence test for [`RenderIndent`] — its incremental `(tabs,
    //! pending_aligns, align_spaces)` state must reproduce Prettier's queue-based
    //! `generateIndent` (`document/printer/indent.js`) under `useTabs` exactly.
    //!
    //! **No corpus can grade this.** A sub-tab alignment only changes the output
    //! at a trailing closing delimiter, and there only the tab-vs-space
    //! *representation* (equal visual width at `tabWidth = 2`), so an arithmetic
    //! slip in the round-up or the space count leaves every formatted file
    //! byte-identical and sails through the fixtures and any size of diff. This
    //! reference — Prettier's algorithm spelled out from scratch — is the only
    //! gate with power over the fact. Corruption-verify any change to
    //! [`RenderIndent`]'s ops by breaking one and watching an assertion fail.
    use super::RenderIndent;
    use crate::config::TAB_WIDTH;

    #[derive(Clone, Copy, Debug)]
    enum Op {
        /// Prettier's `makeIndent` (queue `INDENT`).
        Indent,
        /// Prettier's numeric `makeAlign` (queue `WIDTH { width: n }`).
        Align(u32),
    }

    /// Prettier's `generateIndent` for a queue of INDENT/WIDTH commands, in
    /// `useTabs` mode — spelled out independently of [`RenderIndent`]. Returns
    /// the whitespace `value` and its column `length`.
    fn reference(queue: &[Op]) -> (String, usize) {
        let mut value = String::new();
        let mut length = 0usize;
        let mut last_tabs = 0usize;
        let mut last_spaces = 0usize;
        for op in queue {
            match *op {
                Op::Indent => {
                    // flush() -> flushTabs() (useTabs), then addTabs(1).
                    if last_tabs > 0 {
                        for _ in 0..last_tabs {
                            value.push('\t');
                        }
                        length += TAB_WIDTH * last_tabs;
                    }
                    last_tabs = 0;
                    last_spaces = 0;
                    value.push('\t');
                    length += TAB_WIDTH;
                }
                Op::Align(n) => {
                    last_tabs += 1;
                    last_spaces += n as usize;
                }
            }
        }
        // Final flushSpaces(): emit lastSpaces, discard lastTabs.
        for _ in 0..last_spaces {
            value.push(' ');
        }
        length += last_spaces;
        (value, length)
    }

    fn apply(queue: &[Op]) -> RenderIndent {
        let mut indent = RenderIndent::default();
        for op in queue {
            indent = match *op {
                Op::Indent => indent.indented(),
                Op::Align(n) => indent.aligned(n),
            };
        }
        indent
    }

    fn whitespace(indent: RenderIndent) -> String {
        let mut s = String::new();
        for _ in 0..indent.tabs() {
            s.push('\t');
        }
        for _ in 0..indent.trailing_align_spaces() {
            s.push(' ');
        }
        s
    }

    fn assert_agrees(queue: &[Op]) {
        let (value, length) = reference(queue);
        let indent = apply(queue);
        assert_eq!(
            whitespace(indent),
            value,
            "RenderIndent whitespace disagrees with generateIndent on {queue:?}"
        );
        assert_eq!(
            indent.column(TAB_WIDTH),
            length,
            "RenderIndent column disagrees with generateIndent length on {queue:?}"
        );
    }

    /// Exhaustively grade every op sequence of length 0..=5 over
    /// {Indent, align(1), align(2)} — 3^0 + … + 3^5 = 364 sequences. Covers the
    /// two behaviors that matter: a trailing align run renders as literal spaces
    /// (closing delimiter), and an align run flushed by a following indent rounds
    /// up to whole tabs (content line).
    #[test]
    fn render_indent_matches_prettier_generate_indent() {
        const OPS: [Op; 3] = [Op::Indent, Op::Align(1), Op::Align(2)];
        let mut queue: Vec<Op> = Vec::new();
        fn recurse(queue: &mut Vec<Op>, depth: usize, ops: &[Op], f: &dyn Fn(&[Op])) {
            f(queue);
            if depth == 0 {
                return;
            }
            for &op in ops {
                queue.push(op);
                recurse(queue, depth - 1, ops, f);
                queue.pop();
            }
        }
        recurse(&mut queue, 5, &OPS, &assert_agrees);
    }

    /// The union-member closing-delimiter case, concretely: `level(1)` then a
    /// trailing `align(2)` renders as `1 tab + 2 spaces` (the fix — Prettier's
    /// output), never `2 tabs`.
    #[test]
    fn trailing_align_is_literal_spaces() {
        let indent = RenderIndent::level(1).aligned(2);
        assert_eq!(whitespace(indent), "\t  ");
        assert_eq!(indent.column(TAB_WIDTH), TAB_WIDTH + 2);
    }

    /// An align followed by an indent rounds up to a whole tab (content line),
    /// so member bodies stay byte-identical to the pre-fix whole-tab output.
    #[test]
    fn align_then_indent_rounds_up_to_tab() {
        let indent = RenderIndent::level(1).aligned(2).indented();
        assert_eq!(whitespace(indent), "\t\t\t");
        assert_eq!(indent.column(TAB_WIDTH), 3 * TAB_WIDTH);
    }

    /// Grade `indented()` / `dedented()` on pure whole-tab queues against
    /// Prettier's queue model: a dedent is `queue.slice(0, -1)`, which on a
    /// pure-INDENT queue is exactly popping one tab (saturating at 0, since
    /// slicing an empty queue leaves it empty). Exhaustive over every
    /// {Indent, Dedent} sequence of length 0..=6 — no align, so tsv's
    /// dedent-never-crosses-an-align-run invariant is respected.
    #[test]
    fn dedent_pops_one_tab_like_prettier_queue_slice() {
        #[derive(Clone, Copy, Debug)]
        enum TabOp {
            Indent,
            Dedent,
        }
        // Prettier queue depth: Indent pushes, Dedent slices off the last.
        fn ref_depth(ops: &[TabOp]) -> usize {
            let mut depth = 0usize;
            for op in ops {
                match op {
                    TabOp::Indent => depth += 1,
                    TabOp::Dedent => depth = depth.saturating_sub(1),
                }
            }
            depth
        }
        fn apply_tabs(ops: &[TabOp]) -> RenderIndent {
            let mut indent = RenderIndent::default();
            for op in ops {
                indent = match op {
                    TabOp::Indent => indent.indented(),
                    TabOp::Dedent => indent.dedented(),
                };
            }
            indent
        }
        fn recurse(queue: &mut Vec<TabOp>, depth: usize, f: &dyn Fn(&[TabOp])) {
            f(queue);
            if depth == 0 {
                return;
            }
            for op in [TabOp::Indent, TabOp::Dedent] {
                queue.push(op);
                recurse(queue, depth - 1, f);
                queue.pop();
            }
        }
        let mut queue: Vec<TabOp> = Vec::new();
        recurse(&mut queue, 6, &|ops| {
            let indent = apply_tabs(ops);
            let depth = ref_depth(ops);
            assert_eq!(
                indent.tabs(),
                depth,
                "dedent tab depth disagrees on {ops:?}"
            );
            assert_eq!(indent.column(TAB_WIDTH), depth * TAB_WIDTH);
            assert_eq!(indent.trailing_align_spaces(), 0);
        });
    }

    /// `reset_to_level` (the `AlignRoot` node / template-literal root reset)
    /// clears any pending align run and sets an absolute whole-tab level —
    /// Prettier's root reset emptying the indent queue.
    #[test]
    fn reset_to_level_clears_pending_align_run() {
        // A pending trailing align run, then reset to root (level 0) → empty.
        let indent = RenderIndent::level(3)
            .aligned(2)
            .aligned(1)
            .reset_to_level(0);
        assert_eq!(indent, RenderIndent::default());
        assert_eq!(whitespace(indent), "");
        assert_eq!(indent.column(TAB_WIDTH), 0);
        // Reset to a nonzero absolute level is pure tabs; the run is discarded.
        let indent = RenderIndent::level(1).aligned(2).reset_to_level(2);
        assert_eq!(whitespace(indent), "\t\t");
        assert_eq!(indent.trailing_align_spaces(), 0);
        assert_eq!(indent.column(TAB_WIDTH), 2 * TAB_WIDTH);
    }
}
