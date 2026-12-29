//! Arena-based document builder primitives for prettier-compatible formatting
//!
//! This module implements a declarative document builder architecture inspired by
//! prettier's doc builder (see prettier/doc.js). Formatters describe document
//! structure using primitives like `group()`, `line`, and `indent()` via the
//! `DocArena` allocator, and the rendering algorithm decides how to lay out
//! content based on the print width.
//!
//! ## Core Concepts
//!
//! - **DocArena**: Arena allocator that stores all doc nodes contiguously
//! - **DocId**: Lightweight handle (u32 index) into the arena
//! - **Mode**: Flat (try to fit on one line) vs Break (use line breaks)
//! - **arena_fits_with_lookahead()**: the fits walk — does a doc fit in the remaining width
//! - **arena_print_doc_with_indent_resolved_into()** (and its siblings): Convert doc tree to a
//!   final formatted string
//!
//! ## Architecture Note: Command Stack with Look-Ahead
//!
//! Like prettier's printer, this implementation uses a command stack approach.
//! When checking if a group fits, we pass the remaining command stack so the
//! algorithm can look ahead at what comes after the current group.

pub mod after_operator;
pub mod arena;
mod arena_fits;
mod arena_render;
mod arena_render_fill;
mod arena_render_flat;
mod arena_render_suffix;
mod arena_slot;
mod chain_share;
mod render_config;
#[cfg(feature = "_internal_swallow_check")]
pub mod swallow;
mod types;

// Types
pub use types::{CachedWidth, DocContext, DocText, LineKind, Mode, PoolSpan};

/// Run `$copy` under a `match` on `$len` that names each short length in
/// `[$($k),*]` as its own arm.
///
/// **Every arm is the same expression, and that is the point.** The render
/// loop's output write moves a *mean of 4.69 bytes*, with 5% of calls moving
/// zero. `String::push_str` lowers a runtime-length `copy_nonoverlapping` to an
/// indirect `memcpy@plt`, so those calls cost more than the bytes they carry.
/// Inside an arm that has matched `len == k`, LLVM knows the count is `k` and
/// stores it inline instead — nothing at all for the empty write.
///
/// ⚠️ **Do not "simplify" this to a bare `$copy`.** The arms are load-bearing
/// codegen, invisible to every test because the output is byte-identical either
/// way. Collapsing the render write's nine — measured at **that site alone**,
/// with the only other caller already retired — costs `instructions:u`
/// **+0.97…+1.08%** across five corpora (per-side spread ≤0.004%).
/// Re-slicing to `&x[..k]` inside the arm is *worse*, not better — the arm
/// already establishes the length, and the re-slice only adds a bounds check
/// (measured +0.15% against this spelling, and +576 B).
///
/// ⚠️ **The arm list is a size decision, per call site.** Arms multiply by the
/// number of places the enclosing function is inlined into: the render write has
/// two call sites and affords nine arms for +1,872 B. `DocArena::alloc_children`
/// once afforded exactly **one** — a second arm crossed an inliner threshold and
/// cost **+179 KB of `.text`** — because it was `#[inline]` into a
/// `DocArena::concat` that was itself folded into 1,233 sites. Splitting `concat`
/// into an inlined dispatch over `#[inline(never)]` arms retired that multiplier.
/// Re-measure `.text` before adding an arm — the number moves with what the
/// enclosing function's own inlining is doing, not with this list.
///
/// ⚠️ **First ask whether the length still reaches the `match` at run time.**
/// `alloc_children` carried a ladder to `[2, 3]` on a census saying 65% of child
/// ranges hold two ids, and that same `concat` split then routed every two-child
/// range through a caller that passes a **literal** `&[a, b]` — where the length
/// is a compile-time constant and the arm folds whether or not it is written. The
/// ladder was measuring dispatch overhead on the *remaining* callers. Removing it
/// outright is `instructions:u` **−0.43…−0.52%** on four real corpora. A census of
/// lengths is not a census of the lengths this `match` sees; take the second one,
/// per caller, and re-take it after anything upstream re-routes.
///
/// ⚠️ **An arm is an instruction claim, and instructions is the only channel that
/// can grade it.** The ladder's earlier rungs were quoted as `cycles:u` wins that
/// do not survive an instrument that samples **code layout** (four builds a side
/// differing in the size of a function nothing calls — not four builds differing
/// in a hash constant, which leaves layout untouched, and not a null of
/// byte-identical copies, which shares one layout and so cannot fail). Under that
/// instrument the whole `alloc_children` ladder is cycles-flat inside a ±0.2%
/// resolution. Instructions, by contrast, are layout-invariant to **0.000%** and
/// resolve to ~0.002%: quote a rung there, with its per-side spread, and treat any
/// sub-1% cycles figure attached to an arm list as unmeasured.
///
/// ⚠️ **The constant is the lever, not the call count.** `write_indentation`
/// spells this mechanism by hand, and its ladder priced the difference: turning
/// its per-level one-byte pushes into a single run-slice call — the change that
/// removes the most *calls* — is worth ~0.03% of a run, while naming the short
/// depths as constant-length arms on top of it is worth ~0.2%. A runtime-length
/// copy costs about the same whether it moves one byte or four, so collapsing a
/// per-byte loop buys little; the win is in the length becoming a constant. That
/// site keeps its own `match` rather than calling this macro because its arms
/// each need a *different* value (a tab run of the matched length), and the
/// re-slice spelling this macro warns against stays worse even when the source
/// string and the index are both compile-time constants.
macro_rules! specialize_short_len {
	($len:expr, [$($k:literal),* $(,)?], $copy:expr) => {
		match $len {
			$($k => $copy,)*
			_ => $copy,
		}
	};
}

pub(crate) use specialize_short_len;

/// Stack buffer for assembling a node's doc parts before handing them to
/// `DocArena::concat` / `fill`. Language printers build one such `Vec<DocId>` per
/// AST node — collectively a top format-phase allocation source — yet most nodes
/// have only a handful of parts, so the common case stays on the stack and only
/// larger nodes spill. Shared by the TS chain / binary-operator printers and the
/// Svelte template printer; `DocId` is `Copy` and 4 bytes → 32-byte inline buffer.
///
/// Most assemblies hold one or two parts, and a one-part concat is its part — so parts
/// produced one at a time go through `DocArena::concat_iter`, which pulls three before
/// opening a buffer, and a site whose count is decidable at the site pairs or returns
/// directly. A `DocBuf` is for the site that genuinely accumulates.
pub type DocBuf = smallvec::SmallVec<[arena::DocId; 8]>;

// Arena render
#[cfg(test)]
pub use arena_render::arena_print_doc;
pub use arena_render::{
    arena_measure_doc_flat_resolved, arena_print_css_doc_into,
    arena_print_doc_with_indent_resolved_into,
    arena_print_doc_with_indent_resolved_preserve_whitespace_into,
};
pub use arena_render_flat::arena_try_print_flat_into;

#[cfg(test)]
use arena_fits::arena_fits;
pub use chain_share::{ChainShareStore, ShareKey, SharedBuild};

#[cfg(test)]
mod arena_tests {
    use super::arena::{DocArena, DocId};
    use super::arena_render::arena_print_doc_with_indent_and_render;
    use super::render_config::RenderConfig;
    #[cfg(feature = "_internal_comment_check")]
    use super::render_config::RenderPurpose;
    use super::*;

    /// Test helper: render with explicit width/indent overrides. Wraps the internal
    /// [`arena_print_doc_with_indent_and_render`] for compactness.
    fn render_test(arena: &DocArena, doc: DocId, render: &RenderConfig) -> String {
        arena_print_doc_with_indent_and_render(arena, doc, 0, 0, render)
    }

    /// Test helper: render with default widths.
    fn render_default(arena: &DocArena, doc: DocId) -> String {
        arena_print_doc(arena, doc)
    }

    /// Test helper: render with explicit `print_width`, default indent.
    fn render_pw(arena: &DocArena, doc: DocId, print_width: usize) -> String {
        let render = RenderConfig {
            print_width,
            ..RenderConfig::default()
        };
        render_test(arena, doc, &render)
    }

    /// Test helper: render with explicit `print_width` and 2-space indent
    /// (matches the old `indent: "  "` test setup).
    fn render_pw_spaces(arena: &DocArena, doc: DocId, print_width: usize) -> String {
        let render = RenderConfig {
            print_width,
            indent: "  ",
            keeps_escaped_whitespace: false,
            opens_on_indentation: false,
            #[cfg(feature = "_internal_comment_check")]
            purpose: RenderPurpose::Output,
        };
        render_test(arena, doc, &render)
    }

    /// Test helper: render with explicit `print_width` and tab indent.
    fn render_pw_tab(arena: &DocArena, doc: DocId, print_width: usize) -> String {
        let render = RenderConfig {
            print_width,
            indent: "\t",
            keeps_escaped_whitespace: false,
            opens_on_indentation: false,
            #[cfg(feature = "_internal_comment_check")]
            purpose: RenderPurpose::Output,
        };
        render_test(arena, doc, &render)
    }

    #[test]
    fn test_text_width_precompute_clamps_below_flag() {
        use super::arena::DocNode;
        use super::types::{CachedWidth, TEXT_WIDTH_NEWLINE_FLAG};

        let cached = |s: &str| {
            let arena = DocArena::new();
            let id = arena.text_pooled(s);
            let nodes = arena.borrow_nodes();
            let DocNode::Text(t) = &nodes[id.index()] else {
                panic!("expected text node");
            };
            t.cached_width()
        };

        const MAX_CACHEABLE: u16 = TEXT_WIDTH_NEWLINE_FLAG - 1; // one below the flag

        // Width 32,766 (16,383 CJK × 2): the widest text one below the clamp.
        assert_eq!(
            cached(&"中".repeat(16_383)),
            CachedWidth::Width(MAX_CACHEABLE - 1)
        );
        // Width 32,768 would set TEXT_WIDTH_NEWLINE_FLAG; must clamp.
        assert_eq!(
            cached(&"中".repeat(16_384)),
            CachedWidth::Width(MAX_CACHEABLE)
        );
        // Width 65,536+ would wrap under a bare `as u16` (→ "always fits");
        // must clamp instead.
        assert_eq!(
            cached(&"中".repeat(40_000)),
            CachedWidth::Width(MAX_CACHEABLE)
        );
        // Newline-bearing text is flagged, with its FIRST line's width beside
        // the flag — the tail is never measured, and a first line as wide as
        // the flag clamps like a single line.
        assert_eq!(cached("中\n中"), CachedWidth::HasNewline { first_width: 2 });
        assert_eq!(
            cached("a\tb\n中中中中"),
            CachedWidth::HasNewline { first_width: 4 }
        );
        assert_eq!(
            cached(&("中".repeat(16_384) + "\nx")),
            CachedWidth::HasNewline {
                first_width: MAX_CACHEABLE
            }
        );
    }

