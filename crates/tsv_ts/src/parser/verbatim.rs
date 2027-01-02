//! The proof that a one-line statement, or an object literal's `key: value` on a line of its own,
//! prints as its own source, kept by a format's parse.
//!
//! Each token is judged as it becomes current: whether the gap ahead of it is the one the printer
//! writes between its class and the last one's ([`STEP`]), and whether it prints as it is
//! spelled. [`Marks::odd`] is the last place either failed, so a statement that starts past it
//! holds no such place. Where a neighbour doesn't say what a token is, the grammar does
//! ([`Parser::mark_infix`] and its siblings), and a rule of the printer's that no gap shows
//! refuses the statement ([`Parser::mark_odd`]). [`Parser::note_verbatim`] then asks what is the
//! statement's own: its kind, its width at the deepest indent its nesting allows, and the comments
//! on its line. The printer emits a proven statement's slice and builds no doc for it.
//! [`Parser::note_verbatim_property`] asks the same of a property, where the statement around it
//! is broken and only that line can be proven.
//!
//! **A printer rule that changes a one-line statement has to be known here too**: a proof that
//! misses one is wrong output, which `tsv_debug verbatim_audit` looks for.
//!
//! `V` is whether the parse keeps the proof. Only a format's does, so the parser is compiled twice.

use super::Parser;
use crate::ast::*;
use crate::lexer::{KeywordKind as K, TokenKind as T};
use tsv_lang::Span;

const SEMI: u8 = 0;
const WORD: u8 = 1;
/// A word that is no operand's end: `return`, `typeof`, `in`, `const`, `as`, …
const OPW: u8 = 2;
const IMPORT: u8 = 3;
const NUM: u8 = 4;
const STR: u8 = 5;
const LP: u8 = 6;
const RP: u8 = 7;
const LB: u8 = 8;
const RB: u8 = 9;
const LC: u8 = 10;
const RC: u8 = 11;
const COMMA: u8 = 12;
const COLON: u8 = 13;
const ARROW: u8 = 14;
const DOT: u8 = 15;
const SPREAD: u8 = 16;
const BIN: u8 = 17;
const UN: u8 = 18;
const POST: u8 = 19;
const TNS: u8 = 20;
const THEAD: u8 = 21;
const TMID: u8 = 22;
const TTAIL: u8 = 23;
const AWAIT: u8 = 24;
const HASH: u8 = 25;
const BAD: u8 = 26;
/// `let`, which is a name where no binding follows.
const LET: u8 = 27;
// Settled by the token before them, so never a token's own class.
const PM: u8 = 32;
const INC: u8 = 33;
const BANG: u8 = 34;
/// The `>` of a type-argument list.
const TC: u8 = 30;
/// `as` and `satisfies`, before the token ahead says whether they are operators.
const AS: u8 = 35;

const fn m(classes: &[u8]) -> u32 {
    let mut out = 0;
    let mut i = 0;
    while i < classes.len() {
        out |= 1 << classes[i];
        i += 1;
    }
    out
}

const OPERAND_END: u32 = m(&[WORD, NUM, STR, RP, RB, POST, TNS, TTAIL, TC]);
/// What can start an operand, a `{` left out.
const START: u32 = m(&[WORD, OPW, NUM, STR, LP, LB, UN, TNS, THEAD, AWAIT, IMPORT]);
const CLOSE: u32 = m(&[SEMI, RP, RB, COMMA, TMID, TTAIL]);

