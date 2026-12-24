//! ## The crate's whitespace discipline — read this before adding a whitespace test
//!
//! `tsv_svelte` has exactly **two** standing whitespace questions, one class each, and which
//! one a site wants follows from the question it is answering — never from the language the
//! code is written in. A read that answers neither is an exception and has to argue for itself;
//! the three that do are enumerated at the bottom of this doc.
//!
//! | question | class | where |
//! | --- | --- | --- |
//! | does this END A TOKEN / separate a keyword? (parse) | [`is_svelte_ws`] — JS `\s` | parser, lexer, and any printer read that MIRRORS one |
//! | may a formatter add, drop or respell this without changing what RENDERS? | [`is_collapsible_ws`] — `[ \t\n\r]` | printer text/fill |
//!
//! A third question is the DIFFERENCE of the two: which characters does the parse delete at the
//! very end of the document (`template.trimEnd()`, JS `\s`) that the compiler renders
//! everywhere else? [`is_end_trimmed_content`] answers it, for the one printer read that asks —
//! the template text the section reorder leaves at the end of the output.
//!
//! ⚠️ **Rust's own whitespace is neither, and reaching for it is the recurring bug.**
//! `str::trim*`, `str::split_whitespace` and `char::is_whitespace` are Unicode `White_Space`,
//! which disagrees with JS `\s` in BOTH directions — it **lacks U+FEFF** and **adds U+0085
//! NEL** — while `u8::is_ascii_whitespace` and a hand-written `b' ' | b'\t' | …` byte match are
//! narrower still, missing every non-ASCII member.
//!
//! ⚠️ **The trap is not this crate's**, and treating it as this crate's is how the rest of it
//! stayed open after the sites below were fixed: it has been found in FOUR crates, and the
//! workspace-wide index — every class, which oracle each answers to, and the sites in
//! `tsv_lang` / `tsv_ts` / `tsv_css` — is the module doc on `tsv_lang`'s `whitespace.rs`,
//! beside the shared predicate. The five sites HERE, each reached only by a spelling no
//! fixture and no real repo contains, and each with its own symptom:
//!
//! - an unquoted attribute value's terminator (a BYTE match) absorbed the character, turning
//!   an expression attribute into a quoted string the Svelte compiler rejects;
//! - a `{:…}` continuation run cut at a LITERAL SPACE, so `{:else⏎if x}` over-rejected and
//!   `{:else⇥junk}` over-accepted;
//! - the document's trailing-text `trim_end` dropped a NEL canonical keeps and kept a U+FEFF
//!   canonical drops;
//! - the printer's `lang` read trimmed with `str::trim`, so `lang="<ZWNBSP>css"` froze a body
//!   prettier formats. ⚠️ The only one of the five whose answer is **not** [`is_svelte_ws`]:
//!   that class alone fails the mirror-image case (`lang="<NEL>css"`), so the trim took the
//!   union instead — see the last bullet below;
//! - `scan_past_trailing_comments` (the wire's mimic of acorn's post-expression token scan)
//!   ended early, so `{expr<NBSP>/* c */}` lost the comment's `trailingComments` attachment
//!   AND its root `comments` entry.
//!
//! Three whitespace reads here are deliberately NOT [`is_svelte_ws`], and each carries its own
//! argument. None of them is "Rust's class, and safe" — one is *narrower* than either class
//! above, and naming it Rust's is what would send the next sweep at a site that is already
//! right:
//!
//! - `is_horizontal_ws` (printer/text.rs) is a BYTE match, `[ \t\r]` — narrower than
//!   everything above, and answering to Svelte's own `regex_not_whitespace` (`/[^ \t\r\n]/`).
//!   It asks whether a byte lets a NEWLINE RUN continue; a form feed is rendered content
//!   there, so it must END the run, which every wider class would get wrong.
//! - `is_separator_like_text` (printer/nodes/fragment_doc.rs) is the one read that really is
//!   Rust's `char::is_whitespace`, and deliberately **wider** than either class above: it asks
//!   "is this text node a separator rather than a word for the fill to pack", where an NBSP is
//!   a separator and a `[ \t\n\r]` reading would call it prose.
//! - `narrow_lang_value`'s trim (ast/mod.rs) is wider still — the UNION of JS `\s` and
//!   Rust's `White_Space` — and mirrors no oracle at all: tsv's formattable-`lang` list is an
//!   ALLOWLIST that the trim feeds, so widening can only route a name toward formatting, while
//!   either class alone gives one witness away. Argued in full at that function.
//!
//! ⚠️ Every OTHER `str::trim*` still in this crate is **unclassified, not sanctioned** — the
//! list above is a record of the reads that have been argued, not a clean bill of health for
//! the rest. Ask a new one which oracle it mirrors before assuming Rust's class is fine.

