// Svelte printer - converts internal AST back to formatted source code
//
// ## Architecture
//
// This module is organized by concern to support future expansion:
//
// - **mod.rs** (this file): Core Printer struct and shared comment/section vocabulary
// - **head.rs**: Braced-head content and layout (`HeadExpr`, `HeadLayout`, the value-trailing seam,
//   the fused head-value arm)
// - **root.rs**: The format entry points, the root driver (lifted-run and tail-respell rewrites)
//   and root-fragment printing
// - **section_order.rs**: The order the root's sections and its template print in
// - **root_comments.rs**: Format-ignore directive tests, section freeze verdicts, the
//   ignore-range pairing, and hoisted-comment classification and printing
// - **nodes/**: Node-specific printing (elements, expressions, control flow, etc.)
// - **text.rs**: Text-analysis predicates (leading/trailing whitespace, blank lines)
// - **script_style.rs**: Script and style section printing
// - **attributes.rs**: HTML attribute and directive printing
// - **classification/**: HTML element classification adapters
//
// ## Design Principles
//
// 1. **Match Prettier**: Output matches prettier-plugin-svelte for compatibility
// 2. **Preserve Semantics**: Never change HTML whitespace rendering semantics
// 3. **Source Layout**: Preserve authorial intent via inline run grouping
// 4. **Modularity**: Each module has single responsibility for future maintainability

mod attributes;
mod classification;
mod frozen_body;
#[cfg(test)]
mod fused_spans_tests;
mod head;
mod helpers;
mod lifted_runs;
mod node_slice;
mod nodes;
mod root;
mod root_comments;
mod script_style;
mod section_order;
mod text;

pub(in crate::printer) use head::{HeadExpr, HeadLayout};
pub(crate) use root::{format_svelte, format_svelte_folded_in, format_svelte_in};

use crate::ast::{self, FragmentNode, SvelteView};
use node_slice::NodeSliceAddr;
use smallvec::SmallVec;
use std::cell::{Cell, OnceCell, RefCell};
use std::fmt::Write as _;
use std::ops::{Index, IndexMut};
use tsv_css::ast::CssView;
use tsv_lang::FxHashSet;
use tsv_lang::doc::arena::{DocArena, DocId};
use tsv_lang::printing::LineBreaks;
use tsv_lang::{
    Comment, CommentFreeWindow, EmbedContext, INDENT, OutputBuffer, Span, TAB_WIDTH,
    comments_in_source_from, comments_on_page_from, comments_to_emit_from,
    has_comments_on_page_from, has_comments_to_emit_from, is_format_ignore_range_end,
    is_format_ignore_range_start,
};
use tsv_ts::ast::AstView;
use tsv_ts::ast::{Expression, ExpressionKind};

/// A buffered run of comments from one gap — collected rather than iterated because the
/// callers ask two questions of it (how does each one lay out? and how did the run end?).
/// Mirrors `tsv_ts`'s `CommentVec`, which this crate can't see (`pub(crate)` there).
pub(in crate::printer) type CommentRun<'a> = SmallVec<[&'a Comment; 8]>;

/// A root section the printer lifts out of the fragment and prints at its canonical position.
/// A fragment comment travels with the nearest one that follows it in source order
/// ([`Printer::classify_fragment_comment`]), or stays in the template (`None` there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HoistedSection {
    Options,
    ModuleScript,
    InstanceScript,
    Style,
}

impl HoistedSection {
    /// The hoisted sections in canonical print order. **The single enumeration of what
    /// hoists**: [`root_sections`] maps over it, [`Self::slot`] indexes into it (the agreement
    /// is asserted at compile time below), and [`HoistedComments`] is laid out by it — so the
    /// comment-classification table ([`Printer::classify_fragment_comment`]) and the
    /// range-slice cuts ([`Printer::build_ignore_range_doc`], via `print_root`'s
    /// `hoisted`) read one list, and a section kind cannot join one and silently miss the
    /// other (a kind the cut missed would re-open the duplicate-section emit for exactly that
    /// kind).
    const ALL: [Self; 4] = [
        Self::Options,
        Self::ModuleScript,
        Self::InstanceScript,
        Self::Style,
    ];

    /// This section's index into [`Self::ALL`].
    const fn slot(self) -> usize {
        match self {
            Self::Options => 0,
            Self::ModuleScript => 1,
            Self::InstanceScript => 2,
            Self::Style => 3,
        }
    }

    /// The section's span in `root`, `None` when the component has no such section.
    fn span_in(self, root: &ast::Root) -> Option<Span> {
        match self {
            Self::Options => root.options.as_ref().map(|s| s.span),
            Self::ModuleScript => root.module.as_ref().map(|s| s.span),
            Self::InstanceScript => root.instance.as_ref().map(|s| s.span),
            Self::Style => root.css.as_ref().map(|s| s.span),
        }
    }
}

// `slot` and `ALL` are two spellings of one order; a drift between them is a compile error,
// not a debug-build assertion some fixture has to reach.
const _: () = {
    let mut k = 0;
    while k < HoistedSection::ALL.len() {
        assert!(
            HoistedSection::ALL[k].slot() == k,
            "`HoistedSection::slot` disagrees with `ALL`"
        );
        k += 1;
    }
};

/// The fragment comments one hoisted section prints: the run written directly ABOVE it
/// (`leading`, printed before the section in source order) and the region-end marker written
/// directly BELOW it (`trail`, printed after — [`Printer::region_end_trails`]).
#[derive(Default)]
struct SectionComments {
    leading: Vec<usize>,
    trail: Option<usize>,
}

/// [`SectionComments`] per hoisted section, indexed by the [`HoistedSection`] itself
/// ([`HoistedSection::ALL`] order).
#[derive(Default)]
struct HoistedComments([SectionComments; 4]);

impl Index<HoistedSection> for HoistedComments {
    type Output = SectionComments;

    fn index(&self, section: HoistedSection) -> &SectionComments {
        &self.0[section.slot()]
    }
}

impl IndexMut<HoistedSection> for HoistedComments {
    fn index_mut(&mut self, section: HoistedSection) -> &mut SectionComments {
        &mut self.0[section.slot()]
    }
}

