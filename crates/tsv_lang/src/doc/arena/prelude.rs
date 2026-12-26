//! The statics pre-interned at fixed ids ahead of every document.

#[cfg(debug_assertions)]
use super::measure::node_cell;
use super::measure::{LAYOUT_BREAKS_FORCED, LAYOUT_BREAKS_SOFT};
use super::{DocNode, NodeStore};
use crate::doc::types::{DocText, LineKind};

/// The statics pre-interned at FIXED ids — the prelude every document opens with.
///
/// Seeded into `nodes` by the constructors and by [`DocArena::reset`](super::DocArena::reset) ahead of the
/// document's own first node, so `DocId(i)` names `PRELUDE[i]` in every document and
/// [`DocArena::text`](super::DocArena::text) answers a member without touching the arena at all:
/// [`prelude_index`] is a byte match, and at a literal call site (`text(",")`) it
/// folds to a constant — no hash, no slot probe, no generation compare, no node.
/// A runtime argument (`text(op_str)`) pays the match — a length switch and a byte
/// jump table — ahead of the probe it would have paid anyway.
///
/// The set is the census's head, not a style: on a 1,666-file TypeScript corpus
/// one pass makes 1.57 M `text()` calls over 169 distinct strings, and the ten
/// hottest — every one a piece of punctuation — carry 74% of them (the top 24,
/// 90%); a Svelte corpus adds the tag punctuation, a CSS corpus is 98% `(` / `)`
/// / `,` / `: `. Keywords stay out: their population is long-tailed and each
/// entry lengthens the runtime match. Widths are stated, not measured — a test
/// grades them against [`pooled_text_width`](super::measure::pooled_text_width) — and `"\t"` is [`TAB_WIDTH`](crate::config::TAB_WIDTH).
///
/// Seeding costs a node per entry per document (a few hundred instructions),
/// and buys back the once-per-document miss each member would otherwise pay.
///
/// The stateless singletons sit AHEAD of the statics, at [`PRELUDE_EMPTY`] through
/// [`PRELUDE_FLOW_PROBE_END`]: a node with no per-use state — [`DocArena::empty`](super::DocArena::empty),
/// the four [`LineKind`]s, the line-suffix boundary, the two breaks, the flow-probe
/// sentinel — serves every call site in a document, and at a fixed id every builder
/// is a constant rather than a generation-gated cell probe.
pub(super) const PRELUDE: &[(&str, u16)] = &[
    ("(", 1),
    (")", 1),
    (" ", 1),
    (";", 1),
    (",", 1),
    (".", 1),
    ("}", 1),
    ("{", 1),
    (":", 1),
    ("\t", 2),
    ("]", 1),
    ("[", 1),
    ("<", 1),
    (">", 1),
    ("=", 1),
    ("!", 1),
    ("?", 1),
    ("`", 1),
    ("&", 1),
    ("*", 1),
    ("+", 1),
    ("-", 1),
    ("/", 1),
    ("|", 1),
    ("~", 1),
    ("\"", 1),
    (": ", 2),
    (", ", 2),
    (" =", 2),
    (" =>", 3),
    (" = ", 3),
    ("</", 2),
    ("=\"", 2),
    ("/>", 2),
    ("{ ", 2),
    (" }", 2),
    ("| ", 2),
    (" (", 2),
    (") ", 2),
    ("${", 2),
    ("?.", 2),
    ("...", 3),
    ("{}", 2),
    ("> ", 2),
    (" &", 2),
    ("=>", 2),
];

/// Fixed ids of the singleton nodes seeded ahead of [`PRELUDE`]'s statics, in seeding order.
pub(super) const PRELUDE_EMPTY: u32 = 0;
/// `PRELUDE_LINE + kind as u32` for each [`LineKind`], in discriminant order.
pub(super) const PRELUDE_LINE: u32 = 1;
pub(super) const PRELUDE_LINE_SUFFIX_BOUNDARY: u32 = 5;
pub(super) const PRELUDE_BREAK_PARENT: u32 = 6;
pub(super) const PRELUDE_FLUSH_BREAK: u32 = 7;
pub(super) const PRELUDE_FLOW_PROBE_END: u32 = 8;
/// Where the statics start: `PRELUDE[i]` is `DocId(PRELUDE_STATICS + i)`.
const PRELUDE_STATICS: u32 = 9;