/// Whether `c` is whitespace to **Svelte's parser** — the class that separates tokens,
/// ends a tag-name or attribute-name run, and satisfies a block keyword's required space.
///
/// This is exactly JS's `\s` ([`tsv_lang::is_js_whitespace`], which owns the set and
/// its exhaustive test), because every place Svelte asks the question is spelled in
/// JS: `is_whitespace(cc)` (`1-parse/index.js`, backing `allow_whitespace` /
/// `require_whitespace`) enumerates these code points by hand, and the name-run regexes match
/// the same set through `\s` — `regex_whitespace_or_slash_or_closing_tag = /(\s|\/|>)/` for
/// tag names and `regex_token_ending_character = /[\s=/>"']/` for attribute and directive
/// names (both in `1-parse/state/element.js`), as do the raw-text closes `/<\/script\s*>/`,
/// `/<\/style\s*>/` and the RCDATA close `/<\/textarea(\s[^>]*)?>/iy`.
///
/// It keeps its own name here because the *question* is Svelte-specific — "does this end a
/// token in this parser" — while the shared definition answers only "is this JS `\s`". The
/// two ⚠️ traps (`char::is_whitespace()` differs in both directions; U+FEFF and U+0085 are
/// the witnesses) live with the definition.
///
/// ⚠️ Not [`is_collapsible_ws`], the narrower render
/// class (`[ \t\n\r]`). That one answers "may a formatter add, drop or respell this without
/// changing what renders"; this one answers "does this end a token". A form feed is
/// whitespace here and rendered content there.
///
/// ⚠️ And **not** `tsv_ts`'s `is_es_whitespace`, which is the `WhiteSpace` production
/// *alone*: a JS lexer matches `LineTerminator` separately because a newline drives ASI,
/// so that predicate deliberately omits `<LF>`/`<CR>`/`<LS>`/`<PS>`. This class is the
/// union of both productions (that is what `\s` means), so it is a strict superset.
pub(crate) use tsv_lang::is_js_whitespace as is_svelte_ws;

/// Whether `b` is **collapsible whitespace** — the characters CSS white-space processing
/// actually acts on, and therefore the ones a formatter may add, drop or respell without
/// changing what renders: `[ \t\n\r]`.
///
/// ⚠️ This is **narrower than Rust's `is_ascii_whitespace`**, which includes the form feed
/// `\x0c`, and the difference is not cosmetic. CSS Text 3 §White Space Processing: "white
/// space processing in CSS affects only the document white space characters: spaces
/// (U+0020), tabs (U+0009), and segment breaks" — and in HTML the segment break is U+000A,
/// since the DOM normalizes CR/CRLF away. U+000C is in none of those, so it is *rendered
/// content*: Svelte's `clean_nodes` classifies with `regex_not_whitespace` = `/[^ \t\r\n]/`
/// and keeps a form feed verbatim. Classifying one as whitespace lets the render-free
/// boundary trim delete it and the inter-sibling collapse respell it as a space — both
/// content changes, invisible to a corpus diff against prettier, whose own class
/// (`[\t\n\f\r ]`) has the same defect. See
/// [text_form_feed_prettier_divergence](../../../tests/fixtures/svelte/elements/text_form_feed_prettier_divergence/).
///
/// ⚠️ It is equally **not** the *tokenizer's* whitespace, which does include the form feed (a
/// form feed separates attributes) and every Unicode space besides. This is a question about
/// what RENDERS, so it is the printer's and `Text`'s class alone — the parser and lexer ask
/// the token-separator question instead, and answer it with
/// [`is_svelte_ws`].
#[inline]
pub(crate) const fn is_collapsible_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// `is_collapsible_ws` over a `char`, for the `str` pattern positions
/// (`starts_with`, `ends_with`, `split`, …).
///
/// ⚠️ Not for a trim: `trim_matches(f)` and its halves build a searcher that decodes a char
/// from an end before it can reject, and a text node's edges are asked once per node — use
/// `trim_start_collapsible_ws` / `trim_end_collapsible_ws`, which are the same answer on
/// bytes, since every member of this class is one ASCII byte. The byte walk pays here because
/// what it walks is long (an edge is a newline and its indent): a one-space trim gains only
/// where its byte body inlines, the form of `tsv_lang`'s `trim_start_js_whitespace`.
#[inline]
pub fn is_collapsible_ws_char(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// Byte length of the [`is_collapsible_ws`] run at the head of `s` — exact, since every
/// member is one ASCII byte, so the answer is a byte boundary and a char boundary at once.
#[inline]
pub(crate) fn collapsible_ws_prefix_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && is_collapsible_ws(bytes[i]) {
        i += 1;
    }
    i
}