impl HoistedComments {
    /// Whether no section carries a comment — true for every document whose root fragment
    /// holds no comment, among others.
    fn is_empty(&self) -> bool {
        self.0
            .iter()
            .all(|section| section.leading.is_empty() && section.trail.is_none())
    }

    /// Which of the root fragment's `len` nodes travel with a hoisted section — a leading run
    /// or a region-end trail — indexed like the nodes.
    fn travelling(&self, len: usize) -> Vec<bool> {
        let mut travels = vec![false; len];
        for section in &self.0 {
            for &i in section.leading.iter().chain(&section.trail) {
                travels[i] = true;
            }
        }
        travels
    }
}

/// Append `ch` spelled as an uppercase-hex character reference (`&#xA0;`) — the one spelling
/// every respell the format path makes uses: a character the next parse would otherwise trim
/// from the document's end ([`Printer::template_tail_respell`], `Printer::lifted_runs_source`),
/// and the first character after a glued seam that would otherwise complete a reference the
/// text before it left open (`lifted_runs::glued_seam_respell`, written by the lifted-run
/// rewrite and by [`Printer::build_ignore_range_doc`]).
fn push_char_reference(out: &mut String, ch: char) {
    let _ = write!(out, "&#x{:X};", u32::from(ch));
}

/// Whether each hoisted section is frozen by a format-ignore directive
/// ([`Printer::section_is_frozen`]), in [`HoistedSection::ALL`] order. `<svelte:options>` is
/// never frozen.
type FrozenSections = [bool; 4];

/// What the component's root prints, one part after another: its hoisted sections and its
/// template.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RootPart {
    Section(HoistedSection),
    /// The fragment, every hoisted section taken out of it.
    Template,
}

/// The order the root's parts print in ([`section_order`]).
#[derive(Clone, Copy, PartialEq, Eq)]
struct PrintOrder([RootPart; 5]);

impl PrintOrder {
    /// The canonical order: [`HoistedSection::ALL`], the template ahead of the `<style>`.
    const CANONICAL: Self = Self([
        RootPart::Section(HoistedSection::Options),
        RootPart::Section(HoistedSection::ModuleScript),
        RootPart::Section(HoistedSection::InstanceScript),
        RootPart::Template,
        RootPart::Section(HoistedSection::Style),
    ]);

    /// The canonical order with `part` moved up to right below `<svelte:options>`, which
    /// prints first in every order.
    fn led_by(part: RootPart) -> Self {
        let mut order = Self::CANONICAL.0;
        if let Some(at) = order.iter().position(|&p| p == part)
            && at > 0
        {
            order[1..=at].rotate_right(1);
        }
        Self(order)
    }

    /// The parts printed above the template and the parts printed below it.
    fn around_template(&self) -> (&[RootPart], &[RootPart]) {
        let at = self
            .0
            .iter()
            .position(|&part| part == RootPart::Template)
            .unwrap_or(self.0.len());
        (&self.0[..at], self.0.get(at + 1..).unwrap_or(&[]))
    }

    /// The section `root` prints right below its template, `None` where the template ends the
    /// document.
    fn below_template(self, root: &ast::Root) -> Option<HoistedSection> {
        self.around_template()
            .1
            .iter()
            .find_map(|&part| match part {
                RootPart::Section(section) => section.span_in(root).map(|_| section),
                RootPart::Template => None,
            })
    }
}

/// The four root sections in canonical print order ([`HoistedSection::ALL`]), each with its
/// span when the component has it.
fn root_sections(root: &ast::Root) -> [(Option<Span>, HoistedSection); 4] {
    HoistedSection::ALL.map(|section| (section.span_in(root), section))
}

/// The root fragment's `format-ignore` ranges, paired once per document
/// ([`Printer::ignore_ranges`]) — the one pairing the freeze
/// ([`Printer::print_root_fragment`]), the lifted-run rewrite, the comment classification and
/// the region-end trail all read, so they cannot drift on which nodes a range holds.
///
/// A `…-start` opens a range when none is open, and the first `…-end` after it closes it: a
/// start inside an open range is part of the frozen slice, an end with no range open is an
/// ordinary comment, and a start no end follows (an unclosed one) freezes nothing — tsv
/// prints it as an ordinary comment rather than letting it pin everything after it. One
/// forward pass; every read is a lookup, where scanning from each start for its end is
/// quadratic in a template of unclosed starts.
struct IgnoreRanges {
    /// Each node's range marker ([`range_marker`]), `None` for every other node.
    markers: Vec<Option<RangeMarker>>,
    /// Each range as its (start marker, end marker) fragment indices, in source order.
    pairs: SmallVec<[(usize, usize); 2]>,
    /// The address of the fragment's nodes — which fragment this pairs, so a read against
    /// another fails a debug assertion rather than answering for the wrong nodes.
    nodes_addr: NodeSliceAddr,
}

impl IgnoreRanges {
    fn new(view: SvelteView<'_>, nodes: &[FragmentNode], source: &str) -> Self {
        let markers: Vec<Option<RangeMarker>> = nodes
            .iter()
            .map(|n| match n {
                FragmentNode::Comment(c) => range_marker(c, source),
                _ => None,
            })
            .collect();
        let mut pairs = SmallVec::new();
        let mut open = None;
        for (i, marker) in markers.iter().enumerate() {
            match (marker, open) {
                (Some(RangeMarker::Start), None) => open = Some(i),
                (Some(RangeMarker::End), Some(start)) => {
                    pairs.push((start, i));
                    open = None;
                }
                _ => {}
            }
        }
        Self {
            markers,
            pairs,
            nodes_addr: NodeSliceAddr::of(view, nodes),
        }
    }

    /// The end marker of the range the start marker at `i` opens — `None` when the node at `i`
    /// opens none.
    fn end_of(&self, i: usize) -> Option<usize> {
        self.pairs
            .binary_search_by_key(&i, |&(start, _)| start)
            .ok()
            .map(|k| self.pairs[k].1)
    }

    /// Whether the node at `i` sits **inside** a range — past its start marker, through its end
    /// marker, the slice the freeze prints verbatim.
    fn contains(&self, i: usize) -> bool {
        let k = self.pairs.partition_point(|&(start, _)| start < i);
        k > 0 && i <= self.pairs[k - 1].1
    }
}

