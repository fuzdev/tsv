//! The grammar's answers to the raw scans — whether a `}` ends an operand (read as acorn
//! reads it for a Svelte island's extent, `crate::__private::ACORN_ISLAND_GRAMMAR`, or as
//! this crate's parser does), whether a `>` closes a type-argument list, and whether a `)`
//! or an `of` precedes an operand (a statement header's `)`, a `for` header's `of`) — all
//! given by one forward walk of the region a scan reads ([`Walk`]), kept in the scan's
//! `ScanWalk` and advanced by each ask.

use super::expression_lookahead::{is_arrow_close, is_greater_equal_op, is_less_equal_op};
use super::expression_type_args::type_arg_head_commits;
use super::scan::{
    TemplateHints, identifier_starts_at, skip_identifier, skip_numeric_literal, skip_whitespace,
    skip_whitespace_and_comments,
};
use tsv_lang::FxHashMap;
use tsv_lang::source_scan::{
    OperandAnchor, OperandGrammar, ScanStart, ScanWalk, TriviaProfile, skip_regex_literal,
    skip_trivia,
};

/// Whether the `}` at `rbrace` closes a braced operand — an object literal, or a function or
/// class expression's body that acorn reads as an expression's — so a `/` after it divides.
/// `tsv_lang`'s `ClosesBracedOperand`, for the scan that finds where a Svelte island ends.
///
/// The reading is acorn's, because acorn parses the island and so decides where it ends.
/// Its tokenizer settles a `/` by a stack of token contexts (`tokencontext.js`), and after a
/// `}` by the context that brace pushed; its parser corrects the tokenizer in places. This
/// walks `lower_bound..=rbrace` token by token keeping the part of that state an EXPRESSION
/// reaches ([`TokenContexts`]):
///
/// - A `{` opens an object literal or a block by the tokenizer's `braceIsBlock`, which reads
///   the token before it: a block after a `)` or a `=>` (a body), and after a few tokens
///   where an expression has an object literal — at the region's start, after a
///   conditional's `:`, after a class heritage's `extends`, after a `for` header's `;` or
///   `of⏎`. The parser, which knows it is reading an object literal, overrides the
///   tokenizer at each, and the walk models the first three. An object literal's `}` ends
///   an operand. A TypeScript type literal's `{` gets no override, so the tokenizer's
///   reading stands for it, block or not.
/// - A `function` or `class` keyword opens a function context, an expression's or a
///   statement's by the token before it, and its body's `}` ends an operand when the
///   context is an expression's. That is the tokenizer's heuristic, not the grammar: it
///   takes the keyword for a statement's at the first token of an island, after a name
///   (`yield`, `await`, a decorator's) and after a `:` at the island's top level (a `[`
///   pushes no context, so an array's elements read as the top level does) — and then reads
///   the `/` after the body as a regex, where the grammar has a division
///   (`{c ? x : function () {} / 2}` does not parse in Svelte). The walk reproduces it. The
///   parser's one correction here is for an `async function` it reads as an expression,
///   whose context it rewrites after the token that follows the keyword — unless that token
///   is the `(`, whose own context takes the rewrite instead. So a named or generator one
///   divides (`{async function f() {} / 2}`) and an anonymous one does not.
///
/// The parser's last correction is the one a tokenizer walk cannot model: where the grammar
/// is at the start of a STATEMENT, acorn re-reads a `/` the tokenizer called a division as
/// a regex, so a brace its tokenizer took for an expression's is still followed by one
/// (`a⏎{}⏎/re/.test(s)`, a block after a statement that ended without its `;`; `enum E {…}`
/// and a function declaration with a return type, in TypeScript). Statements begin only
/// inside a block, so a `{`, `function` or `class` directly inside one — a function, arrow
/// or class body, or any brace nested in one with no `(…)` or `${…}` between — answers
/// `false`: a block's answer, and the reading the bytes alone give
/// ([`Frame::statement_level`]). An expression inside such a block therefore still reads a
/// regex after its object literal (`{() => { x = {} / 2 }}` is rejected on one line where
/// Svelte accepts it); a `(…)` or `${…}` there holds expressions only and is answered in
/// full.
///
/// A postfix `!` after the `}` on its line (TypeScript's non-null) leaves the question the
/// brace's: the scan steps over the run to the `}` ([`OperandAnchor`]) and asks about it.
/// Before such a run a function or class body ends an operand whatever acorn's tokenizer
/// took its keyword for — acorn-typescript reads the `!` as ending one — so
/// `{function () {}! / 2}` divides.
///
/// Every other `/` the walk meets is read by the scanners' own rule ([`OperandAnchor`], with
/// this crate's type-argument and statement-header answers), and one after an earlier `}` by
/// that brace's context, as it was answered for. So the walk's tokens are the ones the scan
/// asking it read, a template literal's interpolations included: it tokenizes them in line,
/// as regions of their own ([`ScanStart::Interpolation`]), rather than asking about each. A
/// walk that does not reach `rbrace` as a token of its own — the `}` inside a literal it
/// read differently — or a `}` whose `{` lies before `lower_bound` answers `false`.
///
/// A scan asks in source order, and `resume` is where the walk it began is kept between
/// its asks ([`Walk`]): each picks up where the last stopped, so a region is walked once
/// however many `}` + `/` pairs it holds.
///
/// Asked only for a `/` after a `}`, which real code almost never writes, so the walk's cost
/// is paid there alone.
///
/// `LISTS` is whether the text has type arguments, as TypeScript's does and JavaScript's
/// doesn't ([`Walk::lists`]). It is a parameter of each answer this file gives the scans, so
/// the language comes with the grammar a scan holds.
// TODO: a template literal's interpolation is a region of its own to the scan, and is
// tokenized again in line by each region around it, so nesting costs its depth.
// `parse_expression_to_brace` reads most islands without this walk, which answers for the
// islands it refuses, for the block heads that still scan, and for the lookaheads. Letting
// the parse settle those islands and heads too would retire the walk from the island scan.
// TODO: tracked differences from Svelte.
// - Rejected where Svelte accepts, when the misread regex closes on its line: a braced
//   operand at statement level inside a nested body (`{() => { x = {} / 2 }}`,
//   `{(function* () { yield {} / 2; })}`, a class field's initializer); an object literal
//   the parser overrides at a position the walk does not model — a `for` header's `;`
//   (`for (;{} / 2;) {}`) or `of⏎{`, a heritage's past its first token
//   (`class extends a[{}] {}`); a function whose return type is a type predicate over a
//   type literal (`x + function (): a is {} {} / 2`, `asserts a is {}`), which
//   acorn-typescript divides after — and with them a line that holds any such misread `/`
//   beside a braced operand the walk divides after, whose two misread regexes no longer
//   pair up (`` `${{} / x}${() => { y = {} / f }}` ``).
// - Accepted where Svelte rejects: a function or class body the tokenizer reads as a
//   statement's, when the regex it reads after the body ends inside the island or never
//   closes on its line (`{function () {} / 2 / 3}`) — the scan only settles where the island
//   ends, and the parse that follows reads the grammar's division; and acorn-typescript's
//   own misread of an empty object type (`x as {} / 2`, `function (a: {}) {} / 2`), which
//   this walk does not model.
pub(crate) fn closes_braced_operand<const LISTS: bool>(
    bytes: &[u8],
    rbrace: usize,
    lower_bound: usize,
    start: ScanStart,
    resume: &mut ScanWalk,
) -> Option<bool> {
    match with_walk::<TokenContexts, _>(resume, lower_bound, start, LISTS, |walk, scan| {
        walk.brace(bytes, rbrace, scan)
    }) {
        // acorn's tokenizer always answers: a `}` the walk does not meet ends no operand.
        Reached::Brace(ends_operand) => Some(ends_operand == Some(true)),
        Reached::Missed => Some(false),
        // This crate's answer to a `/` on the way could not be given.
        Reached::Stuck => None,
    }
}

/// What a walk found at a `}` ([`Walk::brace`]).
#[derive(Clone, Copy)]
enum Reached {
    /// The brace, as a token of its own, and whether it ends an operand — `None` when the
    /// reading cannot tell ([`Closed::ends_operand`]).
    Brace(Option<bool>),
    /// No such token: the walk stepped over the brace inside a literal or a comment, met
    /// a `/` after a brace the reading could not place, or left the region it read.
    Missed,
    /// A `/` on the way that the walk's own answers could not read.
    Stuck,
}

/// The walks a scan's `ScanWalk` keeps: this crate's grammar's, which answers every
/// question of [`crate::__private::OPERAND_GRAMMAR`], and acorn's, which answers the `}`
/// question of [`crate::__private::ACORN_ISLAND_GRAMMAR`]. Each is begun at the first ask
/// that needs it.
#[derive(Default)]
struct ScanWalkers {
    grammar: Option<Box<Walk<GrammarContexts>>>,
    acorn: Option<Box<Walk<TokenContexts>>>,
}

/// Run `ask` on the `R` walk `slot` keeps for the region beginning at `lower_bound` as
/// `start` says, whose text has type arguments where `lists` is set — begun now when there is
/// none, or the one kept is of another region.
fn with_walk<R: Reading, T>(
    slot: &mut ScanWalk,
    lower_bound: usize,
    start: ScanStart,
    lists: bool,
    ask: impl FnOnce(&mut Walk<R>, &ScanWalk) -> T,
) -> T {
    let mut walkers = slot.take::<ScanWalkers>().unwrap_or_default();
    let kept = R::kept(&mut walkers);
    let walk = match kept {
        Some(walk)
            if walk.lower_bound == lower_bound && walk.start == start && walk.lists == lists =>
        {
            walk
        }
        _ => kept.insert(Box::new(Walk::new(lower_bound, start, lists))),
    };
    let answer = ask(walk, slot);
    slot.put(walkers);
    answer
}

/// Whether the `>` at `gt` closes a type-argument list this crate's parser would read —
/// `tsv_lang`'s `ClosesTypeArguments` for the TypeScript grammar, so a raw byte scan that
/// meets `f<T> / 2` reads the division the parser will, instead of opening a regex at `/ 2`
/// and running past the expression's end.
///
/// It asks the parser's own LOOKAHEAD question from the other end. The parser tries a list
/// at a `<` that follows an operand (the subscript loop, `new C<T>`, a type reference) where
/// `type_arg_head_commits` admits one, so the scan's walk of its
/// region ([`Walk`]) records each `<` it reads and the `>` that closes it — matched as the
/// delimiters of a list are, a `(`, `[` or `{` holding its own — and answers for the one
/// whose `>` is `gt`. A `<` whose operand position the walk's own reading of the tokens
/// before it says is no operand's end opens no list; nor does one after a postfix `++` /
/// `--` — the update is no subscript base, so the parser reads a comparison there — or after
/// a statement header's `)` (`if (c) <T>x`), where the parser begins a statement.
///
/// Every `/` the walk passes is read by its own earlier answers — a `>` it closed a list
/// at divides, a header's `)` begins a statement and a `for` header's `of` its iterable —
/// so an answer reads nothing past `gt` but the list's follower and the extent of a literal
/// begun before it (which the asking scan reads the same way), and nothing outside the
/// scan's region: the record is the scan's own reading.
///
/// `None` when the walk could not read up to `gt`: a `/` after a `}` or a `)!` it could not
/// place.
// TODO: this answers for the lookahead alone, and the parser goes on to TRY the tail
// of a list that has a separator (`Parser::parse_type_arguments_or_rewind`). Behind a tail
// it abandons the two disagree: `fn(a < b, c + d >⏎/x/.test(e))` is a comparison with a
// regex to the parser, and a list closed ahead of a division to this scan (the line break
// is what makes the lookahead commit there). A raw scan that meets a delimiter inside
// that regex then ends early — a Svelte tag cut at the `}` of `>⏎/}/` — which the parse
// of the cut slice reports. A scan cannot run the type grammar; recording the `<` the
// parser abandoned, where the same scan runs after a parse, would let it agree.
pub(crate) fn closes_type_arguments(
    bytes: &[u8],
    gt: usize,
    lower_bound: usize,
    start: ScanStart,
    walk: &mut ScanWalk,
) -> Option<bool> {
    with_walk::<GrammarContexts, _>(walk, lower_bound, start, true, |walk, scan| {
        walk.type_arguments(bytes, gt, scan)
    })
}

/// Whether the token whose last byte is at `at` precedes an operand in this crate's parser:
/// a statement header's `)` — `if (c)`, `while (c)`, `for (…)`, `for await (…)`,
/// `with (o)` — after which a statement begins, or a `for` header's keyword `of`
/// (`for (x of`), after which its iterable begins. `tsv_lang`'s `PrecedesOperand` for the
/// TypeScript grammar: a scan that meets a `/` after a `)` or an `of`, or a `!` after a `)`
/// on its line, asks it, and reads `if (c) /re/`, `for (x of /re/)` and `if (c)!/re/` as the regex
/// the parser will, where `f() / 2`, `of / 2` and `f()! / 2` divide.
///
/// Read off the same walk as [`closes_type_arguments`] ([`StatementHeaders`]), from
/// `lower_bound` to `at`; `None` as there.
pub(crate) fn precedes_operand<const LISTS: bool>(
    bytes: &[u8],
    at: usize,
    lower_bound: usize,
    start: ScanStart,
    walk: &mut ScanWalk,
) -> Option<bool> {
    with_walk::<GrammarContexts, _>(walk, lower_bound, start, LISTS, |walk, scan| {
        walk.precedes_operand(bytes, at, scan)
    })
}

