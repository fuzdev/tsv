//! The unquoted `url(...)`: where one opens, where it ends, and how it is trimmed.
//!
//! An unquoted `url(...)` is an opaque `<url-token>` (css-syntax-3 §4.3.6): its content —
//! colons (`http://`), commas, quotes, a `/*` — is text, preserved verbatim, with only the
//! whitespace just inside the parens trimmed. So every scanner that walks the *text* of a value
//! or a prelude steps one whole, as it does an escape, a comment and a string, by asking
//! [`opens_url`] of each `(` it meets and [`url_close`] for the end. The parser and the
//! printer both ask, so the rules live here at the crate root rather than in either.
//!
//! The lexer and the declaration's boundary scan bound the token itself
//! ([`crate::lexer::url_token_close`]), which is where [`url_close`] starts from. A reader of
//! *tokens* that must agree with a text scan asks [`url_token_extent`].

use std::borrow::Cow;

use crate::comments::{comment_end_checked, is_comment_start};
use crate::escapes::{decodes_to_ascii_ignore_case, escape_len, live_hex_escape_ends_at};
use crate::lexer::{is_ascii_css_whitespace, string_end, url_arg_is_quoted, url_token_close};

/// Does the `(` at `open` open an unquoted `url(…)`: is the identifier it is glued to `url`,
/// in any case or escape spelling, and its argument no string?
///
/// `open` must stand outside every comment, string and escape, which any scanner that steps
/// those whole is at a `(` it acts on.
///
/// Inlined by force: it is asked at every `(`, and the test of the one byte ahead of it, which
/// turns most away, costs less than the call.
#[expect(clippy::inline_always)]
#[inline(always)]
pub(crate) fn opens_url(text: &str, open: usize) -> bool {
    debug_assert_eq!(text.as_bytes().get(open), Some(&b'('));
    open > 0 && MAY_END_L[text.as_bytes()[open - 1] as usize] && names_url(text, open)
}

/// The bytes that can end a spelling of an `l`: itself, the end of its hex code point
/// (`\6c` / `\4C`), or the whitespace that ends such an escape.
///
/// A table, since every scanner's loop holds this test inline, where a `matches!` costs more.
/// Testing both bytes of [`may_end_url`] there costs more than the calls it saves.
const MAY_END_L: [bool; 256] = {
    let mut table = [false; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        table[i] = matches!(b, b'l' | b'L' | b'c' | b'C') || b.is_ascii_whitespace();
        i += 1;
    }
    table
};

/// The rest of [`opens_url`], past its test of the last byte.
#[inline(never)]
fn names_url(text: &str, open: usize) -> bool {
    may_end_url(&text.as_bytes()[..open])
        && name_is_url(text, open)
        && !url_arg_is_quoted(text, open + 1)
}

/// Can `head`, the text ahead of a `(`, end in a spelling of `url`? A test of its last two
/// bytes, ahead of the walk back over the whole name.
#[inline]
fn may_end_url(head: &[u8]) -> bool {
    let &[.., before, last] = head else {
        return false;
    };
    match last {
        b'l' | b'L' => {
            matches!(before, b'r' | b'R' | b'\\')
                || before.is_ascii_hexdigit()
                || is_ascii_css_whitespace(before)
        }
        b'c' | b'C' => matches!(before, b'4' | b'6'),
        _ => matches!(before, b'c' | b'C' | b'\r'),
    }
}