/// The per-node facts [`Printer::classify_fragment_comment`] reads, taken for the whole
/// fragment in one pass — so classifying every comment of a document is linear. Asked per
/// comment instead, the range and barrier scans each walked the fragment again, which is
/// quadratic in a comment-heavy template.
struct CommentScan<'r> {
    /// The fragment's range markers and which nodes sit inside a range.
    ranges: &'r IgnoreRanges,
    /// The start of the first node after each one that pins a comment there to the template —
    /// a node other than whitespace text or an ordinary comment (a range marker is one).
    next_barrier: Vec<Option<u32>>,
}

impl<'r> CommentScan<'r> {
    fn new(view: SvelteView<'_>, fragment: ast::Fragment, ranges: &'r IgnoreRanges) -> Self {
        let nodes = view.nodes(fragment.nodes);
        let mut next_barrier = vec![None; nodes.len()];
        let mut barrier = None;
        for i in (0..nodes.len()).rev() {
            next_barrier[i] = barrier;
            let pins = match &nodes[i] {
                FragmentNode::Text(t) => !t.is_collapsible_ws_only,
                FragmentNode::Comment(_) => ranges.markers[i].is_some(),
                _ => true,
            };
            if pins {
                barrier = Some(nodes[i].span().start);
            }
        }
        Self {
            ranges,
            next_barrier,
        }
    }
}

/// A format-ignore **range marker**'s kind — the `…-start` / `…-end` pair that brackets a
/// frozen template region.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RangeMarker {
    Start,
    End,
}

/// Classify `comment` as a format-ignore range marker; `None` for every ordinary comment.
///
/// The one spelling of the marker test — the range pairing ([`IgnoreRanges`], which the freeze
/// scan, the comment-classification barrier and the lifted-run rewrite all read) and the
/// region-end trail's exclusion ask it here, so they cannot drift on which comments count as
/// markers. A free function (not a method) because [`IgnoreRanges::new`] holds no printer.
fn range_marker(comment: &ast::HtmlComment, source: &str) -> Option<RangeMarker> {
    let content = comment.content(source);
    if is_format_ignore_range_start(content) {
        Some(RangeMarker::Start)
    } else if is_format_ignore_range_end(content) {
        Some(RangeMarker::End)
    } else {
        None
    }
}

/// The open fragment build [`Printer::enter_fragment`] returns: restores
/// [`Printer::fragment_depth`] to its outer value when dropped.
pub(crate) struct FragmentScope<'p> {
    depth: &'p Cell<usize>,
    outer: usize,
}

impl Drop for FragmentScope<'_> {
    fn drop(&mut self) {
        self.depth.set(self.outer);
    }
}

