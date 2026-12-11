//! Primitive doc builders (text, lines, and the pooled-text writer).

use super::measure::{clamp_text_width, pooled_text_width, source_span_width, text_subtree_layout};
use super::prelude::{PRELUDE_EMPTY, PRELUDE_LINE, prelude_index};
use super::{DocArena, DocId, DocNode, WeldedEntry};
use crate::Span;
#[cfg(feature = "_internal_comment_check")]
use crate::comment_ledger::{DocumentKey, comment_check_enabled, document_key};
use crate::config::TAB_WIDTH;
#[cfg(feature = "_internal_swallow_check")]
use crate::doc::swallow::swallow_check_enabled;
use crate::doc::types::{CachedWidth, DocContext, DocText, LineKind};
use crate::printing::{next_lf, visual_width};

impl DocArena {
    //
    // Primitive builders
    //

    /// Create a text doc from a static string (zero allocation), interned
    /// per document — or, for a [`PRELUDE`](super::prelude::PRELUDE) member, a fixed id.
    ///
    /// Repeated calls with the same static within one format return one
    /// shared node (`text(",")` ×10 K → 1 node). The hottest statics — the
    /// punctuation that is three quarters of a format run's `text()` calls —
    /// are the prelude, seeded at fixed ids ahead of every document, and a
    /// literal call site folds to that id with no probe at all. The rest go
    /// through the direct-mapped slot, which carries the interned `DocId`
    /// alongside the cached width, gated by the arena's `format_gen` so a
    /// `reset()` invalidates every interned node in O(1). Sharing is
    /// output-identical — statics are position-free at render, nodes are
    /// append-only and immutable, and no consumer keys on an interned node's
    /// identity (the identity-keyed tables — the keyed-group map, the swallow and
    /// comment side-sets — key only on nodes that are never interned;
    /// `join_doc` has always shared separator ids). The width half is
    /// amortized the same way as before (measured once per unique string per
    /// arena *lifetime* — the *per-node* eager measure was a measured loss);
    /// fits queries answer from the node alone and `render_text`'s column
    /// advance skips its byte scan.
    ///
    /// Hot path of the interned half: the slot hash, three field loads, and a
    /// ptr/len/gen compare — field loads,
    /// not a slot copy: as one `Cell<StaticSlot>` the 24-byte `get()` went
    /// through a stack temporary at every inlined site. ⚠️ **The hash does not fold.** The
    /// tempting reading is that `s`'s address is a link-time constant, so a
    /// folded call site should carry a literal index — but every shipped target
    /// is PIE, where the address is `image_base + link_offset` and the base is
    /// not known until `execve`. `objdump` shows the arithmetic emitted whole at
    /// every site the interned half inlines into (`lea` the RIP-relative address,
    /// `movabs` the constant, `imul`, `shr`), and the consequence is bigger than
    /// four instructions: the slot index is **re-drawn on every exec**, which is
    /// what [`STATIC_CACHE_SLOTS`](super::STATIC_CACHE_SLOTS) is sized against. The miss path — first use
    /// this document, first sighting ever, or collision evict — allocs and
    /// restamps in the cold helper.
    ///
    /// `inline(always)`: the prelude match is what this wrapper is for, and it
    /// folds only where the wrapper is inlined — the inline-cost analyzer prices
    /// the match and the probe behind it at face value (it does not fold a load
    /// from a constant global), and under plain `#[inline]` LLVM declined the
    /// body at the literal sites, leaving each one a call plus the runtime
    /// match: `.text` fell, instructions did not. Forced, a literal member is a
    /// constant and a literal non-member a direct call to [`Self::text_interned`].
    ///
    /// ⚠️ **The fold needs a literal AT THE CALL SITE.** A `&'static str` that reaches
    /// this call as a runtime value — a builder's parameter, an enum's `as_str()`, a
    /// trimmed const — is the length switch and the byte jump table at that site, and
    /// when its value alternates per caller the jump mispredicts: ~48 cycles a call
    /// where the instruction count says ~8. A builder that receives a delimiter or an
    /// operator therefore takes it as a `DocId` its caller built where the literal is
    /// spelled (`d.text(":")`, `d.text("?.(")`), and emits the node it was handed; a
    /// keyword table's values are longer than any prelude member and fall out of the
    /// switch on one predictable compare, so those sites keep the string.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub fn text(&self, s: &'static str) -> DocId {
        match prelude_index(s) {
            Some(i) => DocId(i),
            None => self.text_interned(s),
        }
    }

    /// The interned half of [`Self::text`] for a static outside the prelude: the
    /// slot probe, and the cold miss behind it.
    #[inline]
    fn text_interned(&self, s: &'static str) -> DocId {
        let ptr = s.as_ptr() as usize;
        // Hash in u64: usize is 32-bit on wasm32, where the Fibonacci constant
        // and the top-11-bit shift would overflow. The `>> 53` keeps the top 11
        // bits ⇒ index < 2048, locked to `STATIC_CACHE_SLOTS` by the assert at
        // its definition (and eliding the bounds check below).
        let slot_i = ((ptr as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 53) as usize;
        let slot = &self.static_cache[slot_i];
        if slot.ptr.get() == ptr
            && slot.len.get() as usize == s.len()
            && slot.node_gen.get() == self.format_gen.get()
        {
            return slot.node_id.get();
        }
        self.text_miss(s, slot_i)
    }

    /// The cold half of [`Self::text_interned`]: alloc the node and (re)stamp the slot.
    ///
    /// Reuses the slot's cached width when only the node half is stale (the
    /// once-per-static-per-document case); measures it on a true width miss
    /// (first sighting or collision evict).
    #[cold]
    #[inline(never)]
    fn text_miss(&self, s: &'static str, slot_i: usize) -> DocId {
        let slot = &self.static_cache[slot_i];
        let ptr = s.as_ptr() as usize;
        let width = if slot.ptr.get() == ptr && slot.len.get() as usize == s.len() {
            slot.width.get()
        } else {
            pooled_text_width(s)
        };
        let node_id = self.alloc(DocNode::Text(DocText::Static(s, width)));
        slot.ptr.set(ptr);
        slot.len.set(s.len() as u32);
        slot.width.set(width);
        slot.node_gen.set(self.format_gen.get());
        slot.node_id.set(node_id);
        node_id
    }

    /// Create a text doc from a dynamically-built string, copied into the
    /// arena text pool.
    ///
    /// Takes `&str` — the body is copied into the pool either way, so callers
    /// with a source slice pass it directly (no transient `String`), and
    /// callers that build a `String` pass a borrow and keep (or immediately
    /// drop) their buffer.
    ///
    /// ⚠️ **A slice of the DOCUMENT wants [`Self::source_span`] instead, and whether that
    /// pays is a question of the slice's length.** The two nodes render identically; this
    /// one adds the pool copy (a `RefCell` borrow, a `push_str`, a `memcpy` call) and
    /// measures the width over the bare slice (a scalar tail under eight bytes), where
    /// `source_span` reads the host's word and copies nothing. Measured on the CSS
    /// printer: a ~12-byte selector leaf is ≈ 48 instructions an ask cheaper as a span
    /// (12.3K asks a pass, −0.34% of the format run); a three-byte function name is the
    /// SAME price either way — the copy of three bytes costs what a span's guard costs —
    /// so a short text the caller cannot prove is the span's head stays pooled.
    ///
    /// Width-cache policy: see [`pooled_text_width`] (always eager, so the
    /// fits walk never touches the pool).
    #[inline]
    pub fn text_pooled(&self, s: &str) -> DocId {
        let w = pooled_text_width(s);
        let span = self.pool_push(s);
        self.alloc(DocNode::Text(DocText::Pooled(span, w)))
    }

    /// Create a multi-line text doc rendered with per-line context indent.
    ///
    /// `s`'s lines (split on `\n`) are emitted as: the first at the current
    /// column, each subsequent one after a context-indented hardline. See
    /// [`DocNode::MultilineText`]. Use for indentable multi-line block comments;
    /// the body must already be framed (delimiters + per-line spacing baked in).
    ///
    /// The first line's visual width is precomputed here (clamped like every
    /// cached text width — the fits verdict only compares against print widths
    /// orders of magnitude below the clamp), so fits measures the node without
    /// borrowing the pool.
    #[inline]
    pub(crate) fn multiline_text(&self, s: &str) -> DocId {
        self.multiline_text_with(s, false)
    }

    /// [`Self::multiline_text`] whose interior breaks are `literalline`s — a bare
    /// newline, no trim and no indent — for a non-indentable multi-line block
    /// comment, whose interior is kept verbatim. Same framing contract: `s` holds
    /// the delimiters and every line exactly as it should print.
    #[inline]
    pub fn multiline_text_literal(&self, s: &str) -> DocId {
        self.multiline_text_with(s, true)
    }

    fn multiline_text_with(&self, s: &str, literal: bool) -> DocId {
        let first = &s[..next_lf(s.as_bytes(), 0)];
        let first_width = clamp_text_width(visual_width(first, TAB_WIDTH));
        let span = self.pool_push(s);
        self.alloc(DocNode::MultilineText {
            span,
            first_width,
            literal,
        })
    }

    /// Create a pooled-text doc (via [`Self::text_pooled`]) for a *line comment*
    /// (`// …` or hashbang) — text whose content runs to end-of-line.
    ///
    /// The swallow check's tests' form of [`Self::line_comment_source_span`], over text
    /// that is no slice of a source: identical to [`Self::text_pooled`] for output, and
    /// while the check is enabled it records the node's id so the renderer can flag any
    /// content emitted on the same physical line after it.
    #[cfg(all(test, feature = "_internal_swallow_check"))]
    pub(crate) fn line_comment_text_pooled(&self, s: &str) -> DocId {
        let id = self.text_pooled(s);
        if swallow_check_enabled() {
            // Recorded in alloc order → sorted ascending (see field doc).
            self.line_comment_ids.borrow_mut().push(id.0);
        }
        id
    }

    /// Start a streaming pooled-text build: assemble a dynamic string piecewise
    /// (no transient caller `String`), then finish into a doc node.
    ///
    /// The writer owns a scratch buffer parked on the arena (`pool_scratch`),
    /// so no pool borrow is held while it is open — interleaved `text_pooled`/
    /// `multiline_text`/nested `pool_writer` calls stay **correct by
    /// construction** (the written bytes enter the shared pool only at
    /// `finish_*`, atomically), not merely non-panicking. Finishing consumes
    /// the writer (`finish_text` / `finish_multiline_text`) and returns the
    /// scratch, capacity retained; a writer dropped unfinished emits nothing
    /// (its buffer, and the capacity it grew, is simply discarded).
    #[inline]
    pub fn pool_writer(&self) -> PoolTextWriter<'_> {
        PoolTextWriter {
            arena: self,
            scratch: self.pool_scratch.take(),
        }
    }

    /// Create a text doc from a verbatim source slice, resolved at render time
    /// against `source` (no `String` allocation). The doc renders byte-identically
    /// to `text_pooled(span.text(source))` — use it wherever a
    /// printer emits an unmodified source slice (comments, template chunks,
    /// already-canonical literals). `source` is read only to precompute width
    /// (the eager [`pooled_text_width`] policy: a real width or the newline
    /// sentinel, so fits and render never re-scan the text) and is **not**
    /// retained — the span lives in the lifetime-less arena and is re-resolved
    /// at render against the document source threaded through the render entry
    /// points (`resolve_text`). Identifier names come through here too — see the
    /// eager width-cache policy on [`pooled_text_width`] for why the deferral
    /// they once had is gone.
    ///
    /// ⚠️ **`#[inline(never)]` here is a PIN, and on the current shape it is inert** —
    /// removing it produces a byte-identical `.text` and an identical instruction
    /// count. It is kept because LLVM has chosen differently before: when
    /// [`source_span_width`]'s body first shrank, LLVM inlined this function into its
    /// then ~50 callers and outlined the width instead, and that split cost **+0.301%**
    /// of a TypeScript format run; the attribute was worth 0.126 points and −12,352 B
    /// of `.text` against it at the time. Since then the identifier-name population —
    /// three quarters of the calls — moved to [`Self::source_span_plain`], and with the
    /// remaining call sites LLVM outlines this function unprompted. The pin costs nothing
    /// now and holds the shape if a later change re-tempts the other split; re-measure
    /// it, never assume it (an attribute is a rung, not a polish step).
    ///
    /// ⚠️ Two shapes that would remove the call itself were measured on the pre-plain
    /// call population and are still not taken: `#[inline(always)]` here recovered
    /// `instructions:u` −1.20% → −1.51% for **+7,264 B** of `.text` (perf's own inline
    /// threshold is a U-curve this codebase already sits at the minimum of, so pushing
    /// it up is a cycles risk), and a second entry point with a **duplicated** body
    /// reached −1.45% for +336 B but splits one width computation across two sites that
    /// nothing keeps in agreement. A profile-guided build makes this choice per call
    /// site without either cost.
    #[inline(never)]
    pub fn source_span(&self, span: Span, source: &str) -> DocId {
        let w = source_span_width(span, source);
        self.alloc(DocNode::Text(DocText::SourceSpan(span, w)))
    }

    /// [`Self::source_span`] for a span the caller has already PROVED holds no byte
    /// the width depends on — no `\t`, no `\n`, nothing at or above `0x80` — so its
    /// visual width IS its byte length and there is nothing to measure. Renders
    /// byte-identically to [`Self::source_span`]; it takes no `source` at all, which
    /// is the contract stated in the signature.
    ///
    /// ⭐ **The caller this exists for is the identifier name**, and it is the single
    /// largest population of width measures a format run makes: 483,358 of the 640,428
    /// source-span widths on a 1,666-file TypeScript corpus (74% of every width call,
    /// mean 8.05 bytes), of which **three** hold a non-ASCII byte. The proof is not a
    /// scan but a fact the lexer already had: `IdentifierPart`'s ASCII subset is
    /// `[A-Za-z0-9_$]`, so a name that took no non-ASCII branch is one column a byte
    /// and can hold no line terminator or tab — see `IdentName::plain_ascii`.
    ///
    /// ⭐ **The second caller class is the verbatim LITERAL, and it knows for two other
    /// reasons — neither of them a scan of its own.** A number literal is plain ASCII by
    /// grammar (34,567 calls, 22.0% of the non-name width measures on that corpus). A
    /// string literal printed between the quotes it was written with is 54.0% of them
    /// (84,771, of which 83,559 claim), and its quote choice has already read every
    /// content byte looking for a `'` — so `printing::optimal_string_quote_in` hands the
    /// width class out of that one pass for the price of one more lane kernel. Both
    /// arrive through `Printer::verbatim_literal_doc`.
    ///
    /// The CSS printer's value leaves are a third class: an identifier its normalization
    /// pass proved free of any byte below `!` or above `~`, an operator, a unit it scanned,
    /// and a named or hex color, ASCII letters and digits by grammar.
    ///
    /// The Svelte printer's fused constructs are a fourth: a template construct that prints
    /// as its own source bytes — an attribute, an expression tag, or the bare name or lone
    /// lookup that is a braced value or a binding-pattern leaf — emitted as one span over
    /// the whole construct once a scan of it (or the name flags of the path it holds)
    /// proved it plain.
    ///
    /// ⚠️ **A wrong claim here is a SILENT width error.** Nothing downstream re-derives
    /// the width, so an over-claiming caller shifts a fits verdict and changes no other
    /// observable — invisible to a byte-identity sweep on any corpus whose names are
    /// ASCII, which is every corpus. The seam that calls this asserts the property in
    /// debug builds; keep that assert wherever a new caller appears.
    ///
    /// The push is spelled here rather than through [`Self::alloc`] so a push onto a full
    /// node list can leave by a tail call to [`Self::source_span_plain_growing`]: the common
    /// push is then a store with no call behind it, and a caller whose own path calls nothing
    /// else (the TypeScript identifier leaf) saves no register for one. The node's layout
    /// cell is its width ([`text_subtree_layout`]), pushed beside it; the cells grow in step
    /// with the nodes (one push each, from the same capacity), so the room test on the
    /// nodes stands for both. It counts its node itself, once, on either path, as `alloc`
    /// would.
    pub fn source_span_plain(&self, span: Span) -> DocId {
        let w = clamp_text_width((span.end - span.start) as usize);
        crate::fanout_probe::node();
        let mut store = self.nodes.borrow_mut();
        let len = store.len();
        if len == store.capacity() {
            drop(store);
            return self.source_span_plain_growing(span, w);
        }
        let text = DocText::SourceSpan(span, w);
        let cell = text_subtree_layout(&text);
        store.push(DocNode::Text(text), cell);
        drop(store);
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(DocId(len as u32));
        DocId(len as u32)
    }

    /// [`Self::source_span_plain`] onto a full node list: the growth and the push. The node
    /// was already counted by the caller, so this pushes directly rather than through
    /// [`Self::alloc`], which would count it a second time.
    #[cold]
    #[inline(never)]
    fn source_span_plain_growing(&self, span: Span, w: u16) -> DocId {
        let text = DocText::SourceSpan(span, w);
        let cell = text_subtree_layout(&text);
        let id = self.nodes.borrow_mut().push(DocNode::Text(text), cell);
        #[cfg(debug_assertions)]
        self.debug_assert_layout_cell(id);
        id
    }

    /// [`Self::source_span`] for a **format-ignored verbatim slice** of a
    /// JavaScript-level construct (the `prettier-ignore` freeze): emits
    /// [`DocText::VerbatimSpan`] — identical in measurement and render, but
    /// opaque to `will_break` (full rationale on the variant's doc). Use ONLY
    /// for those slices; a frozen Svelte template node and genuine multi-line
    /// content (line-continuation strings, `<pre>` text) keep
    /// [`Self::source_span`] so they force-break.
    #[inline]
    pub fn verbatim_source_span(&self, span: Span, source: &str) -> DocId {
        let w = source_span_width(span, source);
        self.alloc(DocNode::Text(DocText::VerbatimSpan(span, w)))
    }

    /// Create a doc for a *line comment* (`// …` or hashbang) as a verbatim source slice —
    /// the one-node form every line-comment emitter uses. Emits a
    /// [`DocText::SourceSpan`] (no allocation) and, under the `_internal_swallow_check`
    /// feature while enabled, records the node so the renderer can flag content
    /// emitted on the same physical line after a `//`/hashbang comment. Without
    /// the feature it is exactly [`Self::source_span`].
    #[inline]
    pub fn line_comment_source_span(&self, span: Span, source: &str) -> DocId {
        let id = self.source_span(span, source);
        #[cfg(feature = "_internal_swallow_check")]
        if swallow_check_enabled() {
            // Recorded in alloc order → sorted ascending (see field doc).
            self.line_comment_ids.borrow_mut().push(id.0);
        }
        id
    }

    /// Whether `id` is a line-comment text node (diagnostic; binary search over
    /// the sorted side-set). Only meaningful while the swallow check is enabled.
    /// Internal to the renderer's swallow check — not part of the builder API.
    #[cfg(feature = "_internal_swallow_check")]
    #[inline]
    pub(crate) fn is_line_comment(&self, id: DocId) -> bool {
        self.line_comment_ids.borrow().binary_search(&id.0).is_ok()
    }

    /// Whether `id` is a bare collapsible `Line` separator (`Normal`/`Soft`) — a fill
    /// part that separates from what follows rather than being content itself. The fill
    /// renderer uses it to recognize a *trailing* separator that a leading-separator
    /// parity shift has stranded in the last-item position, so it renders it by fit
    /// (space when it fits, newline when it doesn't) instead of the content path — which
    /// would break to a new line and then render the `Line` flat, stranding a stray
    /// leading space at the head of the continuation.
    #[inline]
    pub(crate) fn is_collapsible_line(&self, id: DocId) -> bool {
        matches!(
            self.nodes.borrow()[id.index()],
            DocNode::Line(LineKind::Normal | LineKind::Soft)
        )
    }

    /// Whether `id` is a **multi-line leaf** — a `Text` holding a newline or a
    /// `MultilineText`: content whose measured width is its FIRST line's and whose
    /// last line is where the column actually is once it has rendered. The fill
    /// renderer asks it of an item that did not fit at line start: such a leaf cannot
    /// break internally and did not wrap, its first line simply overruns, so the item
    /// after it is placed by the pair check from the leaf's real end rather than by the
    /// isolating break a wrapped item takes (`space_separated_multiline_comment_first_line_long`).
    #[inline]
    pub(crate) fn is_multiline_leaf(&self, id: DocId) -> bool {
        match &self.nodes.borrow()[id.index()] {
            DocNode::Text(t) => matches!(t.cached_width(), CachedWidth::HasNewline { .. }),
            DocNode::MultilineText { .. } => true,
            _ => false,
        }
    }

    /// The **breakable atom** `id` contributes to a flow-boundary measurement, if it is one — an
    /// after-element fold's LEAD element (the inline element its trailing text packs after), or a
    /// bare glued element / glued element run ([`DocContext::glued_atom`]). `None` for anything
    /// else — a text run, a plain concat, a bare element carrying no context.
    ///
    /// This is the question asked of the node at the TOP of the look-ahead stack, and unlike
    /// [`Self::welded_entry`] it does NOT ask whether `id` is glued: the top node sits behind the
    /// very boundary being measured, so only its atom shape matters — a fold contributes its lead
    /// whether or not its own head is welded to the text before it (prettier's pairwise fill:
    /// `text, separator, element` — never the trailing tail, which wraps behind the fold's own
    /// `line`).
    #[inline]
    pub(crate) fn welded_atom(&self, id: DocId) -> Option<DocId> {
        let nodes = self.nodes.borrow();
        let DocNode::WithContext { doc, context } = &nodes[id.index()] else {
            return None;
        };
        self.welded_atom_in(&nodes, *doc, context)
    }

    /// The atom-shape half of [`Self::welded_atom`] / [`Self::welded_entry`], under the caller's
    /// node borrow: `doc`/`context` are a `WithContext`'s payload, already destructured.
    #[inline]
    fn welded_atom_in(&self, nodes: &[DocNode], doc: DocId, context: &DocContext) -> Option<DocId> {
        if context.after_element_fold() {
            // The fold is `fill([element, line, words…])`; its breakable atom is the lead element.
            let DocNode::Fill(range) = &nodes[doc.index()] else {
                return None;
            };
            return range.resolve(&self.children.borrow()).first().copied();
        }
        if context.glued_atom() {
            Some(doc)
        } else {
            None
        }
    }

    /// Classify `id` as an entry of the welded-unit walk — the flow-boundary look-ahead
    /// ([`DocContext::break_before_wide_flow`]) deciding how far past the inline element its
    /// **pairwise** measurement reaches. It normally ends at the element, because the next run
    /// owns a whitespace boundary to wrap at; a welded run ([`DocContext::glued_lead`]) owns none,
    /// so it shares the element's line by construction and must share its fit check too. Measuring
    /// the element as if the text fused to its closing tag were free to move packs it onto a line
    /// it does not fit — which is the `inline_break_before_*` / `inline_nbsp_boundary_long` shape.
    ///
    /// The [`WeldedEntry::TextRun`]-vs-[`WeldedEntry::Atom`] split is the whole rule. An atom must
    /// be measured **flat** (its inherited Break mode would let `arena_fits` short-circuit inside
    /// the element's own group and report a fit after the open tag alone). A text run must NOT be
    /// measured flat — forcing it counts words that will wrap anyway and breaks the boundary far
    /// too early, isolating `(<Link …>` in `example (<Link …>see docs</Link>) for details.` (a
    /// run's own first *internal* whitespace is where the measurement stops, since everything
    /// past it wraps there). The walk continues past **either** kind while the next entry is
    /// still glued — a weld can run element, glued text, element (`.w<b>yy</b>.z<i>q</i>`), and
    /// stopping at the first atom lets an early short element strand a later wide one — and the
    /// unit ends at the first entry that is not glued, which sits behind a break opportunity of
    /// its own.
    ///
    /// The two atom sources are asymmetric on purpose. A fold announces itself by its own identity
    /// flag, so its lead needs no extra marking. A bare glued element has nothing to announce, so
    /// the builder marks it ([`DocContext::glued_atom`]) — inert at render, since only a `Fill`
    /// consumes a context there.
    ///
    /// ⚠️ **Atom-ness is NOT recoverable from the node's shape**, and the `Fill`-sniff that looks
    /// like it works is the trap: a single-word text run is a bare `Text` and a prefixed one is a
    /// `Concat`, so "wraps a non-`Fill`" reads `.w` as an atom and ends the walk one node early —
    /// the boundary then never sees the element behind it. Keep the question on the flag.
    #[inline]
    pub(crate) fn welded_entry(&self, id: DocId) -> WeldedEntry {
        let nodes = self.nodes.borrow();
        let DocNode::WithContext { doc, context } = &nodes[id.index()] else {
            return WeldedEntry::NotGlued;
        };
        if !context.glued_lead() {
            return WeldedEntry::NotGlued;
        }
        match self.welded_atom_in(&nodes, *doc, context) {
            Some(atom) => WeldedEntry::Atom(atom),
            None => WeldedEntry::TextRun,
        }
    }

    /// Debug tripwire for the marker-BURIAL hazard, called at the welded walk's `NotGlued` stop
    /// (`flow_lookahead` in `arena_render_fill`): descend the stopped doc's first-structural-child
    /// chain and panic if a [`DocContext::glued_lead`] marker sits inside.
    ///
    /// Every builder that WRAPS a marked doc is a burial hazard: [`Self::welded_entry`] reads only
    /// the top node, so a marker inside a bare wrapper (`group([marked, line])` — the shape a
    /// since-retired sibling join took, and the bug it caused before it re-hoisted the flags)
    /// is invisible, the walk stops one entry short, and the run stands and tears its last element
    /// open instead of travelling. Burial keeps the marker as the wrapper's FIRST structural child;
    /// a legitimately nested marker (a glued boundary in some deeper fill) sits behind a `Fill` or
    /// other content node, where this descent stops — so a hit is a buried marker, not a false
    /// positive. The descent mirrors that shape: a `WithContext` not itself marked → its doc, a
    /// `Group` → its contents, a `Concat` → its first child; anything else ends the chain. The
    /// entry doc itself was just classified `NotGlued`, so a depth-0 marker cannot occur.
    ///
    /// Debug builds only (the standing audits build `--profile corpus`, which compiles this out —
    /// the armed sweep is the debug-mode fixture suite plus a debug-profile audit run).
    #[cfg(debug_assertions)]
    pub(crate) fn debug_check_buried_welded_marker(&self, id: DocId) {
        let nodes = self.nodes.borrow();
        let children = self.children.borrow();
        let mut cur = id;
        loop {
            cur = match &nodes[cur.index()] {
                DocNode::WithContext { doc, context } => {
                    assert!(
                        !context.glued_lead(),
                        "buried welded-run marker: a glued_lead-marked doc is the first \
                         structural child of a NotGlued welded-walk entry — a wrapping builder \
                         hid the marker from welded_entry — re-hoist its flags onto the wrapper"
                    );
                    *doc
                }
                DocNode::Group { contents, .. } => *contents,
                DocNode::Concat(range) => {
                    let Some(&head) = range.resolve(&children).first() else {
                        return;
                    };
                    head
                }
                _ => return,
            };
        }
    }

    /// The **single** constructor of the inline-sibling wrap — `group(concat([line, x]))`, an
    /// inline child led by a collapsible boundary `line` (a space when the fill fits, a break when
    /// it wraps). Every producer routes through here (`push_inline_child_doc` in `tsv_svelte`), and
    /// [`Self::strip_leading_line_group`] is its exact structural inverse, so the two cannot drift:
    /// a `strip_leading_line_group_round_trips` test asserts `strip(inline_sibling_line_group(x)) ==
    /// Some(x)`. Co-locating the pair here is the guard the ~600-line gap between producer and
    /// matcher otherwise lacks (a silent `None` reintroduces the stray-space non-idempotency).
    #[inline]
    pub fn inline_sibling_line_group(&self, x: DocId) -> DocId {
        self.group(self.concat(&[self.line(), x]))
    }

    /// The inline-sibling wrap whose leading `line` carries
    /// [`DocContext::hold_line_after_broken_flow`] — `group([WithContext(line, hold), X])`: the
    /// line renders as a forced break when the immediately preceding flow probe answered yes,
    /// and as the ordinary collapsible boundary otherwise (the renderer's `WithContext` arm reads
    /// the flag off the `Line`). The flag rides INSIDE the wrap rather than on a wrapper around
    /// it, so the wrap measures exactly as [`Self::inline_sibling_line_group`] does — a fits walk
    /// descends through `WithContext` and sees an ordinary line — and so that
    /// [`Self::strip_leading_line_group_ex`] still matches it and can report which form it found.
    /// Built by `push_inline_child_doc` in `tsv_svelte` for `LeadBoundary::SpacedHeld`, the
    /// layout-keyed sibling boundary.
    #[inline]
    pub fn inline_sibling_line_group_held(&self, x: DocId) -> DocId {
        let held_line = self.with_context(
            self.line(),
            DocContext::default().with_hold_line_after_broken_flow(true),
        );
        self.group(self.concat(&[held_line, x]))
    }

    /// `id` as a `Fill`, wrapping it in a one-part fill when it is not already one.
    ///
    /// A [`DocContext`] carrying a **render-side** flag ([`DocContext::break_before_wide_flow`],
    /// [`DocContext::glued_lead`]) is only ever read off a `Fill`: `WithContext`'s render arm
    /// dispatches to the fill loop and otherwise descends, dropping the context on the floor. So a
    /// builder attaching one to a non-`Fill` doc silently loses it — and the loss is invisible,
    /// since the flag's whole job is to *change* a boundary decision that still produces valid,
    /// idempotent output without it.
    ///
    /// That is not hypothetical: a text run of a single word is a bare `Text` (a glued-prefixed one
    /// a `Concat`), the same shape-vs-flag trap [`Self::welded_entry`] warns about on the walk side.
    /// A one-word run glued to a following element is exactly where the flow boundary matters most,
    /// and its flag reached no reader at all.
    ///
    /// A one-part fill is the faithful spelling rather than a workaround: the run *is* a fill of one
    /// item, and the fill loop's last-item case (Case 1) is what asks the boundary question.
    #[inline]
    pub fn as_fill(&self, id: DocId) -> DocId {
        if matches!(self.nodes.borrow()[id.index()], DocNode::Fill(_)) {
            return id;
        }
        self.fill(&[id])
    }

    /// If `id` is exactly the inline-sibling wrap [`Self::inline_sibling_line_group`] builds — a
    /// non-breaking `Group(Concat([Line(Normal|Soft), X]))` with no conditional-group states —
    /// return the inner `X` (the bare element doc), dropping the leading boundary `Line`. `None` for
    /// any other shape. The exact inverse of that constructor (round-trip-tested); keep them in
    /// lockstep.
    ///
    /// The after-element fold uses this to keep `X` bare in the fold's lead content slot and
    /// hoist the boundary line OUTSIDE the fold. Otherwise the fill's break and the group's own
    /// re-decided leading line both charge the one boundary — a stray leading space on the
    /// continuation line, which the next pass reads as indentation and drops (non-idempotent).
    #[inline]
    pub fn strip_leading_line_group(&self, id: DocId) -> Option<DocId> {
        self.strip_leading_line_group_ex(id).map(|(x, _)| x)
    }

    /// [`Self::strip_leading_line_group`] over both wrap forms: returns the inner `X` and whether
    /// the wrap was the HELD one ([`Self::inline_sibling_line_group_held`], its leading line
    /// hold-flagged), so a caller that strips, rebuilds around `X` and re-wraps can reproduce
    /// the lead it found — dropping the hold on a rejoin would silently un-hold a boundary the
    /// author wrote. Round-trip-tested against both producers.
    #[inline]
    pub fn strip_leading_line_group_ex(&self, id: DocId) -> Option<(DocId, bool)> {
        let nodes = self.nodes.borrow();
        let DocNode::Group {
            contents,
            expanded_states,
            should_break,
            ..
        } = &nodes[id.index()]
        else {
            return None;
        };
        if *should_break {
            return None;
        }
        let children = self.children.borrow();
        if !expanded_states.resolve(&children).is_empty() {
            return None;
        }
        let DocNode::Concat(range) = &nodes[contents.index()] else {
            return None;
        };
        let [first, x] = range.resolve(&children) else {
            return None;
        };
        let held = match &nodes[first.index()] {
            DocNode::Line(LineKind::Normal | LineKind::Soft) => false,
            DocNode::WithContext { doc, context }
                if context.hold_line_after_broken_flow()
                    && matches!(
                        nodes[doc.index()],
                        DocNode::Line(LineKind::Normal | LineKind::Soft)
                    ) =>
            {
                true
            }
            _ => return None,
        };
        Some((*x, held))
    }

    /// Tag `id` as the doc node that emits the comment at `span` in `source`.
    ///
    /// The print-once comment ledger's build-side seam for a doc-based printer: the
    /// *renderer* records the emit when it reaches this node, so a comment assembled into
    /// a `conditional_group` candidate that loses never counts (and one assembled only
    /// into a losing candidate is correctly reported as dropped). `source` is captured as
    /// a [`DocumentKey`] because the renderer holds no source of its own — the arena is
    /// shared across a Svelte host and a nested element's re-parsed island, whose spans
    /// live in different namespaces. A no-op unless the ledger is enabled, and compiled
    /// out entirely without the `_internal_comment_check` feature. See [`crate::comment_ledger`].
    #[cfg(feature = "_internal_comment_check")]
    #[inline]
    pub fn tag_comment_doc(&self, id: DocId, span: Span, source: &str) {
        if comment_check_enabled() {
            // Recorded in alloc order → sorted ascending (see field doc). Every comment
            // doc's root is a fresh alloc (a `SourceSpan` / `MultilineText` leaf or a
            // `Concat` container — none of them interned), so ids strictly increase.
            self.comment_docs
                .borrow_mut()
                .push((id.0, span, document_key(source)));
        }
    }

    /// Whether any comment-doc tags were recorded — the renderer's hoisted gate, so a
    /// document with no comments pays no per-node lookup.
    #[cfg(feature = "_internal_comment_check")]
    #[inline]
    pub(crate) fn has_comment_docs(&self) -> bool {
        !self.comment_docs.borrow().is_empty()
    }

    /// The comment a doc node emits, if it is one (binary search over the sorted
    /// side-set). Internal to the renderer's ledger hook — not part of the builder API.
    #[cfg(feature = "_internal_comment_check")]
    #[inline]
    pub(crate) fn comment_doc_tag(&self, id: DocId) -> Option<(Span, DocumentKey)> {
        let tags = self.comment_docs.borrow();
        let idx = tags
            .binary_search_by_key(&id.0, |&(node, _, _)| node)
            .ok()?;
        let (_, span, key) = tags[idx];
        Some((span, key))
    }

    /// Carry `old`'s comment-doc tag (if any) onto the freshly-allocated `new`.
    ///
    /// A doc-tree *transform* — [`Self::remove_lines`] / [`Self::atomize`] — allocates
    /// a new [`DocId`] for every non-leaf node it rebuilds, including a multi-line block
    /// comment's `Concat` (and, when dropping hard lines, a `MultilineText`). The renderer
    /// records a comment's emit when it reaches the *tagged* node, so a re-allocated comment
    /// doc whose tag stayed on the discarded original would read as **DROPPED** even though it
    /// prints verbatim (the instrument false-positive [`Self::tag_comment_doc`] can't see, because
    /// nothing walks the transform). This copies the tag across the rebuild.
    ///
    /// Sound for the binary-search invariant: the only nodes ever tagged are comment doc roots
    /// (a `SourceSpan` text — left untouched by the transform, so it never reaches here — a
    /// `MultilineText`, or a multi-child `Concat`), and both re-allocated kinds are replaced by
    /// a **fresh** allocation, never an interned/short-circuited id — so whenever this pushes,
    /// `new` is the highest id so far and `comment_docs` stays sorted ascending (see the field
    /// doc + [`Self::tag_comment_doc`]). Safe against double-counting: the transform returns the new
    /// tree and discards the old, and the renderer only records emits for nodes it actually
    /// reaches (a discarded/losing subtree never does), so the old tag left in place never
    /// fires. A no-op unless the ledger is enabled and `old` was tagged; compiled out entirely
    /// without the `_internal_comment_check` feature. See [`crate::comment_ledger`].
    #[cfg(feature = "_internal_comment_check")]
    #[inline]
    pub(crate) fn retag_comment_doc(&self, new: DocId, old: DocId) {
        if !comment_check_enabled() {
            return;
        }
        if let Some((span, key)) = self.comment_doc_tag(old) {
            let mut tags = self.comment_docs.borrow_mut();
            debug_assert!(
                tags.last().is_none_or(|&(last, ..)| new.0 > last),
                "retag_comment_doc must keep comment_docs sorted ascending on the node id"
            );
            tags.push((new.0, span, key));
        }
    }

    /// Create an empty doc that produces no output — a prelude singleton at a
    /// fixed id, so the call is a constant (see [`PRELUDE`](super::prelude::PRELUDE)).
    #[inline]
    pub fn empty(&self) -> DocId {
        DocId(PRELUDE_EMPTY)
    }

    /// Create a normal line break (space if fits, newline if doesn't) — a
    /// prelude singleton at a fixed id (see [`PRELUDE`](super::prelude::PRELUDE)).
    #[inline]
    pub fn line(&self) -> DocId {
        self.line_node(LineKind::Normal)
    }

    /// Create a soft line that disappears in flat mode — a prelude singleton.
    #[inline]
    pub fn softline(&self) -> DocId {
        self.line_node(LineKind::Soft)
    }

    /// Create a hard line break (always breaks) — a prelude singleton.
    #[inline]
    pub fn hardline(&self) -> DocId {
        self.line_node(LineKind::Hard)
    }

    /// Create a literal line break (just newline, no indentation) — a prelude
    /// singleton.
    #[inline]
    pub fn literalline(&self) -> DocId {
        self.line_node(LineKind::Literal)
    }

    /// The prelude's `Line` node for `kind`: a `Line` node carries no per-use
    /// state (mode and indent are supplied per visit by the enclosing render
    /// command), so every line of a kind within one document shares one node —
    /// the layout analog of "statics are position-free" — and at a fixed id
    /// (see [`PRELUDE`](super::prelude::PRELUDE)) the call is a constant, indexed by the kind's
    /// discriminant.
    #[inline]
    fn line_node(&self, kind: LineKind) -> DocId {
        DocId(PRELUDE_LINE + kind as u32)
    }
}