/// The id of `s` in the prelude, as a byte match.
///
/// Spelled as a `match` on byte-string patterns rather than a scan of the table:
/// the patterns fold to a constant at a literal call site once `text` inlines
/// (a scan would need the loop fully unrolled to do the same), and for a runtime
/// argument the match compiles to a length switch plus a byte jump table. The
/// arm order is the table's; a test binds the two.
///
/// `inline(always)`: the fold happens only where this body is inlined, and the
/// inline-cost analyzer prices the one-byte arms — a jump table on a loaded
/// byte — at face value, so under plain `#[inline]` a literal `text(".")` kept
/// a call to this function (a three-byte literal folded; a one-byte one did
/// not). Forced, every literal member is a constant; a runtime argument
/// carries the switch and the table at its site.
#[expect(clippy::inline_always)]
#[inline(always)]
pub(super) fn prelude_index(s: &str) -> Option<u32> {
    let i = match s.as_bytes() {
        b"(" => 0,
        b")" => 1,
        b" " => 2,
        b";" => 3,
        b"," => 4,
        b"." => 5,
        b"}" => 6,
        b"{" => 7,
        b":" => 8,
        b"\t" => 9,
        b"]" => 10,
        b"[" => 11,
        b"<" => 12,
        b">" => 13,
        b"=" => 14,
        b"!" => 15,
        b"?" => 16,
        b"`" => 17,
        b"&" => 18,
        b"*" => 19,
        b"+" => 20,
        b"-" => 21,
        b"/" => 22,
        b"|" => 23,
        b"~" => 24,
        b"\"" => 25,
        b": " => 26,
        b", " => 27,
        b" =" => 28,
        b" =>" => 29,
        b" = " => 30,
        b"</" => 31,
        b"=\"" => 32,
        b"/>" => 33,
        b"{ " => 34,
        b" }" => 35,
        b"| " => 36,
        b" (" => 37,
        b") " => 38,
        b"${" => 39,
        b"?." => 40,
        b"..." => 41,
        b"{}" => 42,
        b"> " => 43,
        b" &" => 44,
        b"=>" => 45,
        _ => return None,
    };
    Some(PRELUDE_STATICS + i)
}

/// Seed the singletons and [`PRELUDE`] into a freshly cleared node store, so their ids
/// are fixed, each with its layout cell.
pub(super) fn seed_prelude(store: &mut NodeStore) {
    debug_assert!(store.is_empty());
    let singletons = [
        DocNode::Text(DocText::Static("", 0)),
        DocNode::Line(LineKind::Normal),
        DocNode::Line(LineKind::Soft),
        DocNode::Line(LineKind::Hard),
        DocNode::Line(LineKind::Literal),
        DocNode::LineSuffixBoundary,
        DocNode::BreakParent,
        DocNode::FlushBreak,
        DocNode::FlowProbeEnd,
    ];
    // Every prelude node is a leaf, so its cell reads no other cell and is a constant:
    // the nodes go in as one bulk extend and their cells as another, rather than a push
    // per node. Debug builds check each cell against `node_cell` below.
    store.nodes.extend(singletons);
    store.cells.extend([
        0,
        1,
        0,
        LAYOUT_BREAKS_FORCED,
        LAYOUT_BREAKS_FORCED,
        LAYOUT_BREAKS_SOFT,
        LAYOUT_BREAKS_FORCED,
        LAYOUT_BREAKS_SOFT,
        0,
    ]);
    debug_assert_eq!(store.len(), PRELUDE_STATICS as usize);
    store.nodes.extend(
        PRELUDE
            .iter()
            .map(|&(s, width)| DocNode::Text(DocText::Static(s, width))),
    );
    store
        .cells
        .extend(PRELUDE.iter().map(|&(_, width)| u32::from(width)));
    debug_assert_eq!(store.nodes.len(), store.cells.len());
    #[cfg(debug_assertions)]
    for (node, &cell) in store.nodes.iter().zip(&store.cells) {
        debug_assert_eq!(
            node_cell(node, &[]),
            cell,
            "a prelude cell is wrong: {node:?}"
        );
    }
}

#[cfg(test)]
mod prelude_tests {
    use super::super::measure::pooled_text_width;
    use super::super::{DocArena, DocId, DocNode, DocText};
    use super::{
        PRELUDE, PRELUDE_BREAK_PARENT, PRELUDE_EMPTY, PRELUDE_FLOW_PROBE_END, PRELUDE_FLUSH_BREAK,
        PRELUDE_LINE, PRELUDE_LINE_SUFFIX_BOUNDARY, PRELUDE_STATICS, prelude_index,
    };
    use crate::doc::LineKind;