/// The answers a [`Walk`] has recorded about the `>`s, `)`s and `of`s it read — the ones
/// its own reading of each `/` after them goes by ([`OWN_GRAMMAR`]), and the scan's asks.
#[derive(Default)]
struct OwnAnswers {
    /// Each `<`…`>` pair whose `<` may open a list, in the order of their `>`s.
    pairs: Vec<Pair>,
    /// The last byte of each token an operand may follow — a statement header's `)`, a
    /// `for` header's `of` — in source order.
    before_operand: Vec<usize>,
}

/// A `<` and the `>` the walk matched it to, with whether the pair is a type-argument list.
struct Pair {
    lt: usize,
    gt: usize,
    grade: Grade,
}

/// What a [`Pair`] is known to be.
#[derive(Clone, Copy)]
enum Grade {
    /// Not graded yet: its `<` follows an operand, and its head is still to be read.
    Pending,
    /// A list (`Some(true)`), no list, or `None` where the walk could not tell whether its
    /// `<` follows an operand.
    Known(Option<bool>),
}

impl OwnAnswers {
    /// The pair whose `>` is at `gt`.
    fn pair(&mut self, gt: usize) -> Option<&mut Pair> {
        let at = self.pairs.binary_search_by_key(&gt, |pair| pair.gt).ok()?;
        self.pairs.get_mut(at)
    }

    /// Whether the `>` at `gt` closes a list, grading its pair now if it is pending — with
    /// the walk's `templates` lent to the head's skips ([`TemplateHints`]) when it has them.
    fn closes_type_arguments(
        &mut self,
        bytes: &[u8],
        gt: usize,
        templates: Option<&mut FxHashMap<usize, usize>>,
    ) -> Option<bool> {
        let pair = self.pair(gt)?;
        Some(pair.graded(bytes, templates)).flatten()
    }
}

impl Pair {
    fn graded(
        &mut self,
        bytes: &[u8],
        templates: Option<&mut FxHashMap<usize, usize>>,
    ) -> Option<bool> {
        if let Grade::Known(known) = self.grade {
            return known;
        }
        let head = skip_whitespace_and_comments(bytes, self.lt + 1);
        let commits = head < bytes.len() && {
            let _hints = templates.map(|templates| TemplateHints::lend(bytes, templates));
            type_arg_head_commits(bytes, head)
        };
        self.grade = Grade::Known(Some(commits));
        Some(commits)
    }
}

/// The grammar a [`Walk`] reads its own `/`s by: its recorded answers for a `>` and a `)`,
/// and no `}` — a `/` after a `}` being the walk's own to answer ([`Region::closed_before`]).
const OWN_GRAMMAR: OperandGrammar = OperandGrammar {
    closes_type_arguments: own_type_arguments,
    precedes_operand: own_precedes_operand,
    ..OperandGrammar::BYTES_ONLY
};

/// [`OWN_GRAMMAR`] with every `}` ending an operand: the probe that tells whether the
/// operand before a `/` ends on a `}` ([`Region::closed_before`]).
const BRACE_ENDS_OPERAND: OperandGrammar = OperandGrammar {
    closes_braced_operand: |_, _, _, _, _| Some(true),
    ..OWN_GRAMMAR
};

/// [`OWN_GRAMMAR`]'s `>` answer: the walk's record, which it graded before asking
/// ([`Walk::grade_last_gt`]).
fn own_type_arguments(
    bytes: &[u8],
    gt: usize,
    _lower_bound: usize,
    _start: ScanStart,
    walk: &mut ScanWalk,
) -> Option<bool> {
    let mut answers = walk.take::<OwnAnswers>()?;
    let closes = answers
        .pair(gt)
        .map_or(Some(false), |pair| pair.graded(bytes, None));
    walk.put(answers);
    closes
}

/// [`OWN_GRAMMAR`]'s `)` and `of` answer: the walk's record.
fn own_precedes_operand(
    _bytes: &[u8],
    at: usize,
    _lower_bound: usize,
    _start: ScanStart,
    walk: &mut ScanWalk,
) -> Option<bool> {
    let answers = walk.take::<OwnAnswers>()?;
    let precedes = answers.before_operand.binary_search(&at).is_ok();
    walk.put(answers);
    Some(precedes)
}

/// How a [`Walk`] reads its tokens: the state that settles what each `}` closed — acorn's
/// tokenizer's ([`TokenContexts`]) or this crate's grammar's ([`GrammarContexts`]).
trait Reading: Sized + 'static {
    fn new(start: ScanStart) -> Self;
    /// The walk of this reading a scan keeps ([`ScanWalkers`]).
    fn kept(walkers: &mut ScanWalkers) -> &mut Option<Box<Walk<Self>>>;
    /// A line terminator lies between the last token and the next.
    fn line_break(&mut self);
    /// Read a punctuator or a literal.
    fn token(&mut self, token: Token);
    /// Read a word: a keyword or a name.
    fn word(&mut self, word: &[u8]);
    /// Whether the innermost open context is a template literal's `${…}`.
    fn in_interpolation(&self) -> bool;
    /// A template literal's `${` was read.
    fn open_interpolation(&mut self);
    /// The innermost interpolation's own `}` was read.
    fn close_interpolation(&mut self);
    /// Whether the last token read is a `}`.
    fn after_brace(&self) -> bool;
    /// What the last `}` closed, while only `!`s follow it.
    fn closed(&mut self) -> Option<&mut Closed>;
}

/// Why a [`Walk`] stopped reading.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Halt {
    /// A `/` whose operand the walk's own answers could not place ([`Reached::Stuck`]).
    Stuck,
    /// A `/` after a brace the reading could not place.
    Unplaced,
    /// The end of the input, or the close of the interpolation the region is.
    End,
}

/// A forward walk of one scanned region, token by token, kept in the scan's `ScanWalk` and
/// advanced by each of its asks: it records what each `}`, `>` and `)` it reads closed, so
/// an ask answers from the record, and reads each `/` by its own earlier answers.
struct Walk<R> {
    lower_bound: usize,
    start: ScanStart,
    /// Whether the text has type arguments. Where it has none (JavaScript), no `<` opens a list
    /// and the walk records no pair, so every `>` answers as an operator.
    lists: bool,
    /// The next byte to read. Everything before it has been tokenized.
    at: usize,
    /// The region `at` is in: the walk's whole range, or the interpolation it is inside.
    region: Region,
    /// The regions around `region`, outermost first.
    outer: Vec<Region>,
    contexts: R,
    /// Why the walk stopped, and where — `None` while it reads on.
    halt: Option<(Halt, usize)>,
    /// Each `}` the walk read as a token of its own, in source order, and what it found
    /// there: [`Reached::Missed`] where it had lost the region by then
    /// ([`GrammarContexts::lost`]).
    braces: Vec<(usize, Reached)>,
    /// The walk's own answers, in the form its anchors ask them through ([`OWN_GRAMMAR`]).
    answers: Option<Box<OwnAnswers>>,
    /// Each template literal the walk read whole, by its backtick: where it ends.
    templates: FxHashMap<usize, usize>,
    /// The backticks of the template literals the walk is inside, innermost last.
    open_templates: Vec<usize>,
}

impl<R: Reading> Walk<R> {
    fn new(lower_bound: usize, start: ScanStart, lists: bool) -> Self {
        Self {
            lower_bound,
            start,
            lists,
            at: lower_bound,
            region: Region::new(lower_bound, start),
            outer: Vec::new(),
            contexts: R::new(start),
            halt: None,
            braces: Vec::new(),
            answers: Some(Box::default()),
            templates: FxHashMap::default(),
            open_templates: Vec::new(),
        }
    }

    /// Read on through every token that begins at or before `target`, stepping over each
    /// template literal the `scan` asking skipped where the scan's skip ended.
    fn advance(&mut self, bytes: &[u8], target: usize, scan: &ScanWalk) {
        while self.halt.is_none() && self.at <= target {
            let at = self.at;
            if let Err(halt) = self.step(bytes, scan) {
                self.halt = Some((halt, at));
            }
        }
    }

    /// Why the walk stopped before reading the token at `at`, if it did.
    fn halted_before(&self, at: usize) -> Option<Halt> {
        self.halt
            .filter(|&(_, from)| from <= at)
            .map(|(halt, _)| halt)
    }

    /// What the `}` at `rbrace` closed.
    fn brace(&mut self, bytes: &[u8], rbrace: usize, scan: &ScanWalk) -> Reached {
        self.advance(bytes, rbrace, scan);
        match self.braces.binary_search_by_key(&rbrace, |&(at, _)| at) {
            Ok(at) => self.braces[at].1,
            Err(_) if self.halted_before(rbrace) == Some(Halt::Stuck) => Reached::Stuck,
            Err(_) => Reached::Missed,
        }
    }

    /// Whether the `>` at `gt` closes a type-argument list ([`closes_type_arguments`]).
    fn type_arguments(&mut self, bytes: &[u8], gt: usize, scan: &ScanWalk) -> Option<bool> {
        self.advance(bytes, gt, scan);
        let templates = &mut self.templates;
        if let Some(answers) = self.answers.as_mut()
            && answers.pair(gt).is_some()
        {
            return answers.closes_type_arguments(bytes, gt, Some(templates));
        }
        self.unread_before(gt)
    }

    /// Whether the token ending at `at` precedes an operand ([`precedes_operand`]).
    fn precedes_operand(&mut self, bytes: &[u8], at: usize, scan: &ScanWalk) -> Option<bool> {
        self.advance(bytes, at, scan);
        if self
            .answers
            .as_ref()
            .is_some_and(|answers| answers.before_operand.binary_search(&at).is_ok())
        {
            return Some(true);
        }
        self.unread_before(at)
    }

    /// The answer for a delimiter at `at` the walk recorded nothing about: `None` when it
    /// stopped before it at a `/` it could not read, and otherwise no.
    fn unread_before(&self, at: usize) -> Option<bool> {
        match self.halted_before(at) {
            Some(Halt::Stuck | Halt::Unplaced) => None,
            _ => Some(false),
        }
    }

    /// Grade the pair of the `>` the region's last token was, if any — before an anchor
    /// that may land on it asks the walk's own grammar about it ([`own_type_arguments`]).
    fn grade_last_gt(&mut self, bytes: &[u8]) {
        if let Some(gt) = self.region.last_gt
            && let Some(answers) = self.answers.as_mut()
            && let Some(pair) = answers.pair(gt)
        {
            pair.graded(bytes, Some(&mut self.templates));
        }
    }

    /// Run `f` on the region's anchor with the walk's own answers in the `ScanWalk` it
    /// asks through ([`OWN_GRAMMAR`]).
    fn with_own<T>(&mut self, f: impl FnOnce(&mut Region, &mut R, &mut ScanWalk) -> T) -> T {
        let mut own = ScanWalk::default();
        own.put(self.answers.take().unwrap_or_default());
        let out = f(&mut self.region, &mut self.contexts, &mut own);
        self.answers = own.take::<OwnAnswers>();
        out
    }

    /// Whether the `/` (or `<`) at `i` stands where an operand has not just ended, by the
    /// walk's own reading of the tokens before it — `Err` where it cannot tell.
    fn reads_regex(&mut self, bytes: &[u8], i: usize) -> Result<bool, Halt> {
        self.grade_last_gt(bytes);
        self.with_own(|region, contexts, own| {
            match region.closed_before(bytes, i, contexts, own) {
                // A brace the reading cannot place leaves the walk unable to read on.
                Some(closed) => closed
                    .ends_operand()
                    .map(|ends| !ends)
                    .ok_or(Halt::Unplaced),
                None => region
                    .anchor
                    .starts_regex(
                        bytes,
                        i,
                        region.lower_bound,
                        region.grammar(OWN_GRAMMAR),
                        own,
                    )
                    .ok_or(Halt::Stuck),
            }
        })
    }