/// Byte length of the [`is_collapsible_ws`] run at the tail of `s` — the mirror of
/// [`collapsible_ws_prefix_len`].
#[inline]
pub(crate) fn collapsible_ws_suffix_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && is_collapsible_ws(bytes[i - 1]) {
        i -= 1;
    }
    bytes.len() - i
}

/// Whether `s` is [`is_collapsible_ws`] throughout (an empty `s` is).
#[inline]
pub(crate) fn is_collapsible_ws_str(s: &str) -> bool {
    collapsible_ws_prefix_len(s) == s.len()
}

/// `s.trim_start_matches(is_collapsible_ws_char)` on bytes — see [`is_collapsible_ws_char`].
#[inline]
pub(crate) fn trim_start_collapsible_ws(s: &str) -> &str {
    &s[collapsible_ws_prefix_len(s)..]
}

/// `s.trim_end_matches(is_collapsible_ws_char)` on bytes — see [`is_collapsible_ws_char`].
#[inline]
pub(crate) fn trim_end_collapsible_ws(s: &str) -> &str {
    &s[..s.len() - collapsible_ws_suffix_len(s)]
}

/// The runs of `s` between [`is_collapsible_ws_char`] characters, empties skipped, each as a
/// slice of `s` — the split the printer counts a text node's prose words with. It steps the
/// same walk as [`collapsible_word_ranges`], the fill's splitter, so a word counted here is a
/// word packed there.
#[inline]
pub(crate) fn split_collapsible_ws(s: &str) -> impl Iterator<Item = &str> {
    CollapsibleWords { s, pos: 0 }
}

/// The runs of `s` between [`is_collapsible_ws_char`] characters, empties skipped, each as
/// its byte range in `s` — the word split of a text node's fill (prettier's
/// `splitTextToDocs`, `/[\t\n\f\r ]+/`). A range rather than a slice because `s` is itself a
/// span of a longer document, and the fill names each word by position (a doc text resolved
/// against the source at render) rather than copying it.
///
/// A word split *is* a whitespace classification — every character it splits at is deleted along
/// with the run it stood for — so it shares [`is_collapsible_ws_char`] rather than restating the
/// class. `str::split_ascii_whitespace` is the same function over the **wider** set, and using it
/// here dropped a form feed out of the middle of a word; `str::split_whitespace` is wider still
/// and would drop a non-breaking space.
///
/// A byte walk, not `str::split(is_collapsible_ws_char)`: that searcher decodes a char per
/// byte of every text node's prose to find a class that is four ASCII bytes, and the fill asks
/// it of every content text it packs.
#[inline]
pub(crate) fn collapsible_word_ranges(s: &str) -> impl Iterator<Item = CollapsibleWord> {
    CollapsibleWordRanges {
        bytes: s.as_bytes(),
        pos: 0,
    }
}