    /// The match and the table are two spellings of one list: every entry answers
    /// its own index, nothing else answers at all, and no entry repeats.
    #[test]
    fn prelude_index_is_the_tables_order() {
        for (i, &(s, _)) in PRELUDE.iter().enumerate() {
            assert_eq!(prelude_index(s), Some(PRELUDE_STATICS + i as u32), "{s:?}");
            assert_eq!(
                PRELUDE.iter().filter(|&&(t, _)| t == s).count(),
                1,
                "{s:?} repeats"
            );
        }
        for s in ["", "const", "await ", "import ", "x", "((", "\n"] {
            assert_eq!(prelude_index(s), None, "{s:?}");
        }
    }

    /// The stated widths are what the measure would have computed.
    #[test]
    fn prelude_widths_match_the_measure() {
        for &(s, width) in PRELUDE {
            assert_eq!(pooled_text_width(s), width, "{s:?}");
        }
    }

    /// Every document opens with the prelude at fixed ids: `text(member)` returns the
    /// seeded node, before and after a `reset()`, and never allocates.
    #[test]
    fn prelude_ids_are_fixed_across_resets() {
        let mut arena = DocArena::new();
        let before = arena.nodes.borrow().len();
        let statics = PRELUDE_STATICS as usize;
        assert_eq!(before, statics + PRELUDE.len());
        for (i, &(s, width)) in PRELUDE.iter().enumerate() {
            assert_eq!(arena.text(s), DocId(PRELUDE_STATICS + i as u32));
            assert!(matches!(
                arena.nodes.borrow()[statics + i],
                DocNode::Text(DocText::Static(t, w)) if t == s && w == width
            ));
        }
        assert_eq!(arena.nodes.borrow().len(), before);
        arena.text("const");
        arena.reset();
        assert_eq!(arena.nodes.borrow().len(), statics + PRELUDE.len());
        assert_eq!(arena.text(","), DocId(PRELUDE_STATICS + 4));
    }

    /// The singletons are the prelude's head, in seeding order, each builder its id.
    #[test]
    fn singletons_are_the_preludes_head() {
        let arena = DocArena::new();
        let nodes = arena.nodes.borrow();
        assert_eq!(arena.empty(), DocId(PRELUDE_EMPTY));
        assert!(matches!(
            nodes[PRELUDE_EMPTY as usize],
            DocNode::Text(DocText::Static("", 0))
        ));
        for kind in [
            LineKind::Normal,
            LineKind::Soft,
            LineKind::Hard,
            LineKind::Literal,
        ] {
            let id = PRELUDE_LINE + kind as u32;
            assert!(matches!(nodes[id as usize], DocNode::Line(k) if k == kind));
        }
        assert_eq!(arena.line(), DocId(PRELUDE_LINE + LineKind::Normal as u32));
        assert_eq!(
            arena.softline(),
            DocId(PRELUDE_LINE + LineKind::Soft as u32)
        );
        assert_eq!(
            arena.hardline(),
            DocId(PRELUDE_LINE + LineKind::Hard as u32)
        );
        assert_eq!(
            arena.literalline(),
            DocId(PRELUDE_LINE + LineKind::Literal as u32)
        );
        assert_eq!(
            arena.line_suffix_boundary(),
            DocId(PRELUDE_LINE_SUFFIX_BOUNDARY)
        );
        assert!(matches!(
            nodes[PRELUDE_LINE_SUFFIX_BOUNDARY as usize],
            DocNode::LineSuffixBoundary
        ));
        assert_eq!(arena.break_parent(), DocId(PRELUDE_BREAK_PARENT));
        assert!(matches!(
            nodes[PRELUDE_BREAK_PARENT as usize],
            DocNode::BreakParent
        ));
        assert_eq!(arena.flush_break(), DocId(PRELUDE_FLUSH_BREAK));
        assert!(matches!(
            nodes[PRELUDE_FLUSH_BREAK as usize],
            DocNode::FlushBreak
        ));
        assert_eq!(arena.flow_probe_end_node(), DocId(PRELUDE_FLOW_PROBE_END));
        assert!(matches!(
            nodes[PRELUDE_FLOW_PROBE_END as usize],
            DocNode::FlowProbeEnd
        ));
        assert_eq!(PRELUDE_FLOW_PROBE_END + 1, PRELUDE_STATICS);
    }
}
