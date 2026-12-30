//! Which language Svelte reads a component in: TypeScript or JS, decided once for the
//! whole document off its raw text.
//!
//! Svelte's parser takes the answer before it parses anything (`Parser.ts`,
//! `1-parse/index.js`), from the first match of
//!
//! ```text
//! /<!--[^]*?-->|<script\s+(?:[^>]*|(?:[^=>'"/]+=(?:"[^"]*"|'[^']*'|[^>\s]+)\s+)*)lang=(["'])?([^"' >]+)\1[^>]*>/g
//! ```
//!
//! that is a `<script`, not a comment: TypeScript exactly when that match's value is `ts`. The
//! pattern reads text, not elements, so the script it finds may be a top-level one, one nested in
//! the markup, or the same characters in a string, an attribute value or a CSS comment, and
//! `data-lang="ts"` counts as a `lang`. Only an HTML comment is stepped over. A script with no
//! `lang` never matches, so it neither decides nor stops the search.
//!
//! [`LangScan`] is that match by hand. The quirks are the pattern's own and are kept:
//! of several `lang`s ahead of the tag's first `>` the last one counts, a bare value runs on past
//! a line break, and a value reads as written, so `lang="&#116;s"` names a language that is not
//! `ts`.

use crate::whitespace::{is_svelte_ws, name_run_end, skip_svelte_ws, svelte_ws_width_at};
use smallvec::{SmallVec, smallvec};
use tsv_lang::FxHashSet;
use tsv_lang::swar::next_byte_of;
use tsv_ts::__private::Dialect;

/// What a document's raw text says about the language it is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DocumentLanguage {
    /// The language Svelte reads the whole document in: every script and every template
    /// expression, whatever its own `<script>` says. tsv parses a script by its own label where
    /// that says TypeScript (`ast::section_script_dialect`).
    pub(crate) dialect: Dialect,
    /// Whether a `<script` with attributes stands in the text, so that another spelling of the
    /// same document could name another language. `false` for nearly every document that names
    /// none.
    pub(crate) spelling_decides: bool,
}

impl DocumentLanguage {
    /// Read off `source`.
    ///
    /// Costs one search for `<` up to the first script that names a language, which is most
    /// often the document's first tag; a document that names none is searched to its end.
    pub(crate) fn of(source: &str) -> Self {
        // The commonest opening, and the search's own answer for it: a first tag that names `ts` and
        // closes behind the name.
        if source.starts_with("<script lang=\"ts\">") {
            let language = Self {
                dialect: Dialect::Ts,
                spelling_decides: true,
            };
            debug_assert_eq!(language, Self::search(source));
            return language;
        }
        Self::search(source)
    }

    /// [`Self::of`] for any text.
    fn search(source: &str) -> Self {
        let mut scan = LangScan::new(source);
        let first = scan.first_script_lang();
        Self {
            dialect: match first {
                Some(ScriptLang { ts: true, .. }) => Dialect::Ts,
                _ => Dialect::Js,
            },
            spelling_decides: scan.read_attributes,
        }
    }

    /// The language of a document already read, for a respelling of it. Its own text was not
    /// searched, so it may hold anything.
    pub(crate) fn settled(dialect: Dialect) -> Self {
        Self {
            dialect,
            spelling_decides: true,
        }
    }
}

/// The first `<script … lang=…>` of a text ([module docs](self)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScriptLang {
    /// The offset of its `<`.
    at: usize,
    /// Whether the value is `ts`, exactly.
    ts: bool,
}

/// The next byte of a set, remembered: the answer for `from` is the answer for every offset
/// between it and the byte found, so asking from many offsets of one run walks it once.
struct NextOf {
    set: &'static [u8],
    from: usize,
    /// The first member at or after `from`, or the text's length.
    at: usize,
}

impl NextOf {
    fn new(set: &'static [u8]) -> Self {
        // an empty window, which holds no offset
        Self {
            set,
            from: usize::MAX,
            at: 0,
        }
    }

    fn at_or_after(&mut self, bytes: &[u8], from: usize) -> Option<usize> {
        if from < self.from || from > self.at {
            self.from = from;
            self.at = bytes[from..]
                .iter()
                .position(|b| self.set.contains(b))
                .map_or(bytes.len(), |len| from + len);
        }
        (self.at < bytes.len()).then_some(self.at)
    }
}

