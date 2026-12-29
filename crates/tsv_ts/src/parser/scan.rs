// Low-level byte scanning utilities for parser lookahead
//
// These are generic helpers for scanning raw bytes, used by both expression
// parsing (arrow function detection) and type parsing (index signature detection).

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use tsv_lang::source_scan::{OperandGrammar, TriviaProfile, skip_template_literal, skip_trivia};

use crate::lexer::{
    is_es_line_terminator, is_es_line_terminator_at, is_es_whitespace, unicode_escape_len_at,
};
use tsv_lang::FxHashMap;

/// 256-entry lookup table for the lookahead whitespace class. `In` is its ASCII half —
/// `<SP>`, `<TAB>`, `<VT>`, `<FF>` from `WhiteSpace` plus `<LF>`, `<CR>` from
/// `LineTerminator`; `Maybe` is the five [`is_es_whitespace_lead`] bytes, which only a
/// decode can settle. Const-derived from the same `matches!` the test below re-spells,
/// so the table and its documented membership can't drift.
///
/// One table rather than a `bool` half plus a separate lead test, so
/// [`skip_whitespace`] and [`skip_identifier`] ask their byte the same way: one load,
/// one verdict. The two scans classify the same bytes for opposite purposes —
/// what ends a name is what a gap is made of — so a byte that is `Maybe` here is `Maybe`
/// there, by construction. `ScanByte::Escape` is the one state this table never emits:
/// a `\` opens an identifier character but is whitespace under no production, so it is
/// `Out` here and a name-run opener there.
const LOOKAHEAD_WS_LUT: [ScanByte; 256] = {
    let mut t = [ScanByte::Out; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        t[i] = if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
            ScanByte::In
        } else if is_es_whitespace_lead(b) {
            ScanByte::Maybe
        } else {
            ScanByte::Out
        };
        i += 1;
    }
    t
};

/// Skip the whitespace run at `pos`, returning the position of the next
/// significant byte.
///
/// The class is ECMAScript `WhiteSpace` ∪ `LineTerminator` — equivalently what
/// JS's `\s` matches, the spec being explicit that "line terminators are included
/// in the set of white space code points that are matched by the `\s` class in
/// regular expressions". That is the same question the
/// [`Lexer`](crate::lexer::Lexer) answers ahead of every token, and this scan must
/// agree with it by construction: a lookahead that stops **earlier** than the
/// lexer mis-reads the shape it is classifying and rejects input the canonical
/// parser accepts. So the two share one spelling of the productions —
/// [`is_es_whitespace`] and [`is_es_line_terminator`] — rather than restating them.
///
/// ⚠️ Crossing a line terminator here is correct and is **not** how a
/// `[no LineTerminator here]` restriction is enforced. These predicates only
/// locate the next token; the restriction is enforced downstream off the lexer's
/// `had_line_terminator` (see `Parser::expect_arrow`), which is why `(a)\n=> a`
/// has always been rejected even though `\n` was in the old, narrower class.
/// Narrowing the class to make some construct reject "works" only by accident and
/// takes every legal whitespace character down with it.
///
/// The scan is a table lookup (the same idiom, and now the same table shape, as the
/// identifier classes below); a decode is reached only at the five
/// [`is_es_whitespace_lead`] bytes, and every other byte `>= 0x80` ends the run without
/// one, so the branch is off the hot path.
#[inline]
pub(super) fn skip_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() {
        match LOOKAHEAD_WS_LUT[bytes[pos] as usize] {
            ScanByte::In => pos += 1,
            // One of the five leads that can begin NBSP/ZWNBSP/a `Zs`/LS/PS — but each
            // also leads ordinary non-ASCII token characters, so only a decode tells
            // them apart, and a partial decode must not advance: step by the character's
            // own width, which is what the shared helper returns.
            ScanByte::Maybe => match non_ascii_es_whitespace_len_at(bytes, pos) {
                0 => break,
                len => pos += len,
            },
            // Unreachable: this table never emits `Escape` (see its doc). A `\` arrives
            // as `Out`, and either way the whitespace run ends here.
            ScanByte::Out | ScanByte::Escape => break,
        }
    }
    pos
}

/// The UTF-8 length of the **non-ASCII** ECMAScript `WhiteSpace` ∪ `LineTerminator`
/// character beginning at `bytes[pos]`, or `0` when none does.
///
/// The one decode both non-ASCII askers share — [`skip_whitespace`], which needs the
/// width to advance, and [`id_class_holds`], which needs only the verdict — so the class
/// keeps exactly one spelling ([`is_es_whitespace`] / [`is_es_line_terminator`], the
/// lexer's own). The ASCII members are answered by table lookup instead
/// ([`LOOKAHEAD_WS_LUT`], and by their `ScanByte::Out` entries in the identifier tables),
/// which is why this never sees an ASCII byte: [`decode_char`] returns `None` for one.
#[inline]
fn non_ascii_es_whitespace_len_at(bytes: &[u8], pos: usize) -> usize {
    match decode_char(bytes, pos) {
        Some(c) if is_es_whitespace(c) || is_es_line_terminator(c) => c.len_utf8(),
        _ => 0,
    }
}

/// The **multi-byte** `char` starting at `pos`, or `None` when no complete one does —
/// including for an ASCII byte, which has no multi-byte lead to match.
///
/// The scans work on `&[u8]` taken from a `&str`, so a lead byte is always
/// followed by its continuation bytes; the fallible form exists so a malformed
/// slice ends the run instead of panicking or advancing onto a continuation byte.
#[inline]
fn decode_char(bytes: &[u8], pos: usize) -> Option<char> {
    let width = match bytes[pos] {
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => return None,
    };
    let end = pos.checked_add(width)?;
    std::str::from_utf8(bytes.get(pos..end)?)
        .ok()?
        .chars()
        .next()
}

/// Skip a line comment (// ...), returning position after the newline
/// Assumes `pos` is at the first `/`
#[inline]
pub(super) fn skip_line_comment(bytes: &[u8], mut pos: usize) -> usize {
    // Skip //
    pos += 2;
    // Read until a LineTerminator or EOF — U+2028/U+2029 end a line comment just
    // as LF/CR do, per the spec. The terminator is not consumed.
    while pos < bytes.len() && !is_es_line_terminator_at(bytes, pos) {
        pos += 1;
    }
    pos
}

/// Skip a block comment (/* ... */), returning position after the closing */
/// Assumes `pos` is at the first `/`
#[inline]
pub(super) fn skip_block_comment(bytes: &[u8], mut pos: usize) -> usize {
    // Skip /*
    pos += 2;
    while pos + 1 < bytes.len() {
        if bytes[pos] == b'*' && bytes[pos + 1] == b'/' {
            return pos + 2;
        }
        pos += 1;
    }
    pos
}