/// Streaming builder for pooled text — see [`DocArena::pool_writer`].
///
/// Assembles a dynamic string piecewise in an arena-parked scratch buffer,
/// replacing the `let s = format!(…); d.text_pooled(&s)` pattern (same copy
/// count — assembly + one pool copy — minus the transient `String`
/// alloc/dealloc pair per call). Implements [`std::fmt::Write`] (never errors) so
/// `write!(w, …)` works for formatted pieces; plain pieces use the infallible
/// [`Self::push_str`] / [`Self::push`].
pub struct PoolTextWriter<'a> {
    arena: &'a DocArena,
    scratch: String,
}

impl PoolTextWriter<'_> {
    /// Append a string piece.
    #[inline]
    pub fn push_str(&mut self, s: &str) {
        self.scratch.push_str(s);
    }

    /// Append a single char.
    #[inline]
    pub fn push(&mut self, c: char) {
        self.scratch.push(c);
    }

    /// Reserve for at least `additional` more bytes (optional — the scratch
    /// capacity is retained across uses, so steady state never grows).
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        self.scratch.reserve(additional);
    }

    /// Whether nothing has been written yet.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.scratch.is_empty()
    }

    /// The scratch itself, for a builder that already writes into a `&mut String` (a
    /// printer helper shared with a `String`-returning path, `printing`'s `_into` forms)
    /// — so it assembles straight into the scratch with no intermediate `String`.
    ///
    /// Append-only by contract: the caller may push to it but must not truncate, clear
    /// or rewrite anything it found there (earlier pieces of this writer's text), and
    /// should not shrink its capacity (which only forfeits reuse). Everything in it when the writer finishes becomes
    /// the text, exactly as if each append had gone through [`Self::push_str`].
    #[inline]
    pub fn as_append_target(&mut self) -> &mut String {
        &mut self.scratch
    }

    /// Finish into a [`DocText::Pooled`] text doc — the streaming equivalent
    /// of [`DocArena::text_pooled`] (same eager width policy).
    #[inline]
    pub fn finish_text(self) -> DocId {
        let id = self.arena.text_pooled(&self.scratch);
        self.park();
        id
    }

    /// Finish into a [`DocNode::MultilineText`] doc — the streaming equivalent
    /// of [`DocArena::multiline_text`] (body must be framed the same way).
    #[inline]
    pub fn finish_multiline_text(self) -> DocId {
        let id = self.arena.multiline_text(&self.scratch);
        self.park();
        id
    }

    /// Finish into a literal-break [`DocNode::MultilineText`] doc — the streaming
    /// equivalent of [`DocArena::multiline_text_literal`].
    #[inline]
    pub fn finish_multiline_text_literal(self) -> DocId {
        let id = self.arena.multiline_text_literal(&self.scratch);
        self.park();
        id
    }

    /// Return the (cleared) scratch to the arena, retaining capacity.
    #[inline]
    fn park(mut self) {
        self.scratch.clear();
        self.arena.pool_scratch.set(self.scratch);
    }
}