    // `MultilineText::first_width` precomputes the first line's visual width with
    // the same clamp below `TEXT_WIDTH_NEWLINE_FLAG` as `pooled_text_width`
    // (`arena/primitives.rs`'s `multiline_text`). No corpus reaches the clamp — it needs a
    // ~32k-column first line — so this is the only gate over that arm (mutation
    // survivor: the `- 1` in the clamp).
    #[test]
    fn test_multiline_first_width_precompute_clamps_below_flag() {
        use super::arena::DocNode;
        use super::types::TEXT_WIDTH_NEWLINE_FLAG;

        let a = DocArena::new();
        let first_width = |s: &str| {
            let id = a.multiline_text(s);
            let nodes = a.borrow_nodes();
            let DocNode::MultilineText { first_width, .. } = &nodes[id.index()] else {
                panic!("expected multiline-text node");
            };
            *first_width
        };

        const MAX_CACHEABLE: u16 = TEXT_WIDTH_NEWLINE_FLAG - 1; // one below the flag

        // Ordinary first lines carry their exact visual width (tabs = TAB_WIDTH).
        assert_eq!(first_width("abcd\ntail"), 4);
        assert_eq!(first_width("a\tb\ntail"), 4);
        // First line 32,766 cols (16,383 CJK × 2): one below the clamp.
        assert_eq!(
            first_width(&("中".repeat(16_383) + "\ntail")),
            MAX_CACHEABLE - 1
        );
        // First line 32,768 cols would set TEXT_WIDTH_NEWLINE_FLAG; must clamp.
        assert_eq!(
            first_width(&("中".repeat(16_384) + "\ntail")),
            MAX_CACHEABLE
        );
        // Only the first line is measured; a wide continuation line is irrelevant.
        assert_eq!(first_width(&format!("ok\n{}", "中".repeat(40_000))), 2);
    }

    #[test]
    fn test_static_text_width_cached_via_static_cache() {
        use super::arena::DocNode;
        use super::types::CachedWidth;

        let cached_static = |arena: &DocArena, s: &'static str| {
            let id = arena.text(s);
            let nodes = arena.borrow_nodes();
            let DocNode::Text(t) = &nodes[id.index()] else {
                panic!("expected text node");
            };
            t.cached_width()
        };