/// `[tight, spaced]`: the classes allowed after each class, with no gap and with one space.
const ALLOW: [[u32; 2]; 32] = {
    let mut t = [[0u32; 2]; 32];
    t[SEMI as usize] = [!0, !0];
    let after = m(&[BIN, OPW, RC]);
    let call = m(&[LP, LB, TNS, THEAD]);
    t[WORD as usize] = [
        CLOSE | call | m(&[DOT, POST, COLON]),
        after | m(&[WORD, STR, LC]),
    ];
    t[NUM as usize] = [CLOSE, after];
    t[STR as usize] = [CLOSE | m(&[DOT]), after | m(&[WORD])];
    let index = m(&[LB, TNS, THEAD]);
    t[RP as usize] = [CLOSE | index | m(&[DOT, COLON]), after | m(&[ARROW])];
    t[TC as usize] = [CLOSE | m(&[LP, LB]), after | m(&[ARROW])];
    t[RB as usize] = [CLOSE | index | m(&[DOT, COLON, POST]), after];
    t[RC as usize] = [CLOSE | m(&[COLON]), m(&[RC, BIN, WORD])];
    t[POST as usize] = [CLOSE, after];
    t[TNS as usize] = [CLOSE | m(&[DOT]), after];
    t[TTAIL as usize] = t[TNS as usize];
    t[OPW as usize] = [CLOSE | m(&[COLON]), (START & !m(&[LP])) | m(&[LC, RC])];
    t[IMPORT as usize] = [m(&[LP, DOT]), m(&[WORD, LC, STR, BIN, OPW, LET])];
    t[LET as usize] = [0, m(&[WORD, LB, LC])];
    t[LP as usize] = [START | m(&[RP, LC, SPREAD]), 0];
    t[LB as usize] = [START | m(&[RB, LC, SPREAD]), 0];
    t[LC as usize] = [m(&[RC]), m(&[WORD, OPW, SPREAD, LB, STR])];
    t[COMMA as usize] = [0, START | m(&[LC, SPREAD])];
    t[COLON as usize] = [0, START];
    t[ARROW as usize] = [0, START];
    t[DOT as usize] = [m(&[WORD, HASH, LP, LB]), 0];
    t[SPREAD as usize] = [m(&[WORD, OPW, LB, LC, LP]), 0];
    t[BIN as usize] = [0, START | m(&[LC])];
    t[UN as usize] = [START & !m(&[AWAIT]), 0];
    t[AWAIT as usize] = [0, m(&[WORD, OPW, NUM, STR, IMPORT])];
    t[THEAD as usize] = [START | m(&[LC]), 0];
    t[TMID as usize] = t[THEAD as usize];
    t[HASH as usize] = [m(&[WORD]), 0];
    t
};

const fn class_of(kind: &T) -> u8 {
    match kind {
        T::Number => NUM,
        T::String => STR,
        T::Identifier => WORD,
        T::Keyword(k) => match k {
            K::True | K::False | K::Null | K::Undefined | K::This | K::Super => WORD,
            K::Number | K::String | K::Boolean | K::Any | K::Never | K::Unknown | K::Object => WORD,
            K::Symbol | K::Bigint | K::From => WORD,
            K::Const | K::Var | K::Void | K::New | K::Instanceof | K::In => OPW,
            K::Return | K::Default | K::Break | K::Continue | K::Throw | K::Typeof => OPW,
            K::Delete | K::With => OPW,
            K::As | K::Satisfies => AS,
            K::Await => AWAIT,
            K::Let => LET,
            K::Import | K::Export => IMPORT,
            _ => BAD,
        },
        T::Colon => COLON,
        T::Semicolon => SEMI,
        T::Comma => COMMA,
        T::BraceOpen => LC,
        T::BraceClose => RC,
        T::BracketOpen => LB,
        T::BracketClose => RB,
        T::ParenOpen => LP,
        T::ParenClose => RP,
        T::Arrow => ARROW,
        T::Dot | T::QuestionDot => DOT,
        T::DotDotDot => SPREAD,
        T::Minus | T::Plus => PM,
        T::MinusMinus | T::PlusPlus => INC,
        T::Tilde => UN,
        T::Bang => BANG,
        T::LessThan | T::GreaterThan | T::Question | T::At => BAD,
        T::LineComment | T::BlockComment | T::RegexLiteral | T::Eof => BAD,
        T::Hash => HASH,
        T::NoSubstitutionTemplate => TNS,
        T::TemplateHead => THEAD,
        T::TemplateMiddle => TMID,
        T::TemplateTail => TTAIL,
        _ => BIN,
    }
}

const TIGHT: u16 = 1 << 5;
const SPACED: u16 = 1 << 6;
/// The token prints otherwise wherever it stands.
const REFUSED: u16 = 1 << 7;
/// A `.` after a call or an index.
const CHAIN: u16 = 1 << 8;

const KEYWORDS: usize = 72;

/// A dense index of the token kinds, each keyword one of its own.
#[expect(clippy::inline_always)]
#[inline(always)]
fn raw_index(kind: &T) -> u8 {
    match kind {
        T::Keyword(k) => KEYWORDS as u8 + *k as u8,
        kind => kind_tag(kind),
    }
}

/// What the class of `kind` is after a token of class `prev`.
const fn settle(prev: u8, kind: &T) -> u8 {
    let class = class_of(kind);
    let ends = (OPERAND_END >> prev) & 1 != 0;
    if let T::Keyword(k) = kind {
        if prev == DOT || (matches!(k, K::Const) && prev == OPW) {
            return WORD;
        }
        if (matches!(k, K::From) && prev == COMMA) || (matches!(k, K::In | K::Instanceof) && !ends)
        {
            return BAD;
        }
    }
    match class {
        PM => {
            if ends {
                BIN
            } else {
                UN
            }
        }
        INC => {
            if ends {
                POST
            } else {
                UN
            }
        }
        AS => {
            if ends {
                OPW
            } else if prev == BIN {
                WORD
            } else {
                BAD
            }
        }
        BANG => {
            if ends {
                BAD
            } else {
                UN
            }
        }
        class => class,
    }
}