/// If `bytes[i]` begins a comment, a string or a template literal, the position just past
/// it; otherwise `None` — `tsv_lang`'s `skip_trivia` under `TriviaProfile::JS`, except that a
/// template literal is skipped whole, its interpolations scanned as the expressions they
/// are ([`skip_template_in_grammar`]).
///
/// The one trivia skip for this crate's raw lookaheads. `skip_trivia` steps from a
/// template's backtick to the next one, which pairs the wrong two when an interpolation
/// holds a backtick of its own (`` `${'`'}` ``, `` `${`a`}` ``) and leaves a quote that runs
/// on past the scan's region — so a lookahead's answer would depend on what follows the
/// expression it reads.
///
/// An unterminated literal or comment returns `end`, as `skip_trivia` does — and so does a
/// template whose interpolation holds a `/` the grammar cannot read, or one nested past the
/// scans' bound, which stops the scan as the end of its input would. Callers must ensure
/// `i < end <= bytes.len()`.
///
/// Interpolations are read as TypeScript, for the scans over type syntax and the lookaheads
/// that part a type-argument list from a comparison. A scan over an expression in either
/// language names its own grammar ([`skip_trivia_under`]).
#[inline]
pub(super) fn skip_trivia_in_grammar(bytes: &[u8], i: usize, end: usize) -> Option<usize> {
    skip_trivia_under(bytes, i, end, &crate::__private::OPERAND_GRAMMAR)
}

/// [`skip_trivia_in_grammar`] with a template literal's interpolations read under `grammar`
/// (`crate::__private::operand_grammar`).
#[inline]
pub(crate) fn skip_trivia_under(
    bytes: &[u8],
    i: usize,
    end: usize,
    grammar: &'static OperandGrammar,
) -> Option<usize> {
    // The hot test `skip_trivia` leads with: almost every byte opens no trivia. Each path
    // counts the one scan step `skip_trivia` would.
    let b = bytes[i];
    if b != b'"' && b != b'\'' && b != b'`' && b != b'/' {
        tsv_lang::fanout_probe::scan(1);
        return None;
    }
    skip_trivia_under_cold(bytes, i, end, b, grammar)
}

/// The cold tail of [`skip_trivia_under`], for a byte that may open trivia.
#[cold]
#[inline(never)]
fn skip_trivia_under_cold(
    bytes: &[u8],
    i: usize,
    end: usize,
    b: u8,
    grammar: &'static OperandGrammar,
) -> Option<usize> {
    if b == b'`' {
        return Some(skip_template_under(bytes, i, end, grammar));
    }
    skip_trivia(bytes, i, end, TriviaProfile::JS)
}

/// Skip the template literal whose backtick is at `i`, its interpolations scanned under this
/// crate's grammar (`crate::__private::OPERAND_GRAMMAR`) — or, where the scan asking the
/// grammar a question has already read the template whole, where that read ended
/// ([`TemplateHints`]).
///
/// The grammar's type-argument answer grades a list's head, and a head that holds a
/// template skips it here: in a nest of `` `${f<…>/2}` `` each level's answer would skip
/// every level inside it once more, and the skip asks the answers again a level deeper —
/// exponential in the nesting. The walk answering the question has read the template
/// already, and lends where it ended. The skips stacked through those answers are templates
/// nested in one another, and `skip_template_literal`'s own count restarts at each, so every
/// skip here counts toward `tsv_lang::NESTING_LIMIT` too, and past it returns `end`, as the
/// scan does past its own count — the parser refuses that nesting anyway.
#[inline]
pub(super) fn skip_template_in_grammar(bytes: &[u8], i: usize, end: usize) -> usize {
    skip_template_under(bytes, i, end, &crate::__private::OPERAND_GRAMMAR)
}

/// [`skip_template_in_grammar`] with the interpolations read under `grammar`.
#[cold]
#[inline(never)]
fn skip_template_under(
    bytes: &[u8],
    i: usize,
    end: usize,
    grammar: &'static OperandGrammar,
) -> usize {
    tsv_lang::fanout_probe::scan(1);
    if let Some(past) = TemplateHints::end_of(bytes, i, end) {
        return past;
    }
    let Some(_template) = SkippedTemplate::enter() else {
        return end;
    };
    skip_template_literal(bytes, i, end, *grammar)
}

thread_local! {
    /// How many [`skip_template_in_grammar`] skips are open on this thread.
    static OPEN_TEMPLATES: Cell<u32> = const { Cell::new(0) };
    /// The template ends lent by the walk answering the grammar's question in progress
    /// ([`TemplateHints::lend`]).
    static TEMPLATE_HINTS: RefCell<Lent> = RefCell::new(Lent::default());
}

/// Whether a [`skip_template_in_grammar`] skip is open on this thread — a walk inside one
/// reads the thread's nesting count, not its bytes alone, so it is not memoized
/// (`expression_lookahead`'s angle-close memo).
pub(super) fn templates_open() -> bool {
    OPEN_TEMPLATES
        .try_with(|open| open.get() > 0)
        .unwrap_or(true)
}

/// One open [`skip_template_in_grammar`], until dropped: one of the templates counted toward
/// the limit.
struct SkippedTemplate;

impl SkippedTemplate {
    /// `None` once `tsv_lang::NESTING_LIMIT` skips are open: the template is nested past
    /// the limit.
    #[inline]
    fn enter() -> Option<Self> {
        let counted = OPEN_TEMPLATES
            .try_with(|open| {
                let templates = open.get();
                let under = templates < tsv_lang::NESTING_LIMIT;
                if under {
                    open.set(templates + 1);
                }
                under
            })
            // A thread whose locals are being torn down counts nothing.
            .unwrap_or(true);
        counted.then_some(Self)
    }
}

impl Drop for SkippedTemplate {
    #[inline]
    fn drop(&mut self) {
        let _ = OPEN_TEMPLATES.try_with(|open| open.set(open.get() - 1));
    }
}

/// The template ends one walk has lent, and the bytes they are about (by address and
/// length — the walk's bytes, which stay put while it is lending).
#[derive(Default)]
struct Lent {
    bytes: (usize, usize),
    ends: FxHashMap<usize, usize>,
}

/// The template literals a grammar walk read whole, lent — for the duration of one grade of
/// a type-argument head — to the template skips the grade makes
/// ([`skip_template_in_grammar`]), so a template the walk has read is not read again.
///
/// A lend names the bytes it is about, and a skip of other bytes, or of a template the walk
/// did not read, or one whose end lies past the skip's bound, reads the template itself.
/// Nested lends — a grade inside a skip inside a grade — set the outer one aside and put it
/// back when they end, unwinding included. A lent end skips the open-template count a read
/// would take, so it differs from a read only past the nesting limit, where the parser refuses
/// the document anyway. A scan records only a template it read to its close (`past < end`), as
/// `tsv_lang`'s own scan does, so no truncated skip is lent.
pub(super) struct TemplateHints<'w> {
    ends: &'w mut FxHashMap<usize, usize>,
    outer: Lent,
}

