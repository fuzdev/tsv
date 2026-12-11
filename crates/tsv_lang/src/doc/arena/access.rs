//! Node access for rendering, and the pooled `DocBuf` guard.

use super::{CmdStack, DocArena, DocId, DocNode, LineSuffixBuf};
use crate::Span;
use crate::doc::DocBuf;
use crate::doc::chain_share::ChainShareStore;
use crate::doc::types::DocText;
use std::cell::RefCell;

impl DocArena {
    //
    // Node access (for rendering)
    //

    /// Get a reference to the node at the given DocId.
    ///
    /// For tight loops during rendering, prefer borrowing the full nodes vec
    /// once with `borrow_nodes()`.
    #[inline]
    pub fn get(&self, id: DocId) -> std::cell::Ref<'_, DocNode> {
        std::cell::Ref::map(self.nodes.borrow(), |nodes| &nodes[id.index()])
    }

    /// The span of a doc that is exactly one [`DocText::SourceSpan`] text, else `None`.
    ///
    /// Through the **preserve-whitespace** render entry
    /// (`arena_print_doc_with_indent_resolved_preserve_whitespace_into`) such a doc
    /// renders as `span.text(source)` and nothing else, at any column, indent and
    /// width: a lone text holds no line for the renderer to decide, and the text arm
    /// appends the resolved slice whatever the width slot says. A printer that writes
    /// each piece through that entry to a buffer of its own can therefore append the
    /// slice itself and skip the render.
    ///
    /// ⚠️ Not so through an entry that trims the rendered piece's last line
    /// (`arena_print_doc_with_indent_resolved_into`): a slice may END in a space or tab
    /// of its own (a CSS escape's payload, `50px\ `), which that trim strips, so a
    /// caller rendering there must not substitute the slice.
    ///
    /// ⚠️ A slice written that way never reaches the renderer's two audit seams (the
    /// `_internal_swallow_check` text hook and the `_internal_comment_check` tag record). That is
    /// sound only for a printer whose docs carry neither a line-comment mark nor a comment tag — the
    /// CSS printer, which records its comments where it writes them.
    #[inline]
    pub fn as_source_span_text(&self, id: DocId) -> Option<Span> {
        match &self.nodes.borrow()[id.index()] {
            DocNode::Text(DocText::SourceSpan(span, _)) => Some(*span),
            _ => None,
        }
    }

    /// If this DocId points to a Group node, return its contents (unwrapping the group).
    /// Otherwise return the DocId unchanged.
    #[inline]
    pub fn unwrap_group(&self, id: DocId) -> DocId {
        let nodes = self.nodes.borrow();
        match &nodes[id.index()] {
            DocNode::Group { contents, .. } => *contents,
            _ => id,
        }
    }

    /// Borrow the full nodes vec for rendering.
    #[inline]
    pub fn borrow_nodes(&self) -> std::cell::Ref<'_, Vec<DocNode>> {
        std::cell::Ref::map(self.nodes.borrow(), |store| &**store)
    }

    /// Borrow the nodes with their layout cells, for a walk that reads both.
    #[inline]
    pub(in crate::doc) fn borrow_node_store(&self) -> std::cell::Ref<'_, super::NodeStore> {
        self.nodes.borrow()
    }

    /// Borrow the full children vec for rendering.
    #[inline]
    pub fn borrow_children(&self) -> std::cell::Ref<'_, Vec<DocId>> {
        self.children.borrow()
    }

    /// Borrow the arena text pool for rendering — the backing store the
    /// [`DocText::Pooled`] / [`DocNode::MultilineText`] spans index into.
    /// Hoisted once per render alongside `borrow_nodes`; the fits walk never
    /// needs it (pooled widths are always precomputed on the node).
    #[inline]
    pub(in crate::doc) fn borrow_text_pool(&self) -> std::cell::Ref<'_, String> {
        self.text_pool.borrow()
    }

    /// Take the parked render-output scratch (logically empty; warm capacity
    /// when previously parked). Pair with [`Self::park_render_scratch`]; a
    /// nested taker gets the `Cell`'s empty default and warms its own buffer,
    /// so overlapping renders stay correct.
    #[inline]
    pub fn take_render_scratch(&self) -> String {
        self.render_scratch.take()
    }

    /// Park the render-output scratch back for the next render, retaining its
    /// capacity (cleared here, so it is always logically empty while parked).
    #[inline]
    pub fn park_render_scratch(&self, mut scratch: String) {
        scratch.clear();
        self.render_scratch.set(scratch);
    }

    /// Acquire a cleared [`DocBuf`] assembly buffer from the free-list (or a
    /// fresh empty one). Prefer the RAII [`Self::pooled_docbuf`]; pair a raw
    /// acquire with [`Self::release_docbuf`]. Recursion-safe: nested builders
    /// each pop a distinct buffer (or `new`), so overlapping assembly stays
    /// correct, and the pool self-sizes to the max concurrent-live buffers.
    #[inline]
    pub(crate) fn acquire_docbuf(&self) -> DocBuf {
        self.docbuf_pool.borrow_mut().pop().unwrap_or_default()
    }

    /// Return a [`DocBuf`] to the free-list, cleared (capacity retained), for a
    /// later builder to reuse. Only affects allocation, never output.
    ///
    /// Only *spilled* buffers are worth keeping: a never-spilled `DocBuf` has no
    /// heap capacity to retain and costs nothing to construct fresh
    /// (`acquire_docbuf`'s `unwrap_or_default`), so pooling it would only bury
    /// the capacity-bearing buffers deeper in the LIFO — a big-need builder
    /// popping a virgin buffer while a spilled one sits below it re-pays the
    /// spill malloc. Dropping virgins keeps every pooled entry capacity-bearing,
    /// so the pop always hands back real capacity when any is free.
    #[inline]
    pub(crate) fn release_docbuf(&self, mut buf: DocBuf) {
        if buf.spilled() {
            buf.clear();
            self.docbuf_pool.borrow_mut().push(buf);
        }
    }

    /// RAII form of [`Self::acquire_docbuf`]: a [`PooledDocBuf`] that derefs to
    /// the buffer for assembly and, on drop, returns it to the pool (called
    /// after the builder's `concat`/`fill` has copied the parts into the arena).
    #[inline]
    pub fn pooled_docbuf(&self) -> PooledDocBuf<'_> {
        PooledDocBuf {
            buf: self.acquire_docbuf(),
            arena: self,
        }
    }

    /// The parked member-chain argument share (see the field doc). Returned as the
    /// `RefCell` itself — the consumer's share scope spans many interleaved
    /// arena calls, so it borrows point-wise per lookup/insert/clear rather
    /// than holding a `RefMut` open. The consumer owns the clear-at-scope-
    /// entry/exit protocol; this accessor deliberately does NOT clear.
    #[inline]
    pub fn chain_share_store(&self) -> &RefCell<ChainShareStore> {
        &self.chain_share_store
    }

    /// Borrow the pooled line-offset scratch (cleared here) — a multi-line
    /// block-comment builder fills it with each body line's `(start, end)`
    /// byte range from one `split('\n')` pass and drops the borrow before the
    /// next comment builds. Held only within one builder call; nothing
    /// downstream of the fill re-borrows it.
    #[inline]
    pub fn borrow_line_spans_scratch(&self) -> std::cell::RefMut<'_, Vec<(u32, u32)>> {
        let mut scratch = self.line_spans_scratch.borrow_mut();
        scratch.clear();
        scratch
    }

    /// Borrow the parked top-level render command stack (cleared here). Held for
    /// the duration of one top-level render; nested renders take
    /// [`Self::take_sub_render_stack`] and never take this borrow.
    #[inline]
    pub(in crate::doc) fn borrow_top_render_stack(&self) -> std::cell::RefMut<'_, CmdStack> {
        let mut stack = self.top_render_stack.borrow_mut();
        stack.clear();
        stack
    }

    /// Take a command stack for a sub-render, warm if the park holds one.
    ///
    /// The companion of [`Self::borrow_top_render_stack`] for the renders
    /// that nest: a fill segment and a line-suffix flush both render inside an
    /// enclosing render, which is already holding the parked top-level stack, so
    /// they cannot borrow it — and sub-renders outnumber top-level renders four
    /// to one on a real corpus (zzz: 6,418 against 1,463), so growing a fresh
    /// `Vec` from nothing at each of them is a measurable tax: 0.84 points of a
    /// fuz_ui pass, and 0.24 of a pure-CSS one.
    ///
    /// A [`Cell`] rather than a [`RefCell`] free list, and the nesting falls out
    /// of `take` on its own: the taker leaves an empty `Vec` behind, so a render
    /// nested inside this one gets that empty stack and grows its own. The
    /// innermost render parks first and the outermost parks last, so the slot
    /// ends up holding the largest of them — which is the one worth keeping.
    /// A stack lost to an unwind is simply not parked.
    #[inline]
    pub(in crate::doc) fn take_sub_render_stack(&self) -> CmdStack {
        let mut stack = self.sub_render_stack.take();
        stack.clear();
        stack
    }

    /// Park a sub-render's command stack — see [`Self::take_sub_render_stack`].
    #[inline]
    pub(in crate::doc) fn return_sub_render_stack(&self, stack: CmdStack) {
        self.sub_render_stack.set(stack);
    }

    /// Borrow the pooled top-level line-suffix buffer (cleared here) — the
    /// companion of [`Self::borrow_top_render_stack`].
    #[inline]
    pub(in crate::doc) fn borrow_line_suffix_scratch(
        &self,
    ) -> std::cell::RefMut<'_, LineSuffixBuf> {
        let mut scratch = self.line_suffix_scratch.borrow_mut();
        scratch.clear();
        scratch
    }

    /// Take the parked line-break-table scratch (logically empty; warm
    /// capacity when previously parked). Pair with
    /// [`Self::park_line_breaks_scratch`]; a nested taker gets the `Cell`'s
    /// empty default and simply warms its own table.
    #[inline]
    pub fn take_line_breaks_scratch(&self) -> Vec<u32> {
        self.line_breaks_scratch.take()
    }

    /// Park the line-break table back for the next format, retaining its
    /// capacity (cleared here, so it is always logically empty while parked).
    #[inline]
    pub fn park_line_breaks_scratch(&self, mut breaks: Vec<u32>) {
        breaks.clear();
        self.line_breaks_scratch.set(breaks);
    }

    /// Estimate output buffer capacity (bytes) for a rendered string.
    ///
    /// Consumer shape: this sizes the reservation for the **per-render-call**
    /// output the `arena_print_doc*` entry points write — usually the
    /// arena-parked scratch the `*_into` forms render into (reserved at each
    /// call; a no-op once the warm scratch has grown past it) rather than a
    /// freshly allocated `String`. Render granularity is per *piece*:
    /// standalone TS renders the whole program doc in one call (plus one call
    /// per template expression when Svelte-embedded), CSS renders per
    /// selector/declaration/value, Svelte per root node and per
    /// `<script>`/`<style>` block. The file-level buffer is sized from
    /// **source length** (`Printer::with_context`'s `buffer_capacity`), not
    /// this estimate. Mid-render-sequence, `nodes.len()` is the *cumulative*
    /// count at that point — an over-estimate for later pieces, absorbed by
    /// the pooled scratch as retained capacity (bounded by the largest
    /// reservation; whether the per-piece reserve still earns its keep on the
    /// warm path is an open calibration question — dropping it must be gated
    /// on the WASM memory probe).
    ///
    /// Pre-interning calibration: rendered output measured **~1.9 bytes per doc
    /// node** (aggregate 1.888×nodes = 1.00×source), so `nodes.len() * 2` reserved
    /// with a few-percent headroom — big files (which dominate the `realloc`
    /// memcpy cost) carry the aggregate ratio and so fit in one reservation, while
    /// only small, high-ratio files pay an (amortized, cheap) realloc. This
    /// avoids the geometric `realloc`+memcpy chain a small default capacity pays
    /// (~2–3 grows per format); output writes are ~8% of the format profile, so
    /// eliminating those memcpys is a native + WASM wall lever.
    ///
    /// The prior `nodes.len() / 4` was calibrated to the old 4-nodes/byte pre-size
    /// (then `nodes/4 ≈ source ≈ output`) and under-provisioned the real output
    /// ~3.8× → every format reallocated 2–3 times. The multiplier tracks the
    /// node-interning ratchet: each interning pass dedupes nodes with output
    /// unchanged, raising output/node, so the multiplier moves in lockstep or
    /// the reallocs it exists to prevent creep back in. It went 2 → 4 with
    /// static-text node interning (per-file output/node p50 ~2.1 → ~3.1) and
    /// 4 → 5 with the singleton Line/boundary interning (p50 ~3.4–3.7,
    /// aggregate ~3.9–4.0×nodes — ×4 would have run at ~1.0× aggregate
    /// clearance, i.e. zero headroom; ×5 restores the ~1.3× the ×4 tuning had,
    /// `arena_stats` calibration).
    ///
    /// Floor: 256 bytes (tiny inputs). Ceiling: 1 GiB — a pure sanity backstop
    /// that no real format approaches (the estimate tracks the actual node count),
    /// raised from the old 1 MiB which capped any file whose output exceeded 1 MB
    /// and re-introduced reallocs on large files.
    #[inline]
    pub fn estimated_output_capacity(&self) -> usize {
        (self.nodes.borrow().len() * 5).clamp(256, 1 << 30)
    }
}