/// `STEP[prev][raw_index]`: the token's class, with the gaps it allows and its flags.
static STEP: [[u16; 128]; 32] = {
    let mut t = [[REFUSED | BAD as u16; 128]; 32];
    let mut prev = 0;
    while prev < 32 {
        let mut i = 0;
        while i < KINDS.len() {
            let class = settle(prev as u8, &KINDS[i]);
            let mut step = class as u16;
            if (ALLOW[prev][0] >> class) & 1 != 0 {
                step |= TIGHT;
            }
            if (ALLOW[prev][1] >> class) & 1 != 0 {
                step |= SPACED;
            }
            if class == BAD {
                step |= REFUSED;
            }
            if class == DOT && (m(&[RP, RB]) >> prev) & 1 != 0 {
                step |= CHAIN;
            }
            let at = match &KINDS[i] {
                T::Keyword(k) => KEYWORDS + *k as usize,
                kind => kind_tag(kind) as usize,
            };
            t[prev][at] = step;
            i += 1;
        }
        prev += 1;
    }
    t
};

/// The comments in the heads of the constructs around the current token. The printer breaks a
/// head a comment stands in, and what the head opens then prints further in, by an indent or
/// by two. They are counted over an item of a list, past which no such indent lasts.
#[derive(Clone, Copy, Default)]
pub(super) struct Heads {
    /// Those of the items around this one.
    outer: u32,
    /// The parser's comments ahead of this item, and in the lists closed in it.
    before: u32,
    /// How many of this item's stood ahead of a list closed in it, at the fewest, or
    /// `u32::MAX` where none was.
    closed: u32,
    /// Where this item starts, in the parser's own source.
    start: u32,
}

/// The marks. Every position is in the parser's own source, before `base_offset`.
#[derive(Clone, Copy, Default)]
pub(super) struct Marks {
    /// A statement starting before this holds something that may not print as written.
    odd: u32,
    /// `odd` before the current token's own verdict, for [`Parser::rejudge`].
    odd_prev: u32,
    /// The last `.` after a call's or an index's close.
    chain_dot: u32,
    /// The columns of indent the templates around the current token may add: the printer
    /// lays a `${…}` out from its template's own indent, which no nesting count bounds.
    template_indent: u32,
    /// The indents the printer may add here that the depth count doesn't hold, less the
    /// levels it holds that print none ([`Parser::indented`]).
    indents: i32,
    heads: Heads,
    /// Whether `heads` may be behind the parser's comments.
    commented: bool,
    /// Past the start of the last statement proven, or `0`.
    proven: u32,
    class: u8,
}