/// The bytes [`next_candidate`] tests a step: four 16-byte vectors, as
/// `crate::parser::next_lt` takes them.
const CHUNK: usize = 64;

/// The first `<` at or after `from` that may open one of the pattern's two alternatives,
/// `<script` and `<!--`: one with a `c` or a `-` two bytes behind it. `None` past the last.
///
/// Costs a vector compare of each chunk against `<`, and one more of a chunk that holds any. That
/// second one is what passes over a document's other tags without walking to each: next to none
/// has either byte there.
fn next_candidate(bytes: &[u8], from: usize) -> Option<usize> {
    let opens = |at: usize| matches!(bytes.get(at + 2), Some(b'c' | b'-'));
    let mut at = from;
    for chunk in bytes[from..].as_chunks::<CHUNK>().0 {
        // Folds with no early exit, which the compiler turns into vector code.
        if chunk.iter().fold(0, |any, &b| any | u8::from(b == b'<')) != 0 {
            let candidate = bytes[at + 2..].first_chunk::<CHUNK>().is_none_or(|behind| {
                chunk.iter().zip(behind).fold(0, |any, (&b, &second)| {
                    let opener = u8::from(second == b'c') | u8::from(second == b'-');
                    any | (u8::from(b == b'<') & opener)
                }) != 0
            });
            if candidate
                && let Some(len) = (0..CHUNK).position(|i| chunk[i] == b'<' && opens(at + i))
            {
                return Some(at + len);
            }
        }
        at += CHUNK;
    }
    (at..bytes.len()).find(|&at| bytes[at] == b'<' && opens(at))
}

/// Past the first `-->` that begins at or after `body`, by its `>`.
fn comment_end(bytes: &[u8], body: usize) -> Option<usize> {
    let mut from = body;
    loop {
        let close = next_byte_of(bytes, from, [b'>']);
        if close >= bytes.len() {
            return None;
        }
        if bytes[body..close].ends_with(b"--") {
            return Some(close + 1);
        }
        from = close + 1;
    }
}

/// One step of the attribute reading's search ([`LangScan::lang_past_attributes`]).
enum Step {
    /// Read another `name=value` here, falling back to what is under it on the stack.
    Attribute(usize),
    /// Read the `lang` here.
    Lang(usize),
}

/// The search for the first match, and what it keeps from one `<script` to the next.
struct LangScan<'s> {
    source: &'s str,
    tag_close: NextOf,
    double_quote: NextOf,
    single_quote: NextOf,
    /// What ends an attribute's name.
    name_stop: NextOf,
    /// The bare value read last: where it starts and where it ends.
    bare_value: Option<(usize, usize)>,
    /// The `>` that no `lang` is read ahead of, of the tags searched so far: a tag opening later
    /// with the same `>` holds a part of the same text.
    no_lang_ahead_of: Option<usize>,
    /// The offsets an attribute was read from and led to no `lang`.
    failed: FxHashSet<usize>,
    /// Whether a `<script` with whitespace behind it was read.
    read_attributes: bool,
}

impl<'s> LangScan<'s> {
    fn new(source: &'s str) -> Self {
        Self {
            source,
            tag_close: NextOf::new(b">"),
            double_quote: NextOf::new(b"\""),
            single_quote: NextOf::new(b"'"),
            name_stop: NextOf::new(b"=>'\"/"),
            bare_value: None,
            no_lang_ahead_of: None,
            failed: FxHashSet::default(),
            read_attributes: false,
        }
    }

    /// The first script that names a language, the one Svelte reads the whole document's off — or
    /// `None` when none does, which makes the document JS.
    ///
    /// Linear in the text up to the match, however many `<script`s that name nothing stand ahead
    /// of it: every search a tag makes past itself is remembered ([`NextOf`],
    /// [`Self::bare_value`]), and a position the attribute reading has failed from is never read
    /// again.
    fn first_script_lang(&mut self) -> Option<ScriptLang> {
        let source = self.source;
        let bytes = source.as_bytes();
        let mut at = 0;
        // Whether a comment opened where no `-->` follows: then none closes a later one either.
        let mut comments_run_on = false;
        loop {
            at = next_candidate(bytes, at)?;
            let rest = &bytes[at..];
            if rest.starts_with(b"<script") {
                if let Some(ts) = self.tag_lang(at + b"<script".len()) {
                    return Some(ScriptLang { at, ts });
                }
            } else if !comments_run_on && rest.starts_with(b"<!--") {
                let body = at + b"<!--".len();
                match comment_end(bytes, body) {
                    Some(end) => {
                        at = end;
                        continue;
                    }
                    None => comments_run_on = true,
                }
            }
            at += 1;
        }
    }