impl<'w> TemplateHints<'w> {
    /// Lend `ends` — where each template the walk read over `bytes` ends, by its backtick —
    /// until the returned guard drops.
    pub(super) fn lend(bytes: &[u8], ends: &'w mut FxHashMap<usize, usize>) -> Self {
        let lent = Lent {
            bytes: (bytes.as_ptr() as usize, bytes.len()),
            ends: std::mem::take(ends),
        };
        let outer = TEMPLATE_HINTS
            .try_with(|hints| std::mem::replace(&mut *hints.borrow_mut(), lent))
            .unwrap_or_default();
        Self { ends, outer }
    }

    /// Where the template whose backtick is at `i` in `bytes` ends, when the walk lending
    /// has read it and it ends by `end`.
    fn end_of(bytes: &[u8], i: usize, end: usize) -> Option<usize> {
        TEMPLATE_HINTS
            .try_with(|hints| {
                let hints = hints.try_borrow().ok()?;
                if hints.bytes != (bytes.as_ptr() as usize, bytes.len()) {
                    return None;
                }
                hints.ends.get(&i).copied().filter(|&past| past <= end)
            })
            .ok()
            .flatten()
    }
}

impl Drop for TemplateHints<'_> {
    fn drop(&mut self) {
        let outer = std::mem::take(&mut self.outer);
        if let Ok(lent) =
            TEMPLATE_HINTS.try_with(|hints| std::mem::replace(&mut *hints.borrow_mut(), outer))
        {
            *self.ends = lent.ends;
        }
    }
}

/// Whether the raw byte scans read the `/` at `slash` the way the parser did — as a regular
/// expression's opening when `regex`, else as a division — judged by the last byte of the token
/// before it, which ends at `prev_end` (the start of the input when it is `0`), and by the gap
/// between the two.
///
/// The scans (`tsv_lang::source_scan::OperandAnchor`, under this crate's grammar or acorn's
/// island reading) decide from the bytes before the `/`, and the parser from the grammar; this
/// names the tokens after which the two provably agree, and answers `false` after every other.
/// Over-reports by design — `false` only sends an island to the bounded path
/// (`crate::__private::parse_expression_to_brace`):
///
/// - A **regex** is read alike after an operator punctuator (`=`, `(`, `,`, `[`, `{`, `;`,
///   `:`, `?`, `&`, `|`, `*`, `%`, `<`, `^`, `~`, `/`, a prefix `!` whose run — past the
///   spaces, tabs and form feeds before and among its `!`s — follows the input's start, a
///   line feed or carriage return, or one of those punctuators but `/` (a comment's `*/`),
///   a single `+` / `-`) and an arrow's `=>`. Not after a header's `)` (`if (c) /re/`) or a
///   `for` header's `of` (`for (x of /re/)`), which the scans read as the regex only where
///   their walk of the region places the header, a block's `}`, a `>` closing a list the
///   parser abandoned, any other word (`return /re/`), a `++`, or a `!` run after a word, a
///   `)`, a `}` or a comment on its line (`for (x of!/re/)`, `if (c) ! /re/`: the scans step
///   back over the run as a postfix non-null and answer by the token before it).
/// - A **division** is read alike after an operand's end — a name that is no reserved word
///   (the scans' `word_before_regex` list), a numeric literal, `)`, `]`, a string or template
///   literal, a postfix `++` / `--`. Not after a `}` (the island scan reads it as acorn does, a
///   lookahead as the grammar does), a `!` (`a ! / 2`), a `>`, a reserved word used as a name
///   (`await / 2`), or a non-ASCII character.
///
/// Either holds only when the gap is trivia the scans read as the lexer does
/// ([`gap_reads_alike`]) — checked narrower than the scans' backward walk, which steps every JS
/// `\s` character and comments: a gap holding a vertical tab or a non-ASCII whitespace character
/// (`aa\u{FEFF}/ bb`) only takes the bounded path.
pub(super) fn scans_read_slash_alike(
    bytes: &[u8],
    prev_end: usize,
    slash: usize,
    regex: bool,
) -> bool {
    if !gap_reads_alike(bytes, prev_end, slash) {
        return false;
    }
    let Some(&last) = prev_end.checked_sub(1).and_then(|at| bytes.get(at)) else {
        return regex;
    };
    let doubled = prev_end >= 2 && bytes[prev_end - 2] == last;
    if regex {
        return match last {
            b'=' | b'(' | b',' | b'[' | b'{' | b';' | b':' | b'?' | b'&' | b'|' | b'*' | b'%'
            | b'<' | b'^' | b'~' | b'/' => true,
            b'!' => {
                // The scans read the run by the byte before it and its `!`s, past the spaces
                // on its line (`OperandAnchor`'s postfix step).
                let mut run = prev_end - 1;
                while run > 0 && matches!(bytes[run - 1], b'!' | b' ' | b'\t' | b'\x0C') {
                    run -= 1;
                }
                run == 0
                    || matches!(
                        bytes[run - 1],
                        b'\n'
                            | b'\r'
                            | b'='
                            | b'('
                            | b','
                            | b'['
                            | b'{'
                            | b';'
                            | b':'
                            | b'?'
                            | b'&'
                            | b'|'
                            | b'*'
                            | b'%'
                            | b'<'
                            | b'^'
                            | b'~'
                    )
            }
            b'+' | b'-' => !doubled,
            b'>' => prev_end >= 2 && bytes[prev_end - 2] == b'=',
            _ => false,
        };
    }
    match last {
        b')' | b']' | b'\'' | b'"' | b'`' => true,
        b'+' | b'-' => doubled,
        b if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' => {
            let mut start = prev_end - 1;
            while start > 0
                && (bytes[start - 1].is_ascii_alphanumeric()
                    || matches!(bytes[start - 1], b'_' | b'$'))
            {
                start -= 1;
            }
            // A non-ASCII character before the ASCII tail is one longer name; leave it to the
            // bounded path rather than read it here.
            (start == 0 || bytes[start - 1] < 0x80)
                && !matches!(
                    &bytes[start..prev_end],
                    b"return"
                        | b"typeof"
                        | b"instanceof"
                        | b"in"
                        | b"void"
                        | b"delete"
                        | b"case"
                        | b"do"
                        | b"else"
                        | b"throw"
                        | b"new"
                        | b"extends"
                        | b"yield"
                        | b"await"
                )
        }
        _ => false,
    }
}

/// Whether `bytes[from..to]` — trivia to the lexer, between two tokens — holds only ASCII
/// whitespace (`u8::is_ascii_whitespace`, which leaves out the vertical tab) and comments, which
/// the scans skip whole ([`skip_trivia`]), whatever they hold: a subset of what the scans' backward
/// walk to the token before a `/` steps over (every JS `\s` character), kept narrow for the hot
/// path.
#[inline]
fn gap_reads_alike(bytes: &[u8], from: usize, to: usize) -> bool {
    let Some(gap) = bytes.get(from..to) else {
        return false;
    };
    // The common gap: a space, or nothing.
    gap.iter().all(u8::is_ascii_whitespace) || gap_with_comments_reads_alike(bytes, from, to)
}