    /// Read the token at `at`, and move `at` past it.
    fn step(&mut self, bytes: &[u8], scan: &ScanWalk) -> Result<(), Halt> {
        let i = self.at;
        let past_whitespace = skip_whitespace(bytes, i);
        if past_whitespace > i {
            if holds_line_terminator(&bytes[i..past_whitespace]) {
                self.contexts.line_break();
            }
            self.at = past_whitespace;
            return Ok(());
        }
        let b = *bytes.get(i).ok_or(Halt::End)?;
        if b == b'`' {
            self.region.last_gt = None;
            if let Some(past) = scan.template_end(i) {
                // A template the scan skipped whole: an operand, which the walk steps over
                // as the scan did.
                self.templates.insert(i, past);
                self.region.anchor.skipped_operand(past);
                self.region.headers.skipped_operand();
                self.contexts.token(Token::Operand);
                self.at = past;
                return Ok(());
            }
            // Template text holds no token; the walk resumes at an interpolation or past
            // the closing backtick.
            self.open_templates.push(i);
            self.at = self.template_text(bytes, i + 1)?;
            return Ok(());
        }
        if let Some(past) = skip_trivia(bytes, i, bytes.len(), TriviaProfile::JS) {
            if b == b'/' {
                self.grade_last_gt(bytes);
            }
            self.with_own(|region, _, own| {
                region.anchor.skipped_trivia(
                    bytes,
                    i,
                    past,
                    region.lower_bound,
                    region.grammar(OWN_GRAMMAR),
                    own,
                );
            });
            if b == b'/' {
                // A comment: transparent, except that a line comment's terminator — or
                // one inside a block comment — is a line break between the tokens
                // around it.
                if bytes[i + 1] == b'/' || holds_line_terminator(&bytes[i..past]) {
                    self.contexts.line_break();
                }
            } else {
                // A string literal: an operand, like a template or a regex.
                self.region.headers.skipped_operand();
                self.region.last_gt = None;
                self.contexts.token(Token::Operand);
            }
            self.at = past;
            return Ok(());
        }
        if b == b'/' {
            let regex = self.region.headers.after_for_of() || self.reads_regex(bytes, i)?;
            self.region.last_gt = None;
            if regex && let Some(past) = skip_regex_literal(bytes, i, bytes.len()) {
                self.region.anchor.skipped_operand(past);
                self.region.headers.skipped_operand();
                self.contexts.token(Token::Operand);
                self.at = past;
                return Ok(());
            }
            self.region.headers.step(bytes, i, i + 1);
            self.contexts.token(Token::Operator);
            self.at = i + 1;
            return Ok(());
        }
        if identifier_starts_at(bytes, i) || b == b'#' {
            let word_start = if b == b'#' { i + 1 } else { i };
            let word_end = skip_identifier(bytes, word_start).max(i + 1);
            self.read_headers(bytes, i, word_end);
            self.region.last_gt = None;
            self.contexts.word(&bytes[i..word_end]);
            self.at = word_end;
            return Ok(());
        }
        if b.is_ascii_digit() || (b == b'.' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let end = skip_numeric_literal(bytes, i).max(i + 1);
            self.read_headers(bytes, i, end);
            self.region.last_gt = None;
            self.at = end;
            self.contexts.token(Token::Operand);
            return Ok(());
        }
        if b == b'}' && self.contexts.in_interpolation() {
            // The interpolation's own `}`: template text follows, in the region around
            // it. One the walk began inside is the scan's own closer, which it never
            // asks about.
            self.region = self.outer.pop().ok_or(Halt::End)?;
            self.contexts.close_interpolation();
            self.at = self.template_text(bytes, i + 1)?;
            return Ok(());
        }
        let (token, len) = punctuator_at(bytes, i);
        for at in i..i + len {
            self.read_angle(bytes, at);
        }
        self.read_headers(bytes, i, i + len);
        self.region.last_gt = match token {
            Token::Gt => Some(i),
            Token::Bang => self.region.last_gt,
            _ => None,
        };
        self.contexts.token(token);
        self.at = i + len;
        if token == Token::BraceR {
            let read = self.contexts.closed().map_or(Reached::Missed, |closed| {
                closed.bang = non_null_follows(bytes, i + 1);
                if closed.unless_line_break {
                    closed.line_break = line_break_follows(bytes, i + 1);
                }
                Reached::Brace(closed.ends_operand())
            });
            self.braces.push((i, read));
        }
        Ok(())
    }

    /// Step the region's [`StatementHeaders`] over the significant bytes `from..end` of one
    /// token, recording each `)` that closes a header and each `for` header's `of`.
    fn read_headers(&mut self, bytes: &[u8], from: usize, end: usize) {
        let mut at = from;
        while at < end {
            let next = self.region.headers.step(bytes, at, end).max(at + 1);
            // A header's `)`, and a `for` header's `of` by its last byte: the tokens after
            // which a statement or an expression begins, which the anchor asks about.
            let before_operand = if bytes[at] == b')' {
                self.region.headers.after_header_close().then_some(at)
            } else {
                self.region.headers.after_for_of().then_some(next - 1)
            };
            if let Some(end) = before_operand
                && let Some(answers) = self.answers.as_mut()
            {
                answers.before_operand.push(end);
            }
            at = next;
        }
    }

    /// Keep the record of `<`…`>` pairs over the punctuator byte at `at` — the delimiters a
    /// list is matched by, as `expression_lookahead::matching_angle_close` matches them:
    /// a `<` opens one level deeper and a `>` closes the innermost open `<` in the same
    /// `(…)`, `[…]` or `{…}`, whose closer, or a `;`, ends the `<`s still open in it. Text with
    /// no type arguments has none to keep ([`Self::lists`]).
    fn read_angle(&mut self, bytes: &[u8], at: usize) {
        if !self.lists {
            return;
        }
        match bytes[at] {
            b'<' if !is_less_equal_op(bytes, at) => {
                let role = if self.region.headers.after_header_close()
                    || follows_postfix_update(bytes, at, self.region.lower_bound)
                {
                    LtRole::NoList
                } else {
                    match self.reads_regex(bytes, at) {
                        Ok(true) => LtRole::NoList,
                        Ok(false) => LtRole::AfterOperand,
                        Err(_) => LtRole::Unknown,
                    }
                };
                self.region.open_angle(OpenLt { pos: at, role });
            }
            b'>' if !is_arrow_close(bytes, at) && !is_greater_equal_op(bytes, at) => {
                let Some(lt) = self.region.close_angle() else {
                    return;
                };
                let grade = match lt.role {
                    LtRole::NoList => return,
                    LtRole::Unknown => Grade::Known(None),
                    LtRole::AfterOperand => Grade::Pending,
                };
                if let Some(answers) = self.answers.as_mut() {
                    answers.pairs.push(Pair {
                        lt: lt.pos,
                        gt: at,
                        grade,
                    });
                }
            }
            b'(' | b'[' | b'{' => self.region.angles.push(Vec::new()),
            b')' | b']' | b'}' => {
                if self.region.angles.len() > 1 {
                    self.region.angles.pop();
                } else if let Some(level) = self.region.angles.last_mut() {
                    level.clear();
                }
            }
            b';' => {
                if let Some(level) = self.region.angles.last_mut() {
                    level.clear();
                }
            }
            _ => {}
        }
    }

    /// Read the template text beginning at `i` and return where tokens resume: inside an
    /// interpolation, which becomes the walk's region, or past the closing backtick.
    fn template_text(&mut self, bytes: &[u8], mut i: usize) -> Result<usize, Halt> {
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'`' => {
                    if let Some(open) = self.open_templates.pop() {
                        self.templates.insert(open, i + 1);
                    }
                    self.region.anchor.skipped_operand(i + 1);
                    self.region.headers.skipped_operand();
                    self.contexts.token(Token::Operand);
                    return Ok(i + 1);
                }
                b'$' if bytes.get(i + 1) == Some(&b'{') => {
                    self.contexts.open_interpolation();
                    self.outer.push(std::mem::replace(
                        &mut self.region,
                        Region::new(i + 2, ScanStart::Interpolation),
                    ));
                    return Ok(i + 2);
                }
                _ => i += 1,
            }
        }
        Err(Halt::End)
    }
}

/// What a `<` the walk read may open ([`OpenLt`]).
#[derive(Clone, Copy)]
enum LtRole {
    /// No list: it follows no operand, a postfix update or a statement header's `)`.
    NoList,
    /// A list, if its head commits: it follows an operand.
    AfterOperand,
    /// Whether it follows an operand, the walk cannot tell.
    Unknown,
}

/// A `<` the walk read whose `>` it has not met yet.
#[derive(Clone, Copy)]
struct OpenLt {
    pos: usize,
    role: LtRole,
}

/// One region the scan reads with an anchor of its own: the walk's whole range, or a
/// template literal's interpolation inside it.
struct Region {
    anchor: OperandAnchor,
    lower_bound: usize,
    /// How the region begins: as the walk's does, or as an interpolation.
    start: ScanStart,
    /// Which open `(` are statement headers' ([`StatementHeaders`]).
    headers: StatementHeaders,
    /// The `<`s still open, by the `(…)`, `[…]` or `{…}` they were read in, innermost
    /// last; the first level is the region's own.
    angles: Vec<Vec<OpenLt>>,
    /// The `>` the last token was — or the one before a `!` run since — which an anchor
    /// landing there asks about.
    last_gt: Option<usize>,
}

impl Region {
    fn new(lower_bound: usize, start: ScanStart) -> Self {
        Self {
            anchor: OperandAnchor::new(lower_bound),
            lower_bound,
            start,
            headers: StatementHeaders::default(),
            angles: vec![Vec::new()],
            last_gt: None,
        }
    }

    /// `grammar` for a region that begins as this one does.
    fn grammar(&self, grammar: OperandGrammar) -> OperandGrammar {
        grammar.starting(self.start)
    }

    fn open_angle(&mut self, lt: OpenLt) {
        if let Some(level) = self.angles.last_mut() {
            level.push(lt);
        }
    }

    fn close_angle(&mut self) -> Option<OpenLt> {
        self.angles.last_mut()?.pop()
    }

    /// What the `}` last closed, when the operand before the `/` at `slash` ends on it —
    /// `None` when it ends on anything else, and the scanners' own rule decides. The brace's
    /// answer is the one the scan was given when it asked about that brace.
    ///
    /// With no token since the brace, the operand ends on it: only whitespace and comments
    /// lie between, which the scan reads past too. A `!` run since is the anchor's to
    /// place, since the scan steps over one only where it is on the line of the operand
    /// before it: the anchor is asked twice, with a `}` ending no operand and with a `}` ending
    /// every one, and the two disagree exactly when it landed on a `}` — the one last
    /// closed, since any token after that brace other than a `!` would be what the anchor
    /// landed on instead.
    ///
    /// The record's [`Closed::ends_operand`] may be `None`: a brace the reading cannot place.
    fn closed_before(
        &self,
        bytes: &[u8],
        slash: usize,
        contexts: &mut impl Reading,
        own: &mut ScanWalk,
    ) -> Option<Closed> {
        let after_brace = contexts.after_brace();
        let closed = *contexts.closed()?;
        let ends_on_brace = after_brace
            || (self.anchor.starts_regex(
                bytes,
                slash,
                self.lower_bound,
                self.grammar(OWN_GRAMMAR),
                own,
            ) == Some(true)
                && self.anchor.starts_regex(
                    bytes,
                    slash,
                    self.lower_bound,
                    self.grammar(BRACE_ENDS_OPERAND),
                    own,
                ) == Some(false));
        ends_on_brace.then_some(closed)
    }
}

/// Which open `(` are statement headers' — `if (`, `while (`, `for (`, `for await (`,
/// `with (` — read forward, token by token, by the raw scans that must tell a header's `)`
/// from any other: a header's `)` ends no operand, since a statement begins after it
/// (`if (c) <T>x`, `if (c) /re/`, `if (c)!/re/`), where after any other `)` (`f()<T>`,
/// `f() / 2`, `f()!`) an operand has just ended. A `for` header's keyword `of` is read
/// alongside: an expression begins after it (`for (x of /re/)`), where any other `of` is a
/// name (`of / 2`).
///
/// Read forward, so a comment between a keyword and its `(` (`if /* c */ (`) is stepped
/// over like any other trivia by the walk that feeds it, and every literal the walk steps
/// over whole — a string, a template, a regex — ends an operand like a word
/// ([`Self::skipped_operand`]).
#[derive(Default)]
struct StatementHeaders {
    /// Each open `(`, `[` or `{`, innermost last.
    open: Vec<Open>,
    /// The header keyword the last significant token was, so a `(` right after it opens
    /// a header.
    keyword: HeaderKeyword,
    /// What the last significant token was, as far as the next one reads it.
    last: Last,
    /// Whether the last significant token ends an operand at the top level of a `for`
    /// header — the one place an `of` after it is the header's keyword (`for (x of`,
    /// `for ([a] of`, `for (of of`), where after anything else it is a name
    /// (`for (of / 2;;)`, `for (let of of`). Past the header's first `;` an `of` follows an
    /// operand only in code that does not parse (no `;` is inserted inside the header), so
    /// the flag needs no reading of the `;`.
    of_may_follow: bool,
}

/// A bracket [`StatementHeaders`] keeps open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A `(` — a header's when it follows a header keyword.
    Paren(HeaderKeyword),
    /// A `[` or a `{`.
    Bracket,
}

/// The last significant token [`StatementHeaders`] read, where the next one depends on it.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Last {
    /// Any other token.
    #[default]
    Other,
    /// The `)` that closed a header's `(`, after which a statement begins.
    HeaderClose,
    /// A `.` or a `#`, which makes the next word a member or private name (`a.if (`,
    /// `this.#if (`), never a keyword.
    Dot,
    /// The `of` of a `for` header (`for (x of`), after which an expression begins — so a
    /// `/` there opens a regex.
    ForOf,
    /// The word `await`, after which `using` begins a declaration (`for (await using of of`),
    /// where alone it is a name (`for (using of`).
    Await,
}