    /// Whether the `<script` whose name ends at `name_end` names `ts`, `None` when it names no
    /// language: the pattern's two ways to a `lang`, in its order.
    fn tag_lang(&mut self, name_end: usize) -> Option<bool> {
        let attributes = name_end + svelte_ws_width_at(self.source, name_end)?;
        self.read_attributes = true;
        // Every reading needs a `>` behind the value.
        let close = self
            .tag_close
            .at_or_after(self.source.as_bytes(), attributes)?;
        self.last_lang_ahead_of(attributes, close)
            .or_else(|| self.lang_past_attributes(attributes))
    }

    /// The pattern's `[^>]*lang=`: the last `lang` with a value ahead of the first `>`, whatever
    /// stands in front of it.
    fn last_lang_ahead_of(&mut self, attributes: usize, close: usize) -> Option<bool> {
        if self.no_lang_ahead_of == Some(close) {
            return None;
        }
        let tag = &self.source.as_bytes()[attributes..close];
        let ts = (0..tag.len())
            .rev()
            .filter(|&eq| tag[eq] == b'=' && tag[..eq].ends_with(b"lang"))
            .find_map(|eq| self.lang_value(attributes + eq - b"lang".len()));
        if ts.is_none() {
            self.no_lang_ahead_of = Some(close);
        }
        ts
    }

    /// The pattern's `(name=value\s+)*lang=`: a `lang` behind attributes read one by one, which
    /// is what steps over a `>` inside a quoted value (`generics="T extends A<B>"`).
    ///
    /// The pattern reads as many attributes as it can and gives them back one at a time, and a
    /// value that opens on a quote reads as a quoted one first and as a bare one after that; the
    /// stack holds those choices in that order.
    fn lang_past_attributes(&mut self, attributes: usize) -> Option<bool> {
        let mut steps: SmallVec<[Step; 8]> = smallvec![Step::Attribute(attributes)];
        while let Some(step) = steps.pop() {
            match step {
                Step::Lang(at) => {
                    let at = skip_svelte_ws(self.source, at);
                    if self.source.as_bytes()[at..].starts_with(b"lang=")
                        && let Some(ts) = self.lang_value(at)
                    {
                        return Some(ts);
                    }
                }
                // Asked before the attribute is read, so that a tag whose first one leads where
                // an earlier tag's did stops there.
                Step::Attribute(at) => {
                    if self.failed.insert(at) {
                        let [quoted, bare] = self.past_attribute(at);
                        steps.push(Step::Lang(at));
                        steps.extend(bare.map(Step::Attribute));
                        steps.extend(quoted.map(Step::Attribute));
                    }
                }
            }
        }
        None
    }

    /// Where the text goes on past one `name=value` and a whitespace character read at `at`: with
    /// the value quoted, and with it bare.
    fn past_attribute(&mut self, at: usize) -> [Option<usize>; 2] {
        let source = self.source;
        let bytes = source.as_bytes();
        let value = match self.name_stop.at_or_after(bytes, at) {
            Some(eq) if bytes[eq] == b'=' && eq > at => eq + 1,
            _ => return [None, None],
        };
        let past_whitespace = |end: usize| svelte_ws_width_at(source, end).map(|width| end + width);
        let quote_close = match bytes.get(value) {
            Some(b'"') => self.double_quote.at_or_after(bytes, value + 1),
            Some(b'\'') => self.single_quote.at_or_after(bytes, value + 1),
            _ => None,
        };
        // Many tags can read one value: each `<script ` ahead of its name opens an attribute.
        let bare_end = match self.bare_value {
            Some((start, end)) if start == value => end,
            _ => name_run_end(source, value, |c| c == '>' || is_svelte_ws(c)),
        };
        self.bare_value = Some((value, bare_end));
        let bare = (bare_end > value)
            .then(|| past_whitespace(bare_end))
            .flatten();
        [
            quote_close.and_then(|close| past_whitespace(close + 1)),
            bare,
        ]
    }