/// The cold tail of [`gap_reads_alike`], for a gap holding anything but ASCII whitespace.
#[cold]
#[inline(never)]
fn gap_with_comments_reads_alike(bytes: &[u8], from: usize, to: usize) -> bool {
    let mut i = from;
    while i < to {
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if bytes[i] == b'/' {
            // Only a comment opens with a `/` in trivia; `skip_trivia` ends a line comment at
            // the line terminators the lexer does.
            match skip_trivia(bytes, i, to, TriviaProfile::JS) {
                Some(past) => i = past,
                None => return false,
            }
        } else {
            return false;
        }
    }
    true
}

/// Skip whitespace and comments, returning new position
#[inline]
pub(super) fn skip_whitespace_and_comments(bytes: &[u8], mut pos: usize) -> usize {
    loop {
        let start = pos;
        pos = skip_whitespace(bytes, pos);
        // Check for comments
        if pos + 1 < bytes.len() && bytes[pos] == b'/' {
            if bytes[pos + 1] == b'/' {
                pos = skip_line_comment(bytes, pos);
            } else if bytes[pos + 1] == b'*' {
                pos = skip_block_comment(bytes, pos);
            } else {
                break;
            }
        } else {
            break;
        }
        // Continue loop to handle whitespace after comment
        if pos == start {
            break;
        }
    }
    pos
}

/// 256-entry lookup tables for the lookahead identifier classes. Each entry is computed
/// from the same predicate the byte tests below expand to, so the tables are exact — a
/// lookup replaces the OR-chain with one L1 load.
///
/// These are the **lookahead** classes, deliberately *not* the lexer's
/// (`lexer::core::ID_START_LUT` / `ID_CONTINUE_LUT`): a lookahead only needs to step
/// over a multi-byte UTF-8 sequence, not validate it, so almost every byte `> 127`
/// counts as an identifier character here where the lexer would decode and test
/// `ID_Start` / `ID_Continue`. That extra term is also why the table beats the chain by
/// more here than it does in the lexer — `> 127` cannot fold into a 64-bit bitmask test,
/// so LLVM emits the full arithmetic chain, and it orders the common case (a letter)
/// *last*, behind the `> 127`, `$`, `_` and digit tests.
///
/// ⚠️ **"Almost" every byte `> 127`, and the exception is one of the two reasons these
/// are tables of [`ScanByte`] rather than of `bool`.** A lookahead asks the identifier
/// classes two different questions — *step over this name* and *does the word end here?* —
/// and the second is a WORD BOUNDARY, where reading a non-ASCII whitespace character as
/// "the identifier continues" merges a keyword into its neighbour. A byte test cannot
/// settle it: `0xC2` leads both `<NBSP>` (`c2 a0`) and ordinary identifier characters
/// (`µ` is `c2 b5`), so the five lead bytes that can begin ECMAScript whitespace are
/// entered as [`ScanByte::Maybe`] and resolved by [`non_ascii_es_whitespace_len_at`]
/// against the same productions [`skip_whitespace`] crosses.
///
/// ⚠️ **The other is that an identifier character need not be a character at all.** A
/// `UnicodeEscapeSequence` spells one out of ASCII punctuation the lexer already
/// understands — `\u0054` is the name `T` — so a `\` is
/// [`ScanByte::Escape`] in BOTH tables, resolved by the lexer's own
/// [`unicode_escape_len_at`] rather than by a shape test of this file's own. Reading it
/// as `Out` ends a name that has not ended, and that answer is wrong in both directions at
/// once: the *step* question stops short of the name (a type-argument head then looks like
/// no head at all), while the *boundary* question reports a word ending where an escape
/// continues it, so `keyof\u0041` — the single name `keyofA` — answers to
/// [`is_word_at`] as the `keyof` operator.
const LOOKAHEAD_ID_START_LUT: [ScanByte; 256] = build_id_lut(false);
const LOOKAHEAD_ID_CONTINUE_LUT: [ScanByte; 256] = build_id_lut(true);

/// What a byte contributes to a lookahead scan — of an identifier, or of a whitespace
/// run. An enum rather than a `u8` sentinel so the verdict arms are exhaustive: a new
/// state cannot be added and silently fall into someone's `_`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ScanByte {
    /// The run ends at this byte.
    Out,
    /// This byte is part of the run, unconditionally.
    In,
    /// A UTF-8 lead byte that begins EITHER an ECMAScript whitespace character or an
    /// ordinary non-ASCII identifier character — only the bytes after it can say which.
    Maybe,
    /// A `\`, which in the identifier classes opens a `UnicodeEscapeSequence` — the one
    /// identifier character spelled out of ASCII punctuation. Resolved by the LEXER's own
    /// [`unicode_escape_len_at`], so the scan admits exactly the escapes the lexer does;
    /// one it rejects ends the run.
    ///
    /// Produced by the two identifier tables only. [`LOOKAHEAD_WS_LUT`] never emits it —
    /// a `\` is not whitespace under any production — so [`skip_whitespace`]'s arm for it
    /// is unreachable and simply ends the run, which keeps `Maybe` meaning exactly what
    /// it means in the identifier tables and preserves the invariant documented there.
    Escape,
}

/// Build one of the two tables above. `continuing` picks the `ID_Continue` membership
/// (digits admitted) over the `ID_Start` one.
const fn build_id_lut(continuing: bool) -> [ScanByte; 256] {
    let mut t = [ScanByte::Out; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        let ascii_member = b == b'_'
            || b == b'$'
            || if continuing {
                b.is_ascii_alphanumeric()
            } else {
                b.is_ascii_alphabetic()
            };
        t[i] = if is_es_whitespace_lead(b) {
            ScanByte::Maybe
        } else if b == b'\\' {
            // A `UnicodeEscapeSequence` is an identifier character in BOTH classes: the
            // spec admits one wherever an `IdentifierStart` or `IdentifierPart` may
            // appear, so `\u0054` heads a name and `keyof\u0041` is ONE name
            // (`keyofA`), not the keyword followed by another.
            ScanByte::Escape
        } else if b > 127 || ascii_member {
            ScanByte::In
        } else {
            ScanByte::Out
        };
        i += 1;
    }
    t
}

/// The five UTF-8 lead bytes that can begin a non-ASCII ECMAScript `WhiteSpace` or
/// `LineTerminator` character: `c2` (U+00A0 `<NBSP>`), `e1` (U+1680), `e2`
/// (U+2000..U+200A, U+2028 `<LS>`, U+2029 `<PS>`, U+202F, U+205F), `e3` (U+3000) and
/// `ef` (U+FEFF `<ZWNBSP>`).
///
/// A conservative *filter*, never the answer: every one of them also leads ordinary
/// identifier characters, which is why a [`ScanByte::Maybe`] entry is resolved by a decode
/// rather than by this. Kept exact by `es_whitespace_leads_cover_the_class` below, which walks
/// the whole code-point space so a widened whitespace class cannot leave a lead behind.
const fn is_es_whitespace_lead(b: u8) -> bool {
    matches!(b, 0xC2 | 0xE1 | 0xE2 | 0xE3 | 0xEF)
}