/// One word of [`collapsible_word_ranges`]: a maximal run of non-[`is_collapsible_ws`] bytes,
/// as offsets into the string that was split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CollapsibleWord {
    pub(crate) start: u32,
    pub(crate) end: u32,
    /// Whether every byte of the word is ASCII, read off the walk that found its end. A
    /// word holds no `\t` and no `\n` (both end one), so an ASCII word is one column a
    /// byte: its display width is its byte length.
    pub(crate) is_ascii: bool,
}

impl CollapsibleWord {
    /// The word's text, sliced from the string it was split out of.
    #[inline]
    pub(crate) fn extract<'a>(&self, s: &'a str) -> &'a str {
        &s[self.start as usize..self.end as usize]
    }
}

/// The next word of `bytes` at or after `from`, as `(start, end, bits)` — the one walk both
/// word iterators step. The class being ASCII is what makes each cut a char boundary.
/// `bits` is the OR of the word's bytes, so its top bit says whether any is non-ASCII; a
/// caller that does not read it pays nothing for it.
#[inline]
fn next_collapsible_word(bytes: &[u8], from: usize) -> Option<(usize, usize, u8)> {
    let mut start = from;
    while start < bytes.len() && is_collapsible_ws(bytes[start]) {
        start += 1;
    }
    if start == bytes.len() {
        return None;
    }
    // `bytes[start]` is a non-member by construction, so the word scan begins past it.
    let mut bits = bytes[start];
    let mut end = start + 1;
    while end < bytes.len() && !is_collapsible_ws(bytes[end]) {
        bits |= bytes[end];
        end += 1;
    }
    Some((start, end, bits))
}

/// The iterator behind [`split_collapsible_ws`]: `pos` is where the unconsumed tail begins.
struct CollapsibleWords<'a> {
    s: &'a str,
    pos: usize,
}

impl<'a> Iterator for CollapsibleWords<'a> {
    type Item = &'a str;

    #[inline]
    fn next(&mut self) -> Option<&'a str> {
        let Some((start, end, _)) = next_collapsible_word(self.s.as_bytes(), self.pos) else {
            self.pos = self.s.len();
            return None;
        };
        self.pos = end;
        Some(&self.s[start..end])
    }
}

/// The iterator behind [`collapsible_word_ranges`].
struct CollapsibleWordRanges<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl Iterator for CollapsibleWordRanges<'_> {
    type Item = CollapsibleWord;

    #[inline]
    fn next(&mut self) -> Option<CollapsibleWord> {
        let Some((start, end, bits)) = next_collapsible_word(self.bytes, self.pos) else {
            self.pos = self.bytes.len();
            return None;
        };
        self.pos = end;
        Some(CollapsibleWord {
            start: start as u32,
            end: end as u32,
            is_ascii: bits < 0x80,
        })
    }
}

/// The `leading` (else trailing) edge whitespace run of a text node's `raw` — its
/// [`is_collapsible_ws_char`] prefix (else suffix), empty when that edge is content. The one
/// slice every edge question reads (a newline count, a blank-line presence, a boundary's
/// authoring), so the edge is delimited by the same class the fill collapses.
#[inline]
pub fn text_edge_ws(raw: &str, leading: bool) -> &str {
    if leading {
        &raw[..collapsible_ws_prefix_len(raw)]
    } else {
        &raw[raw.len() - collapsible_ws_suffix_len(raw)..]
    }
}

/// The number of newlines in a text node's `leading` (else trailing) edge whitespace run
/// ([`text_edge_ws`]) — `0` for a glued edge, `1` for an authored line break, `2+` for an
/// authored blank line. The one count every edge-newline question reads.
///
/// Counted in the walk that finds the edge — every member of the class is one ASCII byte, so
/// the run is the [`collapsible_ws_prefix_len`] / [`collapsible_ws_suffix_len`] walk and the
/// count is its `\n` bytes — rather than delimiting the edge first and then counting through
/// `matches('\n')`, whose `char` searcher is an out-of-line call per newline on a run of a
/// few bytes.
#[inline]
pub(crate) fn text_edge_newlines(raw: &str, leading: bool) -> usize {
    let bytes = raw.as_bytes();
    let mut newlines = 0;
    if leading {
        for &b in bytes {
            if !is_collapsible_ws(b) {
                break;
            }
            newlines += usize::from(b == b'\n');
        }
    } else {
        for &b in bytes.iter().rev() {
            if !is_collapsible_ws(b) {
                break;
            }
            newlines += usize::from(b == b'\n');
        }
    }
    newlines
}