    /// The pattern's `lang=(["'])?([^"' >]+)\1[^>]*>`, whether the value of the `lang=` at `at` is
    /// `ts` — `None` when it is empty, when its quote is not closed by the same one right behind
    /// it (`lang="t s"`), or when no `>` follows.
    fn lang_value(&mut self, at: usize) -> Option<bool> {
        let bytes = self.source.as_bytes();
        let mut start = at + b"lang=".len();
        let quote = match bytes.get(start) {
            Some(&quote @ (b'"' | b'\'')) => {
                start += 1;
                Some(quote)
            }
            _ => None,
        };
        let len = bytes[start..]
            .iter()
            .position(|b| matches!(b, b'"' | b'\'' | b' ' | b'>'))?;
        let end = start + len;
        if len == 0 || quote.is_some_and(|quote| bytes[end] != quote) {
            return None;
        }
        self.tag_close.at_or_after(bytes, end)?;
        Some(&bytes[start..end] == b"ts")
    }
}

#[cfg(test)]
mod tests {
    use super::{Dialect, DocumentLanguage, LangScan, ScriptLang};

    fn first_script_lang(source: &str) -> Option<ScriptLang> {
        LangScan::new(source).first_script_lang()
    }

    /// Each text with the match Svelte's own pattern finds in it: the offset, and whether the
    /// value is `ts`.
    const CASES: &[(&str, Option<(usize, bool)>)] = &[
        ("", None),
        ("<p>text</p>", None),
        // The bare reading of `a` goes on ahead of a value its quoted reading has reached.
        (
            "<script z=\">\" a=\"b c=d lang=ts x\" e=f>",
            Some((0, true)),
        ),
        // A comment opens in a stretch of text that holds no `<script`.
        (
            "<!--                                                                        <script lang=ts>--><script lang=js>",
            Some((95, false)),
        ),
        ("<script>let a;</script>", None),
        ("<script module></script>", None),
        ("<script lang=\"ts\">", Some((0, true))),
        ("<script lang='ts'>", Some((0, true))),
        ("<script lang=ts>", Some((0, true))),
        ("<p></p><script lang=\"js\">", Some((7, false))),
        ("<script lang=\"typescript\">", Some((0, false))),
        ("<script lang=\"TS\">", Some((0, false))),
        ("<script lang=\"&#116;s\">", Some((0, false))),
        ("<script lang={\"ts\"}>", Some((0, false))),
        ("<script type=\"text/typescript\">", None),
        ("<script data-lang=\"ts\">", Some((0, true))),
        ("<script lang>", None),
        ("<script lang=\"\">", None),
        ("<script lang=\"t s\">", None),
        ("<script lang=\"ts'>", None),
        ("<script lang = \"ts\">", None),
        ("<script lang=\"ts\"", None),
        ("<scripts lang=\"ts\">", None),
        ("<SCRIPT lang=\"ts\">", None),
        ("<script\nmodule\n\tlang=\"ts\"\n>", Some((0, true))),
        ("<script\u{a0}lang=\"ts\">", Some((0, true))),
        ("<script lang=ts\n>", Some((0, false))),
        ("<script lang=ts\n generics=\"T\">", Some((0, false))),
        ("<script lang=\"js\" lang=\"ts\">", Some((0, true))),
        ("<script lang=\"ts\" lang=\"js\">", Some((0, false))),
        ("<script lang=\"ts\" lang=\"\">", Some((0, true))),
        (
            "<script lang=\"js\" generics=\"A<B>\" lang=\"ts\">",
            Some((0, false)),
        ),
        (
            "<script generics=\"T extends A<B>\" lang=\"ts\">",
            Some((0, true)),
        ),
        (
            "<script generics=\"T extends A<B>\" a=b lang=\"js\">",
            Some((0, false)),
        ),
        ("<script a='>' b=\">\" lang=ts>", Some((0, true))),
        ("<script a=\">\"lang=\"ts\">", None),
        ("<script a b=\">\" lang=\"ts\">", Some((0, true))),
        ("<script a/b=\">\" lang=\"ts\">", None),
        ("<script><script lang=\"ts\">", Some((8, true))),
        (
            "<script module></script><script lang=\"js\">",
            Some((24, false)),
        ),
        (
            "<!-- <script lang=\"ts\"> --><script lang=\"js\">",
            Some((27, false)),
        ),
        ("<!-- <script lang=\"ts\"> -->", None),
        ("<!-- <script lang=\"ts\">", Some((5, true))),
        ("<!--><script lang=\"ts\">-->", None),
        (
            "<style>/* <script lang=\"ts\"> */</style>",
            Some((10, true)),
        ),
        (
            "<script>let a = '<script lang=\"ts\">';</script>",
            Some((17, true)),
        ),
        (
            "<script>let a = '<script lang=\\'ts\\'>';</script>",
            Some((17, false)),
        ),
        ("\u{e9}<script lang=\"ts\">", Some((2, true))),
        ("<script a=\"b c=d\" lang=\"ts\">", Some((0, true))),
        ("<script a=\"b c=d>\" lang=ts>", Some((0, true))),
        ("<script a=\"b c=d >\" lang=ts>", Some((0, true))),
    ];