/// Whether an identifier character begins at `bytes[pos]` — the lookahead's `ID_Start`
/// class, asked of a POSITION rather than of a byte.
///
/// `false` past the end of `bytes`: nothing starts where there is nothing.
#[inline]
pub(super) fn identifier_starts_at(bytes: &[u8], pos: usize) -> bool {
    id_class_holds(&LOOKAHEAD_ID_START_LUT, bytes, pos)
}

/// Whether an identifier character continues at `bytes[pos]` — the lookahead's
/// `ID_Continue` class, asked of a POSITION rather than of a byte.
///
/// ⚠️ The position is load-bearing, and asking this of a bare byte is the bug this
/// signature exists to prevent: at a **word boundary** (`is_word_at`, the `in` of a
/// mapped type) a non-ASCII whitespace character must END the word, while the `0xC2`
/// that leads `<NBSP>` also leads `µ`. `false` past the end of `bytes`.
///
/// Private on purpose: the word-boundary question has exactly one caller-facing
/// spelling, [`is_word_at`]. A lookahead that reaches for the raw class instead is
/// re-deriving that boundary, which is what let this one go wrong.
#[inline]
fn identifier_continues_at(bytes: &[u8], pos: usize) -> bool {
    id_class_holds(&LOOKAHEAD_ID_CONTINUE_LUT, bytes, pos)
}

/// The shared body of the two predicates above: one table load, and a second look only at
/// the [`ScanByte::Maybe`] leads and at a [`ScanByte::Escape`] backslash.
#[inline]
fn id_class_holds(lut: &[ScanByte; 256], bytes: &[u8], pos: usize) -> bool {
    match bytes.get(pos) {
        Some(&b) => match lut[b as usize] {
            ScanByte::In => true,
            ScanByte::Maybe => non_ascii_es_whitespace_len_at(bytes, pos) == 0,
            ScanByte::Escape => unicode_escape_len_at(bytes, pos) != 0,
            ScanByte::Out => false,
        },
        None => false,
    }
}

/// Check if `word` sits at `pos` as a whole identifier, not as the prefix of a longer
/// one — `is_word_at(b"extendsFoo", 0, b"extends")` is false.
///
/// A bare `starts_with` is the trap this exists to close: what follows the word decides
/// whether a lookahead is looking at a keyword or at an ordinary identifier that happens
/// to share its opening bytes. That "what follows" is an identifier *character*, not a
/// byte, and it can be spelled two ways neither a byte test nor a `starts_with` sees: a
/// keyword followed by `<NBSP>` is still the keyword, while `keyof\u0041` is
/// the single name `keyofA` and no keyword at all. Both are why the boundary test goes
/// through [`identifier_continues_at`].
#[inline]
pub(super) fn is_word_at(bytes: &[u8], pos: usize, word: &[u8]) -> bool {
    bytes[pos..].starts_with(word) && !identifier_continues_at(bytes, pos + word.len())
}

/// Skip a numeric literal, returning the position after it — or `pos` unchanged when no
/// literal starts there. Handles a leading `-` (the only sign a literal *type* may carry —
/// `A[+1]` is not one), radix prefixes (`0x`), separators (`1_000`), a BigInt `n`, and an
/// exponent whose own sign (`1e-3`) would otherwise end the scan.
///
/// Deliberately loose about a literal's DIGITS — it accepts more than the grammar does.
/// Callers use it to find where a literal ENDS, then check what follows, so over-consuming
/// a malformed digit run only makes that follow-check fail. Two places are strict, because
/// each is where a well-formed literal ends and a different token begins:
///
/// - the FIRST character. `-b` would otherwise scan as a literal ending at the very `]` a
///   real one ends at, leaving the follow-check no way to tell a negated identifier from a
///   negative number;
/// - the decimal POINT. A literal holds at most one, and none behind a radix prefix, an
///   exponent or a BigInt suffix, so a `.` past any of those is a MEMBER ACCESS on the
///   literal (`1..x`, `1.5.x`, `.5.x`, `1e3.x`, `0x1.x`, `1n.x`) — swallowing it hides the
///   one token that says the literal is an expression's operand, not a type.
#[inline]
pub(super) fn skip_numeric_literal(bytes: &[u8], pos: usize) -> usize {
    let mut cursor = pos;
    if bytes.get(cursor) == Some(&b'-') {
        cursor += 1;
    }
    // A literal starts with a digit, or a bare `.` for `-.5`. Anything else (`-b`, `-$b`)
    // is a unary negation; reporting "nothing skipped" is how the caller learns that.
    if !matches!(bytes.get(cursor), Some(b'0'..=b'9' | b'.')) {
        return pos;
    }
    let radix_prefixed = bytes[cursor] == b'0'
        && matches!(
            bytes.get(cursor + 1),
            Some(b'x' | b'X' | b'o' | b'O' | b'b' | b'B')
        );
    // Whether a `.` here is still the literal's own.
    let mut takes_point = !radix_prefixed;
    while cursor < bytes.len() {
        let b = bytes[cursor];
        if b == b'.' {
            if !takes_point {
                break;
            }
            takes_point = false;
        } else if b.is_ascii_alphabetic() {
            // A letter in a decimal literal is its exponent or its BigInt suffix, either of
            // which ends the mantissa; in a radix-prefixed one it is the prefix or a digit.
            takes_point = false;
            // An exponent's sign belongs to the literal, not to a following operator.
            if !radix_prefixed
                && matches!(b, b'e' | b'E')
                && matches!(bytes.get(cursor + 1), Some(b'-' | b'+'))
            {
                cursor += 1;
            }
        } else if !(b.is_ascii_digit() || b == b'_') {
            break;
        }
        cursor += 1;
    }
    cursor
}

/// Skip an identifier, returning the position after it. Assumes `pos` is at the start of
/// one.
///
/// The loop is the lookahead's hot path, so it reads the table directly rather than
/// calling [`identifier_continues_at`]: the fast arm stays one L1 load and one compare
/// per byte, and the decode is reached only at the [`ScanByte::Maybe`] leads — in practice
/// once per call, on the byte that ends the run.
///
/// A [`ScanByte::Escape`] backslash advances by the escape's OWN width, never by one:
/// stepping a byte at a time would walk into the escape's `u`/hex tail and read it as
/// ordinary name bytes, which happens to land in the same place for a well-formed escape
/// and does not for a malformed one — and a malformed escape must end the run, since no
/// token occupies those bytes.
#[inline]
pub(super) fn skip_identifier(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() {
        match LOOKAHEAD_ID_CONTINUE_LUT[bytes[pos] as usize] {
            ScanByte::In => pos += 1,
            ScanByte::Maybe if non_ascii_es_whitespace_len_at(bytes, pos) == 0 => pos += 1,
            ScanByte::Escape => match unicode_escape_len_at(bytes, pos) {
                0 => break,
                len => pos += len,
            },
            ScanByte::Maybe | ScanByte::Out => break,
        }
    }
    pos
}