impl StatementHeaders {
    /// Whether the last significant token closed a header's `(`.
    fn after_header_close(&self) -> bool {
        self.last == Last::HeaderClose
    }

    /// Whether the last significant token was a `for` header's `of`.
    fn after_for_of(&self) -> bool {
        self.last == Last::ForOf
    }

    /// A literal the walk stepped over whole, which ends an operand like any word.
    fn skipped_operand(&mut self) {
        self.keyword = HeaderKeyword::None;
        self.last = Last::Other;
        self.of_may_follow = self.at_for_top();
    }

    /// Whether the innermost open bracket is a `for` header's `(`.
    fn at_for_top(&self) -> bool {
        self.open.last() == Some(&Open::Paren(HeaderKeyword::For))
    }

    /// Read the significant, non-whitespace token at `i` — a whole word, or one byte —
    /// and return where the next one may begin. `end` bounds a word.
    fn step(&mut self, bytes: &[u8], i: usize, end: usize) -> usize {
        if identifier_starts_at(bytes, i) {
            let word_end = skip_identifier(bytes, i).min(end);
            if word_end > i {
                let word = &bytes[i..word_end];
                let name = self.last == Last::Dot;
                // A name after a `.` or `#` leaves `of_may_follow` false, so the `of` is
                // never the keyword there.
                let for_of = word == b"of" && self.of_may_follow;
                self.of_may_follow = !for_of
                    && self.at_for_top()
                    && (name || !opens_operand(word, self.last == Last::Await));
                self.keyword = if name {
                    HeaderKeyword::None
                } else {
                    HeaderKeyword::of(word, self.keyword)
                };
                self.last = if for_of {
                    Last::ForOf
                } else if !name && word == b"await" {
                    Last::Await
                } else {
                    Last::Other
                };
                return word_end;
            }
        }
        let b = bytes[i];
        self.last = match b {
            b'(' => {
                self.open.push(Open::Paren(self.keyword));
                Last::Other
            }
            b'[' | b'{' => {
                self.open.push(Open::Bracket);
                Last::Other
            }
            b')' => match self.open.pop() {
                Some(Open::Paren(HeaderKeyword::Header | HeaderKeyword::For)) => Last::HeaderClose,
                _ => Last::Other,
            },
            b']' | b'}' => {
                self.open.pop();
                Last::Other
            }
            b'.' | b'#' => Last::Dot,
            _ => Last::Other,
        };
        self.of_may_follow = match b {
            // A closed group ends an operand (`for (f() of`, `for ([a] of`).
            b')' | b']' | b'}' => self.at_for_top(),
            // A postfix non-null leaves the operand before it (`for (x! of`).
            b'!' => self.of_may_follow,
            _ => false,
        };
        self.keyword = HeaderKeyword::None;
        i + 1
    }
}

/// Whether `word`, read as a keyword at a `for` header's top level, leaves an operand still
/// to come — a declaration keyword, whose binding follows (`for (let of of`), or an operator
/// word (`for (x in of`, `for (x of class extends of`) — so an `of` after it is a name.
/// `using` declares only after `await` (`for (await using of of`): alone it is the name
/// `for (using of` iterates into, never a declaration of `of`.
fn opens_operand(word: &[u8], after_await: bool) -> bool {
    match word {
        b"using" => after_await,
        _ => matches!(
            word,
            b"let"
                | b"const"
                | b"var"
                | b"await"
                | b"in"
                | b"instanceof"
                | b"typeof"
                | b"void"
                | b"delete"
                | b"new"
                | b"yield"
                | b"extends"
                | b"async"
                | b"as"
                | b"satisfies"
        ),
    }
}

/// Whether a word opens a statement header when a `(` follows it — the keyword half of
/// [`StatementHeaders`].
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum HeaderKeyword {
    /// No header keyword: a `(` after it is a call's or a group's.
    #[default]
    None,
    /// `if`, `while` or `with`.
    Header,
    /// `for` or `for await`, whose header an `of` may split.
    For,
}

impl HeaderKeyword {
    /// The keyword `word` is, `previous` being the one before it (`for await`).
    fn of(word: &[u8], previous: Self) -> Self {
        match word {
            b"if" | b"while" | b"with" => Self::Header,
            b"for" => Self::For,
            b"await" if previous == Self::For => Self::For,
            _ => Self::None,
        }
    }
}

/// Whether the significant byte before `pos` closes a postfix `++` / `--`, looking back
/// over whitespace only — a comment in that gap reads as no update, the operand answer.
fn follows_postfix_update(bytes: &[u8], pos: usize, lower_bound: usize) -> bool {
    let mut j = pos;
    while j > lower_bound && bytes[j - 1].is_ascii_whitespace() {
        j -= 1;
    }
    j >= lower_bound + 2 && matches!(&bytes[j - 2..j], b"++" | b"--")
}

/// Whether a postfix `!` run follows the `}` just before `after` — the run the scan steps
/// over to ask about the brace ([`OperandAnchor`]'s rule for a postfix run): one on the
/// brace's line, after whitespace and block comments that hold no line break.
fn non_null_follows(bytes: &[u8], after: usize) -> bool {
    let mut i = after;
    loop {
        let past_whitespace = skip_whitespace(bytes, i);
        if holds_line_terminator(&bytes[i..past_whitespace]) {
            return false;
        }
        match bytes.get(past_whitespace) {
            Some(b'!') => return true,
            Some(b'/') if bytes.get(past_whitespace + 1) == Some(&b'*') => {}
            _ => return false,
        }
        let Some(past) = skip_trivia(bytes, past_whitespace, bytes.len(), TriviaProfile::JS) else {
            return false;
        };
        if holds_line_terminator(&bytes[past_whitespace..past]) {
            return false;
        }
        i = past;
    }
}

/// Whether a line terminator stands between the `}` just before `after` and the token after
/// it, past whitespace, comments and any `!` run ([`Closed::line_break`]).
fn line_break_follows(bytes: &[u8], after: usize) -> bool {
    let mut i = after;
    loop {
        let past_whitespace = skip_whitespace(bytes, i);
        if holds_line_terminator(&bytes[i..past_whitespace]) {
            return true;
        }
        match bytes.get(past_whitespace) {
            Some(b'!') => i = past_whitespace + 1,
            Some(b'/') if matches!(bytes.get(past_whitespace + 1), Some(b'/' | b'*')) => {
                let Some(past) =
                    skip_trivia(bytes, past_whitespace, bytes.len(), TriviaProfile::JS)
                else {
                    return false;
                };
                if holds_line_terminator(&bytes[past_whitespace..past]) {
                    return true;
                }
                i = past;
            }
            _ => return false,
        }
    }
}

/// Whether `bytes` holds an ECMAScript line terminator — LF, CR, LS or PS.
fn holds_line_terminator(bytes: &[u8]) -> bool {
    bytes.iter().enumerate().any(|(k, &b)| {
        matches!(b, b'\n' | b'\r')
            || (b == 0xE2 && matches!(bytes.get(k + 1..k + 3), Some([0x80, 0xA8 | 0xA9])))
    })
}

/// The punctuator token at `i` and its length — the classes [`TokenContexts`] tells apart.
/// Every other operator byte is a one-byte [`Token::Operator`]: an operator run reads the same
/// whether it is one token or several, since each leaves an expression expected after it.
fn punctuator_at(bytes: &[u8], i: usize) -> (Token, usize) {
    let next = bytes.get(i + 1).copied();
    match bytes[i] {
        b'(' => (Token::ParenL, 1),
        b')' => (Token::ParenR, 1),
        b'{' => (Token::BraceL, 1),
        b'}' => (Token::BraceR, 1),
        b']' | b'@' => (Token::Operand, 1),
        b';' => (Token::Semi, 1),
        b':' => (Token::Colon, 1),
        b'!' => (Token::Bang, 1),
        b'.' if next == Some(b'.') && bytes.get(i + 2) == Some(&b'.') => (Token::Operator, 3),
        b'.' => (Token::Dot, 1),
        b'?' if next == Some(b'.') && !bytes.get(i + 2).is_some_and(u8::is_ascii_digit) => {
            (Token::Dot, 2)
        }
        b'?' if next == Some(b'?') => (Token::Operator, 2),
        b'?' => (Token::Question, 1),
        b'=' if next == Some(b'>') => (Token::Arrow, 2),
        b'+' | b'-' if next == Some(bytes[i]) => (Token::Operand, 2),
        b'>' => (Token::Gt, 1),
        _ => (Token::Operator, 1),
    }
}

/// The token classes the context rules tell apart — a token's `beforeExpr` flag in acorn,
/// plus the types its `updateContext` and `braceIsBlock` name that an expression reaches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Token {
    /// Nothing yet: the start of a [`ScanStart::Expression`] region (acorn's `eof`).
    Start,
    /// An identifier — or a keyword read as a property name (after `.`), or one with no
    /// `beforeExpr` and no rule here (`this`, `const`, `await`, …).
    Name,
    /// A literal, or an operand-ending punctuator with no rule (`]`, `@`, `++`).
    Operand,
    /// A `beforeExpr` operator, punctuator or keyword with no rule of its own (`,`, `=`,
    /// `+`, `...`, `[`, `typeof`, `new`, `return`, …) — and the `${` a
    /// [`ScanStart::Interpolation`] region opens after.
    Operator,
    /// A `>` byte: an [`Self::Operator`] to acorn, told apart because it closes a type
    /// argument or parameter list too, which the grammar's reading of a `{` after it asks
    /// ([`GrammarContexts`]).
    Gt,
    /// A `!`: an [`Self::Operator`] to acorn, told apart because a run of them after a `}`
    /// on its line is TypeScript's postfix non-null, which leaves the `/` after it the brace's
    /// question ([`Closed`]).
    Bang,
    ParenL,
    ParenR,
    BraceL,
    BraceR,
    Semi,
    Colon,
    Question,
    Dot,
    Arrow,
    Extends,
    Function,
    Class,
}

impl Token {
    /// acorn's `beforeExpr` — whether an expression may begin after the token.
    fn before_expr(self) -> bool {
        matches!(
            self,
            Token::Operator
                | Token::Gt
                | Token::Bang
                | Token::ParenL
                | Token::BraceL
                | Token::Semi
                | Token::Colon
                | Token::Question
                | Token::Arrow
                | Token::Extends
        )
    }
}

/// acorn's token contexts (`types` in `tokencontext.js`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Context {
    /// `b_stat` — a block or a body, and the base every parse starts in.
    BraceStatement,
    /// `b_expr` — an object literal.
    BraceExpression,
    /// `b_tmpl` — a template literal's `${…}`.
    Interpolation,
    /// `p_expr` / `p_stat` — a paren. What sets a statement header's apart is read only at
    /// statement level, where every brace answers alike.
    Paren,
    /// `f_stat` — a function or class read as a declaration.
    FunctionStatement,
    /// `f_expr` — a function or class read as an expression.
    FunctionExpression,
}

impl Context {
    /// acorn's `isExpr`.
    fn is_expr(self) -> bool {
        matches!(
            self,
            Context::BraceExpression | Context::Paren | Context::FunctionExpression
        )
    }

    fn is_function(self) -> bool {
        matches!(
            self,
            Context::FunctionStatement | Context::FunctionExpression
        )
    }
}

/// One entry of the context stack.
#[derive(Clone, Copy, Debug)]
struct Frame {
    context: Context,
    /// How many conditional `?`s are still open in this context, so a `:` can be told for a
    /// conditional's (where acorn's parser reads the `{` after it as an object literal)
    /// rather than a type annotation's or a property's.
    conditionals: u32,
    /// Whether the frame was pushed where a statement may begin: directly inside a block
    /// other than the region's base — or inside a brace or a function that itself was, since
    /// acorn's tokenizer takes some blocks there for object literals. Its `}` answers
    /// `false` ([`closes_braced_operand`]); a `(…)` or a `${…}` holds expressions only and
    /// starts over.
    statement_level: bool,
}

/// What the last `}` closed, for the `/` after it — kept while only `!`s follow the brace.
#[derive(Clone, Copy, Debug)]
struct Closed {
    /// Whether the brace ends an operand: to acorn's tokenizer an object literal's, or the
    /// body of a function or class it reads as an expression — and not at statement level.
    /// `None` where the reading cannot tell ([`GrammarContexts`]).
    operand: Option<bool>,
    /// Whether it does when a postfix `!` run follows: to acorn any function or class body
    /// as well, which acorn-typescript's non-null reads as an operand whatever the
    /// tokenizer took the keyword for.
    operand_before_bang: Option<bool>,
    /// Whether a postfix `!` run follows the brace on its line ([`non_null_follows`]).
    bang: bool,
    /// Whether the answer stands only while no line terminator follows the brace: the
    /// grammar's object or type literal at statement level, whose `/` past a line break
    /// divides after an object and opens a regex after a type alias's literal — two the
    /// walk does not tell apart ([`GrammarContexts`]).
    unless_line_break: bool,
    /// Whether a line terminator follows the brace before the next token, past any `!` run
    /// ([`line_break_follows`]), read only for [`Self::unless_line_break`].
    line_break: bool,
}