/// Is the identifier ending at `end` the name `url`?
///
/// Read back from its end, over everything an identifier can hold: its own code points, an
/// escape whole, and the whitespace that ends a hex one. A `$` opens an identifier here, so
/// `$url(` is a function like `blurl(`; and an identifier behind a `#` or an `@` is the rest of
/// a hash or an at-keyword (css-syntax-3 §4.3.1), which opens no url either.
fn name_is_url(text: &str, end: usize) -> bool {
    let bytes = text.as_bytes();
    // `url` as nearly every stylesheet writes it: at the start, or behind a byte that is no
    // part of a name and escapes nothing.
    if let Some(at) = end.checked_sub(3)
        && bytes[at..end].eq_ignore_ascii_case(b"url")
        && at.checked_sub(1).is_none_or(|before| {
            matches!(bytes[before], b' ' | b',' | b'(')
                && (before == 0
                    || bytes[before - 1] != b'\\' && !bytes[before - 1].is_ascii_hexdigit())
        })
    {
        return true;
    }
    let mut start = end;
    while let Some(at) = start.checked_sub(1) {
        let b = bytes[at];
        let in_name = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'$' | b'\\')
            || !b.is_ascii()
            || is_ascii_css_whitespace(b) && live_hex_escape_ends_at(bytes, at)
            || is_escaped(bytes, at);
        if !in_name {
            break;
        }
        start = at;
    }
    let behind_sigil = start > 0 && matches!(bytes[start - 1], b'#' | b'@');
    let name = &text[start..end];
    !behind_sigil && decodes_to_ascii_ignore_case(name, b"url") && holds_three_characters(name)
}

/// Does `name` spell three code points, an escape counting as the one it stands for?
///
/// The comparison ahead of it decodes an escape naming no code point (`\d800`, `\110000`) to
/// nothing, where the spec has it a U+FFFD (css-syntax-3 §4.3.7), so `\d800url` is a name of
/// four that compares equal to `url`.
fn holds_three_characters(name: &str) -> bool {
    let bytes = name.as_bytes();
    let (mut i, mut count) = (0, 0);
    while i < bytes.len() {
        i += match bytes[i] {
            b'\\' => escape_len(name, i).unwrap_or(1),
            _ => 1,
        };
        count += 1;
    }
    count == 3
}

/// Is the ASCII byte at `at` what a `\` escapes: does an odd run of them stand ahead of it?
/// Not a newline, which no `\` escapes (css-syntax-3 §4.3.8).
fn is_escaped(bytes: &[u8], at: usize) -> bool {
    let backslashes = bytes[..at]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count();
    backslashes % 2 == 1 && !matches!(bytes[at], b'\n' | b'\r' | b'\x0C')
}

/// One past the `)` that ends the unquoted url whose `(` is at `open` ([`opens_url`]), or
/// `None` when nothing closes it and it takes the rest of the text, as it does for the lexer.
///
/// The url-token ends at its first unescaped `)`, whatever it holds. A bare `(` inside one
/// makes it a `<bad-url-token>`, which a file name with parens in it is (`url(a(1).png)`): its
/// first `)` closes the author's own `(`, and the rest of the name would read as the tokens
/// around the url. So where the parens balance further on, the url is taken to that `)`, and
/// printed as written; where they never do (`url(a(b) red`), the token ends where it ends.
pub(crate) fn url_close(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    // The token's own end ([`url_token_close`]), hopping to the bytes that could move it and
    // to a `(`, which sends the rest out of line.
    let mut i = open + 1;
    loop {
        i = tsv_lang::swar::next_byte_of(bytes, i, [b')', b'\\', b'(']);
        match bytes.get(i)? {
            b')' => return Some(i + 1),
            b'(' => break,
            _ => i = (i + 2).min(bytes.len()),
        }
    }
    let end = url_token_close(bytes, i)?;
    Some(bad_url_balance(text, open, end).unwrap_or(end))
}

/// [`url_close`] for the url the lexer's url-token at `start` begins, whose `(` is the token's
/// first. `None` too where the token follows a `#` or an `@`, which opens no url here
/// ([`opens_url`]).
///
/// For a reader of tokens, whose url-token ends at its first `)` alone.
pub(crate) fn url_token_extent(text: &str, start: usize) -> Option<usize> {
    let open = start + text.as_bytes()[start..].iter().position(|&b| b == b'(')?;
    opens_url(text, open).then(|| url_close(text, open))?
}

/// Does the text of the unquoted url `text[open..end]` hold a quote, a `(` or a `/*`: what
/// opens a string, a group or a comment in ordinary text, and so can be read as nothing else
/// without misreading what stands behind the url as well?
///
/// For the readers that take a url for a plain function, as prettier does: one spelled with an
/// escape in a prelude, one with an operator glued ahead of its name. They keep a url that
/// answers yes as it is written.
pub(crate) fn url_holds_opener(text: &str, open: usize, end: usize) -> bool {
    let bytes = &text.as_bytes()[open + 1..end];
    (0..bytes.len()).any(|i| matches!(bytes[i], b'"' | b'\'' | b'(') || is_comment_start(bytes, i))
}