impl std::fmt::Write for PoolTextWriter<'_> {
    #[inline]
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.scratch.push_str(s);
        Ok(())
    }
}

#[cfg(test)]
mod inline_sibling_line_group_tests {
    //! The inline-sibling wrap producer/matcher must stay in lockstep. The producer
    //! ([`super::DocArena::inline_sibling_line_group`]) lives here in `tsv_lang`; its consumer
    //! ([`super::DocArena::strip_leading_line_group`], the after-element fold's matcher) is asked a
    //! crate away in `tsv_svelte`. A silent shape drift returns `None` there and reintroduces the
    //! stray-space non-idempotency the fold exists to prevent — invisible until an authoring corpus
    //! hits it. This round-trip is the guard the ~600-line producer↔matcher gap otherwise lacks.
    use super::super::DocArena;

    #[test]
    fn strip_leading_line_group_round_trips() {
        let a = DocArena::new();
        let x = a.text("x");
        assert_eq!(
            a.strip_leading_line_group(a.inline_sibling_line_group(x)),
            Some(x),
            "strip_leading_line_group must be the exact inverse of inline_sibling_line_group",
        );
    }

    #[test]
    fn strip_leading_line_group_ex_round_trips_both_forms() {
        let a = DocArena::new();
        let x = a.text("x");
        assert_eq!(
            a.strip_leading_line_group_ex(a.inline_sibling_line_group(x)),
            Some((x, false)),
            "the plain wrap strips to its inner doc and reports NOT held",
        );
        assert_eq!(
            a.strip_leading_line_group_ex(a.inline_sibling_line_group_held(x)),
            Some((x, true)),
            "the held wrap strips to its inner doc and reports held — a rejoin must re-wrap held",
        );
        // The plain matcher strips the held wrap too (it is the same shape to every reader that
        // does not re-wrap), so a caller that only needs `X` sees no difference.
        assert_eq!(
            a.strip_leading_line_group(a.inline_sibling_line_group_held(x)),
            Some(x)
        );
    }