impl Closed {
    fn of(popped: Option<Frame>) -> Self {
        let frame = popped.filter(|frame| !frame.statement_level);
        let operand = frame.is_some_and(|frame| {
            matches!(
                frame.context,
                Context::BraceExpression | Context::FunctionExpression
            )
        });
        Self {
            operand: Some(operand),
            operand_before_bang: Some(
                operand || frame.is_some_and(|frame| frame.context.is_function()),
            ),
            bang: false,
            unless_line_break: false,
            line_break: false,
        }
    }

    /// Whether the brace ends an operand — `None` where the reading cannot tell.
    fn ends_operand(self) -> Option<bool> {
        if self.unless_line_break && self.line_break {
            return None;
        }
        if self.bang {
            self.operand_before_bang
        } else {
            self.operand
        }
    }
}

/// What the context rules read off the token before the current one beyond its class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    None,
    /// The name `async`.
    AsyncName,
    /// A `class` keyword, or the name right after one — so an `extends` next is that
    /// class's heritage clause.
    ClassHead,
    /// A class heritage's `extends`: acorn's parser reads a `{` after it as an object
    /// literal.
    HeritageExtends,
    /// A `:` that closed a conditional opened by a `?` in the same context: acorn's parser
    /// reads a `{` after it as an object literal.
    ConditionalColon,
    /// The `function` of an `async function` acorn parses as an expression. Its parser
    /// rewrites the top context to an expression function's once the NEXT token is read:
    /// the function's own, when that token pushed none (a name, a `*`, a type parameter's
    /// `<`). A `(` there pushes the parameter list's context, which takes the rewrite
    /// instead — so an anonymous one's own context stays a statement's.
    AsyncFunction,
}

/// The part of acorn's tokenizer state an expression reaches, over a walk: the context
/// stack, `exprAllowed`, and the token before the current one.
///
/// A rule acorn states only for a token that begins or ends a STATEMENT — `else`, `return`,
/// a statement header's parens, `yield` in a generator — is not kept: such a token stands
/// directly inside a block, where every brace answers alike ([`Frame::statement_level`]).
struct TokenContexts {
    stack: Vec<Frame>,
    expr_allowed: bool,
    prev: Token,
    /// What else the rules read off `prev` ([`Role`]).
    prev_role: Role,
    /// Whether a line terminator sits between `prev` and the current token.
    newline: bool,
    /// What the last `}` closed ([`Closed`]).
    closed: Option<Closed>,
}

impl TokenContexts {
    fn new(start: ScanStart) -> Self {
        let base = Frame {
            context: Context::BraceStatement,
            conditionals: 0,
            statement_level: false,
        };
        let mut contexts = Self {
            stack: vec![base],
            expr_allowed: true,
            prev: Token::Start,
            prev_role: Role::None,
            newline: false,
            closed: None,
        };
        if start == ScanStart::Interpolation {
            contexts.open_interpolation();
        }
        contexts
    }

    fn top(&self) -> Context {
        self.stack
            .last()
            .map_or(Context::BraceStatement, |frame| frame.context)
    }

    /// Push `context`, at statement level when the frame it lands in is a block other than
    /// the region's base, or a brace or function that is itself at statement level
    /// ([`Frame::statement_level`]).
    fn push(&mut self, context: Context) {
        let statement_level = self.stack.last().is_some_and(|top| match top.context {
            Context::BraceStatement => self.stack.len() > 1,
            Context::BraceExpression | Context::FunctionStatement | Context::FunctionExpression => {
                top.statement_level
            }
            Context::Interpolation | Context::Paren => false,
        });
        self.stack.push(Frame {
            context,
            conditionals: 0,
            statement_level,
        });
    }

    /// acorn's `braceR.updateContext` / `parenR.updateContext`. A close whose opener lies
    /// before the walk pops what the region began inside — the base every parse starts in,
    /// an interpolation's `${` — which is no operand's context.
    fn pop_close(&mut self) -> Option<Frame> {
        let mut out = self.stack.pop()?;
        if out.context == Context::BraceStatement && self.top().is_function() {
            out = self.stack.pop()?;
        }
        Some(out)
    }

    /// acorn's `dollarBraceL.updateContext`: a template literal's `${` opens a context of
    /// its own, and an expression may begin after it.
    fn open_interpolation(&mut self) {
        self.push(Context::Interpolation);
        self.expr_allowed = true;
        self.prev = Token::Operator;
        self.prev_role = Role::None;
        self.newline = false;
        self.closed = None;
    }

    /// Whether the `{` being read opens a block: acorn's `braceIsBlock`, with its parser's
    /// `overrideContext(b_expr)` for a `{` the parser reads as an object literal where the
    /// tokenizer has a block — at a region's start, after a conditional's `:` and after a
    /// class heritage's `extends` (`role`, the one `prev` had).
    fn brace_is_block(&self, role: Role) -> bool {
        let parent = self.top();
        if parent.is_function() {
            // A function's or class's body — or, to the tokenizer, anything braced before it.
            return role != Role::HeritageExtends;
        }
        match self.prev {
            // An arrow's body; and after a `;` — in an expression, a `for` header's — a
            // block to the tokenizer.
            Token::Arrow | Token::Semi => true,
            // After `of`, a block when a line break intervenes.
            Token::Name if self.expr_allowed => self.newline,
            Token::Name => false,
            // A type annotation's `:` at the top of a block, the region's base included; in
            // an object literal a property's.
            Token::Colon
                if matches!(parent, Context::BraceStatement | Context::BraceExpression) =>
            {
                parent == Context::BraceStatement && role != Role::ConditionalColon
            }
            // An object literal where an expression may begin — the region's start
            // included, by the parser's override — and a block after an operand: a
            // method's body follows its `)`.
            _ => !self.expr_allowed,
        }
    }

    /// Read a word: a keyword's token, or a name.
    fn word(&mut self, word: &[u8]) {
        if self.prev == Token::Dot || word.first() == Some(&b'#') {
            // A property name, keyword or not: acorn's `type.keyword && prevType === tt.dot`.
            self.token(Token::Name);
            return;
        }
        let token = match word {
            b"function" => Token::Function,
            b"class" => Token::Class,
            b"extends" => Token::Extends,
            b"case" | b"default" | b"do" | b"else" | b"return" | b"throw" | b"new" | b"in"
            | b"instanceof" | b"typeof" | b"void" | b"delete" => Token::Operator,
            _ => {
                // acorn's `name.updateContext`: an expression may follow `of` where none was
                // expected — a `for` header's.
                let allowed = word == b"of" && !self.expr_allowed;
                let names_class = self.prev_role == Role::ClassHead;
                self.token(Token::Name);
                self.expr_allowed = allowed;
                self.prev_role = if word == b"async" {
                    Role::AsyncName
                } else if names_class {
                    Role::ClassHead
                } else {
                    Role::None
                };
                return;
            }
        };
        self.token(token);
    }

    /// Apply a token's `updateContext` and make it `prev`.
    fn token(&mut self, token: Token) {
        let role = std::mem::replace(&mut self.prev_role, Role::None);
        let closed = self.closed.take();
        match token {
            Token::ParenL => {
                self.push(Context::Paren);
                self.expr_allowed = true;
            }
            Token::ParenR => {
                self.expr_allowed = self.pop_close().is_none_or(|out| !out.context.is_expr());
            }
            Token::BraceR => {
                let out = self.pop_close();
                self.expr_allowed = out.is_none_or(|out| !out.context.is_expr());
                self.closed = Some(Closed::of(out));
            }
            Token::BraceL => {
                self.push(if self.brace_is_block(role) {
                    Context::BraceStatement
                } else {
                    Context::BraceExpression
                });
                self.expr_allowed = true;
            }
            Token::Function | Token::Class => {
                // A statement's keyword after a token no expression follows — and after a
                // `:` at the top of a block, the region's base included.
                let expression = self.prev.before_expr()
                    && !(self.prev == Token::Colon && self.top() == Context::BraceStatement);
                self.push(if expression {
                    Context::FunctionExpression
                } else {
                    Context::FunctionStatement
                });
                self.expr_allowed = false;
                self.prev_role = if token == Token::Class {
                    Role::ClassHead
                } else if role == Role::AsyncName && !self.newline {
                    Role::AsyncFunction
                } else {
                    Role::None
                };
            }
            Token::Extends => {
                // A heritage's `extends` follows the class's keyword, its name, or its type
                // parameters' `>`; one after any other name is a type parameter's constraint.
                if self.top().is_function() && (role == Role::ClassHead || self.prev != Token::Name)
                {
                    self.prev_role = Role::HeritageExtends;
                }
                self.expr_allowed = true;
            }
            Token::Colon => {
                if self.top().is_function() {
                    // A return type's `:` — or the one after a property named `function` or
                    // `class` — ends the function's context, and closes no conditional.
                    self.stack.pop();
                } else if let Some(frame) = self.stack.last_mut()
                    && frame.conditionals > 0
                {
                    frame.conditionals -= 1;
                    self.prev_role = Role::ConditionalColon;
                }
                self.expr_allowed = true;
            }
            Token::Question => {
                if let Some(frame) = self.stack.last_mut() {
                    frame.conditionals += 1;
                }
                self.expr_allowed = true;
            }
            Token::Bang => {
                self.closed = closed;
                self.expr_allowed = true;
            }
            _ => self.expr_allowed = token.before_expr(),
        }
        // acorn's `overrideContext(f_expr)`, one token late: its parser has already read the
        // token after `function` when it sees the `async` before it.
        if role == Role::AsyncFunction
            && let Some(top) = self.stack.last_mut()
            && top.context == Context::FunctionStatement
        {
            top.context = Context::FunctionExpression;
        }
        self.prev = token;
        self.newline = false;
    }
}

impl Reading for TokenContexts {
    fn new(start: ScanStart) -> Self {
        TokenContexts::new(start)
    }

    fn kept(walkers: &mut ScanWalkers) -> &mut Option<Box<Walk<Self>>> {
        &mut walkers.acorn
    }

    fn line_break(&mut self) {
        self.newline = true;
    }

    fn token(&mut self, token: Token) {
        TokenContexts::token(self, token);
    }

    fn word(&mut self, word: &[u8]) {
        TokenContexts::word(self, word);
    }

    fn in_interpolation(&self) -> bool {
        self.top() == Context::Interpolation
    }

    fn open_interpolation(&mut self) {
        TokenContexts::open_interpolation(self);
    }

    fn close_interpolation(&mut self) {
        self.stack.pop();
    }

    fn after_brace(&self) -> bool {
        self.prev == Token::BraceR
    }

    fn closed(&mut self) -> Option<&mut Closed> {
        self.closed.as_mut()
    }
}

/// Whether the `}` at `rbrace` closes a braced operand as this crate's PARSER reads it — an
/// object or type literal, or a function or class expression's body — so a `/` after it
/// divides; `Some(false)` where the `/` opens a regex (a block, an arrow's or a declaration's
/// body), and `None` where the walk cannot tell. `tsv_lang`'s `ClosesBracedOperand` for the
/// raw scans whose only reader is that parser: the lookaheads that find an arrow head's or a
/// function type's `)` ([`crate::__private::OPERAND_GRAMMAR`]) and the template literal
/// skips inside them.
///
/// Those scans read from a `(` or an interpolation's `${`, so their region is an
/// expression, where the brace a `/` may follow is always an operand's — except inside a
/// nested body, where statements begin. The walk keeps the grammar's frames
/// ([`GrammarContexts`]) and answers from the brace's opener and the token before it: the
/// same token walk the acorn reading takes ([`Walk`]), with the grammar's answers where
/// acorn's tokenizer has heuristics (a `function` or `class` keyword is an expression's
/// wherever an expression is expected, an `async function` included; a type literal after
/// `as` or `satisfies` ends an operand).
///
/// **`None` is the answer wherever the reading is not certain**, and the scan that asked
/// then answers as it does at the end of its input: either reading of a misplaced `/` can
/// carry the scan past its region — a regex skip over the region's close, or a division
/// reading a regex body's brackets as code — so a guess would make the answer depend on
/// what follows the region. The uncertain braces are ones valid code almost never divides
/// after: a brace whose opener the walk cannot place (after a type parameter list's `>` at
/// statement level, after a keyword that may be a name, a property named `class`), and an
/// object or type literal at statement level followed by a line break, where the `/`
/// divides after `x = {}` and opens a regex after `type T = {}` — and everything nested in
/// a brace the walk could not place.
// TODO: the uncertain shapes are over-rejected in an arrow head's parameter list (a default
// holding a nested body that writes one): `(a = () => { type T = {}⏎/re/.test(s) }) => a`.
// A Svelte island refuses them too once a `> /` or `)! /` follows in the island
// (`{g(() => { type T = {}⏎/re/.test(s); return f<T> / 2 })}`, which Svelte accepts): the
// type-argument and statement-header answers come from the walk that reads its braces by
// this grammar.
// Recording a `type` alias's `=` would settle the one real-looking member.
pub(crate) fn closes_braced_operand_in_grammar<const LISTS: bool>(
    bytes: &[u8],
    rbrace: usize,
    lower_bound: usize,
    start: ScanStart,
    resume: &mut ScanWalk,
) -> Option<bool> {
    match with_walk::<GrammarContexts, _>(resume, lower_bound, start, LISTS, |walk, scan| {
        walk.brace(bytes, rbrace, scan)
    }) {
        Reached::Brace(ends_operand) => ends_operand,
        Reached::Missed | Reached::Stuck => None,
    }
}