/// Printer state for building output
pub(crate) struct Printer<'a> {
    /// Output buffer
    buffer: OutputBuffer,
    /// Current indentation level
    pub(crate) indent_level: usize,
    /// Embedding context: the build-time layout axes (`EmbedContext`).
    embed: EmbedContext,
    /// Whether the text that can name the document's language prints as written
    /// ([`section_order::Form::keeps_spelling`]).
    keeps_language_spelling: bool,
    /// Arena allocator for doc nodes (borrowed so a multi-file driver can reuse
    /// one arena across files; see [`DocArena::reset`]).
    pub(crate) arena: &'a DocArena,
    /// Source code (needed for preserving whitespace semantics)
    pub(crate) source: &'a str,
    /// Comments from scripts and template expressions
    comments: &'a [Comment],
    /// Reads the template's lists and strings, and hands out the two views below.
    pub(crate) svelte: SvelteView<'a>,
    /// Resolves the ids, runs and pool text of the document's TypeScript (its scripts and
    /// template expressions).
    pub(crate) view: AstView<'a>,
    /// The language the document's islands were parsed in ([`ast::Root::dialect`]), handed to
    /// `tsv_ts` via `ts_inputs()`.
    dialect: tsv_ts::Dialect,
    /// Reads the stores of the top-level `<style>`'s stylesheet, for its format.
    pub(crate) css_view: CssView<'a>,
    /// Whether any of `comments` is owned by a node (`owned_by_node`). Computed once
    /// per document at construction and handed to `tsv_ts` via `ts_inputs()`, so the
    /// embedded owned-comment path short-circuits per `{expr}` without an O(comments)
    /// rescan there. `owned_by_node` is set during the eager parse of embedded TS, so
    /// it is already final before printing.
    has_owned_comments: bool,
    /// Whether any of `comments` is a `format-ignore` directive. Computed once per document
    /// at construction and handed to `tsv_ts` via `ts_inputs()`, so the embedded
    /// `member_gap_frozen` short-circuits per `{expr}` without an O(comments)
    /// rescan there — the same per-`{expr}` trap `has_owned_comments` documents.
    has_format_ignore: bool,
    /// The document's line-break table with its verdict (`tsv_lang::printing::LineBreaks`):
    /// the verdict is taken once at construction, the table is filled only if a line
    /// question falls back to it, and every embedded island borrows it through
    /// [`Self::line_table`].
    line_breaks: LineBreaks<'a>,
    /// Whether a wrapped block-tag head may dangle its `}` (and, later, expand its
    /// body) in the current context. True almost everywhere — including inside
    /// inline elements / components, where the body-expand is render-safe because a
    /// block's *body-boundary* whitespace is non-significant (the sibling boundary,
    /// e.g. `</span>{#if …}`, stays hugged regardless, since the expand never injects
    /// whitespace there). Set false only while building the content of a
    /// whitespace-significant element (`<pre>` / `<textarea>`), where every injected
    /// whitespace would render. Save/restore discipline:
    /// `build_whitespace_sensitive_content_doc` sets it false for its children and
    /// restores the previous value on the way out (so nested contexts reset
    /// correctly).
    block_dangle_allowed: Cell<bool>,
    /// The nesting the printer's own parse of a nested `<script>` / `<style>` body starts
    /// from ([`ast::Root::nested_raw_text_nesting`]), so that parse shares the
    /// document's depth budget.
    pub(crate) nested_raw_text_nesting: Cell<u32>,
    /// Whether the fragment being built is a `<textarea>`'s content — RCDATA, which Svelte
    /// reads with `read_sequence`, where a `{/` opens an expression rather than closing a
    /// block. Read by [`Printer::build_text_expression_tag_doc`]; set (and restored) by the
    /// whitespace-sensitive element builder around a `<textarea>`.
    in_textarea_content: Cell<bool>,
    /// The node the unprefixed `{…}` being built opens on, when it keeps a pair there: the
    /// `let` of a text-position tag (`{(let).a}`; bare, a tag opening on the word is a
    /// declaration tag), or a decorated class at any of them (`{(@dec class {}).a}`; bare,
    /// Svelte reads `{@` as a tag's opener). Set around the value
    /// ([`Printer::build_expression_content_with_comments`] and the text tag's builder) and
    /// taken by the value's doc builder ([`Printer::build_head_value_doc`]).
    tag_pair_target: Cell<Option<Span>>,
    /// How many fragments' children are being built right now — the root fragment counts
    /// one, each container body inside it one more. A container's body is indented one level
    /// past the container (the uniform "each container adds a level" model — element and
    /// component bodies, every block section, special elements), so while a fragment's
    /// children are being built this is the indent level their bodies are EXPECTED to render
    /// at: the level a nested `<style>`'s CSS — written, not built as a doc — is formatted at
    /// ([`Printer::body_indent_level`]). It is a count, not a measurement: no spelling where the
    /// two part is known to be reachable, but nothing about the count guarantees it, so
    /// `build_nested_style_body_doc` formats a second time one level deeper and lets the host's
    /// renderer place each line rather than trusting this number — except where the deeper
    /// format wraps differently, when the body keeps this count. Maintained in ONE place, the
    /// three fragment builders every child list goes through ([`Printer::enter_fragment`]),
    /// never at the indent sites, so a new container cannot forget it.
    fragment_depth: Cell<usize>,
    /// The CSS printer's boundary-whitespace precondition over this whole document
    /// (`tsv_css::__private::HostBoundaryScan`), taken on the first `<style>` island that asks and
    /// shared by every other — one whole-source scan per component, however many nested
    /// `<style>` elements it holds. [`Printer::css_host_scan`] is the one reader.
    css_host_scan_cache: Cell<Option<tsv_css::__private::HostBoundaryScan>>,
    /// Span starts of control-flow blocks the root fragment marked as part of a **single-line
    /// inline run** (`{x}{#if c}…{/if}` with no newline). The unified
    /// [`Printer::build_nodes_doc_multiline`] builds these in inline context (long body
    /// inner-breaks) rather than multiline context (body drops to its own line), so whether
    /// the run is single-line decides the body's layout. Span-keyed, so it scopes to
    /// **root-level** runs only — element-nested blocks (different spans) keep the multiline
    /// body-drop divergence (e.g. `blocks/await/preceding_sibling_body_long`). Populated once by
    /// [`Printer::mark_root_inline_run_blocks`] before the root content is built.
    /// Hashed by `tsv_lang`'s `FxHasher` rather than SipHash — only
    /// `insert`/`contains`/`clear` are used, never iteration, so the hasher is
    /// unobservable (see `tsv_lang::hash`'s module docs).
    root_inline_run_block_starts: RefCell<FxHashSet<u32>>,
    /// The comment-free window this printer's searches drew (`tsv_lang::CommentFreeWindow`).
    /// Every comment lookup here reads it ahead of the search, through the
    /// `comments_*_between` / `has_*_between` wrappers below — never the free function
    /// over `self.comments` — and every island `tsv_ts` printer this one constructs starts
    /// from it and hands its own back ([`Self::ts_inputs`]), since the islands share this
    /// printer's comment array. On a real Svelte corpus three of this printer's own wide
    /// asks in four, and nine of the islands' first searches in ten, lay inside a window
    /// already drawn.
    comment_free_gap: CommentFreeWindow<'a>,
    /// Whether any of `comments` is followed, past whitespace, by a `)` — the statement
    /// tail's comment question (`tsv_ts`'s `PrinterInputs::has_paren_closing_comment`);
    /// `None` until an island first asks. This printer never asks it itself: it holds the
    /// one answer its islands share ([`Self::ts_inputs`]), each seeding from it and handing
    /// its own back, so the array is scanned at most once per document rather than once per
    /// island that arms a statement tail.
    has_paren_closing_comment: Cell<Option<bool>>,
    /// Each fragment's extent and content-edge answer (`nodes::IndexedFragment`), keyed by the
    /// address of its first node — indexed once per document, top down, by
    /// [`Printer::index_fragment_edges`], since a block tag's body reads its edges from where the
    /// tag sits in its parent. A run of a fragment finds its fragment by address — the slice's
    /// address in the store, so a reader hands over a slice of the store — one an accessor
    /// returned, or a sub-slice of it — never one over a copied node, whose stack slot another
    /// node can reuse.
    fragment_edges: RefCell<std::collections::BTreeMap<NodeSliceAddr, nodes::IndexedFragment>>,
    /// Each node slice's glue flags, computed on first ask, in one flag table for the document
    /// (`nodes::GlueCache`).
    fragment_glue_cache: RefCell<nodes::GlueCache>,
    /// The working rows every glue computation fills (`nodes::GlueScratch`), reused from one
    /// to the next across the document — taken out for a computation and put back after it,
    /// never borrowed across a call.
    glue_scratch: Cell<nodes::GlueScratch>,
    /// The root fragment's `format-ignore` range pairing ([`Self::ignore_ranges`]), on first ask.
    ignore_ranges: OnceCell<IgnoreRanges>,
}

#[cfg(test)]
thread_local! {
    /// The tests' switch behind [`fuses_source_spans`].
    static FUSED_SOURCE_SPANS_OFF: Cell<bool> = const { Cell::new(false) };
}

/// Whether a builder may answer a construct that prints as its own source bytes with ONE
/// span over it, instead of assembling the construct's doc part by part.
///
/// Always `true` outside the crate's tests, where it folds away. Every such answer is an
/// optimization with no output of its own, so the tests turn it off
/// (`without_fused_source_spans`) to grade each one against the general builder it
/// stands in for.
#[inline]
pub(in crate::printer) fn fuses_source_spans() -> bool {
    #[cfg(test)]
    {
        !FUSED_SOURCE_SPANS_OFF.get()
    }
    #[cfg(not(test))]
    {
        true
    }
}