/// One past the `)` that balances the unescaped `(`s of the url-token `text[open..end]`, if
/// one does ([`balanced_close`]).
#[cold]
#[inline(never)]
fn bad_url_balance(text: &str, open: usize, end: usize) -> Option<usize> {
    balanced_close(
        text,
        end,
        bare_opens(text, open + 1, end),
        0,
        usize::MAX,
        false,
    )
}

/// How many unescaped `(`s stand in the text of a url-token, `text[from..end]`.
fn bare_opens(text: &str, from: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let (mut i, mut count) = (from, 0);
    while i < end {
        match bytes[i] {
            b'\\' => i += 1,
            b'(' => count += 1,
            _ => {}
        }
        i += 1;
    }
    count
}

/// How many urls with parens of their own [`balanced_close`] follows, one inside the other, and
/// how many parens deep [`group_close`] looks.
///
/// The bound is what keeps urls that nothing balances (`url(a(b) url(a(b) …`) from costing a
/// walk to the end of the text each. A walk that starts at one url and is still going at the
/// next holds that next one open inside it, so no byte is walked for more urls than this,
/// however many there are. No one writes a url inside a url; past the bound the outermost only
/// ends at its first `)`, as its token does. The plain parens in a url are not counted, since
/// the value parser's depth limit is what refuses too many of those. A group's are, for the
/// same reason as the urls: a group that nothing closes holds every later one open.
const MAX_SEARCHES: usize = 32;

/// One past the `)` that closes the `depth` parens open at `from`, or `None` when nothing does.
///
/// `text[from..]` is ordinary text, so an escape, a string and a comment are stepped whole, and
/// so is a url, to the `)` that balances its own parens. One that nothing balances leaves
/// what is around it open too, so its answer is this one's.
///
/// `urls` is how many urls the search is already inside, and `deepest` how many parens may be
/// open at once. `in_group` is whether it is closing a prelude's group, which nothing closes past
/// a bare `;`, `{` or `}`: that is where the prelude ends. A url in a declaration's value has no
/// such bound, its text being the value's already.
fn balanced_close(
    text: &str,
    from: usize,
    mut depth: usize,
    urls: usize,
    deepest: usize,
    in_group: bool,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = from;
    while depth > 0 {
        if depth > deepest {
            return None;
        }
        match *bytes.get(i)? {
            b'\\' => {
                i += escape_len(text, i).unwrap_or(1);
                continue;
            }
            b'"' | b'\'' => {
                i = string_end(bytes, i).ok()?;
                continue;
            }
            b'/' if is_comment_start(bytes, i) => {
                i = comment_end_checked(bytes, i)?;
                continue;
            }
            b'(' if opens_url(text, i) => {
                let end = url_token_close(bytes, i + 1)?;
                i = match bare_opens(text, i + 1, end) {
                    0 => end,
                    _ if urls == MAX_SEARCHES => return None,
                    opens => balanced_close(text, end, opens, urls + 1, usize::MAX, in_group)?,
                };
                continue;
            }
            b'(' => depth += 1,
            b')' => depth -= 1,
            b';' | b'{' | b'}' if in_group => return None,
            _ => {}
        }
        i += 1;
    }
    Some(i)
}

/// One past the `)` that closes the group of a prelude whose `(` is at `open`, its urls taken
/// whole ([`url_close`]). `None` when nothing in `text` does, when a `;`, `{` or `}` stands ahead
/// of it (one in a string, a comment, an escape or a url doesn't count), or when the group nests
/// past [`MAX_SEARCHES`].
pub(crate) fn group_close(text: &str, open: usize) -> Option<usize> {
    balanced_close(text, open + 1, 1, 0, MAX_SEARCHES, true)
}