/// The character at byte offset `i` in `source` and its UTF-8 width, or `None` at or past
/// the end. `i` must be a character boundary.
///
/// The shared scanning primitive behind the name-run and tag-close scans. It dispatches on
/// the raw byte and **decodes only on the non-ASCII branch** (an ASCII byte *is* its own
/// `char`), the way the lexer's own cursor does — these scans run per character of every
/// name in the document, where an unconditional decode is a measurable regression.
///
/// Returning the width is what keeps a caller on character boundaries: a multi-byte
/// character has to be stepped over whole, because the next call slices `source[i..]`.
/// Handing back the `char` rather than a bool lets each scan ask its own question of it, so
/// the byte-vs-char dispatch exists once instead of once per predicate.
#[inline]
pub(crate) fn char_at(source: &str, i: usize) -> Option<(char, usize)> {
    let b = *source.as_bytes().get(i)?;
    if b.is_ascii() {
        return Some((b as char, 1));
    }
    let c = source[i..].chars().next()?;
    Some((c, c.len_utf8()))
}

/// Byte offset of the first character at/after `start` that `is_terminator` accepts, or the
/// end of `source` when none does. The name is `source[start..end]`.
///
/// The one scan behind both of Svelte's `read_tag` name runs — the tag-name class
/// (`parser/element.rs`) and the attribute/directive class (`parser/attribute.rs`) ask the
/// same question of the same cursor and differ **only** in that predicate, so the loop lives
/// here once and each class stays its own named predicate
/// (`is_tag_name_terminator` / `is_attr_name_terminator` — the two sets are genuinely
/// different, and collapsing them into one predicate would be the bug).
///
/// Generic over the predicate rather than taking a `fn` pointer so each caller monomorphizes
/// to its own inlined class test: this runs per character of every name in the document.
#[inline]
pub(crate) fn name_run_end(
    source: &str,
    start: usize,
    is_terminator: impl Fn(char) -> bool,
) -> usize {
    let mut end = start;
    while let Some((c, width)) = char_at(source, end) {
        if is_terminator(c) {
            break;
        }
        end += width;
    }
    end
}

/// The UTF-8 width of the Svelte-whitespace character at byte offset `i` in `source`, or
/// `None` when `i` is at/past the end or the character there is not whitespace.
///
/// The scanning form of [`is_svelte_ws`], for the tag-close scans.
#[inline]
pub(crate) fn svelte_ws_width_at(source: &str, i: usize) -> Option<usize> {
    let (c, width) = char_at(source, i)?;
    is_svelte_ws(c).then_some(width)
}

/// Byte offset of the first non-whitespace character at/after `start`, or the end of `source`
/// when none follows.
///
/// Svelte's `allow_whitespace()` (`1-parse/index.js`) over a raw offset rather than the parser
/// cursor — for the scans that own their own cursor and only resync the lexer once at the end.
#[inline]
pub(crate) fn skip_svelte_ws(source: &str, start: usize) -> usize {
    let mut i = start;
    while let Some(width) = svelte_ws_width_at(source, i) {
        i += width;
    }
    i
}

/// Byte offset where the interior of the `{` at `brace_pos` begins — Svelte's `eat('{')`
/// followed by `allow_whitespace()`.
///
/// ⚠️ **The one question every brace-led reader must ask, and the one place to ask it.**
/// The gap between a brace and what follows it is any width, so a reader that reaches its
/// content by a fixed `brace_pos + 2` has baked in width **zero** — and both bugs that
/// produced this helper were exactly that: `parse_attach_tag` read the author's space as the
/// `attach` keyword's first byte, and the sequence placement guard missed a marker one space
/// over, then rejected the glued form its own printer produced from it. A named helper is
/// what makes a fourth reader that forgets visible; three independent `skip_svelte_ws(source,
/// pos + 1)` calls agreeing was invisible.
///
/// ⚠️ **A fixed offset is not the only spelling of the mistake** — resuming from a lexer
/// TOKEN's end is the same assumption wearing a different hat, since the marker braces are one
/// token ACROSS the gap. That is a question about token boundaries rather than about byte
/// arithmetic, so it is not this helper's to answer; it is answered at
/// `parser::attribute::SvelteParser::attribute_name_run_end`, which is where a static
/// `<script>` head's `{ #a}` folded the author's whitespace into an attribute name. A sweep
/// for this class has to read both spellings.
///
/// `brace_pos + 1` is always a char boundary — `{` is one byte.
#[inline]
pub(crate) fn brace_interior_start(source: &str, brace_pos: usize) -> usize {
    skip_svelte_ws(source, brace_pos + 1)
}