/// Run `f` with every fused-span answer declined ([`fuses_source_spans`]), so the general
/// builders print everything. The previous setting comes back when `f` returns or unwinds.
#[cfg(test)]
pub(crate) fn without_fused_source_spans<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            FUSED_SOURCE_SPANS_OFF.set(self.0);
        }
    }
    let _restore = Restore(FUSED_SOURCE_SPANS_OFF.replace(true));
    f()
}

/// The span of an identifier that is a **plain reference**: a variable name with no `?`
/// and no binding extra (a type annotation, a decorator), spelled in plain ASCII with no
/// escape, whose node covers the name and nothing more. Such a node prints as those bytes
/// (`tsv_ts`'s identifier fast path), one column a byte.
///
/// `extra.is_none()` is the load-bearing clause: a typed block binding (`{#each xs as x: T}`)
/// keeps its span on the bare name with the annotation as a sibling, so nothing about the
/// span says the node prints more than its name.
fn plain_reference_span(id: &tsv_ts::ast::Identifier) -> Option<Span> {
    (id.name_plain_ascii
        && id.escaped_name.is_none()
        && !id.optional
        && id.extra.is_none()
        && id.span.end - id.span.start == u32::from(id.name_len))
    .then_some(id.span)
}

/// The span of an expression that is a **plain path** — `name`, or `name.prop` with the
/// two names one `.` apart, each a plain reference ([`plain_reference_span`]) — when the
/// expression's own span is exactly that.
///
/// A plain path prints as its own source bytes: a name is its node's doc, and a node whose
/// span is the path alone has no paren shell and no gap, so nothing between its ends can
/// hold a comment or a byte the printer respells. The dotted form is as far as that is
/// taken. A lone lookup off a bare identifier is a member chain `tsv_ts` builds as one
/// flat run with no break point (`lone_lookup_off_bare_base`), where a longer chain
/// (`a.b.c`), a `this`, `super` or `import.meta` base and a private lookup (`a.#b`) each
/// take a group that can break before the lookup, and so have a second printed form. The
/// remaining exclusions are conservative, kept so the gate names the one shape whose doc
/// is provably a single flat run: an optional lookup (`a?.b`) and a trailing `!` stay in
/// that flat arm, and a computed lookup breaks only inside its brackets. `!computed` and
/// the span equality below imply each other for `a[b]` — its names are also one byte
/// apart — so either one alone declines it, never neither (the span would stop short of
/// the `]`). The one thing a path's doc can carry from
/// outside the span is a block comment the path **owns** (`docs/comments.md` §Owned
/// comments), which sits glued ahead of it — a caller that prints the span instead of
/// building the doc owes the proof that none does.
pub(in crate::printer) fn plain_path_span(view: AstView<'_>, expr: &Expression) -> Option<Span> {
    let path = match &expr.kind {
        ExpressionKind::Identifier(id) => plain_reference_span(id)?,
        ExpressionKind::MemberExpression(member) if !member.computed && !member.optional => {
            let (ExpressionKind::Identifier(object), ExpressionKind::Identifier(property)) = (
                &view.expr(member.object).kind,
                &view.expr(member.property).kind,
            ) else {
                return None;
            };
            let object = plain_reference_span(object)?;
            let property = plain_reference_span(property)?;
            // One byte between the two names: the `.`, with no paren, gap or comment.
            if object.end + 1 != property.start {
                return None;
            }
            Span::new(object.start, property.end)
        }
        _ => return None,
    };
    (path == expr.span).then_some(path)
}

/// The span of an expression that is a **plain call** — a zero-argument call on a plain
/// reference ([`plain_reference_span`]), `f()` or `f?.()`, spelled with no byte between the
/// name and its empty list — when the expression's own span is exactly that.
///
/// It prints as its own source bytes, as a plain path does ([`plain_path_span`]): a name's
/// doc, then an argument list with nothing in it to break. The callee is a bare name only,
/// kept conservative — a path callee makes the call a member chain, which `tsv_ts` lays out
/// through its own chain rules — and type arguments decline it. A caller that prints the span owes the same proof a plain path's
/// does, that the call owns no block comment glued ahead of it.
pub(in crate::printer) fn plain_call_span(
    view: AstView<'_>,
    source: &str,
    expr: &Expression,
) -> Option<Span> {
    let ExpressionKind::CallExpression(call) = &expr.kind else {
        return None;
    };
    if call.type_args.is_some() || !call.arguments.is_empty() {
        return None;
    }
    let ExpressionKind::Identifier(callee) = &view.expr(call.callee).kind else {
        return None;
    };
    let callee = plain_reference_span(callee)?;
    let list: &[u8] = if call.optional { b"?.()" } else { b"()" };
    (callee.start == expr.span.start
        && source
            .as_bytes()
            .get(callee.end as usize..expr.span.end as usize)
            == Some(list))
    .then_some(expr.span)
}

impl<'a> Printer<'a> {
    /// A printer over `source`, classifying its lines here (standalone layout) — the
    /// tests' constructor; the format entry points hand [`Self::with_line_breaks`] a
    /// table they took.
    #[cfg(test)]
    pub(crate) fn new(
        arena: &'a DocArena,
        source: &'a str,
        comments: &'a [Comment],
        stores: &'a ast::SvelteStores,
    ) -> Self {
        let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
        Self::with_line_breaks(
            arena,
            source,
            comments,
            stores.view(),
            tsv_ts::Dialect::Ts,
            EmbedContext::default(),
            line_breaks,
        )
    }