    #[test]
    fn strip_leading_line_group_rejects_other_shapes() {
        let a = DocArena::new();
        let x = a.text("x");
        // A bare element (no wrap) and a group whose lead is not a boundary line are both `None` —
        // the fold then keeps them intact rather than stripping a line that was never there.
        assert_eq!(a.strip_leading_line_group(x), None);
        let no_lead_line = a.group(a.concat(&[a.text("a"), a.line()]));
        assert_eq!(a.strip_leading_line_group(no_lead_line), None);
        // A forced-break group of the right shape is also rejected (the wrap is non-breaking).
        let broken = a.group_break(a.concat(&[a.line(), x]));
        assert_eq!(a.strip_leading_line_group(broken), None);
    }
}

#[cfg(all(test, debug_assertions))]
mod welded_marker_burial_tests {
    //! [`super::DocArena::welded_entry`] reads only the top node, so ANY builder that wraps a
    //! marked doc can bury the marker: the walk then stops one entry short, and the run stands
    //! and tears its last element open instead of travelling — invisible to every
    //! idempotency-shaped gate, since the torn form is its own fixed point. A retired sibling
    //! join (`group([marked, line])`) was the historical instance, and had to re-hoist the
    //! marker's flags onto the wrapper to stay visible; the tripwire below is what keeps the
    //! next such builder from repeating it.
    use super::super::{DocArena, DocContext, WeldedEntry};