impl<'a, const V: bool> Parser<'a, V> {
    /// Judge the gap ahead of the current token, and the token itself.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn mark_token(&mut self) {
        if !V {
            return;
        }
        let bytes = self.source.as_bytes();
        let start = self.current.start;
        let gap = (start as usize).wrapping_sub(self.prev_end);
        // no gap, one space, or neither: a bit of the step's verdict
        let between = bytes.get(self.prev_end).copied().unwrap_or(0);
        let gap_bit = if gap == 0 {
            TIGHT
        } else if gap == 1 && between == b' ' {
            SPACED
        } else {
            0
        };
        let opens = bytes.get(start as usize).copied().unwrap_or(0);
        // past a line break nothing before it is read: a statement the break ends is over,
        // and one that goes on is no longer one line
        let row = if self.had_line_terminator {
            SEMI
        } else {
            self.marks.class
        };
        let step = STEP[usize::from(row & 31)][usize::from(raw_index(&self.current.kind) & 127)];
        let class = (step & 31) as u8;
        let mut bad = step & REFUSED != 0 || opens == b'"' || self.current_decoded.is_some();
        if class == NUM {
            bad |= !bytes[start as usize..self.current.end as usize]
                .iter()
                .all(u8::is_ascii_digit);
        }
        let odd = self.marks.odd;
        let ok = step & gap_bit != 0;
        let here = if bad {
            start + 1
        } else if ok {
            0
        } else {
            start
        };
        // a chain of three calls may break whatever its width
        let dot = step & CHAIN != 0;
        let chain = if dot { self.marks.chain_dot } else { 0 };
        self.marks.odd_prev = odd;
        self.marks.class = class;
        self.marks.chain_dot = if dot { start } else { self.marks.chain_dot };
        self.marks.odd = odd.max(here).max(chain);
    }

    /// The statement being parsed is not its own print.
    #[inline]
    pub(super) fn mark_odd(&mut self) {
        if !V {
            return;
        }
        let at = self.prev_end as u32;
        self.marks.odd = self.marks.odd.max(at);
        self.marks.odd_prev = self.marks.odd_prev.max(at);
    }

    /// The current token opens a statement with nothing but a `)` ahead of it, so an operator
    /// was judged as one between operands, and a name such as `as` as an operator.
    #[inline]
    pub(super) fn mark_do_while_end(&mut self) {
        if !V {
            return;
        }
        if matches!(self.marks.class, BIN | POST | OPW) {
            self.pending_odd();
        }
    }

    /// [`Parser::mark_odd`], for the current token.
    #[inline]
    pub(super) fn pending_odd(&mut self) {
        if !V {
            return;
        }
        let at = self.current.start + 1;
        self.marks.odd = self.marks.odd.max(at);
        self.marks.odd_prev = self.marks.odd_prev.max(at);
    }

    /// The grammar knows what the current token is, which its neighbours don't say: judge it
    /// again, `gap` bytes due ahead of it, and read what follows as after `class`.
    #[inline]
    fn rejudge(&mut self, gap: usize, class: u8) {
        if !V {
            return;
        }
        let start = self.current.start as usize;
        let ok = start == self.prev_end + gap
            && (gap == 0 || self.source.as_bytes()[self.prev_end] == b' ');
        if ok {
            self.marks.odd = self.marks.odd_prev;
        } else {
            self.marks.odd = start as u32 + 1;
            self.marks.odd_prev = self.marks.odd;
        }
        self.marks.class = class;
    }

    /// The current token is an infix operator (a `?` and a `:` too).
    #[inline]
    pub(super) fn mark_infix(&mut self) {
        self.rejudge(1, BIN);
    }

    /// The current token is past an object literal's string key, the `:` of most. Quotes the key
    /// can't do without are the printer's too.
    #[inline]
    pub(super) fn mark_string_key(&mut self, start: usize) {
        if !V || !self.check(&T::Colon) {
            return;
        }
        let name = |b: &u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$');
        let key = &self.source.as_bytes()[start + 1..self.prev_end - 1];
        if key.iter().any(|b| b.is_ascii() && !name(b)) {
            self.rejudge(0, COLON);
        }
    }

    /// The current token starts the value of an object literal's property. A `{` there is an
    /// object's, which keeps its line.
    #[inline]
    pub(super) fn mark_object_value(&mut self) {
        if V && self.check(&T::BraceOpen) {
            self.rejudge(1, LC);
        }
    }

    #[inline]
    pub(super) fn mark_type_args_open(&mut self) {
        if !V {
            return;
        }
        if self.prev_end > 0 && matches!(self.source.as_bytes()[self.prev_end - 1], b')' | b']') {
            self.mark_odd();
        }
        self.rejudge(0, LP);
    }

    #[inline]
    pub(super) fn mark_type_args_close(&mut self) {
        if !V {
            return;
        }
        let start = self.current.start as usize;
        if self.source.as_bytes()[start - 1] == b',' {
            self.mark_odd();
        } else {
            self.rejudge(0, TC);
        }
    }

    /// The `}` of a template's `${…}`, about to be read again as the template's next part.
    #[inline]
    pub(super) fn mark_template_brace(&mut self) {
        self.rejudge(0, BAD);
    }

    /// The template part just read in place of that `}`.
    #[inline]
    pub(super) fn mark_template_part(&mut self) {
        if !V {
            return;
        }
        self.marks.odd_prev = self.marks.odd;
        self.marks.class = class_of(&self.current.kind);
    }

    /// The indent the templates around a template give what it holds: the `outer` of
    /// [`Parser::mark_template_text`] and [`Parser::mark_template_end`].
    #[inline]
    pub(super) fn template_indent(&self) -> u32 {
        self.marks.template_indent
    }

    /// The template part `quasi` stands ahead of a `${…}`. The indent of its last line is the
    /// `${…}`'s, and every later one's until another part breaks a line.
    #[inline]
    pub(super) fn mark_template_text(&mut self, quasi: Span, outer: u32) {
        if !V {
            return;
        }
        let base = self.base_offset;
        let text = &self.source.as_bytes()[quasi.start as usize - base..quasi.end as usize - base];
        if let Some(line) = text.iter().rposition(|b| *b == b'\n') {
            let blank = text[line + 1..]
                .iter()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            // a tab is two columns, and an odd count rounds up to a whole level
            self.marks.template_indent = outer + 2 * blank as u32 + 1;
        }
    }

    #[inline]
    pub(super) fn mark_template_end(&mut self, outer: u32) {
        if V {
            self.marks.template_indent = outer;
        }
    }

    /// The type behind a predicate's `is` is the current token. `is` was judged as a name, which
    /// a call, an index or a binary operator may follow.
    #[inline]
    pub(super) fn mark_predicate_type(&mut self) {
        if V && !matches!(
            self.current.kind,
            T::Identifier | T::Keyword(_) | T::String | T::BraceOpen
        ) {
            self.pending_odd();
        }
    }

    /// The current token is a type's name. A reserved word, which the grammar takes there, was
    /// judged as the operator it is elsewhere.
    #[inline]
    pub(super) fn mark_type_name(&mut self) {
        if V && self.marks.class != WORD {
            self.pending_odd();
        }
    }

    /// A finished statement of a list: record whether it prints as written at any indent its
    /// nesting allows. A refusal is recorded too, over what an abandoned reading left here.
    #[inline]
    pub(super) fn note_verbatim(&mut self, statement: &Statement) {
        if V {
            if !matches!(statement.kind, StatementKind::EmptyStatement(_)) {
                tsv_lang::verbatim_probe::note_indent(statement.span.start, self.indent_bound());
            }
            let proven = self.is_own_print(statement);
            self.stores.mark_verbatim(statement.span.start, proven);
            if proven {
                self.marks.proven = statement.span.start - self.base_offset as u32 + 1;
            }
        }
    }

    /// A finished `key: value`, the current token past it, `own_line` where it starts its line:
    /// [`Parser::note_verbatim`] for a property. One that shares a line is left to the statement.
    pub(super) fn note_verbatim_property(&mut self, property: Span, own_line: bool) {
        // the property's level is the indent of a value past its key's line, none of its own
        self.add_indents(-1);
        let indent = self.indent_bound();
        self.add_indents(1);
        tsv_lang::verbatim_probe::note_indent(property.start, indent);
        let proven = own_line
            && self.is_own_line_print(property, 1, indent)
            && !self.block_comment_around(property);
        self.stores.mark_verbatim(property.start, proven);
        if proven {
            self.marks.proven = property.start - self.base_offset as u32 + 1;
        }
    }

    /// The property is its object's last, the current token the `}`. A comment between the two
    /// moves up to the property's line.
    #[inline]
    pub(super) fn note_last_property(&mut self, start: usize, end: usize) {
        if V && let Some(last) = self.comments().last()
            && last.span.start as usize >= end
        {
            self.stores.mark_verbatim(start as u32, false);
        }
    }

    /// Whether a block comment may print on the line of a property, whose `,` may stand ahead of
    /// it.
    fn block_comment_around(&self, property: Span) -> bool {
        let bytes = self.source.as_bytes();
        let start = property.start as usize - self.base_offset;
        let end = property.end as usize - self.base_offset;
        let past = end
            + bytes[end..]
                .iter()
                .take_while(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                .count();
        let past_comma = past + usize::from(bytes.get(past) == Some(&b','));
        self.block_comment_past(past_comma)
            || self.odd_gap_past(past_comma)
            || self.block_comment_ahead_of_property(start)
    }

    /// Whether what follows `end`, on its line or a later one, is a space other than the plain
    /// two: the printer reads a comment behind one as no line's own, and may print it on the line
    /// ahead.
    fn odd_gap_past(&self, end: usize) -> bool {
        self.source[end..]
            .chars()
            .find(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
            .is_some_and(|c| c.is_whitespace() || c == '\u{feff}')
    }

    /// Whether the line at `span`, `tail` columns printed past it, holds nothing that prints
    /// otherwise and fits `indent` columns in.
    #[inline]
    fn is_own_line_print(&self, Span { start, end }: Span, tail: u32, indent: u32) -> bool {
        let local = start - self.base_offset as u32;
        // the token past it has been judged already, which is no part of it
        if self.marks.odd_prev > local || end <= start {
            return false;
        }
        let limit = tsv_lang::PRINT_WIDTH as u32;
        let width = end - start + tail;
        if width + indent > limit {
            return false;
        }
        // a tab, which only a string or a template holds here, is one byte and two columns
        let line =
            &self.source.as_bytes()[local as usize..(end - self.base_offset as u32) as usize];
        2 * width + indent <= limit || !line.contains(&b'\t')
    }

    /// The most columns a statement here is printed in: an indent for each level of the depth
    /// count, [`Marks::indents`] setting that right, and the templates' own.
    /// `tsv_debug verbatim_audit` holds every statement it prints to this.
    #[inline]
    fn indent_bound(&self) -> u32 {
        let levels = (self.depth.nesting() + self.grouping_depth + 2 * self.marks.heads.outer)
            as i32
            + self.marks.indents;
        2 * levels.max(0).cast_unsigned() + self.marks.template_indent
    }

    /// Run `f`, which the printer may indent `levels` further than the depth count says, or
    /// where that is negative always indents that much less.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn indented<T>(&mut self, levels: i32, f: impl FnOnce(&mut Self) -> T) -> T {
        self.add_indents(levels);
        let result = f(self);
        self.add_indents(-levels);
        result
    }

    /// The parser's comments before `end`, in its own source.
    fn comments_before(&self, end: usize) -> u32 {
        let comments = self.comments();
        let end = (end + self.base_offset) as u32;
        let past = comments.iter().rev().take_while(|c| c.span.start >= end);
        (comments.len() - past.count()) as u32
    }

    /// The parser took a comment.
    #[inline]
    pub(super) fn mark_comment(&mut self) {
        if V {
            self.marks.commented = true;
        }
    }

    /// The last token opened a list whose items are [`Parser::open_item`]'s. What
    /// [`Parser::close_items`] takes.
    #[inline]
    pub(super) fn open_items(&mut self) -> Heads {
        let around = self.marks.heads;
        if V {
            self.marks.heads.closed = u32::MAX;
            if self.marks.commented {
                let before = self.comments_before(self.prev_end).max(around.before);
                self.marks.heads.outer += before - around.before;
                self.marks.heads.before = before;
            }
        }
        around
    }

    /// The current token is past the last item of the list [`Parser::open_items`] opened.
    #[inline]
    pub(super) fn close_items(&mut self, around: Heads) {
        if V {
            let own = self.marks.heads.outer - around.outer;
            if self.marks.commented {
                self.close_item();
            }
            self.marks.commented |= own > 0;
            self.marks.heads = Heads {
                // all but the item's own ahead of the list
                before: self.marks.heads.before - own,
                closed: around.closed.min(own),
                ..around
            };
        }
    }

    /// The current token starts an item of a list, and ends the one before it.
    #[inline]
    pub(super) fn open_item(&mut self) {
        if V {
            if self.marks.commented {
                self.close_item();
            }
            self.marks.heads.start = self.current.start;
            self.marks.heads.closed = u32::MAX;
        }
    }

    /// The last token ended an item. A comment past a list in it may break the head the list
    /// stands in, which its statements were not proven for. The ones past the item are none of
    /// its, nor any of the next one's.
    #[cold]
    #[inline(never)]
    fn close_item(&mut self) {
        let Heads {
            start,
            before,
            closed,
            ..
        } = self.marks.heads;
        // the last list may have ended past comments that are past this item: a `case`'s, which
        // no token closes
        if self.comments_before(self.prev_end).saturating_sub(before) > closed {
            self.refuse_since(start as usize + self.base_offset);
        }
        let before = self
            .comments_before(self.current.start as usize)
            .max(before);
        self.marks.heads.before = before;
        // one read ahead of the current token is the next item's
        self.marks.commented = before < self.comments().len() as u32;
    }

    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn add_indents(&mut self, levels: i32) {
        if V {
            self.marks.indents += levels;
        }
    }

    /// What began at `start` may print an indent deeper than it was read at, which only what
    /// came after it says: the statements proven inside it are proven no more.
    #[inline]
    pub(super) fn refuse_since(&mut self, start: usize) {
        if !V {
            return;
        }
        let end = self.base_offset + self.prev_end;
        tsv_lang::verbatim_probe::forget_indents(start as u32, end as u32);
        if self.marks.proven as usize > start - self.base_offset {
            self.stores.clear_verbatim(start, end);
            // none is left from `start` on, which an operator chain asks at each operator
            self.marks.proven = (start - self.base_offset) as u32;
        }
    }

    #[inline]
    fn is_own_print(&self, statement: &Statement) -> bool {
        if !self.is_own_line_print(statement.span, 0, self.indent_bound()) {
            return false;
        }
        let bytes = self.source.as_bytes();
        let local = statement.span.start as usize - self.base_offset;
        let local_end = statement.span.end as usize - self.base_offset;
        if bytes[local_end - 1] != b';' || bytes[local] == b'\'' {
            return false;
        }
        // a block comment on the statement's line, ahead of it (its own to print) or after it
        // (part of what has to fit), where a stray `;` may stand between the two
        if self.check(&T::Semicolon) || self.block_comment_beside(local, local_end) {
            return false;
        }
        match &statement.kind {
            StatementKind::ExpressionStatement(s)
                if matches!(
                    self.expr(s.expression).kind,
                    ExpressionKind::TSAsExpression(_) | ExpressionKind::TSSatisfiesExpression(_)
                ) =>
            {
                return false;
            }
            StatementKind::VariableDeclaration(_)
            | StatementKind::ExpressionStatement(_)
            | StatementKind::ReturnStatement(_)
            | StatementKind::ThrowStatement(_)
            | StatementKind::BreakStatement(_)
            | StatementKind::ContinueStatement(_)
            | StatementKind::ImportDeclaration(_)
            | StatementKind::ExportNamedDeclaration(_)
            | StatementKind::ExportAllDeclaration(_)
            | StatementKind::ExportDefaultDeclaration(_)
            | StatementKind::TSTypeAliasDeclaration(_) => {}
            _ => return false,
        }
        true
    }

    /// Whether a block comment may print on the line of `[start, end)`.
    #[inline]
    fn block_comment_beside(&self, start: usize, end: usize) -> bool {
        self.block_comment_past(end) || self.block_comment_ahead(start)
    }

    /// Whether a block comment may follow `end` on its line. A space or a line's end outside
    /// ASCII is taken for one: which of them part a comment from a statement is the printer's to
    /// say.
    #[inline]
    fn block_comment_past(&self, end: usize) -> bool {
        let bytes = &self.source.as_bytes()[end..];
        bytes
            .iter()
            .position(|b| !matches!(b, b' ' | b'\t' | 0x0B | 0x0C))
            .is_some_and(|i| !bytes[i].is_ascii() || bytes[i..].starts_with(b"/*"))
    }

    /// [`Parser::block_comment_past`], for one that a statement at `start` follows.
    #[inline]
    fn block_comment_ahead(&self, start: usize) -> bool {
        let bytes = self.source.as_bytes();
        // a comment ahead of a `;` may print behind it, on whichever line comes next
        let (mut same_line, mut past_semicolon) = (true, false);
        for (i, b) in bytes[..start].iter().enumerate().rev() {
            match b {
                b' ' | b'\t' => {}
                b'\n' => same_line = false,
                // the printer reads no line break past a comment that one of these follows
                b';' | 0x0B | 0x0C => past_semicolon = true,
                b'/' => return (same_line || past_semicolon) && i > 0 && bytes[i - 1] == b'*',
                b if b.is_ascii() => return false,
                _ => {
                    return self.source[..=i]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_whitespace() || c == '\u{feff}');
                }
            }
        }
        false
    }

    /// [`Parser::block_comment_ahead`], for a property: one ahead of the last property's `,`, or
    /// of a `)` that is not printed, prints behind it. One on a line above is the property's own
    /// and keeps to that line, if it has the line to itself.
    #[inline]
    fn block_comment_ahead_of_property(&self, start: usize) -> bool {
        let bytes = self.source.as_bytes();
        let (mut same_line, mut moves) = (true, false);
        for (i, b) in bytes[..start].iter().enumerate().rev() {
            match b {
                b' ' | b'\t' => {}
                b'\n' => same_line = false,
                b',' | b')' | 0x0B | 0x0C => moves = true,
                b'/' if i > 0 && bytes[i - 1] == b'*' => {
                    return same_line || moves || !self.comment_has_its_line(i + 1);
                }
                b => return !b.is_ascii(),
            }
        }
        false
    }

    /// Whether nothing stands ahead of the comment that ends at `end` on its line.
    fn comment_has_its_line(&self, end: usize) -> bool {
        let at = (end + self.base_offset) as u32;
        let own = self.comments().iter().rev().find(|c| c.span.end <= at);
        own.is_some_and(|c| {
            c.span.end == at
                && self.source[..c.span.start as usize - self.base_offset]
                    .trim_end_matches([' ', '\t'])
                    .ends_with('\n')
        })
    }
}