    /// Create a new printer with the given source, comments, embed context and line table.
    ///
    /// `line_breaks` is the document's one whole-source line table: every embedded island
    /// borrows it (`build_program_doc` for `<script>`/`{expr}` TS,
    /// `tsv_css::__private::format_embedded_in` for `<style>` CSS) — never re-classify per island.
    /// Its table, if a line question ever falls back to it, fills the arena-parked scratch
    /// (one warm table across a multi-file driver's files); `into_string` parks it back.
    /// The caller takes it (`format_svelte_in` classifies the source; the folded entry
    /// point `format_svelte_folded_in` carries the fold's own verdict) so a document is
    /// classified exactly once.
    pub(crate) fn with_line_breaks(
        arena: &'a DocArena,
        source: &'a str,
        comments: &'a [Comment],
        svelte: SvelteView<'a>,
        dialect: tsv_ts::Dialect,
        embed: EmbedContext,
        line_breaks: LineBreaks<'a>,
    ) -> Self {
        let view = svelte.ts();
        // The two document-level presence flags come from the one scan `tsv_ts` owns
        // (`PrinterInputs::for_document`); `ts_inputs()` copies them per island.
        let tsv_ts::__private::PrinterInputs {
            has_owned_comments,
            has_format_ignore,
            ..
        } = tsv_ts::__private::PrinterInputs::for_document(
            source,
            comments,
            view,
            line_breaks.table(),
            dialect,
        );
        Self {
            dialect,
            buffer: OutputBuffer::with_capacity(source.len()),
            indent_level: 0,
            embed,
            keeps_language_spelling: false,
            arena,
            source,
            comments,
            svelte,
            view,
            css_view: svelte.css(),
            has_owned_comments,
            has_format_ignore,
            line_breaks,
            block_dangle_allowed: Cell::new(true),
            nested_raw_text_nesting: Cell::new(0),
            in_textarea_content: Cell::new(false),
            tag_pair_target: Cell::new(None),
            fragment_depth: Cell::new(0),
            css_host_scan_cache: Cell::new(None),
            root_inline_run_block_starts: RefCell::new(FxHashSet::default()),
            comment_free_gap: CommentFreeWindow::new(comments),
            has_paren_closing_comment: Cell::new(None),
            fragment_edges: RefCell::new(std::collections::BTreeMap::new()),
            fragment_glue_cache: RefCell::default(),
            glue_scratch: Cell::default(),
            ignore_ranges: OnceCell::new(),
        }
    }

    /// Whether `node` is a control-flow block the root marked as part of a single-line inline
    /// run — see [`Printer::root_inline_run_block_starts`]. Read by `build_nodes_doc_multiline`
    /// to build the block in inline (inner-break) rather than multiline (body-drop) context.
    pub(crate) fn is_root_inline_run_block(&self, node: &FragmentNode) -> bool {
        self.root_inline_run_block_starts
            .borrow()
            .contains(&node.span().start)
    }

    /// Get a reference to the doc arena (convenience for `self.arena`).
    #[inline]
    pub(crate) fn d(&self) -> &DocArena {
        self.arena
    }

    /// Whether a wrapped block-tag head may dangle its `}` in the current context.
    /// See [`Printer::block_dangle_allowed`] for the save/restore discipline.
    #[inline]
    pub(crate) fn block_dangle_allowed(&self) -> bool {
        self.block_dangle_allowed.get()
    }

    /// Set [`Printer::block_dangle_allowed`] to `allowed`, returning the previous
    /// value for the caller to restore. Used by the whitespace-sensitive element
    /// builder to gate the dangle off while building `<pre>` / `<textarea>` content.
    #[inline]
    pub(crate) fn set_block_dangle_allowed(&self, allowed: bool) -> bool {
        self.block_dangle_allowed.replace(allowed)
    }

    /// Whether the fragment being built is a `<textarea>`'s content
    /// ([`Printer::in_textarea_content`]).
    #[inline]
    pub(crate) fn in_textarea_content(&self) -> bool {
        self.in_textarea_content.get()
    }