/// Trim a raw `url(...)` token to prettier's canonical form: strip only the whitespace
/// immediately inside the parens (after `(`, before the final `)`), leaving the opaque
/// content — including colons and commas — verbatim, and preserving the original
/// `url`/`URL` casing. Returns `None` when `raw` is not parenthesized to its last byte, so
/// the caller keeps the source slice as-is: whatever stands behind a `)` is never dropped.
///
/// Borrows the source verbatim on the common already-canonical case — an
/// already-formatted `url(https://fuz.dev)` has no interior padding, so the reconstructed
/// token is byte-for-byte `raw` and the `format!` allocation is skipped. Every caller only
/// needs a `&str` (`push_str` / `text_pooled`), so the borrow spares the temporary String on
/// the hot path; a token that needs trimming still owns its reconstructed form.
///
/// The trailing trim spares an **escape's payload**: the url tokenizer consumes `\ ` as
/// an escape (css-syntax-3 §4.3.6 defers to §4.3.7), so `url(x\ )` is the url `x `, and
/// that space is content. Trimming it strands the backslash onto the closing `)`, which
/// it then escapes — the url token never terminates and the output stops parsing
/// entirely.
pub(crate) fn trim_url_raw(raw: &str) -> Option<Cow<'_, str>> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    if close < open || close + 1 < raw.len() {
        return None;
    }
    let inner_raw = &raw[open + 1..close];
    let inner = crate::escapes::trim_css(inner_raw);
    // Nothing was trimmed, so `format!` would reproduce `raw` exactly — borrow instead.
    if inner.len() == inner_raw.len() {
        return Some(Cow::Borrowed(raw));
    }
    Some(Cow::Owned(format!("{}{})", &raw[..=open], inner)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name is the whole identifier the `(` is glued to, in any spelling of `url`.
    #[test]
    fn a_url_opens_behind_the_name_alone() {
        fn opens(text: &str) -> bool {
            opens_url(text, text.rfind('(').expect("a `(` to open on"))
        }
        for text in [
            "url(a)",
            "URL(a)",
            "url( a)",
            "url()",
            r"u\72l(a)",
            r"\url(a)",
            r"ur\l(a)",
            r"\75 \72 \6c (a)",
            r"\000075 \000072 \00004C (a)",
            // a hex escape ended by each whitespace character
            "ur\\6c\x0C(a)",
            "ur\\6c\t(a)",
            "ur\\6c\r(a)",
            "a url(a)",
            "a,url(a)",
            "a/url(a)",
            "+url(a)",
            "50%url(a)",
            ".url(a)",
            // the `\` ahead of it is escaped by another, or escapes nothing
            r"\\,url(a)",
            "\\\nurl(a)",
        ] {
            assert!(opens(text), "{text:?}");
        }
        for text in [
            // the argument is a string
            "url('a')",
            "url( \"a\")",
            // another name, or a longer one
            "(a)",
            "a (b)",
            "ur(a)",
            "calc(a)",
            "urll(a)",
            "blurl(a)",
            "my-url(a)",
            "_url(a)",
            "5url(a)",
            "$url(a)",
            "\u{e9}url(a)",
            r"\62 url(a)",
            r"\.url(a)",
            r"a\:url(a)",
            r"\ url(a)",
            r"\\url(a)",
            "\\\u{e9}url(a)",
            // an escape that names no code point is a character all the same
            r"\d800url(a)",
            r"\110000 url(a)",
            r"\0 url(a)",
            r"url\DFFF (a)",
            // a hash and an at-keyword
            "#url(a)",
            "@url(a)",
            // a word and a gap
            "url (a)",
        ] {
            assert!(!opens(text), "{text:?}");
        }
        // an escaped sigil is the name's own
        assert!(!opens(r"\#url(a)"));
    }

    /// [`opens_url`] against the lexer, over every run of up to four members of an alphabet of
    /// the ways to spell the name and to end one, and every run of five of those that spell it
    /// or end a hex escape: the `(` behind the run opens a url exactly where the lexer's
    /// url-token holds it. `#url(` and `@url(` are left out, which the lexer reads as a sigil
    /// and a url-token.
    #[test]
    fn a_url_opens_where_the_lexer_reads_one() {
        use crate::lexer::{Lexer, TokenKind};

        const ALPHABET: [&str; 17] = [
            "url", "u", "R", "l", r"\75", r"\72", r"\6c", r"\4C", "\\", " ", "\n", r"\d800",
            r"\110000", r"\0", "\x0C", ".", "$",
        ];
        const SPELLERS: usize = 11;
        let (mut graded, mut opened) = (0u32, 0u32);
        let mut text = String::new();
        for len in 0..=5u32 {
            let members = if len < 5 { ALPHABET.len() } else { SPELLERS };
            for case in 0..members.pow(len) {
                text.clear();
                let mut rest = case;
                for _ in 0..len {
                    text.push_str(ALPHABET[rest % members]);
                    rest /= members;
                }
                let open = text.len();
                text.push_str("(a)");
                let mut lexer = Lexer::at_offset(&text, 0);
                // `None` where the `(` is the text of an escape, or the lexer refuses the run.
                let want = loop {
                    match lexer.next_token() {
                        Ok(token) if token.end as usize > open => {
                            break match token.kind {
                                TokenKind::Url => Some(true),
                                TokenKind::LeftParen => Some(false),
                                _ => None,
                            };
                        }
                        Ok(_) => {}
                        Err(_) => break None,
                    }
                };
                let Some(want) = want else { continue };
                assert_eq!(opens_url(&text, open), want, "{text:?}");
                graded += 1;
                opened += u32::from(want);
            }
        }
        assert!(graded > 100_000 && opened > 1_000, "{graded} {opened}");
    }

    #[test]
    fn what_a_url_holds_that_opens() {
        for (text, want) in [
            ("url(a)", false),
            ("url(a/b*c,d)", false),
            ("url()", false),
            ("url(it's)", true),
            ("url(a\"b)", true),
            ("url(a(b))", true),
            ("url(a/*b)", true),
        ] {
            assert_eq!(url_holds_opener(text, 3, text.len()), want, "{text:?}");
        }
    }

    /// The first unescaped `)`, or the one that balances the author's own parens.
    #[test]
    fn a_url_ends_at_its_own_close() {
        for (text, want) in [
            ("url(a) b)", "url(a)"),
            (r"url(a\)b) c", r"url(a\)b)"),
            ("url(a/*b) */)", "url(a/*b)"),
            ("url(it's) b", "url(it's)"),
            // balanced further on
            ("url(a(b)) c", "url(a(b))"),
            ("url(a(1).png) c)", "url(a(1).png)"),
            ("url(a(b(c), d) e) f)", "url(a(b(c), d) e)"),
            // past the token, text is text again
            ("url(a(b/* ) */) c)", "url(a(b/* ) */)"),
            ("url(a(b) /* ) */ c) d", "url(a(b) /* ) */ c)"),
            ("url(a(b) ')' c) d", "url(a(b) ')' c)"),
            (r"url(a(b) \) c) d", r"url(a(b) \) c)"),
            ("url(a(b) url(c/*d) e) f", "url(a(b) url(c/*d) e)"),
            // never balanced: the token's own end
            ("url(a(b) red", "url(a(b)"),
            ("url(a(b), url(c) d", "url(a(b)"),
            ("url(a(b) /* ) ", "url(a(b)"),
            ("url(a(b) ') ", "url(a(b)"),
            // another inside it, with parens of its own
            ("url(a(b), url(c(d))) e", "url(a(b), url(c(d)))"),
            ("url(a(b) url(c(d(e) f)) g) h", "url(a(b) url(c(d(e) f)) g)"),
            ("url(a(b) url(c(d) e) f", "url(a(b)"),
            // a value's text is bounded already, so no byte in it is a stop
            ("url(a(b) ;{}.png) c", "url(a(b) ;{}.png)"),
            ("url(a(b) url(c(d) ;{}) e) f", "url(a(b) url(c(d) ;{}) e)"),
            // an escaped paren in the token opens nothing
            (r"url(\((b)) c)", r"url(\((b))"),
        ] {
            let open = text.find('(').expect("a `(` to open on");
            let end = url_close(text, open).map(|end| &text[..end]);
            assert_eq!(end, Some(want), "{text:?}");
        }
        // as many urls as there are, as many parens, and as many urls deep as the search goes
        let siblings = format!("url(a(b) {}c)", "url(d(e)) ".repeat(4 * MAX_SEARCHES));
        assert_eq!(url_close(&siblings, 3), Some(siblings.len()));
        let parens = format!("url(a{}b{})", "(".repeat(1000), ")".repeat(1000));
        assert_eq!(url_close(&parens, 3), Some(parens.len()));
        let nested = |n: usize| format!("url(a(b){}{})", " url(a(b)".repeat(n), ")".repeat(n));
        let (deepest, deeper) = (nested(MAX_SEARCHES), nested(MAX_SEARCHES + 1));
        assert_eq!(url_close(&deepest, 3), Some(deepest.len()));
        assert_eq!(url_close(&deeper, 3), Some("url(a(b)".len()));
        assert_eq!(url_close("url(a", 3), None);
        assert_eq!(url_close(r"url(a\)", 3), None);
        assert_eq!(url_close(r"url(a\", 3), None);
    }

    #[test]
    fn a_group_ends_behind_its_urls() {
        for (text, want) in [
            ("(a: url(b(1).png)) c)", Some("(a: url(b(1).png))")),
            ("(a (b) ')' /* ) */ \\)) c", Some("(a (b) ')' /* ) */ \\))")),
            // the url takes the group's own paren
            ("(a: url(b(1)) c", None),
            // a bare `;`, `{` or `}` ends the prelude, and the group with it
            ("(a; b)", None),
            ("(a { b)", None),
            ("(a } b)", None),
            ("(a (b; c) d)", None),
            ("(url(b(1) ; c) d)", None),
            // inside a token it is that token's text
            ("(a ';{}' b) c", Some("(a ';{}' b)")),
            ("(a \";{}\" b) c", Some("(a \";{}\" b)")),
            ("(a /*;{}*/ b) c", Some("(a /*;{}*/ b)")),
            (r"(a \;\{\} b) c", Some(r"(a \;\{\} b)")),
            ("(a url(b;{}) c) d", Some("(a url(b;{}) c)")),
            ("(a url(b;(1);{}.png) c) d", None),
            ("(a url(b;{}(1).png) c) d", Some("(a url(b;{}(1).png) c)")),
            ("(a url(b(1)';{}') c) d", Some("(a url(b(1)';{}') c)")),
        ] {
            assert_eq!(
                group_close(text, 0).map(|end| &text[..end]),
                want,
                "{text:?}"
            );
        }
        let nested = |n: usize| "(".repeat(n) + &")".repeat(n);
        let deepest = nested(MAX_SEARCHES);
        assert_eq!(group_close(&deepest, 0), Some(deepest.len()));
        assert_eq!(group_close(&nested(MAX_SEARCHES + 1), 0), None);
    }

    #[test]
    fn a_url_token_extends_to_the_url_it_opens() {
        assert_eq!(url_token_extent("a url(b(c).d) e", 2), Some(13));
        assert_eq!(url_token_extent("a url(b(c) e", 2), Some(10));
        // a url-token to the lexer, and a hash and a function here
        assert_eq!(url_token_extent("#url(b(c).d) e", 1), None);
    }

    #[test]
    fn trims_inner_whitespace_preserving_content_and_casing() {
        // Inner whitespace trimmed; colons/slashes in the opaque content kept.
        assert_eq!(
            trim_url_raw("url( https://fuz.dev )").as_deref(),
            Some("url(https://fuz.dev)")
        );
        // Original url/URL casing is preserved.
        assert_eq!(trim_url_raw("URL(  foo  )").as_deref(), Some("URL(foo)"));
        // Whitespace-only content collapses to empty parens.
        assert_eq!(trim_url_raw("url(  )").as_deref(), Some("url()"));
    }

    #[test]
    fn returns_none_when_not_parenthesized() {
        assert_eq!(trim_url_raw("noparens"), None);
        // A ')' before the '(' is not a valid token.
        assert_eq!(trim_url_raw(")foo("), None);
        // Nor is one with text behind its ')', which the caller keeps.
        assert_eq!(trim_url_raw("url( a ) red"), None);
    }

    #[test]
    fn matches_any_parenthesized_token_and_uses_last_paren() {
        // Not restricted to the `url` prefix — any parenthesized token works.
        assert_eq!(trim_url_raw("(foo)").as_deref(), Some("(foo)"));
        // The last ')' closes it, so inner content may itself contain ')'.
        assert_eq!(trim_url_raw("url(a)b)").as_deref(), Some("url(a)b)"));
    }
}