/// Whether `c` is template **content** that Svelte's `parse` deletes when it ends the document.
///
/// The parser reads `template.trimEnd()`, and JavaScript's trim class is ECMAScript `WhiteSpace`
/// plus `LineTerminator` ([`is_svelte_ws`], JS `\s`). The compiler's own whitespace, the one
/// that decides what renders, is only `[ \t\r\n]`
/// ([`is_collapsible_ws_char`]) — so the
/// difference is a set of characters that render as text anywhere but at the very end of the
/// source: `<VT>`, `<FF>`, U+00A0, U+FEFF, the other `Zs` spaces, U+2028 and U+2029. Not Rust's
/// `char::is_whitespace`, which lacks U+FEFF and adds U+0085; and nothing in the C1 range, which
/// Svelte's character-reference decoder remaps through windows-1252, is ever a member.
pub(crate) fn is_end_trimmed_content(c: char) -> bool {
    is_svelte_ws(c) && !is_collapsible_ws_char(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ECMAScript `WhiteSpace` + `LineTerminator` code point (the class `trimEnd()`
    /// strips), split by whether Svelte's compiler renders it.
    #[test]
    fn end_trimmed_content_is_the_trim_class_minus_collapsible_whitespace() {
        let collapsible = ['\t', '\n', '\r', ' '];
        let content = [
            '\u{b}', '\u{c}', '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}',
            '\u{2004}', '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}',
            '\u{2028}', '\u{2029}', '\u{202f}', '\u{205f}', '\u{3000}', '\u{feff}',
        ];
        assert_eq!(collapsible.len() + content.len(), 25);
        for c in collapsible {
            assert!(!is_end_trimmed_content(c), "{c:?}");
        }
        for c in content {
            assert!(is_end_trimmed_content(c), "{c:?}");
        }
        // Rust's `White_Space` adds NEL; U+180E left `Zs` in Unicode 6.3; U+200B is `Cf`.
        for c in ['\u{85}', '\u{180e}', '\u{200b}', 'a', ';'] {
            assert!(!is_end_trimmed_content(c), "{c:?}");
        }
        // Exhaustive: exactly the 21 content characters, and no C1 control among them.
        let members: Vec<char> = (0..=0x10_ffff_u32)
            .filter_map(char::from_u32)
            .filter(|&c| is_end_trimmed_content(c))
            .collect();
        assert_eq!(members, content);
    }

    /// `char_at`'s two branches must agree with a plain decode at every code point — the
    /// ASCII branch skips the decoder entirely, so a divergence there would mis-scan silently.
    #[test]
    fn char_at_matches_a_plain_decode_everywhere() {
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let s = c.to_string();
            assert_eq!(char_at(&s, 0), Some((c, c.len_utf8())), "U+{cp:04X}");
        }
        // a mid-string offset, and the two out-of-range forms
        assert_eq!(char_at("aé", 1), Some(('é', 2)));
        assert_eq!(char_at("a", 1), None);
        assert_eq!(char_at("", 0), None);
    }

    #[test]
    fn width_at_decodes_every_member_and_stops_on_non_whitespace() {
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let s = c.to_string();
            assert_eq!(
                svelte_ws_width_at(&s, 0),
                is_svelte_ws(c).then(|| c.len_utf8()),
                "U+{cp:04X}"
            );
        }
        assert_eq!(svelte_ws_width_at("a", 0), None);
        assert_eq!(svelte_ws_width_at("", 0), None);
        assert_eq!(svelte_ws_width_at("a", 9), None);
    }
}