        let mut a = DocArena::new();
        // Statics always carry a real cached width — first sighting (cache miss)
        // and repeat (cache hit) agree.
        assert_eq!(cached_static(&a, ",="), CachedWidth::Width(2));
        assert_eq!(cached_static(&a, ",="), CachedWidth::Width(2));
        // A newline-bearing static routes to the flagged first-line width
        // through the same cache, exactly like pooled text.
        assert_eq!(
            cached_static(&a, "a\nb"),
            CachedWidth::HasNewline { first_width: 1 }
        );
        // The cache survives reset() (entries key on 'static addresses):
        // the next document still reads real widths, including the flag.
        a.reset();
        assert_eq!(cached_static(&a, ",="), CachedWidth::Width(2));
        assert_eq!(
            cached_static(&a, "a\nb"),
            CachedWidth::HasNewline { first_width: 1 }
        );
        // The empty() fast path bypasses the cache with a constant width 0,
        // which must agree with what the cache would compute.
        assert_eq!(cached_static(&a, ""), CachedWidth::Width(0));
    }

    #[test]
    fn test_static_text_node_interned_per_document() {
        let mut a = DocArena::new();
        // A fresh arena holds the prelude (the singletons and the hottest
        // statics at fixed ids) and nothing else.
        let prelude = a.borrow_nodes().len();

        // A prelude member is a fixed id and allocates nothing.
        let comma_1 = a.text(",");
        let comma_2 = a.text(",");
        assert_eq!(comma_1, comma_2);
        assert_ne!(comma_1, a.text(";"));
        assert_eq!(a.empty(), a.empty());
        assert_eq!(a.borrow_nodes().len(), prelude);
        // Repeated statics beyond the prelude share one node per document.
        let kw_1 = a.text("const");
        let kw_2 = a.text("const");
        assert_eq!(kw_1, kw_2);
        assert_eq!(kw_1.index(), prelude);
        // A different static gets its own node.
        let other = a.text("export");
        assert_ne!(kw_1, other);
        assert_eq!(a.borrow_nodes().len(), prelude + 2);

        // reset() re-seeds the prelude (its ids are the same in every document)
        // and invalidates every interned node beyond it: the next document
        // re-allocs rather than returning a prior document's id, and interning
        // resumes within it.
        a.reset();
        assert_eq!(a.borrow_nodes().len(), prelude);
        assert_eq!(a.text(","), comma_1);
        let kw_3 = a.text("const");
        assert_eq!(kw_3.index(), prelude);
        assert_eq!(a.text("const"), kw_3);
    }

    #[test]
    fn test_singleton_nodes_interned_per_document() {
        let mut a = DocArena::new();

        // Each Line kind shares one node per document; kinds stay distinct.
        let normal = a.line();
        assert_eq!(a.line(), normal);
        let soft = a.softline();
        let hard = a.hardline();
        let literal = a.literalline();
        assert_ne!(normal, soft);
        assert_ne!(soft, hard);
        assert_ne!(hard, literal);
        assert_eq!(a.softline(), soft);
        assert_eq!(a.hardline(), hard);
        assert_eq!(a.literalline(), literal);
        // LineSuffixBoundary and BreakParent are singletons too.
        let lsb = a.line_suffix_boundary();
        assert_eq!(a.line_suffix_boundary(), lsb);
        let bp = a.break_parent();
        assert_eq!(a.break_parent(), bp);
        assert_ne!(lsb, bp);
        // Every singleton is a prelude node: nothing was allocated.
        assert_eq!(a.borrow_nodes().len(), DocArena::new().borrow_nodes().len());

        // reset() re-seeds the prelude, so every singleton keeps its id across
        // documents.
        a.reset();
        assert_eq!(a.line(), normal);
        assert_eq!(a.softline(), soft);
        assert_eq!(a.hardline(), hard);
        assert_eq!(a.literalline(), literal);
        assert_eq!(a.line_suffix_boundary(), lsb);
        assert_eq!(a.break_parent(), bp);
    }

    #[test]
    fn test_arena_simple_text() {
        let a = DocArena::new();
        let doc = a.text("hello");
        assert_eq!(render_default(&a, doc), "hello");
    }

    #[test]
    fn test_arena_concat() {
        let a = DocArena::new();
        let doc = a.concat(&[a.text("hello"), a.text(" "), a.text("world")]);
        assert_eq!(render_default(&a, doc), "hello world");
    }

    /// The four arms of `concat` — empty, single, pair, and the general slice —
    /// render identically to their contents, and the two degenerate ones return
    /// an existing `DocId` rather than allocating a `Concat` node. The arms are
    /// separate functions (an inlined dispatch over out-of-line allocating
    /// arms), so the boundaries between them are worth pinning directly.
    #[test]
    fn test_arena_concat_arms() {
        let a = DocArena::new();
        let t = a.text("x");

        assert_eq!(a.concat(&[]), a.empty());
        assert_eq!(a.concat(&[t]), t);
        assert_eq!(render_default(&a, a.concat(&[])), "");
        assert_eq!(render_default(&a, a.concat(&[t])), "x");
        assert_eq!(
            render_default(&a, a.concat(&[a.text("a"), a.text("b")])),
            "ab"
        );
        assert_eq!(
            render_default(&a, a.concat(&[a.text("a"), a.text("b"), a.text("c")])),
            "abc"
        );

        // A pair and a 3+ slice both allocate, and each child range resolves to
        // its own children — the pair arm builds its slice itself, so a shared
        // or mis-sized range would surface here and nowhere else in this crate.
        let pair = a.concat(&[a.text("1"), a.text("2")]);
        let triple = a.concat(&[a.text("3"), a.text("4"), a.text("5")]);
        assert_ne!(pair, triple);
        assert_eq!(render_default(&a, pair), "12");
        assert_eq!(render_default(&a, triple), "345");
    }

    #[test]
    fn test_arena_line_in_flat_mode_fits() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("a"), a.line(), a.text("b")]));
        assert_eq!(render_pw_tab(&a, doc, 10), "a b");
    }

    #[test]
    fn test_arena_line_in_break_mode() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("hello"), a.line(), a.text("world")]));
        assert_eq!(render_pw_tab(&a, doc, 8), "hello\nworld");
    }

    #[test]
    fn test_arena_hardline() {
        let a = DocArena::new();
        let doc = a.concat(&[a.text("a"), a.hardline(), a.text("b")]);
        assert_eq!(render_pw_tab(&a, doc, 100), "a\nb");
    }

    #[test]
    fn test_arena_softline() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("a"), a.softline(), a.text("b")]));
        assert_eq!(render_pw_tab(&a, doc, 10), "ab");
    }

    #[test]
    fn test_arena_indent() {
        let a = DocArena::new();
        let inner = a.concat(&[a.hardline(), a.text("child")]);
        let doc = a.concat(&[a.text("parent"), a.indent(inner)]);
        assert_eq!(render_pw_tab(&a, doc, 80), "parent\n\tchild");
    }

    #[test]
    fn test_arena_group_with_indent() {
        let a = DocArena::new();
        let inner = a.concat(&[a.line(), a.text("content")]);
        let indented = a.indent(inner);
        let doc = a.group(a.concat(&[a.text("("), indented, a.line(), a.text(")")]));

        assert_eq!(render_pw_spaces(&a, doc, 20), "( content )");

        let a2 = DocArena::new();
        let inner2 = a2.concat(&[a2.line(), a2.text("content")]);
        let indented2 = a2.indent(inner2);
        let doc2 = a2.group(a2.concat(&[a2.text("("), indented2, a2.line(), a2.text(")")]));

        assert_eq!(render_pw_spaces(&a2, doc2, 8), "(\n  content\n)");
    }

    #[test]
    fn test_arena_if_break() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[
            a.text("("),
            a.if_break(a.text(",\n"), a.text(", ")),
            a.text(")"),
        ]));

        assert_eq!(render_pw_tab(&a, doc, 20), "(, )");
    }

    #[test]
    fn test_arena_dedent() {
        let a = DocArena::new();
        let inner = a.concat(&[a.hardline(), a.text("back-to-level0")]);
        let dedented = a.dedent(inner);
        let doc = a.indent(a.concat(&[
            a.text("level1"),
            a.hardline(),
            a.text("still-level1"),
            dedented,
        ]));
        assert_eq!(
            render_pw_tab(&a, doc, 80),
            "level1\n\tstill-level1\nback-to-level0"
        );
    }

    #[test]
    fn test_arena_multiline_text() {
        // Renders each `\n` as a hardline: first line in place, the rest broken.
        let a = DocArena::new();
        let doc = a.multiline_text("L0\nL1\nL2");
        assert_eq!(render_pw_tab(&a, doc, 100), "L0\nL1\nL2");

        // Output-identical to the per-line `concat([text, hardline, …])` it replaces.
        let a2 = DocArena::new();
        let concat = a2.concat(&[
            a2.text("L0"),
            a2.hardline(),
            a2.text("L1"),
            a2.hardline(),
            a2.text("L2"),
        ]);
        assert_eq!(render_pw_tab(&a2, concat, 100), "L0\nL1\nL2");
    }

    #[test]
    fn test_arena_multiline_text_context_indent() {
        // The node's reason for existing: the first line trails the preceding
        // content in place, every continuation line picks up the enclosing
        // indent level via its hardline.
        let a = DocArena::new();
        let doc = a.concat(&[a.text("parent"), a.indent(a.multiline_text("a\nb\nc"))]);
        assert_eq!(render_pw_tab(&a, doc, 80), "parenta\n\tb\n\tc");
    }

    #[test]
    fn test_arena_multiline_text_forces_break() {
        // Contains hardlines ⇒ `will_break`, so an enclosing group breaks without
        // a fits check — even at a width where the flat form would fit.
        let a = DocArena::new();
        let ml = a.multiline_text("a\nb");
        assert!(a.will_break(ml));
        let doc = a.group(a.concat(&[a.text("x"), a.line(), ml]));
        // Broke: the `line` is a newline ("x\na\nb"), not a space ("x a\nb").
        assert_eq!(render_pw_tab(&a, doc, 100), "x\na\nb");
    }

    #[test]
    fn test_arena_multiline_text_remove_lines() {
        // `remove_lines` must NOT touch a `MultilineText`: its `\n`s are hard lines, and
        // prettier's `removeLinesFn` gates on `!doc.hard` precisely so content that must
        // break still breaks.
        let a = DocArena::new();
        let flat = a.remove_lines(a.multiline_text("/*a\n b\n c*/"));
        assert_eq!(render_default(&a, flat), "/*a\n b\n c*/");
    }

    /// The glue this guards against, in the shape that shows it.
    ///
    /// The old behavior joined the lines with no separator, and the case above CANNOT see
    /// that: every line of `/*a\n b\n c*/` already starts with a space, so dropping the
    /// newlines still rendered `/*a b c*/` — which reads fine. Only a body whose lines
    /// would FUSE reveals it, so pin one.
    #[test]
    fn test_arena_multiline_text_remove_lines_does_not_glue_words() {
        let a = DocArena::new();
        let flat = a.remove_lines(a.multiline_text("/*text1\ntext2*/"));
        assert_eq!(
            render_default(&a, flat),
            "/*text1\ntext2*/",
            "flattening must not fuse `text1` and `text2` into `text1text2`"
        );
    }

    /// A hard line survives; a soft/normal one does not. The whole contract in one case.
    #[test]
    fn test_arena_remove_lines_keeps_hard_drops_soft_and_normal() {
        let a = DocArena::new();
        // Normal → space, soft → nothing: the flattening `remove_lines` really does do.
        let soft_and_normal = a.concat(&[
            a.text("a"),
            a.line(),
            a.text("b"),
            a.softline(),
            a.text("c"),
        ]);
        assert_eq!(render_default(&a, a.remove_lines(soft_and_normal)), "a bc");

        // Hard and literal → untouched, because removing one deletes a required newline.
        let hard = a.concat(&[a.text("a"), a.hardline(), a.text("b")]);
        assert_eq!(render_default(&a, a.remove_lines(hard)), "a\nb");
        let literal = a.concat(&[a.text("a"), a.literalline(), a.text("b")]);
        assert_eq!(render_default(&a, a.remove_lines(literal)), "a\nb");
    }

    /// Atomizing a `conditional_group` must yield its *least*-expanded state — what
    /// prettier's re-render at `printWidth: Infinity` would pick.
    ///
    /// The states are dead once every line is flattened. Keeping them let render fall
    /// through to the most-expanded one at the real width and emit its separators as
    /// literal spaces (`fn( a, b )`) — the template-interpolation bug this guards.
    #[test]
    fn test_arena_atomize_collapses_conditional_group() {
        let a = DocArena::new();
        let flat = a.concat(&[
            a.text("fn("),
            a.text("a"),
            a.text(", "),
            a.text("b"),
            a.text(")"),
        ]);
        let expanded = a.concat(&[
            a.text("fn("),
            a.indent(a.concat(&[a.line(), a.text("a"), a.text(","), a.line(), a.text("b")])),
            a.line(),
            a.text(")"),
        ]);
        let cg = a.conditional_group(&[flat, expanded]);

        // Far too narrow for any state to fit — without the collapse, render picks the
        // most-expanded state and its flattened `line`s surface as spaces.
        assert_eq!(render_pw_tab(&a, a.atomize(cg), 5), "fn(a, b)");
    }

    /// **The contract of `atomize`, asserted directly: the result renders
    /// identically at every width.**
    ///
    /// It emulates prettier's re-render at `printWidth: Infinity`, so width must stop
    /// being an input. Any node where flattening disagrees with "what would infinite width
    /// print?" shows up here as a width-dependent string — which is precisely how the
    /// `conditional_group` bug behaved (`fn(a, b)` wide, `fn( a, b )` narrow) while every
    /// external gate stayed green: the output was still idempotent, still reparsed, and
    /// still dropped no comment, so only a prettier diff could see it.
    ///
    /// Prefer extending this over adding another single-width case — a new doc shape gets
    /// graded at every width for free.
    #[test]
    fn test_arena_atomize_is_width_invariant() {
        let a = DocArena::new();
        let inner_cg = a.conditional_group(&[
            a.concat(&[a.text("g("), a.text("x"), a.text(")")]),
            a.concat(&[
                a.text("g("),
                a.indent(a.concat(&[a.line(), a.text("x")])),
                a.line(),
                a.text(")"),
            ]),
        ]);
        let shapes: &[(&str, DocId)] = &[
            ("conditional_group", {
                let flat = a.concat(&[
                    a.text("fn("),
                    a.text("a"),
                    a.text(", "),
                    a.text("b"),
                    a.text(")"),
                ]);
                let expanded = a.concat(&[
                    a.text("fn("),
                    a.indent(a.concat(&[
                        a.line(),
                        a.text("a"),
                        a.text(","),
                        a.line(),
                        a.text("b"),
                    ])),
                    a.line(),
                    a.text(")"),
                ]);
                a.conditional_group(&[flat, expanded])
            }),
            (
                "nested conditional_group",
                a.concat(&[a.text("outer("), inner_cg, a.text(")")]),
            ),
            (
                "plain group",
                a.group(a.concat(&[a.text("a"), a.line(), a.text("b")])),
            ),
            (
                "group_break",
                a.group_break(a.concat(&[a.text("a"), a.line(), a.text("b")])),
            ),
            (
                "if_break",
                a.group(a.concat(&[a.text("a"), a.if_break(a.text("B"), a.text("F"))])),
            ),
            (
                "fill",
                a.fill(&[a.text("a"), a.line(), a.text("b"), a.line(), a.text("c")]),
            ),
            (
                "hardline",
                a.concat(&[a.text("a"), a.hardline(), a.text("b")]),
            ),
            (
                "indent + softline",
                a.indent(a.concat(&[a.softline(), a.text("a"), a.softline(), a.text("b")])),
            ),
        ];

        for &(label, doc) in shapes {
            let flat = a.atomize(doc);
            let wide = render_pw_tab(&a, flat, 10_000);
            for width in [1, 2, 5, 13, 40, 100] {
                assert_eq!(
                    render_pw_tab(&a, flat, width),
                    wide,
                    "{label}: atomized doc rendered differently at width {width} than at infinite width"
                );
            }
            assert!(
                !wide.contains('\n'),
                "{label}: atomized doc kept a newline: {wide:?}"
            );
        }
    }

    #[test]
    fn test_arena_fill_all_fit() {
        let a = DocArena::new();
        let doc = a.fill(&[a.text("a"), a.line(), a.text("b"), a.line(), a.text("c")]);
        assert_eq!(render_pw_tab(&a, doc, 20), "a b c");
    }

    #[test]
    fn test_arena_fill_greedy_packing() {
        let a = DocArena::new();
        let doc = a.fill(&[a.text("aa"), a.line(), a.text("bb"), a.line(), a.text("cc")]);
        assert_eq!(render_pw_tab(&a, doc, 6), "aa bb\ncc");
    }

    #[test]
    fn test_arena_fill_long_comma_list() {
        let a = DocArena::new();
        let doc = a.fill(&[
            a.text("aaaa"),
            a.concat(&[a.text(","), a.line()]),
            a.text("bbbb"),
            a.concat(&[a.text(","), a.line()]),
            a.text("cccc"),
            a.concat(&[a.text(","), a.line()]),
            a.text("dddd"),
        ]);
        assert_eq!(render_pw_tab(&a, doc, 15), "aaaa, bbbb,\ncccc, dddd");
    }

    #[test]
    fn test_arena_fill_indented() {
        let a = DocArena::new();
        let doc = a.indent(a.fill(&[
            a.text("1"),
            a.concat(&[a.text(","), a.line()]),
            a.text("2"),
            a.concat(&[a.text(","), a.line()]),
            a.text("3"),
            a.concat(&[a.text(","), a.line()]),
            a.text("4"),
            a.concat(&[a.text(","), a.line()]),
            a.text("5"),
            a.concat(&[a.text(","), a.line()]),
            a.text("6"),
            a.concat(&[a.text(","), a.line()]),
            a.text("7"),
            a.concat(&[a.text(","), a.line()]),
            a.text("8"),
        ]));

        let render = RenderConfig {
            print_width: 12,
            indent: "\t",
            keeps_escaped_whitespace: false,
            opens_on_indentation: false,
            #[cfg(feature = "_internal_comment_check")]
            purpose: RenderPurpose::Output,
        };
        assert_eq!(render_test(&a, doc, &render), "1, 2, 3, 4,\n\t5, 6, 7, 8");
    }

    #[test]
    fn test_arena_join() {
        let a = DocArena::new();
        let docs = vec![a.text("a"), a.text("b"), a.text("c")];
        let doc = a.join(docs, ", ");
        assert_eq!(render_default(&a, doc), "a, b, c");
    }

    #[test]
    fn test_arena_join_empty() {
        let a = DocArena::new();
        let docs: Vec<_> = vec![];
        let doc = a.join(docs, ", ");
        assert_eq!(render_default(&a, doc), "");
    }

    #[test]
    fn test_arena_join_doc_with_line() {
        let a = DocArena::new();
        let sep = a.line();
        let docs = vec![a.text("a"), a.text("b"), a.text("c")];
        let joined = a.join_doc(docs, sep);
        let doc = a.group(joined);

        assert_eq!(render_pw(&a, doc, 20), "a b c");

        let a2 = DocArena::new();
        let sep2 = a2.line();
        let docs2 = vec![a2.text("a"), a2.text("b"), a2.text("c")];
        let joined2 = a2.join_doc(docs2, sep2);
        let doc2 = a2.group(joined2);

        assert_eq!(render_pw(&a2, doc2, 3), "a\nb\nc");
    }

    #[test]
    fn test_arena_parens() {
        let a = DocArena::new();
        let doc = a.parens(a.text("x"));
        assert_eq!(render_default(&a, doc), "(x)");
    }

    #[test]
    fn test_arena_brackets() {
        let a = DocArena::new();
        let doc = a.brackets(a.text("0"));
        assert_eq!(render_default(&a, doc), "[0]");
    }

    #[test]
    fn test_arena_braces() {
        let a = DocArena::new();
        let doc = a.braces(a.text("a: 1"));
        assert_eq!(render_default(&a, doc), "{a: 1}");
    }

    #[test]
    fn test_arena_indent_line() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("prefix"), a.indent_line(a.text("indented"))]));
        assert_eq!(render_pw_spaces(&a, doc, 10), "prefix\n  indented");
    }

    #[test]
    fn test_arena_indent_softline_flat() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("a"), a.indent_softline(a.text("b"))]));
        assert_eq!(render_pw_spaces(&a, doc, 20), "ab");
    }

    #[test]
    fn test_arena_fill_wraps_last_item_at_101() {
        let a = DocArena::new();
        let items = [
            "a0000000000",
            "a1111111111",
            "a2222222222",
            "a3333333333",
            "a4444444444",
            "a5555555555",
            "a6666666666666666",
        ];

        let mut parts = Vec::new();
        for (i, item) in items.iter().enumerate() {
            parts.push(a.text(item));
            if i < items.len() - 1 {
                parts.push(a.concat(&[a.text(","), a.line()]));
            }
        }

        let doc = a.fill(&parts);
        let render = RenderConfig {
            print_width: 100,
            indent: "\t",
            keeps_escaped_whitespace: false,
            opens_on_indentation: false,
            #[cfg(feature = "_internal_comment_check")]
            purpose: RenderPurpose::Output,
        };

        let start_column = 6;
        let indent_level = 3;
        let output =
            arena_print_doc_with_indent_and_render(&a, doc, start_column, indent_level, &render);

        assert!(
            !output.contains("a5555555555, a6666666666666666"),
            "Last item should wrap"
        );
        assert!(
            output.contains("a5555555555,\n\t\t\ta6666666666666666"),
            "Expected last item on own line. Got:\n{output}"
        );
    }

    #[test]
    fn test_arena_join_single() {
        let a = DocArena::new();
        let docs = vec![a.text("a")];
        let doc = a.join(docs, ", ");
        assert_eq!(render_default(&a, doc), "a");
    }

    #[test]
    fn test_arena_join_doc_with_comma_line() {
        let a = DocArena::new();
        let sep = a.concat(&[a.text(","), a.line()]);
        let docs = vec![a.text("item1"), a.text("item2"), a.text("item3")];
        let joined = a.join_doc(docs, sep);
        let doc = a.group(joined);

        assert_eq!(render_pw(&a, doc, 30), "item1, item2, item3");

        let a2 = DocArena::new();
        let sep2 = a2.concat(&[a2.text(","), a2.line()]);
        let docs2 = vec![a2.text("item1"), a2.text("item2"), a2.text("item3")];
        let joined2 = a2.join_doc(docs2, sep2);
        let doc2 = a2.group(joined2);

        assert_eq!(render_pw(&a2, doc2, 10), "item1,\nitem2,\nitem3");
    }

    // Regression guard for tsv's hardcoded `trailingComma: 'none'`: a bracketed
    // `join_doc` list gets inter-item commas but no trailing comma when it breaks.
    #[test]
    fn test_arena_join_doc_no_trailing_comma_in_brackets() {
        let a = DocArena::new();
        let sep = a.concat(&[a.text(","), a.line()]);
        let docs = vec![a.text("item1"), a.text("item2"), a.text("item3")];
        let joined = a.join_doc(docs, sep);
        let sl1 = a.softline();
        let inner = a.concat(&[sl1, joined]);
        let indented = a.indent(inner);
        let sl2 = a.softline();
        let doc = a.group(a.concat(&[a.text("["), indented, sl2, a.text("]")]));

        assert_eq!(render_pw_spaces(&a, doc, 30), "[item1, item2, item3]");

        let a2 = DocArena::new();
        let sep2 = a2.concat(&[a2.text(","), a2.line()]);
        let docs2 = vec![a2.text("item1"), a2.text("item2"), a2.text("item3")];
        let joined2 = a2.join_doc(docs2, sep2);
        let sl1_2 = a2.softline();
        let inner2 = a2.concat(&[sl1_2, joined2]);
        let indented2 = a2.indent(inner2);
        let sl2_2 = a2.softline();
        let doc2 = a2.group(a2.concat(&[a2.text("["), indented2, sl2_2, a2.text("]")]));

        // trailingComma: 'none' — no trailing comma when the list breaks
        assert_eq!(
            render_pw_spaces(&a2, doc2, 15),
            "[\n  item1,\n  item2,\n  item3\n]"
        );
    }

    #[test]
    fn test_arena_fill_single_item() {
        let a = DocArena::new();
        let doc = a.fill(&[a.text("hello")]);
        assert_eq!(render_default(&a, doc), "hello");
    }

    #[test]
    fn test_arena_fill_two_items() {
        let a = DocArena::new();
        let doc = a.fill(&[a.text("a"), a.line(), a.text("b")]);
        assert_eq!(render_pw_tab(&a, doc, 10), "a b");
    }

    #[test]
    fn test_arena_fill_none_fit() {
        let a = DocArena::new();
        let doc = a.fill(&[
            a.text("verylongitem1"),
            a.line(),
            a.text("verylongitem2"),
            a.line(),
            a.text("verylongitem3"),
        ]);
        assert_eq!(
            render_pw_tab(&a, doc, 15),
            "verylongitem1\nverylongitem2\nverylongitem3"
        );
    }

    #[test]
    fn test_arena_fill_with_indent() {
        let a = DocArena::new();
        let doc = a.indent(a.fill(&[
            a.text("aaa"),
            a.line(),
            a.text("bbb"),
            a.line(),
            a.text("ccc"),
        ]));
        assert_eq!(render_pw_tab(&a, doc, 10), "aaa bbb\n\tccc");
    }

    // ---------------------------------------------------------------------
    // Fill render policies — the per-fill layout flags on `DocContext`.
    //
    // Each is set by exactly one builder in `tsv_svelte`, and each was reachable only
    // through that crate's fixture suite: the crate that OWNS the render behavior had no
    // test for it, so a change here could only be graded a crate away. Every test below
    // renders the same fill parts twice, with the flag and without, so the assertion is
    // about the flag rather than about fills in general — a control that also documents
    // what the default fill does at the same site.
    // ---------------------------------------------------------------------

    /// `break_before_wide_flow`: the fill's trailing separator measures the *following*
    /// render-stack node as a whole FLAT unit, so a node that cannot fit flat after the
    /// separator drops to its own line intact. Without it the following node is measured in
    /// its inherited Break mode, where `arena_fits` short-circuits at the node's first
    /// internal line and wrongly reports a fit — packing it onto this line and breaking it
    /// in place instead.
    #[test]
    fn test_fill_break_before_wide_flow_measures_next_flat() {
        let a = DocArena::new();
        let parts = [a.text("word"), a.line()];
        let wide = a.group(a.concat(&[a.text("<AAAA"), a.softline(), a.text("BBBB>")]));
        let flow = a.with_context(
            a.fill(&parts),
            DocContext::default().with_break_before_wide_flow(true),
        );

        // 4 + 1 + 10 = 15 > 12, so the separator breaks and `wide` renders intact at column 0.
        assert_eq!(
            render_pw_tab(&a, a.concat(&[flow, wide]), 12),
            "word\n<AAAABBBB>"
        );
        // Control: the Break-mode short-circuit reports a fit, `wide` packs onto the word's
        // line, and it is the node's own content that breaks.
        assert_eq!(
            render_pw_tab(&a, a.concat(&[a.fill(&parts), wide]), 12),
            "word <AAAA\nBBBB>"
        );
    }

    /// The fill's last item is measured WITH the rest of the render stack (the default
    /// look-ahead): a node byte-glued to the last word belongs to its fit check, so the
    /// fill breaks in front of the word and the welded pair travels to the fresh line
    /// together rather than the tail riding past print width. The smallest welded unit —
    /// one word plus its glued tag — takes the same travel rule as any welded run.
    #[test]
    fn test_fill_last_item_measures_glued_rest() {
        let a = DocArena::new();
        let parts = [a.text("word")];
        let pad = a.text("PADDING");
        // Stands in for the Svelte `{tag}` this rule exists for — braces would read as
        // format arguments to clippy.
        let tag = a.text("[tag]");

        // `word[tag]` (9) does not fit the 5 columns after `PADDING`: the fill breaks in
        // front of `word` and the pair travels together.
        assert_eq!(
            render_pw_tab(&a, a.concat(&[pad, a.fill(&parts), tag]), 12),
            "PADDING\nword[tag]"
        );
        // At 16 the pair fits after the padding and packs.
        assert_eq!(
            render_pw_tab(&a, a.concat(&[pad, a.fill(&parts), tag]), 16),
            "PADDINGword[tag]"
        );
    }

    /// `glued_lead`: the fill's FIRST item is byte-glued to what precedes it, so the boundary
    /// in front of it carries no whitespace and the fresh-line drop would inject a rendered
    /// space. The head renders in place and the run breaks at its first *internal* whitespace
    /// boundary instead. Head only — every later item keeps the ordinary drop.
    #[test]
    fn test_fill_glued_lead_keeps_head_in_place() {
        let a = DocArena::new();
        let parts = [
            a.text("wwwwww"),
            a.line(),
            a.text("xxxx"),
            a.line(),
            a.text("y"),
        ];
        let glued = a.with_context(a.fill(&parts), DocContext::default().with_glued_lead(true));
        let pad = a.text("PADDING");

        // The head does not fit in the 5 remaining columns but does fit at column 0, so the
        // control drops it and fills on from the fresh line (`xxxx` rides beside it, `y` wraps);
        // the glued fill must not drop, since there is no break point there.
        assert_eq!(
            render_pw_tab(&a, a.concat(&[pad, glued]), 12),
            "PADDINGwwwwww\nxxxx y"
        );
        assert_eq!(
            render_pw_tab(&a, a.concat(&[pad, a.fill(&parts)]), 12),
            "PADDING\nwwwwww xxxx\ny"
        );
    }

    /// The mid-fill drop fills on from the fresh line: a newline-bearing text ends the line in
    /// the fits walk, so the pair check `[text, line, word]` returns fits without measuring the
    /// word; a word that then does not fit after the text's last line drops, and the separator
    /// after it is re-measured from the fresh line — the next item rides beside the word when the
    /// pair fits, and wraps beneath it otherwise. Isolating it unconditionally stranded `xx`.
    #[test]
    fn test_fill_mid_fill_drop_fills_from_fresh_line() {
        let a = DocArena::new();
        let multiline = a.text("c\nccccccc");
        let fits = [
            multiline,
            a.line(),
            a.text("wwwwww"),
            a.line(),
            a.text("xx"),
        ];
        let wraps = [
            multiline,
            a.line(),
            a.text("wwwwww"),
            a.line(),
            a.text("xxxxxx"),
        ];

        // `ccccccc wwwwww` is 14 > 12, so the word drops; `wwwwww xx` is 9 and packs.
        assert_eq!(
            render_pw_tab(&a, a.fill(&fits), 12),
            "c\nccccccc\nwwwwww xx"
        );
        // `wwwwww xxxxxx` is 13 > 12: the tail wraps beneath the dropped word.
        assert_eq!(
            render_pw_tab(&a, a.fill(&wraps), 12),
            "c\nccccccc\nwwwwww\nxxxxxx"
        );
    }

    /// A fill inside an `indent` whose line was opened OUTSIDE it (`f(⏎` + `indent(fill)`): the
    /// first item sits one level out from the fill's own line start, on a line holding only
    /// indentation. An item too wide for that line has no fresher line to drop to — a drop
    /// would trim the indentation and leave the line blank — so it renders in place. Both drop
    /// arms: Case 3 (more items behind it) and Case 1 (the fill's only item).
    #[test]
    fn test_fill_unfit_first_item_on_indentation_only_line_does_not_drop() {
        let a = DocArena::new();
        let wide = a.text("wwwwwwwwwwwwww");
        let shell = |fill: DocId| {
            a.indent(a.concat(&[
                a.text("f("),
                a.hardline(),
                a.indent(fill),
                a.hardline(),
                a.text(")"),
            ]))
        };
        let parts = [wide, a.line(), a.text("x")];
        assert_eq!(
            render_pw_tab(&a, shell(a.fill(&parts)), 8),
            "f(\n\twwwwwwwwwwwwww\n\t\tx\n\t)"
        );
        assert_eq!(
            render_pw_tab(&a, shell(a.fill(&[wide])), 8),
            "f(\n\twwwwwwwwwwwwww\n\t)"
        );
        // Control: content ahead of it on the line, the item still drops.
        let mid = a.concat(&[a.text("pp "), a.indent(a.fill(&parts))]);
        assert_eq!(render_pw_tab(&a, mid, 8), "pp\n\twwwwwwwwwwwwww\n\tx");
    }

    /// The fresh line an unfit item drops to is the one its separator would have opened: one
    /// level out from the fill's own where that separator is dedented. Both drop arms: with
    /// items behind it, and last.
    #[test]
    fn test_fill_mid_fill_drop_takes_the_separators_indent() {
        let a = DocArena::new();
        let render = |separator: DocId, tail: &[DocId]| {
            let mut parts = vec![a.text("c\nccccccc"), separator, a.text("wwwwww")];
            parts.extend(tail);
            render_pw_tab(&a, a.indent(a.fill(&parts)), 12)
        };
        let dedented = || a.dedent(a.line());
        let tail = [a.line(), a.text("xxxxxx")];
        assert_eq!(render(dedented(), &[]), "c\nccccccc\nwwwwww");
        assert_eq!(render(dedented(), &tail), "c\nccccccc\nwwwwww\n\txxxxxx");
        // Control: behind a plain separator the item drops to the fill's own line start.
        assert_eq!(render(a.line(), &[]), "c\nccccccc\n\twwwwww");
        assert_eq!(render(a.line(), &tail), "c\nccccccc\n\twwwwww\n\txxxxxx");
    }

    #[test]
    fn test_arena_indent_softline_break() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("a"), a.indent_softline(a.text("b"))]));
        assert_eq!(render_pw_spaces(&a, doc, 1), "a\n  b");
    }

    #[test]
    fn test_arena_indent_softline_in_parens() {
        let a = DocArena::new();
        let sl = a.softline();
        let doc = a.group(a.concat(&[
            a.text("fn("),
            a.indent_softline(a.text("arg1, arg2")),
            sl,
            a.text(")"),
        ]));

        assert_eq!(render_pw_spaces(&a, doc, 30), "fn(arg1, arg2)");

        let a2 = DocArena::new();
        let sl2 = a2.softline();
        let doc2 = a2.group(a2.concat(&[
            a2.text("fn("),
            a2.indent_softline(a2.text("arg1, arg2")),
            sl2,
            a2.text(")"),
        ]));

        assert_eq!(render_pw_spaces(&a2, doc2, 10), "fn(\n  arg1, arg2\n)");
    }

    #[test]
    fn test_arena_indent_line_fits() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("a"), a.indent_line(a.text("b"))]));
        assert_eq!(render_pw_spaces(&a, doc, 20), "a b");
    }

    #[test]
    fn test_arena_wrap_with_nested_content() {
        let a = DocArena::new();
        let inner = a.concat(&[a.text("a"), a.text(", "), a.text("b")]);
        let doc = a.brackets(inner);
        assert_eq!(render_default(&a, doc), "[a, b]");
    }

    #[test]
    fn test_arena_nested_wraps() {
        let a = DocArena::new();
        let inner = a.brackets(a.text("x"));
        let doc = a.braces(a.concat(&[a.text(" "), inner, a.text(" ")]));
        assert_eq!(render_default(&a, doc), "{ [x] }");
    }

    #[test]
    fn test_arena_line_in_break_mode_doesnt_fit() {
        let a = DocArena::new();
        let doc = a.group(a.concat(&[a.text("hello"), a.line(), a.text("world")]));
        assert_eq!(render_pw_tab(&a, doc, 8), "hello\nworld");
    }

    #[test]
    fn test_conditional_group_picks_first_fitting_state() {
        // Three plain-text states of decreasing width; the renderer tries them in
        // order and renders the first whose flat form fits the print width.
        fn build(a: &DocArena) -> DocId {
            a.conditional_group(&[
                a.text("WWWWWWWWWW"), // width 10
                a.text("MMMMM"),      // width 5
                a.text("SS"),         // width 2
            ])
        }
        let a = DocArena::new();
        let doc = build(&a);
        assert_eq!(render_pw(&a, doc, 20), "WWWWWWWWWW"); // first state fits
        assert_eq!(render_pw(&a, doc, 7), "MMMMM"); // only the 5-wide state fits
        assert_eq!(render_pw(&a, doc, 3), "SS"); // only the 2-wide state fits
        // Nothing fits → fall back to the last state.
        assert_eq!(render_pw(&a, doc, 1), "SS");
    }

    #[test]
    fn test_conditional_group_single_state() {
        // A lone state (no expanded states) renders directly.
        let a = DocArena::new();
        let doc = a.conditional_group(&[a.text("x")]);
        assert_eq!(render_pw(&a, doc, 1), "x");
    }

    #[test]
    fn test_gated_state_when_fits_admits_on_a_fitting_probe() {
        // The converse gate: a state that breaks onto the continuation line, admitted only
        // while its value (the probe) fits there. `x = ` + `vvvv(a)` (12 wide) flat;
        // broken after `=`, the value sits on a line one indent deeper (tab = 2).
        fn build(a: &DocArena) -> DocId {
            let value = a.concat(&[a.text("vvvv("), a.text("a"), a.text(")")]);
            let one_line = a.concat(&[a.text("x = "), value]);
            let hung = a.concat(&[a.text("x ="), a.indent(a.concat(&[a.hardline(), value]))]);
            let fallback = a.concat(&[a.text("x = "), a.text("vvvv("), a.hardline(), a.text("a)")]);
            a.conditional_group(&[one_line, a.gated_state_when_fits(value, hung), fallback])
        }
        let a = DocArena::new();
        let doc = build(&a);
        // Everything fits flat → state 0.
        assert_eq!(render_pw_tab(&a, doc, 12), "x = vvvv(a)");
        // Flat overflows, the value fits on the continuation line (2 + 7 = 9 ≤ 10) → hung.
        assert_eq!(render_pw_tab(&a, doc, 10), "x =\n\tvvvv(a)");
        // The value cannot fit there either (9 > 8) → the gate withdraws the state.
        assert_eq!(render_pw_tab(&a, doc, 8), "x = vvvv(\na)");
    }

    #[test]
    fn test_gated_state_when_own_line_overflows_measures_at_the_groups_level() {
        // `f(a): P<xxxxxx>;` in an indented block (tab = 2): the fallback breaks the parameters
        // out and closes them on the group's own line, `): P<xxxxxx>;` — 2 + 13 columns, the
        // `;` coming from the rest commands. The gate admits the settled state below that width
        // alone; a gate one level deeper would admit it a tab too soon.
        fn build(a: &DocArena) -> DocId {
            let ret = a.concat(&[
                a.text(": P<"),
                a.group(a.concat(&[a.softline(), a.text("xxxxxx"), a.softline()])),
                a.text(">"),
            ]);
            let params = a.concat(&[
                a.text("("),
                a.indent(a.concat(&[a.softline(), a.text("a")])),
                a.softline(),
                a.text(")"),
            ]);
            let plain = a.concat(&[params, ret]);
            let settled = a.group_break(a.concat(&[a.group(params), ret]));
            let probe = a.concat(&[a.text(")"), ret]);
            let signature = a.conditional_group(&[
                plain,
                a.gated_state_when_own_line_overflows(probe, settled),
                plain,
            ]);
            a.concat(&[
                a.text("{"),
                a.indent(a.concat(&[a.hardline(), a.text("f"), signature, a.text(";")])),
            ])
        }
        let a = DocArena::new();
        let doc = build(&a);
        assert_eq!(render_pw_tab(&a, doc, 18), "{\n\tf(a): P<xxxxxx>;");
        assert_eq!(
            render_pw_tab(&a, doc, 17),
            "{\n\tf(\n\t\ta\n\t): P<xxxxxx>;"
        );
        assert_eq!(
            render_pw_tab(&a, doc, 15),
            "{\n\tf(\n\t\ta\n\t): P<xxxxxx>;"
        );
        assert_eq!(render_pw_tab(&a, doc, 14), "{\n\tf(a): P<\n\txxxxxx\n\t>;");
    }

    #[test]
    fn test_measure_only_state_is_read_by_a_look_ahead_but_never_rendered() {
        // `x<…>` whose last state is the unbreakable `x<a>` for an enclosing look-ahead, but
        // whose no-fit render takes the broken state before it.
        fn build(a: &DocArena) -> DocId {
            let atomic = a.text("x<a>");
            let broken = a.group_break(a.concat(&[
                a.text("x<"),
                a.indent(a.concat(&[a.softline(), a.text("a")])),
                a.softline(),
                a.text(">"),
            ]));
            let list = a.conditional_group(&[atomic, broken, a.measure_only_state(atomic)]);
            a.group(a.concat(&[
                a.text("fn("),
                a.indent(a.concat(&[a.softline(), list])),
                a.softline(),
                a.text(")"),
            ]))
        }
        let a = DocArena::new();
        let doc = build(&a);
        assert_eq!(render_pw(&a, doc, 8), "fn(x<a>)");
        // The enclosing group breaks first and the list stays whole on its line (2 + 4 ≤ 7).
        assert_eq!(render_pw(&a, doc, 7), "fn(\n\tx<a>\n)");
        // The list cannot fit whole there (2 + 4 > 5); its broken state fits up to the `<`.
        assert_eq!(render_pw(&a, doc, 5), "fn(\n\tx<\n\t\ta\n\t>\n)");
        // Not even the line up to the `<` fits (2 + 2 > 3): no state fits, and the render
        // falls back to the broken state, never the measure-only atomic one.
        assert_eq!(render_pw(&a, doc, 3), "fn(\n\tx<\n\t\ta\n\t>\n)");
    }

    #[test]
    fn test_replace_subdoc_copies_the_path_and_shares_the_rest() {
        let a = DocArena::new();
        let target = a.text("t");
        let shared = a.group(a.concat(&[a.text("s"), a.line(), a.text("s")]));
        let root = a.concat(&[
            shared,
            a.indent(a.concat(&[a.text("<"), target, a.text(">")])),
        ]);
        let copy = a
            .replace_subdoc(root, target, a.text("u"))
            .expect("no keyed group on the path");
        assert_ne!(copy, root);
        assert_eq!(render_pw(&a, root, 80), "s s<t>");
        assert_eq!(render_pw(&a, copy, 80), "s s<u>");
        // Absent: the root itself.
        assert_eq!(a.replace_subdoc(shared, target, a.text("u")), Some(shared));
        // A keyed group on the path declines the swap.
        let keyed = a.group_with_id(a.concat(&[a.text("k"), target]));
        assert_eq!(a.replace_subdoc(keyed.doc(), target, a.text("u")), None);
        // So does a conditional group, whether the target sits in its first state or a
        // later one.
        let in_first = a.conditional_group(&[a.concat(&[a.text("c"), target]), a.text("d")]);
        assert_eq!(a.replace_subdoc(in_first, target, a.text("u")), None);
        let in_later = a.conditional_group(&[a.text("c"), a.concat(&[a.text("d"), target])]);
        assert_eq!(a.replace_subdoc(in_later, target, a.text("u")), None);
    }

    #[test]
    fn test_gated_state_admission_tracks_the_probe() {
        // A miniature member-chain hug window (see `DocNode::GatedState`):
        //   state 0 — everything flat:        `x.f().m({ aaaa })`   (17 wide)
        //   state 1 — gated hug:              `x.f().m({⏎  aaaa⏎})` (head 9 wide)
        //   state 2 — expanded fallback:      `x⏎  .f()⏎  m({ aaaa })`
        // The probe is the last group's flat form, `m({ aaaa })` (11 wide),
        // measured on a fresh line one indent level deeper (tab = 2 → 13
        // columns needed). The hug is admitted only while that line cannot
        // hold it — otherwise the fallback keeping the argument flat is the
        // settled form and must win.
        fn build(a: &DocArena) -> DocId {
            let last_flat = a.concat(&[a.text("m("), a.text("{ aaaa }"), a.text(")")]);
            let one_line = a.concat(&[a.text("x.f()."), last_flat]);
            let hug = a.concat(&[
                a.text("x.f()."),
                a.group_break(a.concat(&[
                    a.text("m({"),
                    a.indent(a.concat(&[a.hardline(), a.text("aaaa")])),
                    a.hardline(),
                    a.text("})"),
                ])),
            ]);
            let expanded = a.concat(&[
                a.text("x"),
                a.indent(a.concat(&[a.hardline(), a.text(".f()"), a.hardline(), last_flat])),
            ]);
            a.conditional_group(&[one_line, a.gated_state(last_flat, hug), expanded])
        }
        let a = DocArena::new();
        let doc = build(&a);
        // Everything fits flat → state 0.
        assert_eq!(render_pw_tab(&a, doc, 20), "x.f().m({ aaaa })");
        // Flat overflows, but the probe fits on the fallback's continuation
        // line (2 + 11 = 13 ≤ 14) → the hug is SKIPPED → expanded fallback.
        assert_eq!(render_pw_tab(&a, doc, 14), "x\n\t.f()\n\tm({ aaaa })");
        // Probe cannot fit (13 > 12) and the hug's head fits (9 ≤ 12) → hug.
        assert_eq!(render_pw_tab(&a, doc, 12), "x.f().m({\n\taaaa\n})");
        // Probe cannot fit AND the hug's head overflows (9 > 8) → fallback.
        assert_eq!(render_pw_tab(&a, doc, 8), "x\n\t.f()\n\tm({ aaaa })");
    }

    #[test]
    fn test_line_probe_measures_its_own_line_at_its_depth() {
        // A two-state group whose middle state is gated on a line two levels
        // below the group (one past the gate's own fresh line): `ab(cccc)` at +2
        // needs 2·2 + 8 = 12 columns, and the line ENDS there — the rest command
        // (`;`) is never charged to it. So at width 12 the probe fits (the
        // fallback is the settled form), and at 11 it overflows (the gated state
        // is admitted).
        fn build(a: &DocArena) -> DocId {
            let line = a.text("ab(cccc)");
            let gated = a.text("G");
            let fallback = a.text("FALLBACK-TOO-WIDE-TO-FIT");
            let group = a.conditional_group(&[
                a.text("FIRST-STATE-TOO-WIDE-TO-FIT"),
                a.gated_state(a.line_probe(1, line), gated),
                fallback,
            ]);
            a.concat(&[group, a.text(";")])
        }
        let a = DocArena::new();
        let doc = build(&a);
        assert_eq!(render_pw_tab(&a, doc, 12), "FALLBACK-TOO-WIDE-TO-FIT;");
        assert_eq!(render_pw_tab(&a, doc, 11), "G;");
        // With no extra level the same line is measured at +1: 2 + 8 = 10.
        let a = DocArena::new();
        let line = a.text("ab(cccc)");
        let group = a.conditional_group(&[
            a.text("FIRST-STATE-TOO-WIDE-TO-FIT"),
            a.gated_state(a.line_probe(0, line), a.text("G")),
            a.text("FALLBACK-TOO-WIDE-TO-FIT"),
        ]);
        let doc = a.concat(&[group, a.text(";")]);
        assert_eq!(render_pw_tab(&a, doc, 10), "FALLBACK-TOO-WIDE-TO-FIT;");
        assert_eq!(render_pw_tab(&a, doc, 9), "G;");
    }

    #[test]
    fn test_gated_first_state_passes_its_gate() {
        // A first state admitted only while its probe (6 wide) fits a fresh line one level
        // deeper (tab = 2 → 8 columns): the gate decides, never the contents' own width.
        fn build(a: &DocArena) -> DocId {
            a.conditional_group(&[
                a.gated_state_when_fits(a.text("pppppp"), a.text("AAAA")),
                a.text("BB"),
                a.text("C"),
            ])
        }
        let a = DocArena::new();
        let doc = build(&a);
        // The probe fits (2 + 6 ≤ 8) and so do the contents → the first state.
        assert_eq!(render_pw_tab(&a, doc, 8), "AAAA");
        // The probe overflows (8 > 7): refused though `AAAA` fits → the next state.
        assert_eq!(render_pw_tab(&a, doc, 7), "BB");
        // The converse gate: admitted only while the probe overflows.
        let a = DocArena::new();
        let doc = a.conditional_group(&[
            a.gated_state(a.text("pppppp"), a.text("AAAA")),
            a.text("BB"),
            a.text("C"),
        ]);
        assert_eq!(render_pw_tab(&a, doc, 8), "BB");
        assert_eq!(render_pw_tab(&a, doc, 7), "AAAA");
    }

    #[test]
    fn test_nested_gates_admit_only_when_every_gate_admits() {
        // A state gated twice, first or later in the ladder, at width 8 (tab = 2): each
        // probe fits up to 6 wide. The state is admitted only when both fit; either one
        // refusing alone refuses it.
        fn build(a: &DocArena, outer: usize, inner: usize, first: bool) -> DocId {
            const P: &str = "pppppppp";
            const Q: &str = "qqqqqqqq";
            let gated = a.gated_state_when_fits(
                a.text(&P[..outer]),
                a.gated_state_when_fits(a.text(&Q[..inner]), a.text("GG")),
            );
            if first {
                a.conditional_group(&[gated, a.text("BB"), a.text("C")])
            } else {
                a.conditional_group(&[a.text("FIRST-TOO-WIDE"), gated, a.text("C")])
            }
        }
        for (first, refused) in [(true, "BB"), (false, "C")] {
            for (outer, inner, expected) in [(6, 6, "GG"), (7, 6, refused), (6, 7, refused)] {
                let a = DocArena::new();
                let doc = build(&a, outer, inner, first);
                assert_eq!(
                    render_pw_tab(&a, doc, 8),
                    expected,
                    "first: {first}, outer: {outer}, inner: {inner}"
                );
            }
        }
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "a measure-only state cannot be first")]
    fn test_conditional_group_measure_only_first_panics() {
        let a = DocArena::new();
        let state = a.measure_only_state(a.text("x"));
        a.conditional_group(&[state, a.text("y"), a.text("z")]);
    }

    #[test]
    #[should_panic(expected = "conditional_group requires at least one state")]
    fn test_conditional_group_empty_panics() {
        let a = DocArena::new();
        a.conditional_group(&[]);
    }

    #[test]
    fn test_arena_tab_width_calculation() {
        fn indent_str_width(indent: &str, tab_width: usize) -> usize {
            indent
                .chars()
                .map(|ch| if ch == '\t' { tab_width } else { 1 })
                .sum()
        }
        assert_eq!(indent_str_width("\t", 2), 2);
        assert_eq!(indent_str_width("\t", 4), 4);
        assert_eq!(indent_str_width("  ", 2), 2);
        assert_eq!(indent_str_width("\t\t", 2), 4);
    }

    // --- arena_fits flat-width fast-path guards ---
    //
    // `flat_width` (arena_fits.rs) shortcuts break-free Flat subtrees with their
    // layout cell's width instead of walking them. The fast path and the slow walk
    // are two hand-maintained code paths that must stay byte-identical, so these
    // tests pin each per-variant arm: a future desync (a miscounted width, or a
    // Some/None that shortcuts a subtree that actually breaks) flips one of these
    // assertions rather than silently producing wrong layout.
    //
    // ⚠️ The cell is shared with `DocArena::will_break`, so each arm below pins
    // BOTH answers: a break verdict that leaked into a width cell, or a width arm
    // that softened a genuine forced break, shows up here as a flipped fit.

    /// Fit `doc` in `width` columns in Flat mode.
    fn fits_flat(a: &DocArena, doc: DocId, width: usize) -> bool {
        arena_fits(a, doc, width, Mode::Flat)
    }

    /// Assert the cell's flat width of `doc` is exactly `w`: it fits in `w` but
    /// not in `w - 1`. Any off-by-N in a fast-path arm flips one of these.
    fn assert_flat_width(a: &DocArena, doc: DocId, w: usize) {
        assert!(fits_flat(a, doc, w), "expected width {w} to fit");
        assert!(
            !fits_flat(a, doc, w - 1),
            "expected width {} not to fit",
            w - 1
        );
    }

    #[test]
    fn test_fits_flat_width_concat_and_lines() {
        let a = DocArena::new();
        // concat sums child widths
        assert_flat_width(&a, a.concat(&[a.text("abcd"), a.text("ef")]), 6);
        // Normal line = 1 (space) in flat; Soft line = 0
        assert_flat_width(&a, a.concat(&[a.text("ab"), a.line(), a.text("cd")]), 5);
        assert_flat_width(&a, a.concat(&[a.text("ab"), a.softline(), a.text("cd")]), 4);
        // fill is summed exactly like concat
        assert_flat_width(&a, a.fill(&[a.text("ab"), a.line(), a.text("cd")]), 5);
    }

    #[test]
    fn test_fits_flat_width_wrappers() {
        let a = DocArena::new();
        // a non-breaking group recurses into its contents
        let g = a.group(a.concat(&[a.text("ab"), a.line(), a.text("cd")]));
        assert_flat_width(&a, g, 5);
        // indent / dedent / align add no width in flat mode (they matter only at breaks)
        assert_flat_width(&a, a.indent(a.text("abc")), 3);
        assert_flat_width(&a, a.dedent(a.text("abcd")), 4);
        assert_flat_width(&a, a.align(4, a.text("ab")), 2);
        // line_suffix content is deferred, so it contributes 0 to the fit width
        let ls = a.concat(&[a.text("ab"), a.line_suffix(a.text("XXXXX")), a.text("cd")]);
        assert_flat_width(&a, ls, 4);
    }

    // --- lineSuffixBoundary: the flush ends the line, and doesn't fit ---
    //
    // The two halves of one rule (Prettier's pushed `hardlineWithoutBreakParent` +
    // its `fits` `hasLineSuffix`). Both are invisible to every output-diff gate
    // when broken: the swallowed form is still *a* string, and the mismeasured one
    // is still valid code — only the column moves. See `docs/comments.md`.

    #[test]
    fn test_line_suffix_boundary_flush_ends_the_line() {
        let a = DocArena::new();
        // `a` + a deferred `// c` + a boundary + `b`. Flushing the comment inline
        // would put `b` INSIDE it — the swallow this node exists to prevent.
        let doc = a.concat(&[
            a.text("a"),
            a.line_suffix(a.text(" // c")),
            a.line_suffix_boundary(),
            a.text("b"),
        ]);
        assert_eq!(render_default(&a, doc), "a // c\nb");
    }

    // --- a multi-line text: the pending suffix flushes AHEAD of it, never inside ---
    //
    // The text is ONE token (a block comment spanning lines), so its interior breaks
    // are not line ends the buffer may drain at: a flush there lands inside the
    // comment and welds the two (`/* a /* t */⏎b */`, unterminated — output that does
    // not reparse). Both comment shapes take the same rule; only the interior break
    // kind differs. See `docs/comments.md` §Trailing and dangling runs.

    #[test]
    fn test_multiline_text_flushes_pending_suffix_ahead_of_itself() {
        let a = DocArena::new();
        // `x;` + a deferred block + a trailing multi-line block: the deferred one
        // lands BEHIND the text's own separator space, in source order.
        let doc = a.concat(&[
            a.text("x;"),
            a.line_suffix(a.text(" /* t */")),
            a.text(" "),
            a.multiline_text_literal("/* a\nb */"),
        ]);
        assert_eq!(render_default(&a, doc), "x; /* t */ /* a\nb */");
        // The indentable shape answers the same way, its interior breaks indented.
        let doc = a.concat(&[
            a.text("x;"),
            a.line_suffix(a.text(" /* t */")),
            a.text(" "),
            a.indent(a.multiline_text("/**\n * a\n */")),
        ]);
        assert_eq!(render_default(&a, doc), "x; /* t */ /**\n\t * a\n\t */");
    }

    #[test]
    fn test_multiline_text_breaks_after_a_flushed_line_comment() {
        let a = DocArena::new();
        // A flushed run ending in a `//` cannot be followed on its line — the text
        // would become the comment's text — so the text opens the next line instead,
        // and the separator space is dropped with the break. The suffix is spelled as
        // the printer spells it (a separator text ahead of the comment's own node):
        // the tail test is the comment node's identity, never the emitted bytes.
        let doc = a.concat(&[
            a.text("x;"),
            a.line_suffix(a.concat(&[a.text(" "), a.text("// c")])),
            a.text(" "),
            a.multiline_text_literal("/* a\nb */"),
        ]);
        assert_eq!(render_default(&a, doc), "x; // c\n/* a\nb */");
    }

    #[test]
    fn test_multiline_text_literal_interior_is_verbatim() {
        let a = DocArena::new();
        // A literal-break body keeps its interior bytes: no trailing-space trim before
        // an interior newline, and no context indent after one — the non-indentable
        // block comment's contract, even under an indent.
        let doc =
            a.indent(a.concat(&[a.hardline(), a.multiline_text_literal("/* a  \n   b\nc */")]));
        assert_eq!(render_default(&a, doc), "\n\t/* a  \n   b\nc */");
        // Without a pending suffix nothing is flushed and nothing else changes.
        let doc = a.concat(&[a.text("x "), a.multiline_text_literal("/* a\nb */")]);
        assert_eq!(render_default(&a, doc), "x /* a\nb */");
    }

    #[test]
    fn test_line_suffix_boundary_without_pending_suffix_is_inert() {
        let a = DocArena::new();
        // No suffix queued → no flush, hence no break: the boundary is a no-op.
        let doc = a.concat(&[a.text("a"), a.line_suffix_boundary(), a.text("b")]);
        assert_eq!(render_default(&a, doc), "ab");
    }

    #[test]
    fn test_line_suffix_boundary_group_breaks_rather_than_measuring_across_it() {
        let a = DocArena::new();
        // The assignment shape (`fluid_after_operator`): the marker group is
        // measured with the boundary in its look-ahead. It fits on width alone, so
        // only the pending suffix can break it — and it must, since the flush ends
        // the line the group would otherwise have measured flat.
        let group = a.group(a.indent(a.line()));
        let doc = a.concat(&[
            a.text("x ="),
            a.line_suffix(a.text(" // c")),
            group,
            a.line_suffix_boundary(),
            a.text("y"),
        ]);
        assert_eq!(render_pw(&a, doc, 100), "x = // c\n\ty");
    }

    #[test]
    fn test_fits_stops_at_a_boundary_with_a_suffix_pending() {
        let a = DocArena::new();
        // Everything here is 3 columns wide flat, so width alone never decides.
        let no_suffix = a.concat(&[a.text("a"), a.line_suffix_boundary(), a.text("bc")]);
        assert!(fits_flat(&a, no_suffix, 3));
        // With a suffix queued before it, the boundary ends the line: what follows
        // is not on this line, so the fit is decided at the boundary and fails.
        let with_suffix = a.concat(&[
            a.text("a"),
            a.line_suffix(a.text("XXXXX")),
            a.line_suffix_boundary(),
            a.text("bc"),
        ]);
        assert!(!fits_flat(&a, with_suffix, 3));
        // …and the order matters: a suffix queued AFTER the boundary is irrelevant.
        let suffix_after = a.concat(&[
            a.text("a"),
            a.line_suffix_boundary(),
            a.line_suffix(a.text("XXXXX")),
            a.text("bc"),
        ]);
        assert!(fits_flat(&a, suffix_after, 3));
    }

    #[test]
    fn test_fits_flat_width_if_break_picks_flat_doc() {
        let a = DocArena::new();
        // In flat mode the flat_doc (", ", width 2) is measured, never break_doc (",\n").
        let doc = a.concat(&[
            a.text("("),
            a.if_break(a.text(",\n"), a.text(", ")),
            a.text(")"),
        ]);
        assert_flat_width(&a, doc, 4);
    }

    #[test]
    fn test_fits_flat_width_cached_non_ascii() {
        let a = DocArena::new();
        // "café" is non-ASCII, so its width is precomputed (cached_width = Some(4));
        // this exercises the cached-`Some(w)` arm rather than the resolve fallback.
        assert_flat_width(&a, a.text_pooled("café"), 4);
    }

    #[test]
    fn test_fits_flat_should_break_group_defers_to_walk() {
        let a = DocArena::new();
        // Flat content is 2+1+8 = 11 wide, but should_break forces Break mode in the
        // walk, where the inner line returns "fits" early. The fast path must NOT
        // shortcut this as an 11-wide flat subtree.
        let content = a.concat(&[a.text("ab"), a.line(), a.text("cdefghij")]);
        assert!(fits_flat(&a, a.group_break(content), 5));
        // contrast: a non-breaking group with identical content does not fit at 5
        let content2 = a.concat(&[a.text("ab"), a.line(), a.text("cdefghij")]);
        assert!(!fits_flat(&a, a.group(content2), 5));
    }

    #[test]
    fn test_fits_flat_hardline_defers_to_walk() {
        let a = DocArena::new();
        // hardline → the walk returns true after the leading text; a fast-path that
        // miscounted the hardline as 0 would compute width 4 and wrongly fail at 3.
        let doc = a.concat(&[a.text("ab"), a.hardline(), a.text("cd")]);
        assert!(fits_flat(&a, doc, 3));
    }

    #[test]
    fn test_fits_flat_break_parent_forces_false() {
        let a = DocArena::new();
        // BreakParent → the walk returns false even at unbounded width; a fast-path
        // that treated it as 0 width would wrongly report "fits".
        let doc = a.concat(&[a.text("ab"), a.break_parent(), a.text("cd")]);
        assert!(!fits_flat(&a, doc, 100));
    }

    // --- flush_break: force only the group the deferred run flushes in ---
    //
    // The scoped alternative to BreakParent for a deferred trailing run whose
    // construct is STRIPPED from the output: the group owning the next line
    // opportunity after the node must break (the flush lands there), while a
    // group with no line after it stays flat — the unscoped force there was a
    // break the reparse could not reproduce (format∘format ≠ format). See the
    // stripped paren shell in `tsv_ts` (`build_parenthesized_type_unwrap_doc`).

    #[test]
    fn test_flush_break_breaks_the_flush_group_not_the_closed_one() {
        let a = DocArena::new();
        // The union/intersection shape: the suffix + flush sit inside `inner`
        // (the intersection), whose only line is BEFORE them; the next line
        // opportunity is `outer`'s if_break separator. Outer must break — the
        // deferred comment flushes at its separator line — while inner, with
        // nothing left to put on a new line, stays flat.
        let inner = a.group(a.concat(&[
            a.text("(B"),
            a.line(),
            a.text("& A"),
            a.line_suffix(a.text(" // c")),
            a.flush_break(),
            a.text(")"),
        ]));
        let sep = a.if_break(a.concat(&[a.line(), a.text("| ")]), a.text(" | "));
        let outer = a.group(a.concat(&[inner, sep, a.text("C")]));
        assert_eq!(render_pw(&a, outer, 100), "(B & A) // c\n| C");
    }

    #[test]
    fn test_fits_flat_flush_break_without_following_line_fits() {
        let a = DocArena::new();
        // No line opportunity after the node → nothing this group could break
        // to flush the run → it fits (contrast BreakParent's unconditional
        // false above). This is the intermediate-group half of the contract.
        let doc = a.concat(&[
            a.text("ab"),
            a.line_suffix(a.text("X")),
            a.flush_break(),
            a.text("cd"),
        ]);
        assert!(fits_flat(&a, doc, 100));
    }

    #[test]
    fn test_fits_flat_flush_break_vetoes_a_following_flat_line() {
        let a = DocArena::new();
        // A breakable line after the node is the flush's landing — measured
        // flat it renders no line end, so the group must break: doesn't fit.
        let doc = a.concat(&[
            a.text("ab"),
            a.line_suffix(a.text("X")),
            a.flush_break(),
            a.line(),
            a.text("cd"),
        ]);
        assert!(!fits_flat(&a, doc, 100));
        // …and order matters: a line BEFORE the node is not the flush point.
        let line_before = a.concat(&[
            a.text("ab"),
            a.line(),
            a.line_suffix(a.text("X")),
            a.flush_break(),
            a.text("cd"),
        ]);
        assert!(fits_flat(&a, line_before, 100));
    }

    #[test]
    fn test_fits_flat_flush_break_vetoes_an_if_break_with_a_breakable_arm() {
        let a = DocArena::new();
        // The composite separator shape: flat the if_break renders " | " (no
        // line end), but its break arm holds one — the group must break to
        // take it, so measured flat it doesn't fit…
        let sep = a.if_break(a.concat(&[a.line(), a.text("| ")]), a.text(" | "));
        let doc = a.concat(&[
            a.text("ab"),
            a.line_suffix(a.text("X")),
            a.flush_break(),
            sep,
            a.text("cd"),
        ]);
        assert!(!fits_flat(&a, doc, 100));
        // …while an if_break whose break arm has no line to offer changes
        // nothing and the walk continues into the flat arm.
        let lineless = a.if_break(a.text(","), a.empty());
        let doc2 = a.concat(&[
            a.text("ab"),
            a.line_suffix(a.text("X")),
            a.flush_break(),
            lineless,
            a.text("cd"),
        ]);
        assert!(fits_flat(&a, doc2, 100));
    }

    #[test]
    fn test_if_break_flat_arm_break_is_not_a_forced_break() {
        // The ONE place the two packed layout answers diverge, and the only arm
        // of `node_cell` that has to actively separate them.
        //
        // An `if_break`'s flat width is its FLAT arm's, so a hardline inside that
        // arm leaves the node with no flat width — but it must NOT make the node
        // force a break: tsv reads an `if_break` as the *consequence* of a break
        // decision, never its cause (prettier's `willBreak` walks both arms; see
        // `node_cell`'s doc). Since the two answers share one packed cell, the forced-break
        // half has to be softened on the way up. Drop that softening and this
        // test's `will_break` flips to true while every width assertion stays
        // green — which is exactly why it is pinned here and not left to the
        // corpus.
        let a = DocArena::new();
        let doc = a.if_break(a.text("BREAK"), a.concat(&[a.text("x"), a.hardline()]));
        assert!(
            !a.will_break(doc),
            "an if_break must not force a break, whatever its flat arm holds"
        );
        // The width half is unchanged: the hardline still denies the node a flat
        // width, so the fits walk visits it rather than summarizing it — "x"
        // costs its column and the hardline then ends the line.
        assert!(!fits_flat(&a, doc, 0));
        assert!(fits_flat(&a, doc, 1));
        // A group around it therefore stays flat.
        assert!(!a.will_break(a.group(a.concat(&[a.text("a"), doc]))));
        // Control: the same hardline NOT behind an if_break does force a break.
        assert!(a.will_break(a.concat(&[a.text("x"), a.hardline()])));
    }

    #[test]
    fn test_flush_break_is_invisible_to_will_break_and_render() {
        let a = DocArena::new();
        // No particular group is forced by the subtree query (the fits walk
        // decides per group), and the node renders nothing.
        let doc = a.concat(&[a.text("a"), a.flush_break(), a.text("b")]);
        assert!(!a.will_break(doc));
        assert_eq!(render_default(&a, doc), "ab");
    }

    #[test]
    fn test_flush_break_pending_meets_a_hard_line_in_the_lookahead() {
        let a = DocArena::new();
        // The pending state rides into the rest-commands look-ahead like
        // `has_line_suffix` does — and a HARD line there already ends the line
        // (the flush lands on it), so the measured group has nothing left to
        // break for and stays flat. Only a *breakable* line while pending vetoes.
        let inner = a.group(a.concat(&[
            a.text("(B"),
            a.line(),
            a.text("& A"),
            a.line_suffix(a.text(" // c")),
            a.flush_break(),
            a.text(")"),
        ]));
        let doc = a.concat(&[inner, a.hardline(), a.text("C")]);
        assert_eq!(render_pw(&a, doc, 100), "(B & A) // c\nC");
    }

    #[test]
    fn test_fits_flat_newline_text_charges_its_first_line() {
        let a = DocArena::new();
        // Static newline text: cached under the newline flag (via the static
        // width cache) with its first line's width — the walk charges that line
        // and then returns true, so the text fits at 1 and not at 0.
        assert!(fits_flat(&a, a.text("a\nb"), 1));
        assert!(!fits_flat(&a, a.text("a\nb"), 0));
        // Pooled newline text: the same flagged slot, the same charge. Both
        // cases pin the eager width policy — the first-line width is measured
        // at build, which is what lets fits answer without borrowing the text
        // pool and without the document source.
        assert!(fits_flat(&a, a.text_pooled("café\nx"), 4));
        assert!(!fits_flat(&a, a.text_pooled("café\nx"), 3));
        // Only the first line is charged: a wide tail never reaches the measure.
        let wide_tail = a.text_pooled(&format!("ab\n{}", "x".repeat(500)));
        assert!(fits_flat(&a, wide_tail, 2));
        assert!(!fits_flat(&a, wide_tail, 1));
        // A hardline after the text is never reached — the text ended the line.
        let followed = a.concat(&[a.text_pooled("ab\nc"), a.text_pooled(&"y".repeat(50))]);
        assert!(fits_flat(&a, followed, 2));
    }

    /// A keyed group and the conditionals keyed on it, as ONE fill item: `head` wraps at
    /// its `line` when it does not fit, a keyed `if_break` marks it, and a keyed
    /// `indent_if_break` indents a following hardline only when it broke.
    fn keyed_fill_item(a: &DocArena) -> DocId {
        let head = a.group_with_id(a.concat(&[a.text("aaaa"), a.line(), a.text("bbbb")]));
        let dangle = a.if_break_with_id(a.text("!"), a.text("."), head);
        let body = a.indent_if_break(a.concat(&[a.hardline(), a.text("c")]), head);
        a.concat(&[head.doc(), dangle, body])
    }

    #[test]
    fn test_keyed_conditionals_in_a_fill_item_read_its_group() {
        let a = DocArena::new();
        let doc = a.fill(&[keyed_fill_item(&a), a.line(), a.text("tail")]);
        // Fits: the group stays flat, so the keyed conditionals take their flat arms.
        assert_eq!(render_pw_spaces(&a, doc, 100), "aaaa bbbb.\nc tail");
        // Too narrow: the group breaks inside the fill item's sub-render, and the keyed
        // conditionals in the same item read that — not an unresolved (flat) group.
        assert_eq!(render_pw_spaces(&a, doc, 6), "aaaa\nbbbb!\n  c\ntail");
    }

    #[test]
    fn test_keyed_group_map_is_scoped_to_its_top_level_render() {
        let a = DocArena::new();
        let broken = a.fill(&[keyed_fill_item(&a), a.line(), a.text("tail")]);
        assert_eq!(render_pw_spaces(&a, broken, 6), "aaaa\nbbbb!\n  c\ntail");
        // A later render starts from a cleared map, so a conditional keyed on a group this
        // render never resolves reads flat, however a previous render resolved that group.
        let head = a.group_with_id(a.concat(&[a.text("aaaa"), a.line(), a.text("bbbb")]));
        assert_eq!(render_pw_spaces(&a, head.doc(), 6), "aaaa\nbbbb");
        let reader = a.if_break_with_id(a.text("!"), a.text("."), head);
        assert_eq!(render_pw_spaces(&a, reader, 6), ".");
    }

    /// A keyed reader reads ITS group's mode when another keyed group resolves between the
    /// two — nested in the group's contents, or a sibling ahead of the reader — in both
    /// directions (a broken group past a flat one, a flat one past a broken one).
    #[test]
    fn test_keyed_reader_reads_its_own_group_past_another() {
        let a = DocArena::new();
        let reader = |id| a.if_break_with_id(a.text("B"), a.text("F"), id);

        // Nested in the contents: the outer group breaks, the inner one stays flat.
        let inner = a.group_with_id(a.text("i"));
        let outer = a.group_with_id_break(a.concat(&[a.text("o"), inner.doc()]), true);
        let doc = a.concat(&[outer.doc(), reader(outer), reader(inner)]);
        assert_eq!(render_pw_spaces(&a, doc, 100), "oiBF");

        // A sibling ahead of the reader: the first group stays flat, the second breaks.
        let first = a.group_with_id(a.text("a"));
        let second = a.group_with_id_break(a.text("b"), true);
        let doc = a.concat(&[first.doc(), second.doc(), reader(first), reader(second)]);
        assert_eq!(render_pw_spaces(&a, doc, 100), "abFB");
    }
}
