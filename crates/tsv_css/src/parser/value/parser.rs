// ValueParser - Same-source recursive parser for CSS values
//
// Maintains ONE source string throughout entire parse tree to avoid position drift.
// Tracks (start, end) ranges within that source instead of creating substrings.

use crate::ast::{CssStores, CssValue};
use crate::parser::value::cursor::ValueCursor;
use crate::parser::value::lists::{ValueSeparator, classify_separators};
use crate::parser::value::scan::{
    comment_run_end, is_comment_start, is_value_separator, quoted_run_end, table_run_end,
    value_skip_table,
};
use crate::url::{opens_url, url_close};
use crate::whitespace::is_css_whitespace;
use tsv_lang::Span;
use tsv_lang::store::{ListMark, Run, flush_run};

/// [`ValueParser::fast_scan`]'s skip table. Beyond the structural set — which already
/// carries the comment introducer (`/`) — it must see both separators it classifies on,
/// [`is_value_separator`]'s comma and ASCII whitespace.
///
/// The exhaustiveness argument, which is what makes the skip byte-identical: a skipped
/// byte reaches no arm of the loop. It is not `/` (comment probe), not `\` (escape
/// probe), not a paren (nesting), not a quote (the string hop), not `,` and not
/// whitespace (the separators).
const FAST_SCAN_SKIP: [bool; 256] = value_skip_table!(|b| is_value_separator(b));

/// Skip table for the comma-list split's delimiter, `|c| c == ','`.
const COMMA_SKIP: [bool; 256] = value_skip_table!(|b| b == b',');

/// Skip table for the whitespace-list split's delimiter, [`is_css_whitespace`] — which
/// is `char::is_ascii_whitespace`, so the table is total over it. Note this deliberately
/// does **not** mirror `char::is_whitespace`, whose ASCII half also includes U+000B
/// (vertical tab).
const CSS_WS_SKIP: [bool; 256] = value_skip_table!(|b| b.is_ascii_whitespace());

/// Which separator a `split_top_level` walk splits on.
///
/// The two arms differ in more than the delimiter byte, and the differences are
/// *correlated* — a pair of bools could be set to a combination neither grammar has —
/// so they ride one tag that each is derived from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SplitKind {
    /// Top-level commas. A comma is a **list separator**, so the (possibly empty)
    /// stretch between two of them is an element; a comment is ordinary element
    /// content.
    Comma,
    /// Top-level whitespace runs. Whitespace is a **gap**, so an empty stretch is
    /// nothing at all; a comment run instead opens its own element (`comment_is_element`).
    Whitespace,
}

/// Position-tracking parser for CSS values
///
/// Maintains ONE source string throughout entire parse tree.
/// Tracks (start, end) ranges within that source.
/// All spans calculated relative to SAME source → no position drift.
///
/// # Example
/// ```ignore
/// // Internal API - not publicly accessible
/// use tsv_css::parser::value::parser::ValueParser;
/// use tsv_lang::Span;
///
/// let source = "red 01%, blue 02%";
/// let span = Span { start: 100, end: 117 };
/// let parser = ValueParser::new(source, span);
/// let value = parser.parse();
/// // All nested values have accurate spans pointing to correct bytes in source
/// ```
#[derive(Debug)]
pub(crate) struct ValueParser<'a> {
    /// Original value string (NEVER changes through recursion)
    source: &'a str,

    /// Parse range start in source (current level's slice start)
    start: usize,

    /// Parse range end in source (current level's slice end)
    end: usize,

    /// Base offset in full CSS document (for absolute span calculation)
    base_offset: u32,

    /// Whether a `:` can stand as a value operator in this range —
    /// [`super::operators::split_value_run`]'s `colon_is_operator`: inside a group, and at
    /// the top level of a **custom property's** value. ⚠️ Not a synonym for the
    /// constructor's `in_group`, which also decides the head weld: a custom property's
    /// value welds its head `+` (`--x: +a(2.5)`) exactly as a plain property's does.
    colon_is_operator: bool,

    /// Whether a `+` opening this range's first run welds onto the word after it —
    /// [`super::operators::split_value_run`]'s `head_welds`. True for a declaration's
    /// whole value; false inside a group (its `(` is a node to postcss, so a `+` there is
    /// an operator) and for every comma element but the first. A whitespace element
    /// straight after an operator member welds whatever this says.
    head_welds: bool,
}

/// Outcome of `ValueParser::fast_scan` — the single-pass classification of a value.
enum FastScan {
    /// A top-level comma was found; the comma list is already split and parsed.
    Comma(Run<CssValue>),
    /// No comma but a top-level whitespace run — a whitespace list.
    Whitespace,
    /// Neither a comma nor top-level whitespace — a single leaf value; whether its first
    /// group closes on its last byte (`false` for a quote-led text, and for one holding a
    /// comment, which ends the scan as `Comment` first).
    Leaf(bool),
    /// A `/* */` comment was found; take the comment-aware two-pass fallback.
    Comment,
}

/// ASCII bytes that `str::trim` (via `char::is_whitespace`) strips: the CSS
/// whitespace set plus U+000B (vertical tab), which `char::is_whitespace`
/// includes and `is_css_whitespace` does not. A conservative superset of what the
/// boundary trims themselves strip (CSS whitespace only, via
/// [`crate::escapes::trim_start_css`] / [`crate::escapes::trim_end_preserving_escape`],
/// which exclude U+000B). Used only to check — from a value range's boundary bytes —
/// whether it is already trimmed, so the fast path can skip a redundant trim; any
/// non-ASCII boundary byte conservatively takes the trimming path instead (where a
/// non-ASCII space is preserved, not dropped).
const fn is_trim_boundary_ws(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | 0x0B | 0x0C | b'\r' | b' ')
}

/// Is `text` already trimmed, read from its boundary bytes alone? Both ends ASCII and
/// not whitespace ([`is_trim_boundary_ws`]) ⇒ the ASCII trim is a no-op. `false` for an
/// empty text, an ASCII-whitespace end (rare: `text` is trimmed in practice) and a
/// non-ASCII end byte — which may be a non-ASCII space (NBSP, em space), CSS value
/// content the trimming path keeps.
#[inline]
fn has_trimmed_ascii_boundaries(text: &str) -> bool {
    let bytes = text.as_bytes();
    matches!(
        (bytes.first(), bytes.last()),
        (Some(&first), Some(&last))
            if first < 0x80
                && last < 0x80
                && !is_trim_boundary_ws(first)
                && !is_trim_boundary_ws(last)
    )
}

impl<'a> ValueParser<'a> {
    /// Create parser from value string and its span in full CSS
    ///
    /// # Arguments
    /// * `source` - The value string to parse
    /// * `base_span` - The span of this value in the full CSS document
    ///
    /// # Example
    /// ```ignore
    /// let parser = ValueParser::new("red, blue", Span { start: 50, end: 59 });
    /// ```
    pub(crate) fn new(source: &'a str, base_span: Span) -> Self {
        Self::new_within(source, base_span, false)
    }

    /// [`Self::new`], saying whether the range is inside a function's argument list or a
    /// parenthesized group — set by [`super::functions::parse_function_arguments`], the `(`
    /// being a node to postcss. It is the source of both per-range flags and is not kept:
    /// a group's interior is where a `:` stands as an operator, and is where a head `+`
    /// does NOT weld.
    pub(crate) fn new_within(source: &'a str, base_span: Span, in_group: bool) -> Self {
        Self {
            source,
            start: 0,
            end: source.len(),
            base_offset: base_span.start,
            head_welds: !in_group,
            colon_is_operator: in_group,
        }
    }

    /// [`Self::new`] for a **custom property's** whole value, the other range where a `:`
    /// is a value operator (see [`Self::colon_is_operator`]). Its head welds and its `(`
    /// is no node, so it is a top-level value in every other respect.
    pub(crate) fn new_custom_property(source: &'a str, base_span: Span) -> Self {
        Self {
            colon_is_operator: true,
            ..Self::new(source, base_span)
        }
    }