/// RAII guard wrapping a pooled [`DocBuf`] (see [`DocArena::pooled_docbuf`]).
/// Derefs to the buffer for assembly; on drop, returns it to the arena's
/// free-list (cleared, capacity retained). `#![forbid(unsafe_code)]`-clean: the
/// drop moves the buffer out via `mem::take` (`DocBuf: Default`), leaving a
/// stack-only empty `SmallVec` to drop as a no-op.
pub struct PooledDocBuf<'a> {
    buf: DocBuf,
    arena: &'a DocArena,
}

impl std::ops::Deref for PooledDocBuf<'_> {
    type Target = DocBuf;
    #[inline]
    fn deref(&self) -> &DocBuf {
        &self.buf
    }
}

impl std::ops::DerefMut for PooledDocBuf<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut DocBuf {
        &mut self.buf
    }
}

impl Drop for PooledDocBuf<'_> {
    #[inline]
    fn drop(&mut self) {
        self.arena.release_docbuf(std::mem::take(&mut self.buf));
    }
}

#[cfg(test)]
mod as_source_span_text_tests {
    use super::super::DocArena;
    use crate::Span;

    /// `Some` for a doc that is one source-span text, measured or claimed plain, and for
    /// nothing else — not a static or pooled text, not the will-break-opaque verbatim
    /// span, not a concat holding a source span.
    #[test]
    fn only_a_lone_source_span_answers() {
        let source = "abc def";
        let span = Span { start: 0, end: 3 };
        let a = DocArena::for_source(source);

        assert_eq!(
            a.as_source_span_text(a.source_span(span, source)),
            Some(span)
        );
        assert_eq!(a.as_source_span_text(a.source_span_plain(span)), Some(span));

        assert_eq!(a.as_source_span_text(a.text("abc")), None);
        assert_eq!(a.as_source_span_text(a.text_pooled("abc")), None);
        assert_eq!(
            a.as_source_span_text(a.verbatim_source_span(span, source)),
            None
        );
        let pair = a.concat(&[a.source_span_plain(span), a.text(";")]);
        assert_eq!(a.as_source_span_text(pair), None);
    }
}