/// The two leading-zero numeric literals the sloppy grammar admits and strict code
/// makes a Syntax Error — one of the strict-mode rules
/// [`Parser::strict`](super::Parser::strict) gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeadingZeroLiteral {
    /// `LegacyOctalIntegerLiteral` — `0` followed by octal digits only (`010`,
    /// `0777`, `00`), read in base 8. Takes no fraction, exponent or BigInt suffix.
    LegacyOctal,
    /// `NonOctalDecimalIntegerLiteral` — `0` followed by a digit run holding an `8`
    /// or `9` (`08`, `089`), read as decimal; a fraction and an exponent may follow.
    NonOctalDecimal,
}

/// Classify a numeric literal's raw text as one of the two leading-zero forms, or
/// `None` for every other literal — a lone `0`, a `0.5`, and the radix-prefixed
/// `0x` / `0b` / `0o` spellings (whose second byte is not a digit).
///
/// One spelling of the question for its two askers: the parser's strict-mode gate
/// (`Parser::parse_number_or_bigint_literal`, which names the form in its error) and
/// the value decoder (`parse_number_literal`, which reads the octal form in base 8).
/// The lexer scans the run rather than asking this — it is deciding where the token
/// ends — but applies the same rule (an all-octal run closes the literal; an `8`/`9`
/// demotes it to decimal).
pub(crate) fn classify_leading_zero(raw: &str) -> Option<LeadingZeroLiteral> {
    let bytes = raw.as_bytes();
    if bytes.first() != Some(&b'0') || !bytes.get(1).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let mut run = bytes[1..].iter().take_while(|b| b.is_ascii_digit());
    if run.all(|&b| b < b'8') {
        Some(LeadingZeroLiteral::LegacyOctal)
    } else {
        Some(LeadingZeroLiteral::NonOctalDecimal)
    }
}

/// Parse a JS number literal (hex, binary, octal, scientific, BigInt)
/// Returns f64 (BigInt suffix 'n' is ignored for value, preserved in raw)
///
/// Note: Precision loss for large integers (>2^52) matches JS behavior.
pub(crate) fn parse_number_literal(raw: &str) -> Result<f64, std::num::ParseFloatError> {
    // Numeric separators (`_`) are uncommon; only allocate to strip them when
    // they're actually present. The common literal (`42`, `0xff`, `3.14`) carries
    // no separator and borrows the source slice directly — no per-literal alloc.
    let clean: Cow<'_, str> = if raw.as_bytes().contains(&b'_') {
        Cow::Owned(raw.chars().filter(|&c| c != '_').collect())
    } else {
        Cow::Borrowed(raw)
    };

    // Strip BigInt suffix
    let clean = clean.strip_suffix('n').unwrap_or(&clean);

    if clean.len() >= 2 {
        let prefix = &clean[..2];
        let digits = &clean[2..];
        match prefix {
            // Hex: 0xff
            "0x" | "0X" => return Ok(parse_radix_f64(digits, 16)),
            // Binary: 0b1010
            "0b" | "0B" => return Ok(parse_radix_f64(digits, 2)),
            // Octal: 0o77
            "0o" | "0O" => return Ok(parse_radix_f64(digits, 8)),
            _ => {}
        }
    }

    // `LegacyOctalIntegerLiteral` (`010`, `0777`, `00`) is read in base 8, acorn's
    // `parseInt(str, 8)`; the production admits no fraction or exponent, so the digit
    // run is the whole literal. The `NonOctalDecimalIntegerLiteral` forms (`08`,
    // `089`, `08.5e1`) fall through to the decimal parse below and read as written.
    if let Some(LeadingZeroLiteral::LegacyOctal) = classify_leading_zero(clean) {
        return Ok(parse_radix_f64(&clean[1..], 8));
    }

    // Regular decimal (including scientific notation)
    clean.parse::<f64>()
}