/// How a `{` directly inside a [`GrammarFrame`] reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scope {
    /// Expressions and types only: the region's base, a `(…)`, a `${…}`, an object or type
    /// literal, a class body — a `{` there is a literal's where an expression may begin.
    Expressions,
    /// A statement list: a block, or a function's, arrow's or method's body — a `{` there
    /// is a block's where a statement may begin.
    Statements,
}

/// What opened a [`GrammarFrame`], which says what closes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opener {
    /// The region's own start — nothing in the walk closes it.
    Base,
    Paren,
    Interpolation,
    Brace,
}

/// One open frame of [`GrammarContexts`].
#[derive(Clone, Copy, Debug)]
struct GrammarFrame {
    opener: Opener,
    scope: Scope,
    /// What the frame's `}` answers ([`Closed::operand`]): `None` where the walk could not
    /// place the brace, or any brace around it.
    ends_operand: Option<bool>,
    /// An object or type literal directly in a statement list ([`Closed::unless_line_break`]).
    statement_literal: bool,
    /// How many conditional `?`s are open in the frame, so a `:` can be told for a
    /// conditional's.
    conditionals: u32,
}

/// The token before the current one, as [`GrammarContexts`] tells tokens apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Prev {
    /// An expression may begin after it: an operator, `(`, `,`, `[`, `?`, a prefix `!`, an
    /// operator keyword (`typeof`, `new`, `in`, `await`, …), a declaration's `let`.
    Operator,
    /// `void`: an operator keyword in an expression, a type in a function's return type.
    Void,
    /// `return` / `yield`: an expression may begin after it on the same line, and none after
    /// a line break (ASI).
    Restricted,
    /// A contextual keyword a type or an expression follows — `as`, `satisfies`, `of`,
    /// `is`, `keyof`, `infer`, `extends` — and which may be a name too.
    Contextual,
    /// An operand: a name, a literal, `]`, a postfix `++` / `--`.
    Operand,
    /// A keyword a block follows: `else`, `do`, `try`, `finally`, a class's `static`.
    BlockKeyword,
    /// A keyword the walk does not place (`default`).
    Unplaced,
    /// The word `async`, with what a `function` keyword in its place would have read as.
    Async(Option<bool>),
    Function,
    Class,
    ParenR,
    BraceL,
    BraceR,
    Semi,
    /// A `:` that closed a conditional opened in the same frame.
    ConditionalColon,
    /// Any other `:` — a label's, a `case`'s, a type annotation's, a property's.
    Colon,
    Arrow,
    Gt,
    Dot,
}

/// A `function` or `class` keyword whose body the walk has not reached yet.
#[derive(Clone, Copy, Debug)]
struct Head {
    /// The frame depth the keyword was read at; its body's `{` opens at the same depth.
    depth: usize,
    /// What the body's `}` answers: an expression's ends an operand, a declaration's does
    /// not, and `None` when the keyword stood where neither is certain.
    ends_operand: Option<bool>,
    class: bool,
}

/// The part of this crate's grammar a braced operand's `}` turns on, over a walk: the
/// frames ([`GrammarFrame`]), the `function` and `class` heads not yet at their bodies, and
/// the token before the current one.
///
/// A `{` reads by the frame it opens in and the token before it ([`Self::brace`]): in an
/// expression it is an object or type literal wherever an expression or a type may begin,
/// an arrow's body after `=>` and a method's after `)` or its return type; in a statement
/// list it is a block wherever a statement may begin — after `{`, `;`, `}`, a header's `)`, a label's `:`, an
/// operand (a line break before it ends the statement, or it opens a TypeScript
/// declaration's body: `enum E {`) — and a literal where an expression may begin. A
/// `function` or `class` keyword is an expression's where an expression may begin and a
/// declaration's where a statement may, and its body is the first `{` at its depth after a
/// token a type or a heritage clause can end on (`)`, a name, `}`, `>`, `void`); every `{`
/// before that is a return type's or a heritage's literal.
struct GrammarContexts {
    stack: Vec<GrammarFrame>,
    heads: Vec<Head>,
    prev: Prev,
    /// Whether a line terminator sits between `prev` and the current token.
    newline: bool,
    /// What the last `}` closed ([`Closed`]).
    closed: Option<Closed>,
    /// Whether a closer met no frame it closes: the walk has left the region it read, and
    /// answers no brace past it.
    lost: bool,
}

impl GrammarContexts {
    fn top(&self) -> GrammarFrame {
        // The base frame is never popped: a close that would pop it loses the walk instead.
        self.stack.last().copied().unwrap_or(GrammarFrame {
            opener: Opener::Base,
            scope: Scope::Expressions,
            ends_operand: None,
            statement_literal: false,
            conditionals: 0,
        })
    }

    /// Push a frame opened by `opener`, poisoned when the frame around it is: what a brace
    /// the walk could not place holds is not placed either.
    fn push(&mut self, opener: Opener, scope: Scope, ends_operand: Option<bool>) {
        let poisoned = self
            .stack
            .last()
            .is_some_and(|top| top.opener == Opener::Brace && top.ends_operand.is_none());
        let statement_literal = opener == Opener::Brace
            && scope == Scope::Expressions
            && ends_operand == Some(true)
            && self.top().scope == Scope::Statements;
        self.stack.push(GrammarFrame {
            opener,
            scope,
            ends_operand: if poisoned { None } else { ends_operand },
            statement_literal,
            conditionals: 0,
        });
    }

    /// Pop the innermost frame when `opener` opened it, dropping the heads read inside it.
    /// `None` when another frame is innermost: the closer is not the walk's to read, and the
    /// walk is lost.
    fn pop(&mut self, opener: Opener) -> Option<GrammarFrame> {
        let top = *self.stack.last()?;
        if top.opener != opener {
            self.lost = true;
            return None;
        }
        self.stack.pop();
        let depth = self.stack.len();
        self.heads.retain(|head| head.depth <= depth);
        Some(top)
    }

    /// Whether an expression may begin after `prev`.
    fn expression_expected(&self) -> bool {
        match self.prev {
            Prev::Operator | Prev::Void | Prev::Gt | Prev::Arrow | Prev::ConditionalColon => true,
            Prev::Restricted | Prev::Contextual => !self.newline,
            Prev::Colon => self.top().scope == Scope::Expressions,
            _ => false,
        }
    }

    /// Whether a statement may begin after `prev`, in a statement list.
    fn statement_expected(&self) -> bool {
        self.top().scope == Scope::Statements
            && match self.prev {
                Prev::BraceL
                | Prev::Semi
                | Prev::BraceR
                | Prev::ParenR
                | Prev::BlockKeyword
                | Prev::Colon => true,
                Prev::Operand | Prev::Restricted => self.newline,
                _ => false,
            }
    }

    /// What a `function` or `class` keyword read now begins: an expression (its body's `}`
    /// ends an operand), a declaration (it does not), or `None` where neither is certain.
    fn head_ends_operand(&self) -> Option<bool> {
        if self.statement_expected() {
            Some(false)
        } else if self.expression_expected() {
            Some(true)
        } else {
            None
        }
    }

    /// Read a `{`: the body of the head pending at this depth, or a brace read by the
    /// frame it opens in and the token before it.
    fn brace(&mut self) {
        let depth = self.stack.len();
        if let Some(head) = self
            .heads
            .last()
            .copied()
            .filter(|head| head.depth == depth)
        {
            // A body follows a token a return type or a heritage clause ends on; any other
            // `{` there opens a type or a heritage's literal.
            let body = matches!(
                self.prev,
                Prev::ParenR | Prev::Operand | Prev::BraceR | Prev::Gt | Prev::Void | Prev::Class
            );
            if body {
                self.heads.pop();
                let scope = if head.class {
                    Scope::Expressions
                } else {
                    Scope::Statements
                };
                self.push(Opener::Brace, scope, head.ends_operand);
            } else {
                self.push(Opener::Brace, Scope::Expressions, Some(true));
            }
            return;
        }
        let block = Some(false);
        let literal = Some(true);
        let (scope, ends_operand) = match self.top().scope {
            Scope::Expressions => match self.prev {
                // An arrow's body, a method's or accessor's, a class's static block.
                Prev::Arrow | Prev::ParenR | Prev::BlockKeyword => (Scope::Statements, block),
                _ if self.expression_expected() => (Scope::Expressions, literal),
                // A contextual keyword a type follows across a line break.
                Prev::Contextual => (Scope::Expressions, literal),
                // A method's or accessor's body after its return type (`m(): T {`,
                // `m(): { a: 1 } {`): no expression or type puts a `{` right after an
                // operand or a `}` in an expression's frame, and a function's or class's
                // head is read apart ([`Head`]).
                // TODO: a return type ending in `>` or `void` (`m(): Promise<T> {`,
                // `m(): void {`) is read above as a literal's start, where `a > {}` and
                // `void {}` begin one; a body read so is uncertain at its first nested brace.
                Prev::Operand | Prev::BraceR => (Scope::Statements, block),
                _ => (Scope::Statements, None),
            },
            Scope::Statements => match self.prev {
                Prev::Arrow => (Scope::Statements, block),
                _ if self.statement_expected() => (Scope::Statements, block),
                // A TypeScript declaration's body (`enum E {`, `namespace N {`).
                Prev::Operand => (Scope::Statements, block),
                // `>` closes `interface I<T>`'s parameters or a comparison's operator, and
                // a line break after a contextual keyword leaves it a name or an operator.
                Prev::Gt => (Scope::Statements, None),
                _ if self.expression_expected() => (Scope::Expressions, literal),
                _ => (Scope::Statements, None),
            },
        };
        self.push(Opener::Brace, scope, ends_operand);
    }

    /// Read a `function` or `class` keyword.
    fn head(&mut self, class: bool) {
        let ends_operand = match self.prev {
            // `async function`: read where the `async` stood.
            Prev::Async(ends_operand) if !class && !self.newline => ends_operand,
            _ => self.head_ends_operand(),
        };
        self.heads.push(Head {
            depth: self.stack.len(),
            ends_operand,
            class,
        });
        self.set(if class { Prev::Class } else { Prev::Function });
    }

    /// Make `prev` the token just read.
    fn set(&mut self, prev: Prev) {
        self.prev = prev;
        self.newline = false;
    }
}

impl Reading for GrammarContexts {
    fn kept(walkers: &mut ScanWalkers) -> &mut Option<Box<Walk<Self>>> {
        &mut walkers.grammar
    }

    fn new(start: ScanStart) -> Self {
        let mut contexts = Self {
            stack: Vec::new(),
            heads: Vec::new(),
            prev: Prev::Operator,
            newline: false,
            closed: None,
            lost: false,
        };
        contexts.push(Opener::Base, Scope::Expressions, None);
        if start == ScanStart::Interpolation {
            contexts.open_interpolation();
        }
        contexts
    }

    fn line_break(&mut self) {
        self.newline = true;
    }

    fn token(&mut self, token: Token) {
        let closed = self.closed.take();
        let prev = self.prev;
        match token {
            Token::ParenL => {
                // A `(` right after `class` names a method `class`, not a class.
                if prev == Prev::Class {
                    self.heads.pop();
                }
                self.push(Opener::Paren, Scope::Expressions, None);
                self.set(Prev::Operator);
            }
            Token::ParenR => {
                let _ = self.pop(Opener::Paren);
                self.set(Prev::ParenR);
            }
            Token::BraceL => {
                self.brace();
                self.set(Prev::BraceL);
            }
            Token::BraceR => {
                let popped = self.pop(Opener::Brace);
                let ends_operand = popped.and_then(|frame| frame.ends_operand);
                self.closed = Some(Closed {
                    operand: ends_operand,
                    // A postfix `!` changes no answer of the grammar's: it follows an
                    // operand, and a block or declaration ends a statement, after which a
                    // `!` is prefix.
                    operand_before_bang: ends_operand,
                    bang: false,
                    unless_line_break: popped.is_some_and(|frame| frame.statement_literal),
                    line_break: false,
                });
                self.set(Prev::BraceR);
            }
            Token::Semi => {
                let depth = self.stack.len();
                // A head with no body: an overload's or an ambient declaration's.
                self.heads.retain(|head| head.depth != depth);
                self.set(Prev::Semi);
            }
            Token::Colon => {
                // A `:` right after the keyword names a property `function` or `class`.
                if matches!(prev, Prev::Function | Prev::Class) {
                    self.heads.pop();
                }
                let conditional = self.stack.last_mut().is_some_and(|frame| {
                    let open = frame.conditionals > 0;
                    if open {
                        frame.conditionals -= 1;
                    }
                    open
                });
                self.set(if conditional {
                    Prev::ConditionalColon
                } else {
                    Prev::Colon
                });
            }
            Token::Question => {
                if let Some(frame) = self.stack.last_mut() {
                    frame.conditionals += 1;
                }
                self.set(Prev::Operator);
            }
            Token::Bang => {
                self.closed = closed;
                self.set(Prev::Operator);
            }
            Token::Arrow => self.set(Prev::Arrow),
            Token::Gt => self.set(Prev::Gt),
            Token::Dot => self.set(Prev::Dot),
            Token::Operand | Token::Name => self.set(Prev::Operand),
            Token::Function => self.head(false),
            Token::Class => self.head(true),
            Token::Extends => self.set(Prev::Contextual),
            Token::Start | Token::Operator => self.set(Prev::Operator),
        }
    }