/// A dense index of the token kinds, every keyword one.
const fn kind_tag(kind: &T) -> u8 {
    match kind {
        T::Number => 0,
        T::String => 1,
        T::Identifier => 2,
        T::Keyword(_) => 3,
        T::Equals => 4,
        T::Colon => 5,
        T::Semicolon => 6,
        T::Comma => 7,
        T::BraceOpen => 8,
        T::BraceClose => 9,
        T::BracketOpen => 10,
        T::BracketClose => 11,
        T::ParenOpen => 12,
        T::ParenClose => 13,
        T::Arrow => 14,
        T::Dot => 15,
        T::DotDotDot => 16,
        T::Minus => 17,
        T::MinusMinus => 18,
        T::Plus => 19,
        T::PlusPlus => 20,
        T::Star => 21,
        T::StarStar => 22,
        T::Slash => 23,
        T::Percent => 24,
        T::Caret => 25,
        T::Tilde => 26,
        T::LeftShift => 27,
        T::RightShift => 28,
        T::UnsignedRightShift => 29,
        T::LessThan => 30,
        T::GreaterThan => 31,
        T::LessThanEquals => 32,
        T::GreaterThanEquals => 33,
        T::EqualsEquals => 34,
        T::EqualsEqualsEquals => 35,
        T::BangEquals => 36,
        T::BangEqualsEquals => 37,
        T::Ampersand => 38,
        T::AmpersandAmpersand => 39,
        T::Pipe => 40,
        T::PipePipe => 41,
        T::QuestionQuestion => 42,
        T::QuestionDot => 43,
        T::Bang => 44,
        T::Question => 45,
        T::PlusEquals => 46,
        T::MinusEquals => 47,
        T::StarEquals => 48,
        T::SlashEquals => 49,
        T::PercentEquals => 50,
        T::StarStarEquals => 51,
        T::LeftShiftEquals => 52,
        T::RightShiftEquals => 53,
        T::UnsignedRightShiftEquals => 54,
        T::AmpersandEquals => 55,
        T::PipeEquals => 56,
        T::CaretEquals => 57,
        T::AmpersandAmpersandEquals => 58,
        T::PipePipeEquals => 59,
        T::QuestionQuestionEquals => 60,
        T::LineComment => 61,
        T::BlockComment => 62,
        T::NoSubstitutionTemplate => 63,
        T::TemplateHead => 64,
        T::TemplateMiddle => 65,
        T::TemplateTail => 66,
        T::RegexLiteral => 67,
        T::At => 68,
        T::Hash => 69,
        T::Eof => 70,
    }
}