    /// Get current parse text (zero-cost slice)
    ///
    /// Returns a view into the source string for the current parse range.
    /// No allocation - just returns a slice reference.
    fn text(&self) -> &'a str {
        &self.source[self.start..self.end]
    }

    /// Get absolute span for current range
    ///
    /// Calculates the span in the full CSS document by adding base_offset
    /// to the current range positions.
    fn absolute_span(&self) -> Span {
        Span {
            start: self.base_offset + self.start as u32,
            end: self.base_offset + self.end as u32,
        }
    }

    /// Create sub-parser for a range (same source, different start/end)
    ///
    /// This is the key to avoiding position drift: we create a new parser
    /// that tracks a different range in the SAME source string, rather than
    /// creating a substring.
    ///
    /// # Arguments
    /// * `range_start` - Start offset relative to current start
    /// * `range_end` - End offset relative to current start
    ///
    /// # Returns
    /// New parser with same source but adjusted range
    fn sub_parser(&self, range_start: usize, range_end: usize) -> ValueParser<'a> {
        ValueParser {
            source: self.source,             // ✅ SAME source!
            start: self.start + range_start, // Offset into same source
            end: self.start + range_end,
            base_offset: self.base_offset, // Same base offset
            // Both per-range flags are inherited: a group's interior stays a group's
            head_welds: self.head_welds,
            colon_is_operator: self.colon_is_operator,
        }
    }

    /// [`Self::sub_parser`] for one element of a list: the element's head welds a `+`
    /// only when this range's own head does and nothing precedes it, or when the member
    /// just before it is an operator (`1.5 / +a` welds across the authored gap).
    fn element_parser(
        &self,
        range_start: usize,
        range_end: usize,
        values: &[CssValue],
    ) -> ValueParser<'a> {
        let mut sub = self.sub_parser(range_start, range_end);
        sub.head_welds = (values.is_empty() && self.head_welds)
            || values.last().is_some_and(|v| self.member_is_operator(v));
        sub
    }

    /// Is this member an operator to postcss — the node kind its `operator()` reads as
    /// "the last node is an operator" before welding a `+`?
    ///
    /// A [`CssValue::Operator`] is one unless it is the `:` (a `colon` node there:
    /// `f(a: +b)` → `f(a: + b)`). A whitespace-separated operator stands ALONE in its run,
    /// and the splitter mints that one-token run as an operator member too
    /// ([`super::operators::split_value_run`]), so the node kind answers here as well
    /// (`a - +b` → `a - +b`, `a / +b` → `a / +b`) and nothing is read back off the bytes.
    fn member_is_operator(&self, value: &CssValue) -> bool {
        // Spans are absolute; the member is inside this range, so both offsets clear
        // `base_offset` (a debug underflow here would be a span from another document).
        let text = |span: Span| {
            &self.source
                [(span.start - self.base_offset) as usize..(span.end - self.base_offset) as usize]
        };
        match value {
            CssValue::Operator { span } => text(*span) != ":",
            _ => false,
        }
    }

    /// Calculate trimmed end position for a text range
    ///
    /// Removes trailing whitespace from a range and returns the adjusted end position —
    /// except whitespace a CSS escape owns (`var(--a, 50px\ )`), which stays part of the
    /// element (see `super::trim_end_preserving_escape`).
    ///
    /// # Arguments
    /// * `text` - The full text being parsed
    /// * `start` - Start position in text
    /// * `end` - End position in text (may include trailing whitespace)
    ///
    /// # Returns
    /// End position after removing trailing whitespace
    fn trimmed_end(&self, text: &str, start: usize, end: usize) -> usize {
        let slice = &text[start..end];
        start + crate::escapes::trim_end_preserving_escape(slice).len()
    }

    /// Main parse entry point
    ///
    /// Determines the value's structure and delegates. The parse range is trimmed
    /// at every level (both `ValueParser::new` entry points pass a trimmed string,
    /// and every `sub_parser` slice trims its bounds), so a value whose boundary
    /// bytes are ASCII and non-whitespace takes a single fused pass (`fast_scan`):
    /// a comma list is split and its elements built inline (no second `ValueCursor`
    /// walk), a whitespace list or single leaf dispatches to the same builders as
    /// before, and — because `text` is already trimmed — the leaf is built without
    /// re-trimming. A value with a `/* */` comment falls back to the two-pass path:
    /// the fused pass has no comment state of its own, while `classify_separators`
    /// and the `ValueCursor` split both step over a comment whole, so the fallback is
    /// the only path that reads a comment's interior as interior. A whitespace or
    /// non-ASCII boundary byte (rare, since the range is trimmed) also takes the
    /// two-pass path, which trims first —
    /// CSS-whitespace-only (`trim_start_css` / `trim_end_preserving_escape`), so an
    /// ASCII-whitespace boundary comes off (identical to what the fast path would
    /// produce) while a non-ASCII space (NBSP, em space) is kept as leaf content,
    /// never dropped.
    pub(crate) fn parse(&self, stores: &mut CssStores) -> CssValue {
        self.parse_classified(stores, None)
    }

    /// [`Self::parse`], with the value's separator class supplied instead of derived.
    ///
    /// A declaration's value is walked for its **extent** before it is parsed at all — the
    /// boundary scan in `crate::parser::decl_scan` runs the `;`/`}` terminator, the
    /// `!important` roll-back and the comment flag out of one byte pass. That pass crosses
    /// the same bytes [`Self::fast_scan`] does and tracks the same paren nesting, so it
    /// records the two facts the classification turns on ([`is_value_separator`]) as it
    /// goes, and the fused pass here is skipped for the value it already answered — the
    /// third walk of one value's text becoming the second. `None` means the scan could not
    /// say (it declined, the value holds a comment, or a url-token hid bytes from it), never
    /// that there is no separator.
    ///
    /// Only the two comma-free outcomes take the shortcut. A comma list still runs
    /// `fast_scan`, whose comma arm splits the elements *inline* — knowing the class in
    /// advance would save that walk only by handing the split back to the two-pass path the
    /// fused one replaced, so the class is derived for all three and spent on two.
    ///
    /// The value parser's own splits classify an element they have already split, and
    /// call [`Self::parse_scanned`] to state its group close as well:
    /// [`Self::split_top_level`], whose whitespace elements are separator-free by
    /// construction, and [`Self::push_comma_segment`], which records its segment's class
    /// during the fused pass. [`Self::unclassified_path_builds_leaf`] is the claim a
    /// `Some(None)` from any of them is held to.
    pub(crate) fn parse_classified(
        &self,
        stores: &mut CssStores,
        class: Option<ValueSeparator>,
    ) -> CssValue {
        self.parse_scanned(stores, class, false)
    }

    /// [`Self::parse_classified`] for a caller that states one more thing about a text it
    /// classed a leaf: `group_closes_text`, that the text's head construct closes on its
    /// last byte — the declaration scan (`ValueFacts::group_closes_value`: the opening
    /// string of a quote-led value, else its first parenthesized group), and the comma and
    /// whitespace splits (the first group of an element that is not quote-led). It answers
    /// the leaf's own close scan in advance (`parse_single_value`); `false` is "not known".
    /// Read only beside a leaf class — the claim is about the whole text.
    ///
    /// The leaf class is most calls, so it is answered here, inline at each caller, and
    /// everything else goes to [`Self::parse_scanned_rest`] out of line, so a leaf never
    /// pays that body's prologue or class switch.
    #[inline]
    pub(crate) fn parse_scanned(
        &self,
        stores: &mut CssStores,
        class: Option<ValueSeparator>,
        group_closes_text: bool,
    ) -> CssValue {
        let text = self.text();
        // The caller's answer, where it has one. `debug_assert` grades it against the
        // pass it replaces — the strongest oracle available, since it is the very path
        // whose answer is being skipped, and every CSS fixture re-proves it. It does not
        // recurse, so the check costs a debug build a walk or two of `text`.
        if class == Some(ValueSeparator::None) && has_trimmed_ascii_boundaries(text) {
            debug_assert!(
                self.unclassified_path_builds_leaf(text),
                "caller called {text:?} separator-free, the unclassified path disagreed"
            );
            return self.build_scanned_leaf(text, group_closes_text, stores);
        }
        self.parse_scanned_rest(stores, class)
    }

    /// [`Self::parse_scanned`] past its leaf arm: the whitespace and comma classes, the
    /// unclassified call, and any text whose boundary bytes do not prove it trimmed.
    #[inline(never)]
    fn parse_scanned_rest(
        &self,
        stores: &mut CssStores,
        class: Option<ValueSeparator>,
    ) -> CssValue {
        let text = self.text();
        // A leaf class reaches this function only when `parse_scanned`'s boundary test
        // failed, so it fails the same test below and takes the trimming path.
        debug_assert!(
            class != Some(ValueSeparator::None) || !has_trimmed_ascii_boundaries(text),
            "a trimmed leaf is answered by `parse_scanned`"
        );

        // Fast path: a text whose boundary bytes prove it already trimmed skips the
        // redundant trim the two-pass path runs. An ASCII-whitespace end is trimmed by
        // the path below (same value); a non-ASCII end byte may be a non-ASCII space,
        // which that path keeps — it is CSS value content, not whitespace.
        if has_trimmed_ascii_boundaries(text) {
            match class {
                Some(ValueSeparator::Whitespace) => {
                    debug_assert!(
                        matches!(self.oracle_scan(text), FastScan::Whitespace),
                        "caller called {text:?} whitespace-separated, fast_scan disagreed"
                    );
                    return self.parse_space_separated(stores);
                }
                Some(ValueSeparator::None | ValueSeparator::Comma) | None => {}
            }

            match self.fast_scan(text, stores) {
                FastScan::Comma(values) => {
                    return CssValue::CommaSeparated {
                        values,
                        span: self.absolute_span(),
                    };
                }
                FastScan::Whitespace => return self.parse_space_separated(stores),
                FastScan::Leaf(closes) => return self.build_scanned_leaf(text, closes, stores),
                // A `/* */` comment was found — defer to the comment-aware path.
                FastScan::Comment => {}
            }
        }

        // Fallback (comment present, a non-ASCII/whitespace boundary, or a
        // non-trimmed range): trim, then classify and split, both comment-aware.
        let trimmed = crate::escapes::trim_css(text);
        if trimmed.is_empty() {
            return CssValue::Identifier {
                span: self.absolute_span(),
            };
        }
        match classify_separators(trimmed) {
            ValueSeparator::Comma => self.parse_comma_separated(stores),
            ValueSeparator::Whitespace => self.parse_space_separated(stores),
            ValueSeparator::None => self.parse_single(stores),
        }
    }

    /// Would the unclassified path build `text` as one leaf? The claim a `Some(None)`
    /// class makes to [`Self::parse_classified`], stated as the path it skips: `text` is
    /// the range's own text, its boundary bytes ASCII and not whitespace.
    ///
    /// `fast_scan` answers `Leaf`, or `Comment` — it bails on a comment ANYWHERE outside
    /// quotes, a parenthesized one included, where the two-pass path then trims (a no-op
    /// on those boundary bytes) and asks `classify_separators`, whose `None` reaches
    /// `parse_single` and so `build_leaf` over the same text. A whitespace list's element
    /// takes that second arm whenever a comment sits inside its parens
    /// (`f(a /* c */ b)`), which the declaration's boundary scan never reports (it
    /// withholds the class on any comment). The debug-assertion oracle for every caller.
    fn unclassified_path_builds_leaf(&self, text: &str) -> bool {
        match self.oracle_scan(text) {
            FastScan::Leaf(_) => true,
            FastScan::Comment => {
                crate::escapes::trim_css(text).len() == text.len()
                    && classify_separators(text) == ValueSeparator::None
            }
            FastScan::Comma(_) | FastScan::Whitespace => false,
        }
    }

    /// [`Self::fast_scan`] for the debug-assertion oracles, over stores of its own: an oracle
    /// re-reads a text the parse reads once, so it hands the scan nothing of the stylesheet's
    /// to write to, and a debug build's stores hold what a release build's do.
    fn oracle_scan(&self, text: &str) -> FastScan {
        self.fast_scan(text, &mut CssStores::new())
    }

    /// One fused pass over the (already-trimmed) value `text`, doing the work of
    /// `classify_separators` and the comma arm of `split_top_level` at once:
    ///
    /// - a top-level comma commits the value to a comma list, whose elements are
    ///   split and parsed inline here — skipping the second `ValueCursor` walk the
    ///   old comma path took;
    /// - otherwise a top-level whitespace run makes it a whitespace list and a bare
    ///   run makes it a single leaf, both handled by the existing builders, so the
    ///   fast pass only reports which;
    /// - a `/* */` comment outside quotes is reported so the caller takes the
    ///   comment-aware two-pass path (the comment-blind split here would diverge).
    ///
    /// Paren nesting is tracked and an unquoted url stepped exactly as `classify_separators`
    /// and `ValueCursor` do, and a quoted string — which those two walk under a quote flag — is
    /// hopped whole to the same end (`quoted_run_end`), so for a comment-free value the
    /// comma split is byte-for-byte identical to the two-pass result.
    fn fast_scan(&self, text: &str, stores: &mut CssStores) -> FastScan {
        let bytes = text.as_bytes();
        let mut in_parens: u32 = 0;
        let mut ws_seen = false;

        // The comma list's frame, opened at the first top-level comma: only a comma pushes to
        // it, so a value holding none — most values — opens no frame at all.
        let mut frame: Option<ListMark<CssValue>> = None;
        let mut seg_start = 0usize; // start of the current comma segment
        // The segment's separator class, recorded in passing so its element need not
        // re-derive it: `lead_end` is where a top-level whitespace byte would still
        // extend the segment's leading run (which the element trims off), and
        // `seg_ws` is the first top-level whitespace byte past that run — inside the
        // element when it falls before the element's trimmed end, trailing otherwise.
        let mut lead_end = 0usize;
        let mut seg_ws = usize::MAX;
        // The segment's first group close (`)` taking the depth from one to zero).
        let mut seg_close = usize::MAX;

        let mut i = 0;
        while i < bytes.len() {
            let mut b = bytes[i];

            // Most of a value's bytes are inert content, which no arm below can act
            // on (see `FAST_SCAN_SKIP`). One L1 load retires them ahead of the whole
            // comment/escape/nesting/separator branch chain.
            //
            // ⛔ The table is the right rung HERE, and the word-at-a-time hop the lexers'
            // token-body scans took (`tsv_lang::swar::next_byte_of`'s shape) was built two
            // ways and refused on `instructions:u`, with a ±0.000% control: as a complete
            // hop with its own scalar tail it costs **+1.05%** of the CSS wire run (+0.77%
            // format), and hopping only while a whole word still fits in the value, handing
            // the remainder back to this table, **+0.45%** (+0.33%). The inert runs are the
            // wrong shape for it. Its class is seven needles plus a whitespace range — ~31
            // instructions a word even vectorized, plus ~13 per hop — so it breaks even near
            // thirteen inert bytes, while 78% of these runs are under eight (36% are empty)
            // and a value averages under four words, so every value's last word is a tail.
            // Half the BYTES do sit in runs of 13+ (mean 25), which bounds what any tuning
            // could recover here at a few tenths of a percent.
            //
            // What does pay is the table walked in chunks (`table_run_end`): one bound check
            // per chunk rather than per byte, with no word kernel. The byte that ends the run
            // is no skip byte, so it goes straight to the arms below, never re-tested.
            if FAST_SCAN_SKIP[b as usize] {
                i = table_run_end(bytes, i + 1, &FAST_SCAN_SKIP);
                let Some(&stop) = bytes.get(i) else { break };
                b = stop;
            }

            // A block comment outside quotes: *this loop's* inline split is comment-blind
            // (it has no comment state), so hand the whole value to the two-pass fallback,
            // whose `classify_separators` + `ValueCursor` both step over a comment whole.
            // Comment-bearing values are rare enough that teaching the fused pass to skip
            // them would buy nothing the fallback doesn't already get right.
            if is_comment_start(bytes, i) {
                // The fallback re-splits the value from its start, so the elements pushed
                // before the comment go with this frame: left on the scratch stack, they
                // would land in whatever list encloses the value.
                if let Some(mark) = frame {
                    stores.runs.value_scratch.truncate(mark);
                }
                return FastScan::Comment;
            }

            // Delimiter tests use the nesting level as of *before* this byte, then
            // the byte updates the nesting — the same order `ValueCursor` uses.
            //
            // An escape is OPAQUE: step over it whole (`crate::escapes::escape_len`), so
            // nothing inside it reads as structure. Every byte it can hide is one this
            // scanner would otherwise act on — an escaped paren (`url(  a\)b  )` would drop
            // the depth to 0 and expose the interior whitespace as a false top-level
            // separator, mis-splitting the opaque url-token); an escaped comma (`x\,y`)
            // would split one ident in two, which the comma path then rejoins with `", "`,
            // inserting a space *inside* the ident; an escaped space (`xxxxx\ yyyyy`) would
            // become a wrap point, and `\` before a newline is not a valid escape (§4.3.4),
            // so the output stops re-parsing. A hex escape's whitespace terminator is part
            // of the escape too (`\41 2px` is ONE ident, §4.3.7).
            //
            // Kept identical in the twin `ValueCursor` / `classify_separators` trackers
            // (the fused-pass invariant).
            if b == b'\\'
                && let Some(len) = crate::escapes::escape_len(text, i)
            {
                i += len;
                continue;
            }
            let top = in_parens == 0;
            match b {
                // A string is opaque, so it is hopped whole rather than walked under a
                // quote flag: no arm of this loop can act inside one, and its interior
                // is where a value's longest runs are (a data URI). The twin trackers
                // keep the flag; `quoted_run_end` holds the two to one string model.
                b'\'' | b'"' => {
                    i = quoted_run_end(text, i);
                    continue;
                }
                // An unquoted url is opaque too, and its `)` closes the segment's first group.
                b'(' if opens_url(text, i) => {
                    let close = url_close(text, i);
                    i = close.unwrap_or(bytes.len());
                    if top && close.is_some() {
                        seg_close = seg_close.min(i - 1);
                    }
                    continue;
                }
                b'(' => in_parens += 1,
                b')' => {
                    if in_parens == 1 && seg_close == usize::MAX {
                        seg_close = i;
                    }
                    in_parens = in_parens.saturating_sub(1);
                }
                b',' if top => {
                    let mark = *frame.get_or_insert_with(|| stores.runs.value_scratch.mark());
                    self.push_comma_segment(mark, text, seg_start, i, seg_ws, seg_close, stores);
                    seg_start = i + 1;
                    lead_end = i + 1;
                    seg_ws = usize::MAX;
                    seg_close = usize::MAX;
                }
                _ if top && b.is_ascii_whitespace() => {
                    ws_seen = true;
                    if i == lead_end {
                        lead_end = i + 1;
                    } else {
                        seg_ws = seg_ws.min(i);
                    }
                }
                _ => {}
            }

            i += 1;
        }

        if let Some(mark) = frame {
            // Final segment runs to EOF (`seg_end == text.len()`). Every comma-terminated
            // segment pushed an element (an empty one the sentinel), so the frame is
            // non-empty here and the leaf guard cannot arm.
            self.push_comma_segment(
                mark,
                text,
                seg_start,
                bytes.len(),
                seg_ws,
                seg_close,
                stores,
            );
            FastScan::Comma(flush_run(
                &mut stores.runs.value_scratch,
                &mut stores.runs.values,
                mark,
            ))
        } else if ws_seen {
            FastScan::Whitespace
        } else {
            FastScan::Leaf(
                seg_close.wrapping_add(1) == bytes.len() && !matches!(bytes[0], b'"' | b'\''),
            )
        }
    }

    /// Emit one comma-list element for the raw segment `text[seg_start..seg_end]`,
    /// reproducing `split_top_level`'s per-element handling: skip leading and trim
    /// trailing whitespace, emit an empty element as the empty-identifier sentinel,
    /// and parse the first element that runs to EOF as a single leaf (the progress
    /// guard). `seg_end` is the segment's end — a comma index, or `text.len()` for
    /// the final segment. `seg_ws` is the segment's first top-level whitespace byte past
    /// its leading run (`usize::MAX` for none), which classifies the element: the segment
    /// holds no comment (`fast_scan` returns at the first comment, before the segment
    /// holding it is pushed) and no top-level comma, so a top-level whitespace byte inside
    /// the element makes it a whitespace list and none makes it a single leaf. `seg_close`
    /// is the segment's first group close — the `)` taking the paren depth from one to
    /// zero, `usize::MAX` for none — which tells a leaf element whether its first group
    /// closes on its last byte.
    // `seg_ws` and `seg_close` are scalars the fused scan keeps in registers; a struct
    // bundling them would be built and passed through memory on every comma.
    #[expect(clippy::too_many_arguments)]
    fn push_comma_segment(
        &self,
        mark: ListMark<CssValue>,
        text: &str,
        seg_start: usize,
        seg_end: usize,
        seg_ws: usize,
        seg_close: usize,
        stores: &mut CssStores,
    ) {
        let seg = &text[seg_start..seg_end];
        // Match `split_top_level`'s asymmetric trimming exactly: leading whitespace is
        // skipped ASCII-only (like `ValueCursor::skip_whitespace`), trailing is trimmed
        // CSS-whitespace-only and escape-aware (like `trimmed_end`'s
        // `trim_end_preserving_escape`). A non-ASCII space (e.g. NBSP) on either end
        // therefore stays part of the element — it is CSS value content, not a
        // separator — rather than being dropped (which, for a string element, would
        // delete the whole element).
        let after_lead = seg.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let core = crate::escapes::trim_end_preserving_escape(after_lead);
        let value_start = seg_start + (seg.len() - after_lead.len());
        if core.is_empty() {
            // An empty element is still an element — but only when a comma terminated
            // it. CSS Syntax 3 §"parse a comma-separated list of component values"
            // consumes up to the separator, discards it, and stops once the input is
            // empty, so the stretch after a *final* comma produces no group at all
            // (`a,` is the one-element list `[a]`). Everything else — a leading comma,
            // two adjacent ones — is a real element that a `<media-query>` reads as
            // `not all` and a declaration value reads as invalid; dropping it shortens
            // the authored list, and in a declaration that turns a dead declaration
            // (`linear-gradient(red,,blue)`, which the UA drops) into a live one.
            if seg_end < text.len() {
                let empty = CssValue::Identifier {
                    span: self.sub_parser(value_start, value_start).absolute_span(),
                };
                stores.runs.value_scratch.push(empty);
            }
            return;
        }
        let value_end = value_start + core.len();
        // The list read so far, which the element's head reads its weld off.
        let open = stores.runs.value_scratch.frame(mark);
        let first = open.is_empty();
        let sub = self.element_parser(value_start, value_end, open);
        // Same guard as `split_top_level`: a first non-empty element whose raw end
        // reaches EOF is parsed as a single leaf (the classify/cursor disagreement
        // safety, reachable only via leading delimiters — `fast_scan` never runs on a
        // comment-bearing value).
        let node = if first && seg_end == text.len() {
            sub.parse_single(stores)
        } else {
            let class = if seg_ws < value_end {
                ValueSeparator::Whitespace
            } else {
                ValueSeparator::None
            };
            let group_closes = seg_close.wrapping_add(1) == value_end
                && !matches!(text.as_bytes()[value_start], b'"' | b'\'');
            sub.parse_scanned(stores, Some(class), group_closes)
        };
        stores.runs.value_scratch.push(node);
    }

    /// Parse comma-separated values: "a, b, c"
    fn parse_comma_separated(&self, stores: &mut CssStores) -> CssValue {
        CssValue::CommaSeparated {
            values: self.split_top_level(stores, |c| c == ',', &COMMA_SKIP, SplitKind::Comma),
            span: self.absolute_span(),
        }
    }

    /// Parse space-separated values: "a b c"
    fn parse_space_separated(&self, stores: &mut CssStores) -> CssValue {
        CssValue::List {
            values: self.split_top_level(
                stores,
                is_css_whitespace,
                &CSS_WS_SKIP,
                SplitKind::Whitespace,
            ),
            span: self.absolute_span(),
        }
    }

    /// Split the current range into top-level values at `is_delimiter`, parsing
    /// each recursively.
    ///
    /// Uses same-source recursion — every parsed value points to a range in the
    /// SAME source string, avoiding position drift. Leading/trailing whitespace
    /// around each element is trimmed and empty elements are dropped, so both
    /// the comma form (`a, b, c`) and the whitespace form (`a b c`, where runs
    /// collapse) fall out of the same loop. The delimiter is consumed after each
    /// element; for whitespace the next iteration's `skip_whitespace` absorbs the
    /// rest of the run.
    ///
    /// `comment_is_element` — set for the whitespace split only — makes **a top-level
    /// comment boundary an element boundary on both sides**, so a comment run is always
    /// its own element even when nothing separates it from the tokens around it
    /// (`0.3s/* c */z` is three elements). A comment is its own node — the unit prettier's
    /// comma-list layout counts, see the printer's `value_node_count` — so this is the AST
    /// agreeing with the model the printer already reads.
    ///
    /// Two things depend on it. The declaration printer's `raws.between` hoist cuts
    /// element 0 at exactly that member boundary, and a leading run left fused to the next
    /// token gives it nothing to cut: dropping the fused member drops its content, keeping
    /// it prints the comment twice. And each side of a glued comment is re-classified on
    /// its own, so it reaches the leaf printer that normalizes it — a fused
    /// `0.3s/* c */` parsed as one `Dimension` kept the glue (every other leaf kind fell
    /// through to `Identifier`, whose whitespace normalizer inserts the space), and a fused
    /// `"s"/* c */` lost its quote normalization.
    ///
    /// The comma split does **not** take this rule — `/* c */ a, b` is two comma elements,
    /// and the run belongs to the first.
    fn split_top_level<F>(
        &self,
        stores: &mut CssStores,
        is_delimiter: F,
        skip: &[bool; 256],
        kind: SplitKind,
    ) -> Run<CssValue>
    where
        F: Fn(char) -> bool,
    {
        let comment_is_element = kind == SplitKind::Whitespace;
        // A whitespace element holds no top-level separator by construction: the walk
        // below cuts it at every top-level whitespace run and comment boundary, and a
        // whitespace list holds no top-level comma. So it is parsed with that class
        // named, and `parse_scanned` skips re-deriving it with `fast_scan` — a second
        // walk of the element's bytes that could only answer `Leaf` (or bail on a
        // parenthesized comment toward the same leaf).
        let element_class = comment_is_element.then_some(ValueSeparator::None);
        let text = self.text();
        let bytes = text.as_bytes();
        let mut cursor = ValueCursor::new(text);
        let mark = stores.runs.value_scratch.mark();

        loop {
            let pos = cursor.skip_whitespace();
            if cursor.is_eof() {
                break;
            }

            // A comment run opening this element is emitted as its own element (see
            // `comment_is_element` above). `Identifier` is the representation a
            // whitespace-separated comment already had — the printer emits it verbatim
            // from its span, so the interior is never re-tokenized.
            if comment_is_element && let Some(run_end) = comment_run_end(bytes, pos) {
                let comment = CssValue::Identifier {
                    span: self.sub_parser(pos, run_end).absolute_span(),
                };
                stores.runs.value_scratch.push(comment);
                cursor.set_position(run_end);
                continue;
            }

            let (value_start, value_end_raw) =
                cursor.consume_until(&is_delimiter, skip, comment_is_element);
            let value_end = self.trimmed_end(text, value_start, value_end_raw);

            if value_end == value_start && kind == SplitKind::Comma {
                // An empty element is still an element (the twin of
                // `push_comma_segment`'s arm — see it for the spec basis). Only a
                // comma-terminated stretch reaches here: the loop breaks on EOF above,
                // so the nothing after a *final* comma never becomes one.
                let empty = CssValue::Identifier {
                    span: self.sub_parser(value_start, value_start).absolute_span(),
                };
                stores.runs.value_scratch.push(empty);
            } else if value_end > value_start {
                // Non-empty value; its head reads its weld off the list read so far
                let open = stores.runs.value_scratch.frame(mark);
                let first = open.is_empty();
                let sub_parser = self.element_parser(value_start, value_end, open);
                // Progress guard: the cursor reached EOF without finding a
                // delimiter (`value_end_raw == text.len()`) and this is the only
                // element, so the whole range is a single value — `classify_separators`
                // and the cursor disagreed (a value opening with a delimiter, e.g.
                // `,a b`). Re-`parse()`ing the identical range would re-classify it the
                // same way and recurse forever, so parse it as a leaf instead.
                let parsed = if first && value_end_raw == text.len() {
                    sub_parser.parse_single(stores)
                } else {
                    let group_closes = !cursor.saw_comment
                        && cursor.group_close.wrapping_add(1) == value_end
                        && !matches!(bytes[value_start], b'"' | b'\'');
                    // Recursive, but same source!
                    sub_parser.parse_scanned(stores, element_class, group_closes)
                };
                // An operator run is FLATTENED into the list around it, because the
                // separator rule reads across the element boundary: `1.5 /2.5` is a
                // number, an operator and a number to prettier exactly as `1.5/2.5` is,
                // and only the authored gap between them differs. A whitespace element
                // holds no top-level whitespace or comma by construction, so the only
                // thing that can come back as a `List` here is such a run
                // (`super::parse_single_value`'s first arm).
                //
                // The run's members are copied onto this list's open frame from the store
                // the run was flushed into, the run itself left an orphan there.
                match parsed {
                    CssValue::List { values: run, .. } if kind == SplitKind::Whitespace => {
                        let runs = &mut stores.runs;
                        for &member in runs.values.slice(run) {
                            runs.value_scratch.push(member);
                        }
                    }
                    v => stores.runs.value_scratch.push(v),
                }
            }

            cursor.set_position(value_end_raw);
            // Consume the delimiter that stopped the scan (a comma, or the first
            // char of a whitespace run); EOF leaves nothing to consume.
            if let Some(delimiter) = cursor.peek()
                && is_delimiter(delimiter)
            {
                cursor.advance(delimiter);
            }
        }

        flush_run(
            &mut stores.runs.value_scratch,
            &mut stores.runs.values,
            mark,
        )
    }

    /// Build a leaf (single value) from already-trimmed `text`.
    ///
    /// The fast path passes `self.text()` directly (the range is trimmed), skipping
    /// the redundant `str::trim` that `parse_single` runs for the two-pass path.
    /// Identifier text is recovered from `span` at print time, so the fallback
    /// stores no copied string.
    #[inline]
    fn build_leaf(&self, text: &'a str, stores: &mut CssStores) -> CssValue {
        self.build_scanned_leaf(text, false, stores)
    }

    /// [`Self::build_leaf`] carrying [`Self::parse_scanned`]'s `group_closes_text`.
    ///
    /// The one out-of-line body every leaf is built in, with the leaf classifier
    /// (`parse_single_value`) inlined into it: a function leaf's arguments re-enter the
    /// value parser from here, so a second frame between the two is a frame on every
    /// level of a nested value.
    #[inline(never)]
    fn build_scanned_leaf(
        &self,
        text: &'a str,
        group_closes_text: bool,
        stores: &mut CssStores,
    ) -> CssValue {
        let span = self.absolute_span();
        super::parse_single_value(
            text,
            span,
            self.colon_is_operator,
            self.head_welds,
            group_closes_text,
            stores,
        )
    }

    /// Parse single value (leaf node), trimming first.
    ///
    /// Used by the two-pass fallback, where the range may carry surrounding
    /// whitespace; the fast path calls `build_leaf` directly. The trim is
    /// CSS-whitespace-only and escape-aware (`trim_start_css` /
    /// `trim_end_preserving_escape`): a non-ASCII space (NBSP, em space) at either end
    /// is leaf content and stays, so the text handed to `build_leaf` still matches
    /// `span` (trimming it would desync the two and drop a string element — see the
    /// helper).
    fn parse_single(&self, stores: &mut CssStores) -> CssValue {
        let text = self.text();
        self.build_leaf(crate::escapes::trim_css(text), stores)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `parse_scanned` answers a trimmed leaf inline and hands every other text to
    /// `parse_scanned_rest`; whatever class a caller states, the value must be the one the
    /// unclassified parse builds. Texts the boundary test declines (a non-ASCII end, a
    /// comment) are the hand-off cases the corpus reaches only through the declaration and
    /// list paths. A text the unclassified path would not build as one leaf is skipped: no
    /// caller states the leaf class for it (the debug assertion holds callers to that).
    #[test]
    fn a_stated_class_parses_as_the_unclassified_path_does() {
        let leaf_texts = [
            "u",
            "f(a)",
            "u\u{a0}",
            "\u{a0}u",
            " u",
            "u\t",
            "a/* c */b",
            "f(a /* c */ b)",
        ];
        let list_texts = ["a b", "a b\u{a0}", "\u{a0}a b"];
        let cases = leaf_texts
            .iter()
            .map(|&t| (t, ValueSeparator::None))
            .chain(list_texts.iter().map(|&t| (t, ValueSeparator::Whitespace)));
        for (text, class) in cases {
            let span = Span::new(0, text.len() as u32);
            let mut stated = CssStores::new();
            let mut plain = CssStores::new();
            let parser = ValueParser::new(text, span);
            if class == ValueSeparator::None && !parser.unclassified_path_builds_leaf(text) {
                continue;
            }
            let a = parser.parse_classified(&mut stated, Some(class));
            let b = ValueParser::new(text, span).parse(&mut plain);
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "{text:?} as {class:?}");
            assert_eq!(
                stated.runs.values.len(),
                plain.runs.values.len(),
                "{text:?} as {class:?}: stores"
            );
        }
    }

    /// The **fused-pass invariant**: the three top-level trackers — `fast_scan`,
    /// `ValueCursor::consume_until`, and `classify_separators` — must agree on what is
    /// structure and what is the interior of an escape / quote / comment / paren.
    ///
    /// Each carries a comment asserting they are "kept identical"; nothing enforced it, and
    /// they had already drifted once (all three skipped only `\(` / `\)`, so an escaped
    /// comma or space read as a separator and tore an ident in half).
    ///
    /// This is a **regression net, not a proof**: it pins the invariant the three now hold,
    /// so the next edit to one of them fails here instead of silently in a corpus. It does
    /// not demonstrate the original bug — that was fixed before this test existed.
    #[test]
    fn twin_trackers_agree_on_top_level_structure() {
        // Each case pairs a shape with what the top level really contains, so a tracker
        // that mis-reads an escape's interior disagrees with the other two.
        let cases = [
            // (input, has_top_level_comma, has_top_level_whitespace)
            ("red", false, false),
            ("red blue", false, true),
            ("red, blue", true, true),
            ("rgba(1, 2, 3)", false, false),
            ("calc(1px + 2px)", false, false),
            // Escaped separators are CONTENT, not structure.
            (r"x\,y", false, false),
            (r"x\ y", false, false),
            (r"a\+b", false, false),
            (r"a\(b", false, false),
            (r"a\)b", false, false),
            // A hex escape swallows one whitespace terminator — still one token.
            (r"\41 2px", false, false),
            (r"\41 2px 3px", false, true),
            // An escaped backslash does NOT escape what follows it (even run).
            (r"a\\ b", false, true),
            (r"a\\,b", true, false),
            // Escapes next to real structure.
            (r"x\,y, z", true, true),
            (r"x\ y z", false, true),
            // Quotes, comments and parens still shield their interiors.
            ("'a, b'", false, false),
            ("url(a b)", false, false),
            // Inside a string `/*` is content, not a comment start — it must not swallow
            // the closing quote and hide the comma after it.
            (r#""/*", a"#, true, true),
            // An escape at end-of-input has no payload to consume — it must not run past
            // the end or swallow a separator that is not there.
            (r"a\", false, false),
            (r"a\ ", false, false),
            // A `\r` terminator on a hex escape (CSS whitespace, unlike an escape payload).
            ("\\41\r2px", false, false),
            ("\\41\r2px 3px", false, true),
        ];

        for (text, want_comma, want_ws) in cases {
            let span = Span {
                start: 0,
                end: text.len() as u32,
            };
            let parser = ValueParser::new(text, span);

            // 1. `classify_separators` — the standalone classifier.
            let classified = classify_separators(text);
            let classify_comma = classified == ValueSeparator::Comma;
            let classify_ws = classified == ValueSeparator::Whitespace;
            assert_eq!(
                classify_comma, want_comma,
                "classify_separators comma verdict for {text:?}"
            );
            assert_eq!(
                classify_ws,
                want_ws && !want_comma,
                "classify_separators whitespace verdict for {text:?}"
            );

            // 2. `fast_scan` — the fused single pass. Its verdict must match.
            let fast_comma = matches!(
                parser.fast_scan(text, &mut CssStores::new()),
                FastScan::Comma(_)
            );
            let fast_ws = matches!(
                parser.fast_scan(text, &mut CssStores::new()),
                FastScan::Whitespace
            );
            assert_eq!(
                fast_comma, classify_comma,
                "fast_scan disagrees with classify_separators on a comma in {text:?}"
            );
            assert_eq!(
                fast_ws, classify_ws,
                "fast_scan disagrees with classify_separators on whitespace in {text:?}"
            );

            // 3. `ValueCursor::consume_until` — the splitter's scanner. Stopping before
            // EOF means it found a top-level delimiter.
            let mut cursor = ValueCursor::new(text);
            let (_, comma_end) = cursor.consume_until(|c| c == ',', &COMMA_SKIP, false);
            assert_eq!(
                comma_end < text.len(),
                want_comma,
                "ValueCursor disagrees on a top-level comma in {text:?}"
            );
            let mut cursor = ValueCursor::new(text);
            let (_, ws_end) = cursor.consume_until(is_css_whitespace, &CSS_WS_SKIP, false);
            assert_eq!(
                ws_end < text.len(),
                want_ws,
                "ValueCursor disagrees on top-level whitespace in {text:?}"
            );
        }

        // A comment-bearing value is parsed by `classify_separators` and `ValueCursor`
        // together, so they must agree — this is the pairing that had drifted. Each is
        // graded in the mode its production caller uses: the comma split takes
        // `stop_at_comment: false` (a comment belongs to the element around it), the
        // whitespace split takes `true` (there a comment is its own element).
        //
        // `want_sep` is therefore "does a top-level SEPARATOR exist", and a top-level
        // comment is one — its boundary separates elements exactly as whitespace does, so
        // `a/* c */b` and `a /* c */ b` are the same three nodes. That is what routes a
        // value whose ONLY separator is a glued comment (`0.3s/* c */5px`) to the split
        // instead of fusing it into one leaf.
        let comment_cases = [
            // (input, has_top_level_comma, has_top_level_separator)
            // A separator inside `/* … */` is comment text — but the comment itself is a
            // boundary, so these are separated values, just not COMMA-separated ones.
            ("a/* , */b", false, true),
            ("a/* */b", false, true),
            ("a /* , */ b", false, true),
            ("red /* x */, blue", true, true),
            // A paren or quote inside a comment opens no nesting, so the real delimiter
            // after it stays reachable.
            ("/* ( ' */ a, b", true, true),
            ("/* ) */ a b", false, true),
            // An unterminated comment reaches end-of-input (§4.3.2) and swallows the rest,
            // so nothing after it is structure — but its own opening is still a boundary.
            ("a /* , b", false, true),
            ("a/* , b", false, true),
        ];
        for (text, want_comma, want_sep) in comment_cases {
            let classified = classify_separators(text);
            assert_eq!(
                classified == ValueSeparator::Comma,
                want_comma,
                "classify_separators comma verdict for {text:?}"
            );
            assert_eq!(
                classified == ValueSeparator::Whitespace,
                want_sep && !want_comma,
                "classify_separators separator verdict for {text:?}"
            );

            let mut cursor = ValueCursor::new(text);
            let (_, comma_end) = cursor.consume_until(|c| c == ',', &COMMA_SKIP, false);
            assert_eq!(
                comma_end < text.len(),
                want_comma,
                "ValueCursor disagrees on a top-level comma in {text:?}"
            );
            let mut cursor = ValueCursor::new(text);
            let (_, ws_end) = cursor.consume_until(is_css_whitespace, &CSS_WS_SKIP, true);
            assert_eq!(
                ws_end < text.len(),
                want_sep,
                "ValueCursor disagrees on a top-level separator in {text:?}"
            );

            // `fast_scan` has no comment state of its own — it recognizes the comment and
            // hands the value to the two-pass path graded above. Pin the bail, since the
            // fused pass's own verdict is never consulted for such a value.
            let span = Span {
                start: 0,
                end: text.len() as u32,
            };
            let parser = ValueParser::new(text, span);
            assert!(
                matches!(
                    parser.fast_scan(text, &mut CssStores::new()),
                    FastScan::Comment
                ),
                "fast_scan must bail to the two-pass path for {text:?}"
            );
        }
    }

    #[test]
    fn comment_is_its_own_list_member() {
        // A top-level comment boundary is an element boundary on BOTH sides, so gluing
        // never fuses a comment to a neighbour. Two things rest on it: the declaration
        // printer's `raws.between` hoist cuts element 0 at that boundary (fused, it would
        // either drop the token's content or print the comment twice), and each side is
        // re-classified on its own so it reaches the leaf printer that normalizes it.
        for (source, want) in [
            ("/* c */color 0.3s", vec!["/* c */", "color", "0.3s"]),
            ("/* c */ color 0.3s", vec!["/* c */", "color", "0.3s"]),
            // Consecutive comments are one run (§4.3.2 loops), so they split as one member
            // and the printer's whitespace normalizer spaces them on emit.
            ("/* c *//* d */color", vec!["/* c *//* d */", "color"]),
            ("/* c */ /* d */ color", vec!["/* c */", "/* d */", "color"]),
            // A run mid-list splits the same way, at every element start.
            ("a /* c */b", vec!["a", "/* c */", "b"]),
            // Glued to the token BEFORE it, a comment still ends that element. Fused, the
            // `0.3s/* c */` case below parsed as one `Dimension` and kept the glue —
            // `build_dimension_doc` emits from its span and never runs the whitespace
            // normalizer, unlike the `Identifier` every other leaf kind falls through to.
            ("a/* c */ b", vec!["a", "/* c */", "b"]),
            ("a 0.3s/* c */", vec!["a", "0.3s", "/* c */"]),
            ("a 0.3s/* c */z", vec!["a", "0.3s", "/* c */", "z"]),
            // Inside parens the comment is interior text: the function is one element and
            // its argument list is never split here.
            ("a f(x/* c */y)", vec!["a", "f(x/* c */y)"]),
        ] {
            let span = Span {
                start: 0,
                end: source.len() as u32,
            };
            let mut stores = CssStores::new();
            let value = ValueParser::new(source, span).parse(&mut stores);
            let CssValue::List { values, .. } = value else {
                panic!("expected a space-separated list for {source:?}, got {value:?}");
            };
            let values = stores.view().values(values);
            let got: Vec<&str> = values.iter().map(|v| v.span().text(source)).collect();
            assert_eq!(got, want, "member split for {source:?}");
        }

        // A value of nothing but comments is a one-member list holding the whole run —
        // consecutive comments fold (§4.3.2 loops), and the member's own leaf printer
        // spaces their interior, so folding costs nothing at emit.
        for source in ["/* c */", "/* c *//* d */"] {
            let span = Span {
                start: 0,
                end: source.len() as u32,
            };
            let mut stores = CssStores::new();
            let value = ValueParser::new(source, span).parse(&mut stores);
            let CssValue::List { values, .. } = value else {
                panic!("expected a list for the comment-only {source:?}, got {value:?}");
            };
            let values = stores.view().values(values);
            assert_eq!(values.len(), 1);
            assert_eq!(values[0].span().text(source), source);
        }
    }

    /// A function whose arguments hold a comma before a comment, as a member of a list: the
    /// fast pass reads the arguments up to the comment, pushing an element at the comma, and
    /// hands them to the fallback, which re-splits them from their start. The element the
    /// fast pass pushed goes with its frame, so the list holds the identifier and the
    /// function and nothing between them — and the grid printer, which lays the members out
    /// row by row, prints the value as written.
    #[test]
    fn a_scan_handed_to_the_fallback_leaves_no_element_behind() {
        let source = "x f(a, b /*c*/, d)";
        let span = Span {
            start: 0,
            end: source.len() as u32,
        };
        let mut stores = CssStores::new();
        let value = ValueParser::new(source, span).parse(&mut stores);
        let CssValue::List { values, .. } = value else {
            panic!("expected a space-separated list, got {value:?}");
        };
        let values = stores.view().values(values);
        let got: Vec<&str> = values.iter().map(|v| v.span().text(source)).collect();
        assert_eq!(got, ["x", "f(a, b /*c*/, d)"]);
        assert!(matches!(values[1], CssValue::Function { .. }));

        let grid = "a {\n\tgrid-template-columns:\n\t\t[x] f(a, b /*c*/, d)\n\t\tauto;\n}\n";
        assert_eq!(crate::format(grid).expect("formats"), grid);
    }

    #[test]
    fn test_new_parser() {
        let source = "red, blue";
        let span = Span {
            start: 100,
            end: 109,
        };
        let parser = ValueParser::new(source, span);

        assert_eq!(parser.source, "red, blue");
        assert_eq!(parser.start, 0);
        assert_eq!(parser.end, 9);
        assert_eq!(parser.base_offset, 100);
    }

    #[test]
    fn test_text() {
        let source = "red, blue";
        let span = Span {
            start: 100,
            end: 109,
        };
        let parser = ValueParser::new(source, span);

        assert_eq!(parser.text(), "red, blue");
    }

    #[test]
    fn test_text_with_range() {
        let source = "red, blue";
        let parser = ValueParser {
            source,
            start: 5,
            end: 9,
            base_offset: 100,
            head_welds: true,
            colon_is_operator: false,
        };

        assert_eq!(parser.text(), "blue");
    }

    #[test]
    fn test_absolute_span() {
        let source = "red, blue";
        let span = Span {
            start: 100,
            end: 109,
        };
        let parser = ValueParser::new(source, span);

        let abs_span = parser.absolute_span();
        assert_eq!(abs_span.start, 100);
        assert_eq!(abs_span.end, 109);
    }

    #[test]
    fn test_absolute_span_with_range() {
        let source = "red, blue";
        let parser = ValueParser {
            source,
            start: 5, // "blue" starts at byte 5
            end: 9,   // "blue" ends at byte 9
            base_offset: 100,
            head_welds: true,
            colon_is_operator: false,
        };

        let abs_span = parser.absolute_span();
        assert_eq!(abs_span.start, 105); // 100 + 5
        assert_eq!(abs_span.end, 109); // 100 + 9
    }

    #[test]
    fn test_sub_parser() {
        let source = "red, blue, green";
        let span = Span {
            start: 100,
            end: 116,
        };
        let parser = ValueParser::new(source, span);

        // Create sub-parser for "blue" (bytes 5-9 in source)
        let sub = parser.sub_parser(5, 9);

        assert_eq!(sub.source, "red, blue, green"); // Same source
        assert_eq!(sub.start, 5);
        assert_eq!(sub.end, 9);
        assert_eq!(sub.base_offset, 100); // Same base
        assert_eq!(sub.text(), "blue");

        let sub_span = sub.absolute_span();
        assert_eq!(sub_span.start, 105); // 100 + 5
        assert_eq!(sub_span.end, 109); // 100 + 9
    }

    #[test]
    fn test_nested_sub_parsers() {
        let source = "a, b, c";
        let span = Span { start: 0, end: 7 };
        let parser = ValueParser::new(source, span);

        // First level: "b, c" (bytes 3-7)
        let sub1 = parser.sub_parser(3, 7);
        assert_eq!(sub1.text(), "b, c");
        assert_eq!(sub1.absolute_span().start, 3);
        assert_eq!(sub1.absolute_span().end, 7);

        // Second level: "c" (bytes 6-7, but relative to sub1's start)
        // In sub1's coordinates: "c" is at position 3 (because sub1.start = 3)
        // So we want bytes 6-7 in original, which is 6-3=3 to 7-3=4 relative to sub1
        let sub2 = sub1.sub_parser(3, 4);
        assert_eq!(sub2.source, "a, b, c"); // Still same source!
        assert_eq!(sub2.text(), "c");
        assert_eq!(sub2.absolute_span().start, 6); // 0 + 3 + 3
        assert_eq!(sub2.absolute_span().end, 7); // 0 + 3 + 4
    }

    #[test]
    fn test_multiline_source() {
        let source = "val1,\n    val2";
        let span = Span {
            start: 100,
            end: 114,
        };
        let parser = ValueParser::new(source, span);

        assert_eq!(parser.text(), "val1,\n    val2");
        assert_eq!(parser.source, "val1,\n    val2"); // Preserves whitespace
    }

    #[test]
    fn test_empty_range() {
        let source = "test";
        let parser = ValueParser {
            source,
            start: 2,
            end: 2, // Empty range
            base_offset: 0,
            head_welds: true,
            colon_is_operator: false,
        };

        assert_eq!(parser.text(), "");
        let abs_span = parser.absolute_span();
        assert_eq!(abs_span.start, 2);
        assert_eq!(abs_span.end, 2);
    }

    // Tests: Parsing Methods

    #[test]
    fn test_parse_single_identifier() {
        let source = "auto";
        let span = Span { start: 0, end: 4 };
        let parser = ValueParser::new(source, span);
        let value = parser.parse(&mut CssStores::new());
        assert!(matches!(value, CssValue::Identifier { .. }));
        if let CssValue::Identifier { span } = value {
            assert_eq!(span.text(source), "auto");
        }
    }

    #[test]
    fn test_parse_comma_separated_simple() {
        let source = "red, blue, green";
        let span = Span {
            start: 100,
            end: 116,
        };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));
        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 3);
        }
    }

    #[test]
    fn test_parse_space_separated_simple() {
        let source = "10px 20px 30px";
        let span = Span { start: 0, end: 14 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::List { .. }));
        if let CssValue::List { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 3);
        }
    }

    #[test]
    fn test_parse_multiline_comma_separated() {
        // Simulate box-shadow with multiline formatting
        let source = "0 1px rgba(0, 0, 0, 0.1),\n    0 2px rgba(0, 0, 0, 0.2)";
        let span = Span {
            start: 100,
            end: 154,
        };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));
        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 2);
            // Verify both values parsed correctly
            assert!(matches!(values[0], CssValue::List { .. }));
            assert!(matches!(values[1], CssValue::List { .. }));
        }
    }

    #[test]
    fn test_parse_nested_function_in_list() {
        // box-shadow value with rgba function
        let source = "0 2px 4px rgba(0, 0, 0, 0.1)";
        let span = Span { start: 0, end: 28 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::List { .. }));
        if let CssValue::List { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 4); // "0", "2px", "4px", "rgba(...)"
            // Last value should be a color (rgba is recognized as color function)
            assert!(matches!(values[3], CssValue::Color { .. }));
        }
    }

    #[test]
    fn test_parse_preserves_leading_zeros_in_function() {
        // This is the key test - leading zeros should be preserved
        let source = "linear-gradient(90deg, red 01%, blue 02%)";
        let span = Span { start: 0, end: 42 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::Function { .. }));
        if let CssValue::Function {
            name_span, args, ..
        } = value
        {
            let args = stores.view().values(args);
            assert_eq!(name_span.text(source), "linear-gradient");
            // Arguments should have accurate spans pointing to original source
            assert_eq!(args.len(), 3); // "90deg", "red 01%", "blue 02%"
        }
    }

    #[test]
    fn test_parse_handles_empty_values() {
        // Edge case: double comma (empty value between). CSS Syntax 3 §"parse a
        // comma-separated list of component values" produces a group for the stretch
        // between the two commas, so the list has THREE elements, the middle one the
        // zero-width empty-identifier sentinel. Dropping it would shorten the authored
        // list — and in a declaration that turns an invalid (dropped) declaration into a
        // valid one, a render change.
        let source = "a,,c";
        let span = Span { start: 0, end: 4 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));
        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 3);
            assert!(
                matches!(values[1], CssValue::Identifier { span } if span.start == span.end),
                "the middle element is the empty sentinel"
            );
        }

        // A *closing* comma produces no further group (the algorithm stops once the
        // input is empty), so `a,` is the one-element list `[a]`.
        let mut stores = CssStores::new();
        let trailing = ValueParser::new("a,", Span { start: 0, end: 2 }).parse(&mut stores);
        let CssValue::CommaSeparated { values, .. } = trailing else {
            panic!("expected a comma list");
        };
        assert_eq!(stores.view().values(values).len(), 1);
    }

    #[test]
    fn test_parse_handles_trailing_whitespace() {
        let source = "red  ,  blue  ";
        let span = Span { start: 0, end: 14 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));
        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 2);
            // Spans should exclude trailing whitespace
        }
    }

    #[test]
    fn test_parse_single_value_with_whitespace() {
        let source = "  auto  ";
        let span = Span { start: 0, end: 8 };
        let parser = ValueParser::new(source, span);
        let value = parser.parse(&mut CssStores::new());
        assert!(matches!(value, CssValue::Identifier { .. }));
        if let CssValue::Identifier { span } = value {
            assert_eq!(span.text(source).trim(), "auto");
        }
    }

    #[test]
    fn test_trimmed_end_helper() {
        let source = "red  ,  blue";
        let span = Span { start: 0, end: 12 };
        let parser = ValueParser::new(source, span);

        // Test trimming "red  " (positions 0-5, trimmed should be 0-3)
        let trimmed = parser.trimmed_end(source, 0, 5);
        assert_eq!(trimmed, 3);

        // Test trimming "  blue" (no trailing space)
        let trimmed = parser.trimmed_end(source, 8, 12);
        assert_eq!(trimmed, 12);
    }

    #[test]
    fn test_nested_sub_parsers_with_parse() {
        // Test same-source recursion through actual parsing
        let source = "a, b, c";
        let span = Span { start: 0, end: 7 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));

        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 3);

            // Each value should have correct span
            for (i, val) in values.iter().enumerate() {
                let val_span = val.span();
                // Verify spans are in correct order and non-overlapping
                if i > 0 {
                    let prev_span = values[i - 1].span();
                    assert!(val_span.start > prev_span.end);
                }
            }
        }
    }

    #[test]
    fn test_multibyte_non_ascii_value_is_single_leaf() {
        // U+4E20 encodes a 0xA0 byte that a per-byte `as char` cast would alias
        // to NBSP, classifying the lone token as a whitespace list and recursing
        // on the identical range forever. It must parse as a single leaf.
        let source = "丠";
        let span = Span {
            start: 0,
            end: source.len() as u32,
        };
        let parser = ValueParser::new(source, span);
        let value = parser.parse(&mut CssStores::new());
        assert!(matches!(value, CssValue::Identifier { .. }));
    }

    #[test]
    fn test_comment_unbalanced_paren_does_not_open_nesting() {
        // A `(` inside a comment is comment text. Stepping over the comment whole
        // (`scan::comment_end`) leaves the paren depth at 0, so the real top-level comma
        // still splits and `classify_separators` and the cursor agree.
        //
        // While the cursor was comment-blind this `(` opened a paren it never closed, the
        // comma became unreachable, and the progress guard collapsed the whole range to a
        // single leaf.
        let source = "/* ( */ a, b";
        let span = Span {
            start: 0,
            end: source.len() as u32,
        };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        let CssValue::CommaSeparated { values, .. } = value else {
            panic!("expected a comma list, got {value:?}");
        };
        let values = stores.view().values(values);
        assert_eq!(values.len(), 2);
        // Element 0 is `/* ( */ a` — the comment is ONE member, so its interior is
        // never re-tokenized.
        let CssValue::List {
            values: members, ..
        } = values[0]
        else {
            panic!(
                "expected a space-separated first element, got {:?}",
                values[0]
            );
        };
        let members = stores.view().values(members);
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].span().text(source), "/* ( */");
        assert!(matches!(values[1], CssValue::Identifier { .. }));
    }

    #[test]
    fn whitespace_element_with_a_parenthesized_comment_is_one_leaf() {
        // A whitespace list's element reaches `parse_scanned` already classified
        // separator-free, while `fast_scan` bails on this element's comment though it
        // sits inside the parens — the case `unclassified_path_builds_leaf` grades (its
        // `debug_assert` runs here). The element stays one member, its comment inside it.
        let source = "f(a /* c */ b) x";
        let span = Span {
            start: 0,
            end: source.len() as u32,
        };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        let CssValue::List { values, .. } = value else {
            panic!("expected a space-separated list, got {value:?}");
        };
        let values = stores.view().values(values);
        assert_eq!(values.len(), 2);
        assert_eq!(values[0].span().text(source), "f(a /* c */ b)");
        assert!(parser.unclassified_path_builds_leaf("f(a /* c */ b)"));
        assert_eq!(values[1].span().text(source), "x");
    }

    #[test]
    fn test_comment_interior_comma_is_not_a_separator() {
        // The corruption this opacity exists to prevent: the comma inside the comment
        // would split the element in two, and the halves would come back re-tokenized —
        // interior whitespace collapsed, the body broken at its own comma, `#FFF` and
        // `.5px` normalized *inside* the comment.
        let source = "color 0.3s /* keep   this,  #FFF  .5px */, background 0.3s";
        let span = Span {
            start: 0,
            end: source.len() as u32,
        };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        let CssValue::CommaSeparated { values, .. } = value else {
            panic!("expected a comma list, got {value:?}");
        };
        let values = stores.view().values(values);
        assert_eq!(values.len(), 2);
        assert_eq!(
            values[0].span().text(source),
            "color 0.3s /* keep   this,  #FFF  .5px */"
        );
        assert_eq!(values[1].span().text(source), "background 0.3s");
    }

    #[test]
    fn test_complex_multiline_box_shadow() {
        // Real-world test case from fixture
        let source = "0 2px 4px rgba(0, 0, 0, 0.1),\n    0 4px 8px rgba(0, 0, 0, 0.2)";
        let span = Span { start: 0, end: 63 };
        let parser = ValueParser::new(source, span);
        let mut stores = CssStores::new();
        let value = parser.parse(&mut stores);
        assert!(matches!(value, CssValue::CommaSeparated { .. }));

        if let CssValue::CommaSeparated { values, .. } = value {
            let values = stores.view().values(values);
            assert_eq!(values.len(), 2);

            // First value: "0 2px 4px rgba(0, 0, 0, 0.1)"
            assert!(matches!(values[0], CssValue::List { .. }));
            if let &CssValue::List { values: parts, .. } = &values[0] {
                let parts = stores.view().values(parts);
                assert_eq!(parts.len(), 4);
                // Last part should be a color (rgba recognized as color)
                assert!(matches!(parts[3], CssValue::Color { .. }));
            }

            // Second value: "0 4px 8px rgba(0, 0, 0, 0.2)"
            assert!(matches!(values[1], CssValue::List { .. }));
        }
    }
}