    fn word(&mut self, word: &[u8]) {
        if self.prev == Prev::Dot || word.first() == Some(&b'#') {
            self.set(Prev::Operand);
            return;
        }
        let prev = match word {
            b"function" => return self.head(false),
            b"class" => return self.head(true),
            b"async" => Prev::Async(self.head_ends_operand()),
            b"void" => Prev::Void,
            b"return" | b"yield" => Prev::Restricted,
            b"as" | b"satisfies" | b"of" | b"is" | b"keyof" | b"infer" | b"extends" => {
                Prev::Contextual
            }
            b"else" | b"do" | b"try" | b"finally" | b"static" => Prev::BlockKeyword,
            b"default" => Prev::Unplaced,
            b"typeof" | b"new" | b"in" | b"instanceof" | b"delete" | b"await" | b"case"
            | b"throw" | b"let" | b"const" | b"var" => Prev::Operator,
            _ => Prev::Operand,
        };
        self.set(prev);
    }

    fn in_interpolation(&self) -> bool {
        self.stack
            .last()
            .is_some_and(|frame| frame.opener == Opener::Interpolation)
    }

    fn open_interpolation(&mut self) {
        self.push(Opener::Interpolation, Scope::Expressions, None);
        self.closed = None;
        self.set(Prev::Operator);
    }

    fn close_interpolation(&mut self) {
        let _ = self.pop(Opener::Interpolation);
        self.closed = None;
        self.set(Prev::Operand);
    }

    fn after_brace(&self) -> bool {
        self.prev == Prev::BraceR
    }