    /// A document's scripts are handed the document's language, whichever script names it, but
    /// for one whose own label says TypeScript.
    #[test]
    fn a_documents_scripts_are_parsed_in_its_own_language() {
        for (source, dialect) in [
            ("<script>let a;</script>", Dialect::Js),
            ("<script lang=\"js\">let a;</script>", Dialect::Js),
            ("<script lang=\"ts\">let a;</script>", Dialect::Ts),
            (
                "<script>let a;</script><script module lang=\"ts\">let b;</script>",
                Dialect::Ts,
            ),
            (
                "<script lang=\"js\">let a;</script><script module lang=\"ts\">let b;</script>",
                Dialect::Js,
            ),
            (
                "<p><script lang=\"ts\">let c;</script></p><script lang=\"js\">let a;</script>",
                Dialect::Ts,
            ),
        ] {
            let parsed = crate::__private::parse(source).expect(source);
            assert_eq!(parsed.root.dialect, dialect, "{source}");
            for script in [&parsed.root.instance, &parsed.root.module]
                .into_iter()
                .flatten()
            {
                let tag = script.span.start as usize..script.content.span.start as usize;
                let labelled = source[tag].contains("lang=\"ts\"");
                let expected = if labelled { Dialect::Ts } else { dialect };
                assert_eq!(script.content.dialect, expected, "{source}");
            }
        }
    }

    #[test]
    fn matches_what_sveltes_pattern_does() {
        for &(source, expected) in CASES {
            let ts = matches!(expected, Some((_, true)));
            let dialect = DocumentLanguage::of(source).dialect;
            assert_eq!(dialect == Dialect::Ts, ts, "{source:?}");
            let expected = expected.map(|(at, ts)| ScriptLang { at, ts });
            assert_eq!(first_script_lang(source), expected, "{source:?}");
        }
    }

    /// A text of many tags that name nothing takes one pass, whichever search each of them runs
    /// to the end of the text: a quadratic scan would not return.
    #[test]
    fn unclosed_tags_do_not_multiply() {
        for piece in [
            "<script ",
            "<script a=\"",
            "<script a='",
            "<script a=b ",
            "<script a='>' ",
            "<script a=\"b c=d ",
            "<script\u{a0}",
            "<!--",
            "<!-- >",
        ] {
            names_nothing(&piece.repeat(200_000), piece);
        }
    }

    /// Nor does a long run behind them, which every one of the tags reads into.
    #[test]
    fn unclosed_tags_do_not_read_one_run_each() {
        for (lead, run) in [
            ("a=", "x"),
            ("a=b c=", "x"),
            ("", "x"),
            ("a=b c", "x"),
            ("", " "),
            ("a", "="),
            ("a=", "\""),
            ("", "a=b "),
        ] {
            let tags = "<script ".repeat(200_000);
            let text = format!("{tags}{lead}{}", run.repeat(200_000));
            names_nothing(&text, &format!("{lead:?} and many {run:?}"));
        }
    }

    fn names_nothing(text: &str, what: &str) {
        assert_eq!(first_script_lang(text), None, "{what}");
        let closed = format!("{text} >");
        assert_eq!(first_script_lang(&closed), None, "{what}, closed");
    }
}