#[cfg(test)]
mod collapsible_ws_tests {
    use super::*;

    /// Every arrangement of the four members, a non-member ASCII space relative (`<FF>`), a
    /// multi-byte space (`<NBSP>`), content, and the two ASCII controls at the ends of the
    /// range (`<NUL>`, `<DEL>`), zero to four pieces long — the axis a corpus samples
    /// arbitrarily and a byte walk must get right at every offset.
    fn for_every_arrangement(check: impl FnMut(&str)) {
        let nul = char::from(0_u8).to_string();
        let del = char::from(0x7f_u8).to_string();
        let pieces = [
            " ", "\t", "\n", "\r", "\u{c}", "\u{a0}", "x", "é", &nul, &del,
        ];
        crate::test_support::for_every_arrangement(&pieces, 4, check);
    }

    /// The byte trims agree with the char-predicate searchers.
    #[test]
    fn byte_trims_match_the_searchers() {
        for_every_arrangement(|s| {
            assert_eq!(
                trim_start_collapsible_ws(s),
                s.trim_start_matches(is_collapsible_ws_char),
                "{s:?}"
            );
            assert_eq!(
                trim_end_collapsible_ws(s),
                s.trim_end_matches(is_collapsible_ws_char),
                "{s:?}"
            );
            assert_eq!(
                text_edge_ws(s, true).len(),
                collapsible_ws_prefix_len(s),
                "{s:?}"
            );
            assert_eq!(
                text_edge_ws(s, false).len(),
                collapsible_ws_suffix_len(s),
                "{s:?}"
            );
        });
    }

    /// The edge newline count is the `\n` count of the edge run [`text_edge_ws`] delimits, at
    /// both ends — a `\r` (alone or before a `\n`) is edge whitespace but no newline, and a
    /// form feed or a no-break space ends the edge like content.
    #[test]
    fn edge_newlines_match_the_edge_run() {
        for_every_arrangement(|s| {
            for leading in [true, false] {
                assert_eq!(
                    text_edge_newlines(s, leading),
                    text_edge_ws(s, leading).matches('\n').count(),
                    "{s:?} leading={leading}"
                );
            }
        });
        assert_eq!(text_edge_newlines("\r\n\r\n\tx", true), 2);
        assert_eq!(text_edge_newlines("x\n\t\r\n  ", false), 2);
        assert_eq!(text_edge_newlines("\n\u{c}\nx", true), 1);
        assert_eq!(text_edge_newlines("x\n\u{a0}\n", false), 1);
        assert_eq!(text_edge_newlines("\n\n", true), 2);
        assert_eq!(text_edge_newlines("", false), 0);
    }

    /// The byte splitter yields exactly the words `split(is_collapsible_ws_char)` yields with
    /// the empties dropped.
    #[test]
    fn byte_split_matches_the_searcher() {
        for_every_arrangement(|s| {
            let words: Vec<&str> = split_collapsible_ws(s).collect();
            let reference: Vec<&str> = s
                .split(is_collapsible_ws_char)
                .filter(|w| !w.is_empty())
                .collect();
            assert_eq!(words, reference, "{s:?}");
        });
    }

    /// The range splitter names exactly the words the slice splitter yields, each range
    /// extracting to its word and flagged ASCII exactly when the word is — which, for a word,
    /// is exactly when it holds no byte a width depends on.
    #[test]
    fn word_ranges_match_the_slice_split() {
        for_every_arrangement(|s| {
            let words: Vec<&str> = split_collapsible_ws(s).collect();
            let ranged: Vec<&str> = collapsible_word_ranges(s)
                .map(|word| {
                    let text = word.extract(s);
                    assert_eq!(word.is_ascii, text.is_ascii(), "{s:?} word {text:?}");
                    assert_eq!(
                        word.is_ascii,
                        !text.bytes().any(tsv_lang::printing::is_width_relevant),
                        "{s:?} word {text:?}"
                    );
                    text
                })
                .collect();
            assert_eq!(ranged, words, "{s:?}");
        });
    }
}