    fn closed(&mut self) -> Option<&mut Closed> {
        if self.lost {
            return None;
        }
        self.closed.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use tsv_lang::source_scan::{ScanStart, ScanWalk};

    /// The acorn reading's answer, which is always given.
    fn closes_braced_operand(
        bytes: &[u8],
        rbrace: usize,
        lower_bound: usize,
        start: ScanStart,
        walk: &mut ScanWalk,
    ) -> bool {
        super::closes_braced_operand::<true>(bytes, rbrace, lower_bound, start, walk)
            .expect("acorn's tokenizer always answers")
    }

    /// One ask, with no walk to resume.
    fn closes(src: &[u8], rbrace: usize, lower_bound: usize, start: ScanStart) -> bool {
        closes_braced_operand(src, rbrace, lower_bound, start, &mut ScanWalk::default())
    }

    #[test]
    fn a_postfix_run_follows_a_brace_on_its_line() {
        for src in ["}!", "} !", "}\t! !", "}/* c */!", "} /* c */ /* d */ !"] {
            assert!(super::non_null_follows(src.as_bytes(), 1), "{src:?}");
        }
        for src in [
            "}\n!",
            "} \n !",
            "}/* c\n */!",
            "}\n/* c */ !",
            "} /* c */\n!",
            "} x!",
        ] {
            assert!(!super::non_null_follows(src.as_bytes(), 1), "{src:?}");
        }
    }

    /// The `}`s a `/` follows, past whitespace alone — the ones a scan asks about.
    fn braces_before_a_slash(src: &str) -> impl DoubleEndedIterator<Item = usize> {
        src.bytes()
            .enumerate()
            .filter(|&(at, b)| b == b'}' && src[at + 1..].trim_start().starts_with('/'))
            .map(|(at, _)| at)
    }

    /// Whether the first `}` a `/` follows ends an operand, the walk starting at byte 0 as
    /// `start` says.
    fn divides(src: &str, start: ScanStart) -> bool {
        let rbrace = braces_before_a_slash(src)
            .next()
            .expect("a `}` before a `/` to ask about");
        closes(src.as_bytes(), rbrace, 0, start)
    }

    /// [`divides`] for a whole island.
    fn island_divides(src: &str) -> bool {
        divides(src, ScanStart::Expression)
    }

    // Each verdict is Svelte's (`svelte.parse` of the island, which hands acorn the
    // expression as a parse of its own): whether the `/` after the `}` continues the
    // expression. The rows marked as a block's answer are the ones the walk answers `false`
    // by construction, where Svelte divides.

    #[test]
    fn an_object_literal_ends_an_operand() {
        for src in [
            "{} / 2",
            "{ a: 1 } / 2",
            "x + {} / 2",
            "c ? {} / 2 : d",
            "c ? d : {} / 2",
            "[{} / 2]",
            "{ a: function () {} } / 2",
            "{ class: 1 } / 2",
            "{ function: 1 } / 2",
            "`${a}` + {} / 2",
            "a.function + {} / 2",
            "f(c ? d : {} / 2)",
            // a paren inside a nested body holds expressions only
            "() => { f({} / 2) }",
            "(function* () { f(yield {} / 2); })",
            "[async function (a = {} / 2) {}]",
            // a `?` before a number's `.` opens a conditional
            "c ?.5 : {} / 2",
        ] {
            assert!(island_divides(src), "{src:?}");
            assert!(
                divides(src, ScanStart::Interpolation),
                "{src:?} interpolated"
            );
        }
    }

    #[test]
    fn a_function_or_class_acorn_reads_as_an_expression_ends_an_operand() {
        for src in [
            "x + function () {} / 2",
            "c ? function () {} / 2 : d",
            "f(c ? d : function () {} / 2)",
            "!function () {} / 2",
            "a = function () {} / 2",
            "x + class {} / 2",
            "x + class A extends f() { m() {} } / 2",
            "new class {} / 2",
            "x + function* () {} / 2",
            "[...function () {} / 2]",
            "typeof function () {} / 2",
            "void function () {} / 2",
            "delete function () {} / 2",
            "x in function () {} / 2",
            "x instanceof class {} / 2",
            // a `for` header's `;` inside a nested body: the parens hold expressions only
            "() => { for (;function () {} / 2;) {} }",
            "() => { for (;;function () {} / 2) {} }",
        ] {
            assert!(island_divides(src), "{src:?}");
        }
    }

    #[test]
    fn a_type_literal_is_braced_as_the_tokenizer_reads_it() {
        // acorn-typescript's parser overrides nothing for a `{` in a type, so the tokenizer's
        // reading stands: a return type's at the top level is a block, after whose `}` the
        // body's `{` reads as an object literal — and in a paren or an object literal it is
        // the other way round.
        for src in [
            "x + function (): {} {} / 2",
            "x + function (): { a: 1 } {} / 2",
            "x + function (): string {} / 2",
            // the return type's `:` closes no conditional
            "c ? x + function (): {} {} / 2 : d",
            // `?.` opens none
            "[a?.b, x + function (): {} {} / 2]",
        ] {
            assert!(island_divides(src), "{src:?}");
        }
        for src in [
            "(x + function (): {} {} / 2)",
            "{ k: x + function (): {} {} / 2 }",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
    }

    #[test]
    fn a_function_or_class_acorn_reads_as_a_statement_ends_none() {
        for src in [
            "function () {} / 2",
            "class {} / 2",
            "class extends B {} / 2",
            "c ? d : function () {} / 2",
            "[c ? d : function () {} / 2]",
            "x ? y : z ? {} : function () {} / 2",
            "c ? d : class {} / 2",
            // `yield` and `await` are names to the tokenizer, which no expression follows.
            "await function () {} / 2",
            "x + await class {} / 2",
            "yield function () {} / 2",
            "(function* () { f(yield function () {} / 2); })",
            // a decorator's name is one too
            "x + @dec class {} / 2",
            // a `:` pops a function context, so a property named `function` or `class`
            // leaves none behind to change what the conditional's `:` reads
            "[{function: 1}, c ? d : function () {} / 2]",
            "[{class: 1}, c ? d : class {} / 2]",
            // `?.` opens no conditional
            "[a?.b, c ? d : function () {} / 2]",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
    }

    #[test]
    fn an_async_function_is_an_expression_unless_anonymous() {
        // acorn's parser rewrites the context once it has read the token after `function`:
        // the function's own when that is a name, a `*` or a type parameter's `<`, and the
        // parameter list's when it is the `(`.
        for src in [
            "async function f() {} / 2",
            "x + async function f() {} / 2",
            "async function* () {} / 2",
            "async function* f() {} / 2",
            "c ? x : async function f() {} / 2",
            "[async function f() {} / 2]",
            "async function <T>() {} / 2",
            "async function f(a = {}) {} / 2",
            "x + async /* c */ function f() {} / 2",
        ] {
            assert!(island_divides(src), "{src:?}");
            assert!(
                divides(src, ScanStart::Interpolation),
                "{src:?} interpolated"
            );
        }
        for src in [
            "async function () {} / 2",
            "x + async function () {} / 2",
            "f(async function () {} / 2)",
            "async function (a = {}) {} / 2",
            // a line break after `async` ends the statement it is, a comment's included
            "async\nfunction f() {} / 2",
            "async // c\nfunction f() {} / 2",
            // a property named `async` is no keyword
            "x.async function f() {} / 2",
        ] {
            assert!(!island_divides(src), "{src:?}");
            assert!(
                !divides(src, ScanStart::Interpolation),
                "{src:?} interpolated"
            );
        }
    }

    #[test]
    fn a_class_heritage_object_is_an_object_literal() {
        // The heritage's `{` is an object literal, so the class's own context is still
        // open when its body closes.
        assert!(!island_divides("class extends {}.x {} / 2"));
        assert!(!island_divides("class A extends {}.x {} / 2"));
        assert!(island_divides("x + class extends {}.x {} / 2"));
        assert!(island_divides("x + class A extends {}.x {} / 2"));
        assert!(island_divides("x + class extends {} {} / 2"));
        assert!(!island_divides("class A<T> extends {}.x {} / 2"));
        assert!(island_divides("x + class A<T> extends {}.x {} / 2"));
        // A type parameter's constraint is no heritage: acorn-typescript's tokenizer takes
        // that `{` for a block, which pops the function's context with it.
        assert!(!island_divides("x + function <T extends {}>() {} / 2"));
        assert!(island_divides("x + class A<T extends {}> {} / 2"));
    }

    #[test]
    fn an_interpolation_reads_its_first_function_as_an_expression() {
        // Inside a template's `${`, the token before the keyword is the `${`.
        assert!(divides("function () {} / 2", ScanStart::Interpolation));
        assert!(divides(
            "c ? d : function () {} / 2",
            ScanStart::Interpolation
        ));
    }

    #[test]
    fn a_block_ends_none() {
        for src in [
            "() => { if (c) {} /}/ }",
            "() => { function f() {} /}/ }",
            "() => { a; {} /}/ }",
            "() => { a; function f() {} /}/.test(s) }",
            "() => { return\nfunction f() {}\n/}/.test(s) }",
            "() => { switch (a) { case 1: {} } /}/ }",
            "() => { switch (a) { case 1: {} /}/.test(s) } }",
            "() => { l: {} /}/.test(s) }",
            "() => { a?.b; l: {} /}/.test(s) }",
            "() => { try {} finally {} /}/ }",
            "() => { return // c\n{} /}/.test(s) }",
            "() => { return /* c\n */ {} /}/.test(s) }",
            "(function* () { yield\n{}\n/}/.test(s) })",
            "(a, b) => {} /}/",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
    }

    #[test]
    fn a_brace_at_statement_level_ends_none() {
        // Where a statement may begin, acorn's parser re-reads the tokenizer's division as a
        // regex, so a brace the tokenizer takes for an expression's is still followed by one.
        for src in [
            // a block after a statement that ended without its `;`
            "() => { a\n{} /}/.test(s) }",
            "() => { a = b\n{} /}/.test(s) }",
            "function () { a\n{} /}/.test(s) }",
            // TypeScript: a return type's `:` pops the function's context, and a declaration's
            // body follows a name or an `=`
            "() => { function f(): void {}\n/}/.test(s) }",
            "() => { function f(): string {}\n/[{]/.test(s) }",
            "() => { enum E { A }\n/}/.test(s) }",
            "() => { interface I {}\n/}/.test(s) }",
            "() => { namespace N {}\n/}/.test(s) }",
            "() => { type T = {}\n/}/.test(s) }",
            // inside a brace the tokenizer took for an object literal, and a class body
            "() => { namespace N { function f(): void {}\n/}/.test(s) } }",
            "x + class { static { a\n{} /}/.test(s) } }",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
        // The same answer where the grammar has a division, and Svelte divides.
        for src in [
            "() => { x = {} / 2 }",
            "() => { x = function () {} / 2 }",
            "() => { x = async function f() {} / 2 }",
            "(function* () { yield {} / 2; })",
            "(async function () { await {} / 2; })",
            "(function* () { yield x + function () {} / 2; })",
            "(async function () { await x + function () {} / 2; })",
            "x + class { a = {} / 2 }",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
        // A class's heritage is at the level its keyword is.
        assert!(!island_divides("() => { class A extends {} / 2 {} }"));
    }

    #[test]
    fn a_for_headers_object_literal_reads_as_the_tokenizers_block() {
        // acorn's parser overrides its tokenizer for an object literal after a `for`
        // header's `;` or its `of` and a line break; the walk keeps the tokenizer's block,
        // where Svelte divides.
        for src in [
            "() => { for (;{} / 2;) {} }",
            "() => { for (const x of\n{} / 2) {} }",
        ] {
            assert!(!island_divides(src), "{src:?}");
        }
        // On `of`'s own line the tokenizer has an object literal too.
        assert!(island_divides("() => { for (const x of {} / 2) {} }"));
    }

    #[test]
    fn a_brace_opened_before_the_walk_ends_none() {
        // The walk cannot see the `{`: the scan began inside it.
        assert!(!closes(b"a } / 2", 2, 0, ScanStart::Interpolation));
        assert!(!closes(b"a } / 2", 2, 0, ScanStart::Expression));
    }

    #[test]
    fn a_brace_inside_a_literal_is_no_token_of_the_walk() {
        // The asked offset is a `}` inside a string, or template text; the walk steps over
        // both whole.
        assert!(!closes(b"'{}' / 2", 2, 0, ScanStart::Expression));
        assert!(!closes(b"`{}` / 2", 2, 0, ScanStart::Expression));
        assert!(!closes(b"`${a}{}` / 2", 6, 0, ScanStart::Expression));
    }

    #[test]
    fn comments_and_line_breaks_are_transparent() {
        assert!(island_divides("x + {} /* c */ / 2"));
        assert!(island_divides("x + /* { */ {} / 2"));
        assert!(island_divides("x + // {\n{} / 2"));
        assert!(!island_divides("/* c */ function () {} / 2"));
        // A comment between the `}` and the `/` asked about.
        let src = b"x + {} // c\n/ 2";
        assert!(closes(src, 5, 0, ScanStart::Expression));
    }

    /// [`island_divides`] for the LAST `}` a `/` follows.
    fn last_divides(src: &str) -> bool {
        let rbrace = braces_before_a_slash(src)
            .next_back()
            .expect("a `}` before a `/` to ask about");
        closes(src.as_bytes(), rbrace, 0, ScanStart::Expression)
    }

    #[test]
    fn the_walk_reads_its_own_earlier_slashes_as_it_answers() {
        // An earlier `} /` in the region is read by the same contexts, so the tokens after
        // it are the ones the scan read.
        for src in [
            "[{} / 1, {} / 2]",
            "{} / {} / 2",
            "x + function () {} / {} / 2",
            "[/a/ / 1, {} / 2]",
            "`${a}` + f<T> / {} / 2",
        ] {
            assert!(last_divides(src), "{src:?}");
        }
        // One that opens a regex swallows what follows it.
        assert!(!last_divides("function () {} / {} / 2"));
    }

    #[test]
    fn a_template_literal_is_tokenized_in_line() {
        for src in [
            "`${{} / 1}` + {} / 2",
            "[`${{} / 1}`, {} / 2]",
            "`${`${{} / 1}`}` + {} / 2",
            "`a${b}c${{} / 1}d` + {} / 2",
            "`\\${` + {} / 2",
            "`${function () {} / 1}` + {} / 2",
            "[() => { x = `${{} / 1}` }, {} / 2]",
        ] {
            assert!(last_divides(src), "{src:?}");
        }
        // The answer inside an interpolation is the one a walk beginning there gives.
        let src = "x + `${function () {} / 1}`";
        let rbrace = braces_before_a_slash(src)
            .next()
            .expect("a `}` before a `/`");
        let interpolation = src.bytes().position(|b| b == b'$').expect("a `${`") + 2;
        assert!(closes(src.as_bytes(), rbrace, 0, ScanStart::Expression));
        assert!(closes(
            src.as_bytes(),
            rbrace,
            interpolation,
            ScanStart::Interpolation
        ));
    }

    #[test]
    fn template_nesting_is_walked_once() {
        // Each level holds a `} /` after the template nested in it. A walk that re-scanned
        // a template it passes — asking again about each `} /` inside — would double its
        // work per level, and this depth would not finish.
        let mut src = String::from("{} / 1");
        for _ in 0..200 {
            src = format!("`${{{src}}}` + {{}} / 1");
        }
        assert!(last_divides(&src));
    }

    #[test]
    fn a_non_null_run_leaves_the_question_the_braces() {
        // TypeScript's postfix `!`, glued to the `}`.
        let bang = |src: &str| {
            let rbrace = src
                .bytes()
                .zip(src.bytes().skip(1))
                .position(|pair| pair == (b'}', b'!'))
                .expect("a `}!` to ask about");
            closes(src.as_bytes(), rbrace, 0, ScanStart::Expression)
        };
        for src in [
            "{}! / 2",
            "{}!! / 2",
            "x + function () {}! / 2",
            // a function or class body ends an operand before a `!`, whatever the tokenizer
            // took its keyword for
            "function () {}! / 2",
            "class {}! / 2",
            "x + async function () {}! / 2",
            "c ? x : function () {}! / 2",
            "[c ? x : function () {}! / 2]",
            "function () {}!! / 2",
        ] {
            assert!(bang(src), "{src:?}");
        }
        for src in [
            // an arrow's body is a block
            "() => {}! / 2",
            // a statement's `}` and a prefix `!`
            "() => { function f() {}!/}/.test(s) }",
            "() => { if (c) {}!/}/.test(s) }",
            "() => { x = function () {}! / 2 }",
        ] {
            assert!(!bang(src), "{src:?}");
        }
        // A run on the brace's line, past whitespace and one-line block comments, is one
        // the scan steps over too.
        assert!(closes(b"{} /* c */! / 2", 1, 0, ScanStart::Expression));
        assert!(closes(b"{} ! / 2", 1, 0, ScanStart::Expression));
        for src in [
            "function () {} /* c */! / 2",
            "function () {}/* c */ /* d */! / 2",
            "function () {} /* c */ ! / 2",
            "function () {} ! ! / 2",
        ] {
            assert!(
                closes(src.as_bytes(), 13, 0, ScanStart::Expression),
                "{src:?}"
            );
        }
        // Not one after a line break, a comment that spans lines, or a line comment: a
        // prefix operator, whose brace the scan never asks about.
        for src in [
            "function () {}\n! / 2",
            "function () {} /* c\n */! / 2",
            "function () {} // c\n! / 2",
            "function () {}\n/* c */ ! / 2",
        ] {
            assert!(
                !closes(src.as_bytes(), 13, 0, ScanStart::Expression),
                "{src:?}"
            );
        }
        // An earlier `}!` the walk passes reads the same way.
        assert!(last_divides("{}! / {} / 2"));
        assert!(last_divides("function () {}! / {} / 2"));
        assert!(last_divides("{} /* c */! / {} / 2"));
        // A `!` with a space before it on the brace's line is postfix too, to the scan and
        // the walk alike; after a line break it is a prefix operator to both, and the walk
        // reads a regex after it.
        assert!(last_divides("{} ! / {} / 2"));
        assert!(!last_divides("{}\n! / {} / 2"));
    }

    #[test]
    fn a_resumed_walk_answers_as_a_fresh_one() {
        // A scan asks about each `}` + `/` of a region in turn, handing back the walk the
        // last ask left: every answer is the one a walk from the region's start gives.
        for src in [
            "[{} / 1, {} / 2, x + function () {} / 3, function () {} / 4]",
            "{} / {} / 2 + c ? d : function () {} / 5",
            "`${{} / 1}` + {} / 2 + `a${`${function () {} / 3}`}b` + {} / 4",
            "() => { a\n{} /}/.test(s) } + {} / 2",
            "{}! / {} / 2 + function () {}! / {} / 3",
            "x + async function f() {} / async function () {} / 2",
            "x + class extends {} {} / {} / 2",
            "{ a: {} / 1, b: () => { x = {} / 2 }, c: {} / 3 } / 4",
            "'}' / {} / 1 + /}/ / {} / 2",
            "f<T> / {} / 1 + {} / f<T> / 2",
        ] {
            for start in [ScanStart::Expression, ScanStart::Interpolation] {
                let mut walk = ScanWalk::default();
                // Twice over: the second pass begins with a walk left past its first brace,
                // which is not one to resume.
                for rbrace in braces_before_a_slash(src).chain(braces_before_a_slash(src)) {
                    let fresh = closes(src.as_bytes(), rbrace, 0, start);
                    let resumed =
                        closes_braced_operand(src.as_bytes(), rbrace, 0, start, &mut walk);
                    assert_eq!(resumed, fresh, "{src:?} at {rbrace}");
                }
            }
        }
        // Nor is a walk begun for another region: from its `function`, this one reads a
        // regex after the body, which swallows the object literal.
        let src = b"x + function () {} / {} / 2";
        let mut walk = ScanWalk::default();
        assert!(closes_braced_operand(
            src,
            17,
            0,
            ScanStart::Expression,
            &mut walk
        ));
        assert!(!closes_braced_operand(
            src,
            22,
            4,
            ScanStart::Expression,
            &mut walk
        ));
        // Nor one begun as another kind of region: inside an interpolation the body ends an
        // operand, and as a whole expression the same bytes open on a statement's keyword.
        let src = b"function () {} / 2 + {} / 3";
        let mut walk = ScanWalk::default();
        assert!(closes_braced_operand(
            src,
            13,
            0,
            ScanStart::Interpolation,
            &mut walk
        ));
        assert!(!closes_braced_operand(
            src,
            22,
            0,
            ScanStart::Expression,
            &mut walk
        ));
    }

    #[test]
    fn a_region_of_many_braced_operands_is_walked_once() {
        // Asked about every `}` in turn with the walk handed back, the region is tokenized
        // once. Walked from its start at each ask, this many pairs would not finish.
        let pairs = 200_000;
        let src = format!("[{}]", vec!["{} / 1"; pairs].join(", "));
        let mut walk = ScanWalk::default();
        let mut divided = 0;
        for rbrace in braces_before_a_slash(&src) {
            divided += usize::from(closes_braced_operand(
                src.as_bytes(),
                rbrace,
                0,
                ScanStart::Expression,
                &mut walk,
            ));
        }
        assert_eq!(divided, pairs);
    }

    /// The grammar reading's answer for the first `}` a `/` follows, the walk starting at
    /// byte 0 of a region that begins as an expression.
    fn grammar_divides(src: &str) -> Option<bool> {
        let rbrace = braces_before_a_slash(src)
            .next()
            .expect("a `}` before a `/` to ask about");
        super::closes_braced_operand_in_grammar::<true>(
            src.as_bytes(),
            rbrace,
            0,
            ScanStart::Expression,
            &mut ScanWalk::default(),
        )
    }

    #[test]
    fn the_grammar_reads_a_brace_by_its_opener() {
        // An operand's brace: a literal where an expression or a type may begin, and a
        // function or class expression's body — wherever acorn's tokenizer takes it.
        for src in [
            "({} / 2)",
            "(a = { b: 1 } / 2)",
            "(function () {} / 2)",
            "(c ? x : function () {} / 2)",
            "(async function () {} / 2)",
            "(class extends B {} / 2)",
            "(function (): { a: 1 } {} / 2)",
            "(x as {} / 2)",
            "(x satisfies { a: 1 } / 2)",
            "(() => { x = {} / 2 })",
            "(() => { return {} / 2 })",
            "(() => { x = function () {} / 2 })",
            "(class { m(): number { x = {} / 2 } })",
            "`${{} / 2}`",
        ] {
            assert_eq!(grammar_divides(src), Some(true), "{src:?}");
        }
        // A statement's brace: a block, an arrow's body, a declaration's body.
        for src in [
            "(() => { if (c) {} /re/ })",
            "(() => { {} /re/ })",
            "(() => { a\n{} /re/ })",
            "(() => { l: {} /re/ })",
            "(() => { function f() {} /re/ })",
            "(() => { function f(): {} {} /re/ })",
            "(() => { class A {} /re/ })",
            "(() => { enum E {} /re/ })",
            "(() => { return\n{} /re/ })",
            "(() => { x => {}\n/re/ })",
            // A method's body after its return type.
            "(class { m(): number { if (c) {} /re/ } })",
            "(class { m(): number { {} /re/ } })",
            "({ m(): number { {} /re/ } })",
            "(class { m(): { a: 1 } { {} /re/ } })",
            "(class { get a(): A[] { {} /re/ } })",
            "(class { m(x): x is A { {} /re/ } })",
            "(class extends B { m(): number { {} /re/ } })",
        ] {
            assert_eq!(grammar_divides(src), Some(false), "{src:?}");
        }
        // A brace the walk cannot place, and an object or type literal at statement level
        // before a line break.
        for src in [
            "(() => { interface I<T> {} /re/ })",
            "(() => { type T = {}\n/re/ })",
            "(() => { x = {}\n/ 2 })",
            "(() => { default {} /re/ })",
        ] {
            assert_eq!(grammar_divides(src), None, "{src:?}");
        }
    }
}