    /// Open one fragment's child build for [`Printer::fragment_depth`]; the depth returns to
    /// its previous value when the guard drops, on every exit path. Called at the top of the
    /// three fragment builders (`build_nodes_doc_trimmed`, `build_container_content_doc`,
    /// `build_whitespace_sensitive_content_doc`) and nowhere else.
    pub(crate) fn enter_fragment(&self) -> FragmentScope<'_> {
        let outer = self.fragment_depth.get();
        self.fragment_depth.set(outer + 1);
        FragmentScope {
            depth: &self.fragment_depth,
            outer,
        }
    }

    /// The indent level at which the body of an element being built right now is expected to
    /// render: one past the element's own, which is its parent fragment's depth. See
    /// [`Printer::fragment_depth`] for why that is a count and not a measurement.
    pub(crate) fn body_indent_level(&self) -> usize {
        self.indent_level + self.fragment_depth.get()
    }

    /// This document's `tsv_css::__private::HostBoundaryScan`, scanned on first use — see
    /// [`Printer::css_host_scan_cache`].
    pub(crate) fn css_host_scan(&self) -> tsv_css::__private::HostBoundaryScan {
        if let Some(scan) = self.css_host_scan_cache.get() {
            return scan;
        }
        let scan = tsv_css::__private::HostBoundaryScan::of(self.source);
        self.css_host_scan_cache.set(Some(scan));
        scan
    }

    /// Write a string to the buffer
    pub(crate) fn write(&mut self, s: &str) {
        self.buffer.write(s);
    }

    /// Write `span` of the source **verbatim** to the buffer.
    ///
    /// The format-ignore seam for a whole `<script>` / `<style>` section: the island's
    /// comments (which `Root.comments` holds) ride out inside the raw slice and never
    /// reach an emitter, so the ledger is told the range is covered. The doc-side
    /// verbatim seams use [`Self::source_span_covering_comments_doc`] (a frozen template node,
    /// a range) and [`Self::verbatim_source_doc`] (a frozen value inside a node).
    pub(crate) fn write_verbatim_span(&mut self, span: Span) {
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_verbatim_range(self.source, span.start, span.end);

        self.write(span.text(self.source));
    }

    /// A doc emitting `span` of the source **verbatim** and **layout-opaque** — the doc-side
    /// twin of [`Self::write_verbatim_span`] for a freeze of a JS-level value inside a
    /// node: a braced head's value ([`Self::build_frozen_node_doc`]) and the `{@debug}`
    /// identifier list.
    ///
    /// Opaque to `will_break`, as prettier's `printIgnored` string is. The opacity changes no
    /// layout at these seams: a directive is honored there only on its own line in the head's
    /// gap, so the head opens its own line ([`Self::indent_own_line_head`]) and that hardline,
    /// not the slice, is what breaks the groups around the value. A frozen TEMPLATE node is not
    /// one of them — it takes [`Self::source_span_covering_comments_doc`], whose line breaks
    /// break the fragment holding it.
    pub(crate) fn verbatim_source_doc(&self, span: Span) -> DocId {
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_verbatim_range(self.source, span.start, span.end);

        self.d().verbatim_source_span(span, self.source)
    }

    /// A doc emitting `span` of the source as an ordinary [`DocId`] source slice — an
    /// interior newline breaks the enclosing group, unlike [`Self::verbatim_source_doc`]'s
    /// layout-opaque one — that also registers every comment inside the span with the
    /// comment ledger as printed by the slice. For a slice whose bytes are printed as written
    /// and can hold comments no comment emitter reaches: a frozen template node (in flow
    /// content and inside `<pre>` alike), and a format-ignore range, whose frozen line breaks
    /// are line breaks in the output, as prettier-plugin-svelte's `literalline` makes them.
    pub(crate) fn source_span_covering_comments_doc(&self, span: Span) -> DocId {
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_verbatim_range(self.source, span.start, span.end);

        self.d().source_span(span, self.source)
    }

    /// The frozen slice for a node the freeze resolved, **plus the owned-comment claim it
    /// owes** — the Svelte twin of `tsv_ts`'s `build_frozen_node_doc`, and the emitter
    /// every value-head freeze in this printer goes through.
    ///
    /// A block comment glued before the frozen node is *owned* by it, so the slice owes
    /// the claim ([`Self::claim_owned_leading_comment`]). It sits outside the slice's own
    /// span, so widening the slice is not the fix; the claim is. Prettier keeps the
    /// comment right where the author glued it, before the frozen value, and so does this.
    pub(in crate::printer) fn build_frozen_node_doc(&self, span: Span) -> DocId {
        self.claim_owned_leading_comment(self.verbatim_source_doc(span), span.start)
    }

    /// Prepend the block comment **owned** by the node beginning at `start`, when one is
    /// bound there (glued on the token's own line, or — for a JSDoc cast — from the line
    /// above its `(`) — the claim any builder owes that assembles a node's doc itself
    /// instead of routing through `tsv_ts`'s comment-aware expression builder (which
    /// makes the claim via `prepend_owned_leading_comment`).
    ///
    /// Two such builders exist in this printer: the freeze above, and the binding-pattern
    /// printer's object/array delimiter builders (`build_object_braces` /
    /// `build_array_brackets`, reached from [`Printer::build_pattern_doc`]). Both are
    /// docs/comments.md hazard 1 — the comment rides *inside* the doc these replace, and
    /// every gap emitter around it skips owned comments (the to-emit axis), so unless the
    /// builder prints it nothing does.
    ///
    /// ⚠️ The claim belongs to the node whose doc is being **assembled here**, never to a
    /// whole dispatch: two nested nodes can begin at the same offset (an
    /// `AssignmentPattern` and its `left`, a paren-less arrow and its parameter), and a
    /// claim made at both is a double print.
    ///
    /// ⚠️ **The separator is the author's, not a constant** — the same rule, and the same
    /// reason, as `tsv_ts`'s `prepend_owned_leading_comment_at`. Ownership's two producers
    /// bind at two different glues, so a claim that always writes a space is right only for
    /// the glued one: a JSDoc cast owns its comment from the line **above** its `(`, and
    /// pulling that comment up onto the `(`'s line is a relocation the unfrozen path does
    /// not make (`{@const a =⏎/** @type {T} */⏎(b)}` keeps the break, and so does prettier).
    /// Reading the newline off the source keeps the two claims answering with one rule.
    pub(in crate::printer) fn claim_owned_leading_comment(&self, doc: DocId, start: u32) -> DocId {
        if !self.has_owned_comments {
            return doc;
        }
        let Some(comment) = tsv_lang::owned_leading_comment_at(self.source, self.comments, start)
        else {
            return doc;
        };
        let d = self.d();
        let comment_doc = tsv_ts::__private::build_comment_doc(d, comment, &self.ts_inputs());
        let separator = if tsv_lang::printing::has_newline_between_scan(
            self.source.as_bytes(),
            self.line_table(),
            comment.span.end,
            start,
        ) {
            d.hardline()
        } else {
            d.text(" ")
        };
        d.concat(&[comment_doc, separator, doc])
    }

    /// Get the source code
    pub(crate) fn source(&self) -> &str {
        self.source
    }

    /// The document's line table — what every embedded TypeScript island reads its line
    /// questions from (the table is the whole document's; spans are absolute).
    pub(crate) fn line_table(&self) -> tsv_lang::printing::LineTable<'_> {
        self.line_breaks.table()
    }

    /// Standard `tsv_ts::__private::PrinterInputs` for embedding TypeScript: this
    /// document's source, comments, and line breaks — and this printer's comment-free
    /// window and statement-tail comment answer, which the island takes at construction
    /// and hands back when it finishes.
    /// A call site that overrides `comments` (`PrinterInputs { comments: &[], .. }`) is
    /// handing the island a different array and must clear `comment_free_window` and
    /// `has_paren_closing_comment` too: each is a fact about one array, and `take_from`
    /// asserts as much for the window in a debug build, `Printer::with_context` for the
    /// answer.
    pub(crate) fn ts_inputs(&self) -> tsv_ts::__private::PrinterInputs<'_> {
        tsv_ts::__private::PrinterInputs {
            source: self.source,
            comments: self.comments,
            view: self.view,
            line_table: self.line_table(),
            // The document's. A `<script>` prints through its own program's instead.
            dialect: self.dialect,
            keeps_string_spelling: self.keeps_language_spelling,
            // The document-level owned-comment flag, computed once at construction
            // (never here — this is called per `{expr}`; see the field's doc).
            has_owned_comments: self.has_owned_comments,
            // Likewise the document-level format-ignore flag (computed once at construction).
            has_format_ignore: self.has_format_ignore,
            // The island reads this printer's window and hands its own back: one array, one
            // window (see the field).
            comment_free_window: Some(&self.comment_free_gap),
            // Likewise the statement tail's comment question: one array, one answer.
            has_paren_closing_comment: Some(&self.has_paren_closing_comment),
        }
    }

    /// Whether `[start, end)` is known to hold no comment of any kind **without a search**
    /// (`CommentFreeWindow::known_comment_free` over [`Self::comment_free_gap`]) — the
    /// `tsv_ts` printer's gate of the same name. The inline head of
    /// [`Self::first_index_between`], and the gate a builder puts ahead of work whose only
    /// product on a comment-free gap is "nothing".
    #[inline]
    pub(in crate::printer) fn gap_known_comment_free(&self, start: u32, end: u32) -> bool {
        self.comment_free_gap.known_comment_free(start, end)
    }

    /// The index a comment walk over `[start, end)` starts at: `len` (an empty walk) for a
    /// gap known to hold no comment ([`Self::gap_known_comment_free`]), else the outlined
    /// search — the same inline gate over one `#[inline(never)]` body the `tsv_ts` printer
    /// spells (see `CommentFreeWindow`).
    #[inline]
    fn first_index_between(&self, start: u32, end: u32) -> usize {
        if self.gap_known_comment_free(start, end) {
            self.comment_free_gap.comments().len()
        } else {
            self.first_index_between_wide(start)
        }
    }

    /// The search half of [`Self::first_index_between`] — one outlined copy, taking the
    /// printer.
    #[inline(never)]
    fn first_index_between_wide(&self, start: u32) -> usize {
        self.comment_free_gap.search_from(start)
    }

    /// **to emit**: the comments in `[start, end)` that *this* caller must print — an owned
    /// comment **skipped** (the node its token begins prints it). The printer's form of
    /// `tsv_lang::comments_to_emit_in_range`, reading the comment-free window
    /// ([`Self::comment_free_gap`]) ahead of the search; see `tsv_lang::comment` for the
    /// three axes.
    #[inline]
    pub(crate) fn comments_to_emit_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + use<'a> {
        comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **on page**: every comment occupying the page in `[start, end)` — an owned comment
    /// **counted**. For a layout gate whose rule is per-comment.
    #[inline]
    pub(crate) fn comments_on_page_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + use<'a> {
        comments_on_page_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **in source**: every comment physically inside `[start, end)` — an owned comment
    /// **counted**. For a cursor stepping over comment *bytes*.
    #[inline]
    pub(crate) fn comments_in_source_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + use<'a> {
        comments_in_source_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **to emit**: whether *this* caller has a comment to print in `[start, end)`.
    #[inline]
    pub(crate) fn has_comments_to_emit_between(&self, start: u32, end: u32) -> bool {
        has_comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **on page**: whether any comment occupies the page in `[start, end)` — the existence
    /// check for a layout gate, an owned comment **counted**.
    #[inline]
    pub(crate) fn has_comments_on_page_between(&self, start: u32, end: u32) -> bool {
        has_comments_on_page_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// Write indentation based on current indent level
    pub(crate) fn write_indent(&mut self) {
        tsv_lang::write_indent(&mut self.buffer, self.indent_level, INDENT);
    }

    /// Get the formatted output
    ///
    /// Simply extracts the buffer. Whitespace stripping is handled by the doc rendering layer:
    /// - Normal elements: rendered with `arena_print_doc_with_indent_resolved_into` which strips
    /// - Whitespace-sensitive elements: rendered with
    ///   `arena_print_doc_with_indent_resolved_preserve_whitespace_into` which preserves
    pub(crate) fn into_string(self) -> String {
        // Park the line-break scratch back on the arena for the next format
        // (capacity retained, filled or not; see `with_line_breaks`).
        self.arena
            .park_line_breaks_scratch(self.line_breaks.into_scratch());
        self.buffer.into_string()
    }

    /// Render a DocId immediately at current buffer position
    ///
    /// This is the foundation for doc-first formatting. Instead of using
    /// imperative printing, callers build a Doc and render it in one step.
    ///
    /// The doc is rendered starting at the current column position with
    /// the current indent level, so it seamlessly integrates with any
    /// preceding output.
    ///
    /// Always uses the preserve-whitespace variant because the doc tree may contain
    /// whitespace-sensitive elements (`<pre>`, `<textarea>`) whose trailing whitespace
    /// must be preserved. Normal elements have trailing whitespace stripped during
    /// doc building, not rendering.
    pub(crate) fn render_doc_immediate(&mut self, d: DocId) {
        let col = self.buffer.current_column(TAB_WIDTH);
        // Render into the arena-parked scratch: one warm buffer across the
        // document's root nodes instead of an alloc/free per node.
        let mut output = self.arena.take_render_scratch();
        // Pass the document source: the doc tree's verbatim leaves — this
        // printer's own markup text / comment slices plus any embedded
        // `tsv_ts` docs — are `DocText::SourceSpan` (host-absolute spans).
        tsv_lang::doc::arena_print_doc_with_indent_resolved_preserve_whitespace_into(
            self.arena,
            d,
            col,
            self.indent_level,
            self.source,
            &mut output,
        );
        self.write(&output);
        self.arena.park_render_scratch(output);
    }
}

impl<'a> Printer<'a> {
    /// Build a DocId for a TS expression (with comments) in our arena.
    ///
    /// Uses the standard parameters: self.comments, self.embed, self.line_breaks — i.e. the
    /// unfrozen arm of [`Self::build_head_value_doc`] under the host's own embed, spelled
    /// once there. For calls that need a custom embed context or empty comments, use the
    /// tsv_ts functions directly.
    pub(crate) fn build_ts_expression_doc(&self, expr: &Expression) -> DocId {
        self.build_head_value_doc(expr, false, self.embed)
    }

    /// [`Self::build_ts_expression_doc`] for a **braced-head** value: the host's embed plus
    /// the leading-cast reflow every hugging braced head owes (`jsdoc_cast_cannot_hang` —
    /// see [`Self::build_head_value_doc`]). The `{#each}` key's fallback arm and the
    /// pattern printer's computed key use it; the main key arm reaches the same flag
    /// through [`Self::build_expression_doc_for_block`].
    pub(crate) fn build_ts_expression_doc_cannot_hang(&self, expr: &Expression) -> DocId {
        self.build_head_value_doc(expr, false, self.cannot_hang_embed())
    }

    /// The host's embed plus `jsdoc_cast_cannot_hang` — the recipe for a hugging braced
    /// head measured where it sits (the block-head inline arm, a prefixed attribute
    /// head); the heads that re-base their measurement carry the flag in their own
    /// recipes instead ([`Self::head_embed`], the unprefixed value's default-based embed).
    pub(in crate::printer) fn cannot_hang_embed(&self) -> EmbedContext {
        EmbedContext {
            jsdoc_cast_cannot_hang: true,
            ..self.embed
        }
    }
}