const KINDS: [T; 123] = [
    T::Number,
    T::String,
    T::Identifier,
    T::Equals,
    T::Colon,
    T::Semicolon,
    T::Comma,
    T::BraceOpen,
    T::BraceClose,
    T::BracketOpen,
    T::BracketClose,
    T::ParenOpen,
    T::ParenClose,
    T::Arrow,
    T::Dot,
    T::DotDotDot,
    T::Minus,
    T::MinusMinus,
    T::Plus,
    T::PlusPlus,
    T::Star,
    T::StarStar,
    T::Slash,
    T::Percent,
    T::Caret,
    T::Tilde,
    T::LeftShift,
    T::RightShift,
    T::UnsignedRightShift,
    T::LessThan,
    T::GreaterThan,
    T::LessThanEquals,
    T::GreaterThanEquals,
    T::EqualsEquals,
    T::EqualsEqualsEquals,
    T::BangEquals,
    T::BangEqualsEquals,
    T::Ampersand,
    T::AmpersandAmpersand,
    T::Pipe,
    T::PipePipe,
    T::QuestionQuestion,
    T::QuestionDot,
    T::Bang,
    T::Question,
    T::PlusEquals,
    T::MinusEquals,
    T::StarEquals,
    T::SlashEquals,
    T::PercentEquals,
    T::StarStarEquals,
    T::LeftShiftEquals,
    T::RightShiftEquals,
    T::UnsignedRightShiftEquals,
    T::AmpersandEquals,
    T::PipeEquals,
    T::CaretEquals,
    T::AmpersandAmpersandEquals,
    T::PipePipeEquals,
    T::QuestionQuestionEquals,
    T::LineComment,
    T::BlockComment,
    T::NoSubstitutionTemplate,
    T::TemplateHead,
    T::TemplateMiddle,
    T::TemplateTail,
    T::RegexLiteral,
    T::At,
    T::Hash,
    T::Eof,
    T::Keyword(K::Const),
    T::Keyword(K::Let),
    T::Keyword(K::Var),
    T::Keyword(K::True),
    T::Keyword(K::False),
    T::Keyword(K::Null),
    T::Keyword(K::Undefined),
    T::Keyword(K::Number),
    T::Keyword(K::String),
    T::Keyword(K::Boolean),
    T::Keyword(K::Any),
    T::Keyword(K::Void),
    T::Keyword(K::Never),
    T::Keyword(K::Unknown),
    T::Keyword(K::Object),
    T::Keyword(K::Symbol),
    T::Keyword(K::Bigint),
    T::Keyword(K::New),
    T::Keyword(K::Instanceof),
    T::Keyword(K::In),
    T::Keyword(K::Return),
    T::Keyword(K::If),
    T::Keyword(K::Else),
    T::Keyword(K::For),
    T::Keyword(K::While),
    T::Keyword(K::Do),
    T::Keyword(K::Switch),
    T::Keyword(K::Case),
    T::Keyword(K::Default),
    T::Keyword(K::Break),
    T::Keyword(K::Continue),
    T::Keyword(K::Try),
    T::Keyword(K::Catch),
    T::Keyword(K::Finally),
    T::Keyword(K::Throw),
    T::Keyword(K::Function),
    T::Keyword(K::Class),
    T::Keyword(K::Enum),
    T::Keyword(K::Typeof),
    T::Keyword(K::Delete),
    T::Keyword(K::Async),
    T::Keyword(K::Await),
    T::Keyword(K::This),
    T::Keyword(K::Super),
    T::Keyword(K::Extends),
    T::Keyword(K::Export),
    T::Keyword(K::Import),
    T::Keyword(K::From),
    T::Keyword(K::As),
    T::Keyword(K::Satisfies),
    T::Keyword(K::Yield),
    T::Keyword(K::Debugger),
    T::Keyword(K::With),
];