    fn marker(a: &DocArena) -> super::super::DocId {
        a.with_context(
            a.text("el"),
            DocContext::default()
                .with_glued_lead(true)
                .with_glued_atom(true),
        )
    }

    /// The burial tripwire must FIRE on the historical bug shape — a marker wrapped in a bare
    /// `group([marked, line])` with its flags NOT re-hoisted.
    #[test]
    #[should_panic(expected = "buried welded-run marker")]
    fn burial_tripwire_fires_on_a_bare_wrapping_join() {
        let a = DocArena::new();
        let buried = a.group(a.concat(&[marker(&a), a.line()]));
        assert!(matches!(a.welded_entry(buried), WeldedEntry::NotGlued));
        a.debug_check_buried_welded_marker(buried);
    }

    /// …and stay QUIET on the legitimate shapes: the hoisting join itself (never classified
    /// `NotGlued`, but the descent must also not fire through it), a marker sitting behind a
    /// `Fill`'s items (a glued boundary in some deeper fill — the descent stops at the `Fill`),
    /// and plain markerless content.
    #[test]
    fn burial_tripwire_quiet_on_legitimate_nesting() {
        let a = DocArena::new();
        // A marker deeper in a fill: first structural child chain ends at the Fill node.
        let nested = a.group(a.fill(&[marker(&a), a.line(), a.text("word")]));
        a.debug_check_buried_welded_marker(nested);
        // Ordinary content, arbitrarily wrapped.
        let plain = a.group(a.concat(&[a.indent(a.text("x")), a.line()]));
        a.debug_check_buried_welded_marker(plain);
        // A WithContext without the marker flag descends without firing. The flag has to be a
        // BUILD-side one — the CSS printer's `trailing_reserve` marker is the real instance — since
        // `with_context`'s own tripwire holds the render-side flags to a `Fill`.
        let flagged = a.with_context(a.text("y"), DocContext::reserving(4));
        a.debug_check_buried_welded_marker(a.group(a.concat(&[flagged, a.line()])));
    }
}