/// Fold radix digits into an `f64`, rounding at each digit — exactly acorn's
/// `readInt` accumulation, which past 2^53 can land one ulp below the
/// correctly rounded value (e.g. `0x47874750d3a412a2`); matching acorn is the
/// conformance target, so don't "fix" this with a u128 cast. An integer-typed
/// accumulator would also overflow to 0 on long literals like
/// `0x123abcdef456ABCDEF`.
fn parse_radix_f64(digits: &str, radix: u32) -> f64 {
    digits.chars().fold(0f64, |acc, c| {
        // These radixes are all powers of two, so `acc * radix` only rescales the
        // exponent and is exact — making this byte-identical to `mul_add`. Keep the
        // explicit multiply-and-add as a faithful transcription of acorn's
        // `total = total * radix + val` rather than fusing it.
        #[expect(clippy::suboptimal_flops)]
        {
            acc * f64::from(radix) + f64::from(c.to_digit(radix).unwrap_or(0))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode `c` on its own, plus the trailing bytes some callers need past it.
    fn utf8(c: char) -> Vec<u8> {
        let mut buf = [0u8; 4];
        c.encode_utf8(&mut buf).as_bytes().to_vec()
    }

    #[test]
    fn a_prefix_bang_run_is_read_alike_by_the_token_before_its_line_spaces() {
        // Whether the regex the parser read at the last `/` is read alike.
        let alike = |src: &str| {
            let slash = src.rfind('/').unwrap();
            let bang_end = src.rfind('!').unwrap() + 1;
            scans_read_slash_alike(src.as_bytes(), bang_end, slash, true)
        };
        for src in [
            "!/",
            "x = !/",
            "x = ! /",
            "x = ! ! /",
            "a\n !/",
            "a\n\t! /",
            "a && ! /",
        ] {
            assert!(alike(src), "{src:?}");
        }
        // The scans read these by the token before the run, which only their walk places.
        for src in [
            "if (c) ! /",
            "if (c)!/",
            "for (x of ! /",
            "for (x of!/",
            "{} ! /",
        ] {
            assert!(!alike(src), "{src:?}");
        }
    }

    /// ECMAScript `WhiteSpace` ∪ `LineTerminator`, spelled from the spec's two tables
    /// rather than from the predicates under test — the reference the whole file grades
    /// against, so a widening has to be made in two places to pass.
    fn in_js_s_class(cp: u32) -> bool {
        matches!(
            cp,
            0x0009 // <TAB>
            | 0x000B // <VT>
            | 0x000C // <FF>
            | 0xFEFF // <ZWNBSP>
            | 0x0020 | 0x00A0 | 0x1680 | 0x2000
                ..=0x200A | 0x202F | 0x205F | 0x3000 // <USP>: Zs
            | 0x000A | 0x000D | 0x2028 | 0x2029 // LineTerminator
        )
    }

    // The lookahead scanners decide identifier bytes from the `[u8; 256]` tables rather
    // than the OR-chain they were written as. The tables are const-derived from that
    // chain, so this grades the lookup against a plain re-spelling of the predicate —
    // the guard against a table and its documented membership drifting.
    //
    // Every entry is graded as a whole `ScanByte`, never as its `== In` projection: the
    // two *resolved* states are exactly the ones a byte test cannot answer for — a
    // `Maybe` lead (graded per code point below) and an `Escape` backslash (graded by
    // `identifier_scan_crosses_a_unicode_escape_by_its_own_width`) — and both project to
    // "not `In`" the same way `Out` does, so a projection would let either collapse back
    // to `Out` unnoticed. That is the drift this test exists to catch.
    #[test]
    fn lookahead_id_luts_match_the_predicates_they_replace() {
        for b in 0..=u8::MAX {
            let verdict = |member: bool| {
                if is_es_whitespace_lead(b) {
                    ScanByte::Maybe
                } else if b == b'\\' {
                    ScanByte::Escape
                } else if member {
                    ScanByte::In
                } else {
                    ScanByte::Out
                }
            };
            assert_eq!(
                LOOKAHEAD_ID_START_LUT[b as usize],
                verdict(b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b > 127),
                "id_start mismatch at byte {b:#x}"
            );
            assert_eq!(
                LOOKAHEAD_ID_CONTINUE_LUT[b as usize],
                verdict(b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b > 127),
                "id_continue mismatch at byte {b:#x}"
            );
        }
    }

    /// `is_es_whitespace_lead` is a *filter* in front of the decode, so it must cover
    /// the class exactly: a member left out is a whitespace character the identifier
    /// scans would swallow (the bug this file's `Maybe` state exists to fix), and a
    /// non-member left in is a decode on the hot path buying nothing.
    #[test]
    fn es_whitespace_leads_cover_the_class() {
        let mut expected = [false; 256];
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            if in_js_s_class(cp) && cp > 0x7f {
                expected[utf8(c)[0] as usize] = true;
            }
        }
        for b in 0..=u8::MAX {
            assert_eq!(
                is_es_whitespace_lead(b),
                expected[b as usize],
                "whitespace-lead filter is wrong at byte {b:#x}"
            );
        }
    }

    /// The word-BOUNDARY claim, graded at every code point rather than at the handful a
    /// fixture can reach: an identifier ends at exactly the ECMAScript whitespace and
    /// line-terminator characters, and at nothing else the lexer would accept inside a
    /// name.
    ///
    /// Both directions matter and both have bitten. Under-matching was the live bug —
    /// `0xC2` was read as "the identifier continues", so `[K in<NBSP>keyof T]` and
    /// `f<T extends<NBSP>string ? 1 : 2>(1)` were rejected and
    /// `f<new<NBSP>(v: T) => R>(1)` was silently reprinted as a comparison. Over-matching
    /// is the failure the naive fix produces: excluding the `0xC2` lead wholesale would
    /// end an identifier inside `µ` (`c2 b5`), so every real Unicode name sharing a
    /// whitespace lead byte is checked against the lexer's own `ID_Continue`.
    #[test]
    fn identifier_scan_ends_at_exactly_the_js_s_class() {
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let bytes = utf8(c);
            let is_space = in_js_s_class(cp);

            // A whitespace character never continues (or starts) an identifier…
            if is_space {
                assert!(
                    !identifier_continues_at(&bytes, 0),
                    "U+{cp:04X} must end an identifier"
                );
                assert!(
                    !identifier_starts_at(&bytes, 0),
                    "U+{cp:04X} must not start an identifier"
                );
                assert_eq!(
                    skip_identifier(&bytes, 0),
                    0,
                    "U+{cp:04X} must not be skipped as an identifier character"
                );
                continue;
            }

            // …and every character the LEXER admits inside a name still does, which is
            // what keeps the whitespace-lead filter from eating real identifiers.
            if crate::lexer::ident::is_id_continue(c) {
                assert!(
                    identifier_continues_at(&bytes, 0),
                    "U+{cp:04X} is `ID_Continue` and must not end an identifier"
                );
                assert_eq!(
                    skip_identifier(&bytes, 0),
                    bytes.len(),
                    "U+{cp:04X} is `ID_Continue` and must be skipped whole"
                );
            }
            if crate::lexer::ident::is_id_start(c) {
                assert!(
                    identifier_starts_at(&bytes, 0),
                    "U+{cp:04X} is `ID_Start` and must start an identifier"
                );
            }
        }
    }

    /// The same class, asked through [`is_word_at`] — the shape that decides whether a
    /// `<` opens type arguments. A keyword followed by any whitespace character is still
    /// that keyword; a keyword followed by any `ID_Continue` character is not.
    #[test]
    fn is_word_at_ends_the_word_at_exactly_the_js_s_class() {
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let mut bytes = b"extends".to_vec();
            bytes.extend_from_slice(&utf8(c));
            if in_js_s_class(cp) {
                assert!(
                    is_word_at(&bytes, 0, b"extends"),
                    "`extends` followed by U+{cp:04X} is still the keyword"
                );
            } else if crate::lexer::ident::is_id_continue(c) {
                assert!(
                    !is_word_at(&bytes, 0, b"extends"),
                    "`extends` followed by U+{cp:04X} is one longer identifier"
                );
            }
        }
        // The end of input is a boundary too.
        assert!(is_word_at(b"extends", 0, b"extends"));
    }

    /// A whitespace character glued to a keyword must leave the scan positioned on the
    /// *next* token, not inside the character — the composition every caller relies on
    /// (`skip_identifier` then `skip_whitespace_and_comments`) and the one a byte-wise
    /// step would break.
    #[test]
    fn identifier_scan_hands_off_to_the_whitespace_scan() {
        for cp in 0..=0x10ffff_u32 {
            if !in_js_s_class(cp) {
                continue;
            }
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            let s = format!("in{c}keyof");
            let bytes = s.as_bytes();
            let after_word = skip_identifier(bytes, 0);
            assert_eq!(after_word, 2, "U+{cp:04X} was absorbed into `in`");
            let after_gap = skip_whitespace(bytes, after_word);
            assert_eq!(
                &s[after_gap..],
                "keyof",
                "U+{cp:04X} left the cursor off the next token"
            );
        }
    }

    /// The escape spelling of an identifier character, graded at the two questions the
    /// tables answer — *does a name start here* and *how wide is it* — plus the word
    /// boundary that falls out of the second.
    ///
    /// The REJECTING rows are what this exists for: no fixture can reach them. A malformed
    /// escape makes the file a lexer error either way, so an `input_invalid_*` fixture
    /// rejects whatever the scan does; what changes is only where the scan leaves the
    /// cursor. Admitting a bare `\u` unvalidated walks [`skip_identifier`] into the
    /// escape's own tail and reports a name ending inside bytes no token occupies, so the
    /// follow-token check that decides a `<` then reads the wrong token entirely.
    ///
    /// They also pin the agreement itself: the resolver is the LEXER's, so a value past
    /// `U+10FFFF` and a lone surrogate — neither an identifier character — end the run
    /// here exactly as they end a name there. A shape-only test of this file's own would
    /// call both of those names and drift the two apart again.
    #[test]
    fn identifier_scan_crosses_a_unicode_escape_by_its_own_width() {
        // (source, the escape's byte length at 0 — `0` where none starts there)
        let cases: &[(&str, usize)] = &[
            ("\\u0054", 6),
            ("\\uFFFF", 6),
            ("\\u0030", 6), // a digit: the escape's VALUE is deliberately not judged
            ("\\u{54}", 6),
            ("\\u{102A7}", 9),
            ("\\u{0000000000000042}", 20), // the braced form caps the value, not the digit count
            ("\\u054", 0),                 // three hex digits, then EOF
            ("\\u054 ", 0),                // three hex digits, then a non-hex byte
            ("\\uZZZZ", 0),
            ("\\u{}", 0),   // the braced form needs at least one digit
            ("\\u{54", 0),  // unterminated
            ("\\uD800", 0), // a lone surrogate is no identifier character
            ("\\u{D800}", 0),
            ("\\u{110000}", 0), // past U+10FFFF
            ("\\x0054", 0),     // \x is a string escape, never an identifier one
            ("\\", 0),
        ];
        for &(src, len) in cases {
            let bytes = src.as_bytes();
            let admitted = len != 0;
            assert_eq!(
                unicode_escape_len_at(bytes, 0),
                len,
                "escape length at {src:?}"
            );
            assert_eq!(
                identifier_starts_at(bytes, 0),
                admitted,
                "identifier start at {src:?}"
            );
            assert_eq!(
                identifier_continues_at(bytes, 0),
                admitted,
                "identifier continue at {src:?}"
            );
            // A well-formed escape is crossed whole; a malformed one ends the run AT the
            // backslash rather than somewhere inside its tail.
            assert_eq!(skip_identifier(bytes, 0), len, "skip_identifier at {src:?}");
        }

        // An escape composes with the rest of a name like any other identifier character…
        assert_eq!(skip_identifier(b"\\u0054foo", 0), 9);
        assert_eq!(skip_identifier(b"x\\u0054y", 0), 8);

        // …and the word boundary falls out of that: `keyof\u0041` is the single name
        // `keyofA`, while a malformed escape continues nothing and leaves the keyword.
        assert!(!is_word_at(b"keyof\\u0041", 0, b"keyof"));
        assert!(is_word_at(b"keyof\\", 0, b"keyof"));
        assert!(is_word_at(b"keyof x", 0, b"keyof"));
    }

    /// The whitespace table, graded the same way as the identifier ones: each entry
    /// against a plain re-spelling of the membership its doc claims. The `Maybe` leads
    /// are the same five bytes the identifier tables carry — a byte test cannot answer
    /// for them, which `identifier_scan_hands_off_to_the_whitespace_scan` grades per
    /// code point.
    #[test]
    fn lookahead_ws_lut_matches_the_predicate_it_replaces() {
        for b in 0..=u8::MAX {
            let expected = if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
                ScanByte::In
            } else if is_es_whitespace_lead(b) {
                ScanByte::Maybe
            } else {
                ScanByte::Out
            };
            assert_eq!(
                LOOKAHEAD_WS_LUT[b as usize], expected,
                "ws lut mismatch at byte {b:#x}"
            );
        }
    }

    /// `skip_whitespace` must cross exactly ECMAScript `WhiteSpace` ∪
    /// `LineTerminator` — JS's `\s` — at **every** code point, not just the ones
    /// some fixture happens to contain. The reference set is spelled out from the
    /// spec's two tables rather than reusing the predicates under test, so this
    /// grades the class instead of restating it.
    ///
    /// The exact membership is the whole point of the test: the class was once
    /// `[ \t\n\r]`, which rejected `(a)<NBSP>=> a` — legal ECMAScript the
    /// canonical parser accepts. Both over- and under-matching are caught, so
    /// reaching for Rust's `char::is_whitespace` (which drops U+FEFF and adds
    /// U+0085) fails here rather than in a corpus months later.
    #[test]
    fn skip_whitespace_crosses_exactly_the_js_s_class() {
        for cp in 0..=0x10ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            // ES `WhiteSpace` (table-white-space-code-points) ∪ `LineTerminator`
            // (table-line-terminator-code-points), spelled from the spec.
            let expected = matches!(
                cp,
                0x0009 // <TAB>
                | 0x000B // <VT>
                | 0x000C // <FF>
                | 0xFEFF // <ZWNBSP>
                | 0x0020 | 0x00A0 | 0x1680 | 0x2000
                    ..=0x200A | 0x202F | 0x205F | 0x3000 // <USP>: Zs
                | 0x000A | 0x000D | 0x2028 | 0x2029 // LineTerminator
            );
            let mut buf = [0u8; 4];
            let encoded = c.encode_utf8(&mut buf).len();
            let bytes = &buf[..encoded];
            let crossed = skip_whitespace(bytes, 0) == encoded;
            assert_eq!(
                crossed, expected,
                "U+{cp:04X} is on the wrong side of `\\s`"
            );
        }
    }

    /// A whitespace character glued to a following token must leave the cursor on
    /// that token, never inside it — the failure a byte-wise `pos += 1` over a
    /// multi-byte character would produce, landing on a continuation byte.
    #[test]
    fn skip_whitespace_lands_on_a_character_boundary() {
        for s in [
            "\u{a0}=>",
            "\u{feff}=>",
            "\u{3000}=>",
            "\u{2028}=>",
            "\u{b}=>",
            " \u{a0}\t=>",
        ] {
            let bytes = s.as_bytes();
            let pos = skip_whitespace(bytes, 0);
            assert!(
                s.is_char_boundary(pos),
                "{s:?} stopped mid-character at {pos}"
            );
            assert_eq!(&s[pos..], "=>", "{s:?} did not stop at the token");
        }
    }

    /// A non-ASCII character that is *not* whitespace ends the run — including
    /// U+0085 (`<NEL>`), which Rust calls whitespace and ECMAScript does not, and
    /// an ordinary identifier character sharing NBSP's `0xC2` lead byte.
    #[test]
    fn skip_whitespace_stops_at_non_es_whitespace() {
        for s in ["\u{85}x", "\u{b5}x", "\u{180e}x", "x"] {
            assert_eq!(
                skip_whitespace(s.as_bytes(), 0),
                0,
                "{s:?} should not be crossed"
            );
        }
    }
}
