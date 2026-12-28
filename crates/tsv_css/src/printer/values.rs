//! CSS value printing
//!
//! Handles printing of all CSS value types:
//! - Simple values (identifiers, strings, dimensions, colors)
//! - Compound values (lists, functions)
//! - Semantic formatting with source fidelity
//!
//! ## Architecture
//!
//! This module uses a doc-first approach where all formatting logic lives in
//! `build_*_doc()` methods. The `print_*` methods are thin wrappers that call
//! the corresponding doc builder and write the result.
//!
//! The main entry point is `build_css_value_doc()`, which dispatches to
//! specialized doc builders for each value type.

use super::{Printer, value_normalization};
use crate::ast::{Color, CssValue, StringCooked};
use crate::lexer::hyphen_starts_own_token;
use crate::number::sign_starts_number;
use crate::url::{opens_url, trim_url_raw, url_holds_opener};
use std::borrow::Cow;
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};
use tsv_lang::printing::format_string_literal;

/// A value operator's kind, read back off the single byte
/// `parser::value::operators::split_value_run` emitted as a
/// [`CssValue::Operator`].
///
/// The kind is what the separator rule turns on, and it is not stored on the node: the
/// byte IS the kind, so reading it at print time keeps the AST at one field (the
/// span-for-verbatim idiom every other leaf takes).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ValueOperator {
    /// `/` — a division. Glued or spaced by its neighbours' kinds.
    Division,
    /// `*` — a multiplication. Always spaced.
    Multiplication,
    /// `+` — an addition. Like `Division`, but reached by a different disjunct.
    Addition,
    /// `-` — a subtraction. Never spaced by tsv where the author glued it.
    Subtraction,
    /// `:` — a key/value colon inside a group. Never spaced *before*; the space after it
    /// is the colon's own, not a separator.
    Colon,
}

impl ValueOperator {
    /// The operator this member is, or `None` when the member is an operand.
    fn of(value: &CssValue, source: &str) -> Option<Self> {
        let CssValue::Operator { span } = value else {
            return None;
        };
        match span.text(source).as_bytes() {
            [b'/'] => Some(Self::Division),
            [b'*'] => Some(Self::Multiplication),
            [b'+'] => Some(Self::Addition),
            [b'-'] => Some(Self::Subtraction),
            [b':'] => Some(Self::Colon),
            // Unreachable: the value splitter is the only producer of the node and emits
            // one of the five above. Reading an operand rather than defaulting to a kind
            // keeps the conservative answer (an ordinary member gap) if it ever isn't.
            _ => {
                debug_assert!(false, "a CssValue::Operator over {:?}", span.text(source));
                None
            }
        }
    }

    /// Is this one of the `<calc-sum>` operators css-values-4 requires whitespace around
    /// — the pair prettier prints exactly as authored inside `calc()`?
    const fn is_sum(self) -> bool {
        matches!(self, Self::Addition | Self::Subtraction)
    }
}

/// Where in the document a value sits, as its separator rule reads it — the part of
/// [`ValueCtx`] that is fixed before the value is reached and does not change as the
/// recursion descends.
///
/// prettier asks both of these of the *path* (`getPropOfDeclNode`, `insideAtRuleNode`),
/// walking up from the node. tsv has no path, so the printer parks the answers for the
/// declaration's duration (`Printer::value_scope`) instead of threading them through
/// every doc builder.
#[derive(Clone, Copy, Default)]
pub(super) struct ValueScope {
    /// The declaration is `font` or a custom property, whose glued `/` beside a font-size
    /// operand stays glued (prettier's §"Formatting `font` property", `isPossibleFontSize`).
    pub(super) font_shorthand: bool,
    /// The declaration sits in an `@utility` block, where a word followed by `*` is
    /// glued — Tailwind's `--value(--tab-size-*)`.
    pub(super) in_utility_at_rule: bool,
    /// The declaration's whole value is one `{…}` block (`--x: { color: red; }`), and
    /// this is its span. css-syntax-3 singles that block out ("a top-level {}-block is
    /// only allowed as the entire value of a non-custom property"), and prettier never
    /// grades it at the value level — it reads the declaration as a nested rule, or
    /// throws — so its own braces keep their authored gaps where a brace *inside* a
    /// value is glued to its interior. `css/values/variables/block_value_*`.
    pub(super) whole_value_block: Option<Span>,
    /// The declaration's value holds a comment, so its members may be comments, and a string
    /// glued to another word has its quotes normalized as the value's other strings do.
    pub(super) holds_comment: bool,
}

/// What a value's surroundings contribute to its separator rule: its [`ValueScope`] plus
/// what the value recursion sets at each function and group it enters.
#[derive(Clone, Copy)]
pub(super) struct ValueCtx {
    /// Fixed before the value is reached.
    pub(super) scope: ValueScope,
    /// The nearest enclosing function, where its name changes the gap rule.
    pub(super) nearest: NearestFunction,
    /// The members are a math expression: the nearest enclosing named function is a math
    /// function ([`FunctionName::Math`], or `calc()`), or an arbitrary substitution
    /// function ([`FunctionName::Substitution`]) or a nameless group inside one. Its `+` / `-` gaps
    /// print as authored, because css-values-4 requires whitespace on both sides of those
    /// two in every `<calc-sum>`, so the gap is the difference between a valid declaration
    /// and an invalid one and a formatter must not invent or remove one. ⚠️ Wider than
    /// prettier, which keeps the gap only under the nearest `calc()`
    /// (`css/values/functions/math_function_sum_gap_prettier_divergence`).
    pub(super) in_math: bool,
    /// Which list the members are, where that changes their gap rule. Cleared to
    /// [`MemberList::Plain`] at every function and group.
    pub(super) members: MemberList,
}

/// The nearest enclosing function, as the gap rule reads it ([`ValueCtx::nearest`]) — one
/// axis, since a function has one name. Each is prettier's `insideValueFunctionNode` or
/// its colour-adjuster cousin, whose answers rest on the closest `value-func` alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NearestFunction {
    /// None, or one whose name the gap rule does not read.
    Other,
    /// `calc()` — prettier's `insideValueFunctionNode(path, "calc")`, whose `findAncestor`
    /// stops at the closest `value-func`. It takes prettier's "Formatting `/`, `+`, `-`
    /// sign" arm out, so a glued `/` is spaced. A named function nested inside `calc()`
    /// clears it, a nameless group (no `value-func` of its own) keeps it. The `+` / `-`
    /// gap is [`ValueCtx::in_math`]'s.
    Calc,
    /// `type()` — prettier's `insideValueFunctionNode(path, "type")`. Its `<syntax>`
    /// argument's `+` multiplier stays glued where the author glued it: css-values-5
    /// forbids whitespace before a `<syntax-multiplier>`, so a space there makes the
    /// `<syntax>` invalid. Cleared and kept like [`Self::Calc`].
    Type,
    /// One of prettier's colour adjusters (`isColorAdjusterFuncNode`), which takes a head
    /// sign's rule out inside a group of its own. ⚠️ Unlike [`Self::Calc`] this is a
    /// PARENT test: prettier reads `path.grandparent` — the function whose paren group
    /// holds this very comma group — so a nameless group nested inside an adjuster
    /// clears it.
    ColorAdjuster,
}

/// Which list a value's members are, as their gap rule reads it ([`ValueCtx::members`]) —
/// one axis, since a member list is at most one of these.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum MemberList {
    /// Any other member list.
    Plain,
    /// One item's of a broken comma list, whose layout turns on the item being more than
    /// one word.
    CommaItem,
    /// A grid property's TOP-LEVEL members (`Printer::is_grid_row_property`) — prettier's
    /// `isGridValue`, whose `parentNode.type === "value-value"` reaches no deeper, and whose
    /// arm answers every gap there ahead of the operator arm.
    GridRows,
}

impl ValueCtx {
    /// The context a function's arguments inherit: the function bits are rewritten at
    /// each level by the caller, which decides what a nameless group keeps, and the
    /// member-list role belongs to the list's own members.
    fn within_function(self, nearest: NearestFunction, in_math: bool) -> Self {
        Self {
            nearest,
            in_math,
            members: MemberList::Plain,
            ..self
        }
    }
}

/// What a named function's name is, as [`Printer::build_value_function_doc`] reads it —
/// answered by [`classify_function_name`], so one look at the name answers every
/// question the function printer asks of it.
///
/// Two recognitions with different rules meet here. `calc`, `type`, `url` and `var` are
/// grammar keywords: function names are ASCII case-insensitive ("like keywords, function
/// names are ASCII case-insensitive" — css-values-4 §"Functional Notations"), and a name
/// may be escape-spelled (`\75 rl(` is a `url()`). The value subtree stores the author's
/// own bytes (`CssValue::Function::name_span`), so recognition — not emission — is where
/// an escape is resolved. The colour adjusters, the math functions and the substitution
/// functions are read from the name **verbatim** (ASCII case aside): the adjusters are
/// prettier's own table, whose value parser hands back the author's bytes, so an
/// escape-spelled `\72 gb(` is no `rgb` on either side (measured); the math and
/// substitution sets follow the same reading. Every keyword in every set is distinct, so
/// a name is at most one of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FunctionName {
    /// None of the names below.
    Other,
    /// `calc()`, verbatim or escape-spelled — [`NearestFunction::Calc`], and math.
    Calc,
    /// `type()`, verbatim or escape-spelled — [`NearestFunction::Type`].
    Type,
    /// `url()`, verbatim or escape-spelled — opaque, printed by its own arm.
    Url,
    /// `var()` spelled verbatim: the empty-fallback arm's, and a substitution function.
    Var,
    /// `var()` escape-spelled (`\76 ar(`): the empty-fallback arm's, but — read verbatim —
    /// no substitution function.
    EscapedVar,
    /// One of prettier's colour adjusters (`colorAdjusterFunctions`,
    /// `src/language-css/utilities/index.js`; `isColorAdjusterFuncNode` lowercases the
    /// node's value before probing) — the colour-component functions a head `+` / `-` is
    /// an ADJUSTMENT inside of rather than an operator. [`NearestFunction::ColorAdjuster`].
    ColorAdjuster,
    /// A math function ([`ValueCtx::in_math`]): css-values-4's (§Mathematical
    /// Expressions, `calc()` aside — it is [`Self::Calc`]) and css-values-5's
    /// (`progress()`, `random()`, `calc-mix()`, `calc-interpolate()`). Every one takes
    /// `<calc-sum>` arguments, where a `+` / `-` needs whitespace on both sides.
    Math,
    /// An arbitrary substitution function other than a verbatim `var()` — `env()`
    /// (css-env), `attr()` / `if()` / `inherit()` / `random-item()` (css-values-5), or a
    /// `--dashed()` custom function (css-mixins). Its arguments are substituted into the
    /// value around it before that value is parsed, so inside a math function its
    /// fallback is math too ([`ValueCtx::in_math`]).
    Substitution,
}

impl FunctionName {
    /// The nearest-function bit a named function with this name sets.
    fn nearest(self) -> NearestFunction {
        match self {
            Self::Calc => NearestFunction::Calc,
            Self::Type => NearestFunction::Type,
            Self::ColorAdjuster => NearestFunction::ColorAdjuster,
            _ => NearestFunction::Other,
        }
    }

    /// Are this function's arguments math, given whether its parent's are? A math
    /// function opens math, a substitution function keeps its parent's, any other named
    /// function closes it.
    fn in_math(self, parent_in_math: bool) -> bool {
        match self {
            Self::Calc | Self::Math => true,
            Self::Var | Self::Substitution => parent_in_math,
            _ => false,
        }
    }
}

/// Classify a function name ([`FunctionName`]) — asked of every named function node the
/// printer meets. Always inlined: [`Printer::build_value_function_doc`] asks it at the
/// top of every function node and again in its rare `var` arm, and with two call sites
/// the compiler would otherwise move it out of line on the hot one too.
///
/// One lookup answers every verbatim keyword, whatever the name: its bytes read a word at
/// a time from the document, folded to lowercase a word at a time, and hashed into a table
/// built at compile time whose slot holds the one keyword the name can be
/// ([`classify_verbatim_name`], [`NameWordTable`]) — no per-byte loop, no dispatch on the
/// length or the first byte. What misses it is a `--dashed` name, or a name that could still
/// be an escape-spelled grammar keyword. An escape spends at least two bytes on the one
/// character it spells, so a decoded spelling of a keyword is always LONGER than it — an
/// exact-length miss is final — and a longer name's first decoded character is either its
/// first byte verbatim or an escape's `\`, so only a first byte that is `\` or opens `calc` /
/// `type` / `url` / `var` reaches the escape walk, which is outlined and cold
/// ([`classify_escaped_function_name`]).
///
/// Since the value classifier reads postcss's word rather than the spec's ident sequence
/// (`parser::value::is_function_name`), a name that survives the first-byte test is two
/// things rather than one: an escape-spelled name, from an `@import` prelude or from that
/// classifier, and a name carrying the punctuation a word admits (`u/rl`, `url/`). Only
/// the first can match, and the walk settles it — it requires a `\` in the name before it
/// decodes anything, so `url/(a.png)` stays the generic function prettier also prints.
#[expect(clippy::inline_always)]
#[inline(always)]
fn classify_function_name(source: &str, name_span: Span) -> FunctionName {
    let name = name_span.text(source);
    let bytes = name.as_bytes();
    if bytes.len() <= NAME_WORD_BYTES {
        let verbatim = classify_verbatim_name(source.as_bytes(), name_span.start_usize(), bytes);
        if verbatim != FunctionName::Other {
            return verbatim;
        }
    }
    match bytes.first() {
        Some(b'-') if bytes.get(1) == Some(&b'-') => FunctionName::Substitution,
        Some(b'\\' | b'c' | b'C' | b't' | b'T' | b'u' | b'U' | b'v' | b'V') => {
            classify_escaped_function_name(name)
        }
        _ => FunctionName::Other,
    }
}

/// Does a function of this name keep its arguments on one line whatever their width? A `url()`
/// does, and a `var()` whose arguments end in a comma — the two
/// [`Printer::build_value_function_doc`] answers flat.
#[inline(never)]
pub(super) fn function_stays_flat(name: &str, closing_comma: bool) -> bool {
    match classify_function_name(name, Span::new(0, name.len() as u32)) {
        FunctionName::Url => true,
        FunctionName::Var | FunctionName::EscapedVar => closing_comma,
        _ => false,
    }
}

/// The longest name [`classify_function_name`] reads as words: the longest verbatim
/// keyword, `calc-interpolate`. A longer name is no keyword verbatim.
const NAME_WORD_BYTES: usize = 16;

/// What covers a name's word past the name's end, in every lane, so the hash and the
/// first-word compare read the name alone and not the bytes after it. It is the length
/// compare ([`NameWordTable::classify`]) that refuses a keyword followed by more bytes, NUL
/// included; `0xFF`, which occurs in no UTF-8 text, only adds that the cover can never
/// spell a byte of a name either.
const NAME_WORD_PAD: u64 = u64::MAX;

/// `word` with every lane from lane `n` up covered by [`NAME_WORD_PAD`]; nothing covered at
/// `n >= 8`, where the `8 * n` bit shift overflows the word and `checked_shl` answers none.
#[inline]
fn pad_name_word(word: u64, n: usize) -> u64 {
    word | NAME_WORD_PAD.checked_shl(8 * n as u32).unwrap_or(0)
}

/// The verbatim keyword class of `name`, at `start` in `host` and at most
/// [`NAME_WORD_BYTES`] long ([`NameWordTable::classify`]).
///
/// The name is read from the HOST — the sixteen bytes from its start, two word loads, the
/// lanes past its end covered by the classifier — where copying a run-time length into a
/// padded buffer is a `memcpy` call. A name ends with a `(` and its arguments after it, so
/// only one within sixteen bytes of the document's end has no such window, and that one is
/// classified out of line ([`classify_verbatim_name_near_end`]).
#[expect(clippy::inline_always)]
#[inline(always)]
fn classify_verbatim_name(host: &[u8], start: usize, name: &[u8]) -> FunctionName {
    debug_assert_eq!(host.get(start..start + name.len()), Some(name));
    match host
        .get(start..)
        .and_then(<[u8]>::first_chunk::<NAME_WORD_BYTES>)
    {
        Some(window) => NAME_WORDS.classify(window, name.len()),
        None => classify_verbatim_name_near_end(name),
    }
}

/// [`classify_verbatim_name`] for a name within sixteen bytes of its host's end: the name
/// copied into a window of its own, the bytes after it ones the classifier covers.
#[cold]
#[inline(never)]
fn classify_verbatim_name_near_end(name: &[u8]) -> FunctionName {
    let mut window = [0; NAME_WORD_BYTES];
    window[..name.len()].copy_from_slice(name);
    NAME_WORDS.classify(&window, name.len())
}

/// Every verbatim keyword [`classify_function_name`] answers, by class, space-separated —
/// the one list; the table below is built from it.
const NAME_WORD_KEYWORDS: &[(FunctionName, &str)] = &[
    (FunctionName::Calc, "calc"),
    (FunctionName::Type, "type"),
    (FunctionName::Url, "url"),
    (FunctionName::Var, "var"),
    (
        FunctionName::ColorAdjuster,
        "red green blue alpha a rgb hue h saturation s lightness l whiteness w blackness b \
         tint shade blend blenda contrast hsl hsla hwb hwba",
    ),
    (
        FunctionName::Math,
        "min max clamp round mod rem sin cos tan asin acos atan atan2 pow sqrt hypot log exp \
         abs sign progress random calc-mix calc-interpolate",
    ),
    (
        FunctionName::Substitution,
        "env attr if inherit random-item",
    ),
];

/// [`NAME_WORD_KEYWORDS`] as a perfect hash, built at compile time.
/// A test build tolerates a collision ([`NameWordTable::build`]), so the multiplier's draw
/// still compiles to be run; the committed-multiplier test fails there instead.
static NAME_WORDS: NameWordTable = NameWordTable::build(NAME_WORD_KEYWORDS, !cfg!(test));

/// A perfect hash of the verbatim keywords over a name's FIRST word — its first eight bytes,
/// the lanes past a shorter name's end covered by [`NAME_WORD_PAD`], ASCII-lowercased a word
/// at a time (`swar::ascii_lowercase_word`, exact per lane: only `A`..=`Z` change, so the
/// pad and every other byte stay as they are). The first word tells every keyword apart —
/// the keywords longer than a word differ in their first eight bytes from each other and from
/// the eight-byte ones — so a name's slot ([`NameWordTable::slot`]) holds the one keyword it
/// can be, and a lookup is one multiply, one load and the compares, whatever the name.
///
/// A slot answers a name that matches its keyword's first word AND length — the length is
/// what refuses a name that only extends the keyword past its first word (`contrastx`) —
/// and then, only for a keyword longer than a word, its second word, folded the same way.
/// An empty slot holds no keyword's length and answers [`FunctionName::Other`].
struct NameWordTable {
    entries: [NameWordEntry; NameWordTable::SLOTS],
}

#[derive(Clone, Copy)]
struct NameWordEntry {
    /// The keyword's two words, folded and padded as a name's are.
    word: [u64; 2],
    /// The keyword's length; zero in an empty slot. The one name an empty slot can match is
    /// the empty one — a nameless group, whose all-pad first word may hash there — and it
    /// reads the slot's [`FunctionName::Other`], as it should.
    len: u8,
    class: FunctionName,
}

impl NameWordTable {
    /// The slot count's bits — the knob to raise as the keyword list grows: a draw that
    /// separates the keywords takes far more tries as the table fills.
    const SLOT_BITS: u32 = 8;
    const SLOTS: usize = 1 << Self::SLOT_BITS;

    /// The first draw of a `splitmix64` stream seeded at zero, each draw OR'd with 1 to make
    /// it odd, that sends every keyword's first word to a slot of its own — drawn by the
    /// ignored test `draw_name_word_multiplier`
    /// (`cargo test -p tsv_css --lib draw_name_word_multiplier -- --ignored --nocapture`;
    /// `--lib`, since a doctest build is no test build). [`Self::build`] proves it at
    /// compile time, so a keyword list it no longer separates fails the build until that
    /// test is run and its multiplier pasted here (a test build compiles regardless, so the
    /// draw can run, and `the_committed_multiplier_separates_every_keyword` fails in its
    /// place).
    const MULTIPLIER: u64 = 0x3505_b779_6bd1_a507;

    #[inline]
    const fn slot(first_word: u64) -> usize {
        Self::slot_under(first_word, Self::MULTIPLIER)
    }

    /// A first word's slot under `multiplier` — [`Self::slot`]'s hash, and the one the
    /// multiplier's draw tries.
    #[inline]
    const fn slot_under(first_word: u64, multiplier: u64) -> usize {
        (first_word.wrapping_mul(multiplier) >> (u64::BITS - Self::SLOT_BITS)) as usize
    }

    /// The table of `keywords`, refusing to build if two of them share a first word — which
    /// no multiplier can separate — and, when `refuse_collisions`, if two share a slot.
    const fn build(keywords: &[(FunctionName, &str)], refuse_collisions: bool) -> Self {
        let empty = NameWordEntry {
            word: [NAME_WORD_PAD; 2],
            len: 0,
            class: FunctionName::Other,
        };
        let mut entries = [empty; Self::SLOTS];
        let mut i = 0;
        while i < keywords.len() {
            let (class, list) = keywords[i];
            let list = list.as_bytes();
            let mut start = 0;
            while start < list.len() {
                let mut end = start;
                while end < list.len() && list[end] != b' ' {
                    end += 1;
                }
                let word = Self::keyword_word(list, start, end);
                let mut placed = 0;
                while placed < Self::SLOTS {
                    assert!(
                        entries[placed].len == 0 || entries[placed].word[0] != word[0],
                        "two function-name keywords share their first eight bytes: the \
                         table would need the second word in its hash"
                    );
                    placed += 1;
                }
                let slot = Self::slot(word[0]);
                assert!(
                    !refuse_collisions || entries[slot].len == 0,
                    "two function-name keywords share a slot: run `cargo test -p tsv_css --lib \
                     draw_name_word_multiplier -- --ignored --nocapture` and paste the \
                     multiplier it prints into `NameWordTable::MULTIPLIER`"
                );
                entries[slot] = NameWordEntry {
                    word,
                    len: (end - start) as u8,
                    class,
                };
                start = end + 1;
            }
            i += 1;
        }
        Self { entries }
    }

    /// The keyword `list[start..end]` as two words, at compile time, as [`Self::classify`]
    /// reads a name's. The keyword must already be its own fold — lowercase ASCII — and fit
    /// the two words, or the build fails.
    const fn keyword_word(list: &[u8], start: usize, end: usize) -> [u64; 2] {
        assert!(start < end && end - start <= NAME_WORD_BYTES);
        let mut word = [NAME_WORD_PAD; 2];
        let mut i = start;
        while i < end {
            let b = list[i];
            assert!(b.is_ascii_graphic() && !b.is_ascii_uppercase());
            let lane = i - start;
            let shift = 8 * (lane % 8);
            word[lane / 8] = (word[lane / 8] & !(0xFF << shift)) | ((b as u64) << shift);
            i += 1;
        }
        word
    }

    /// The class of the name of `len` bytes, at most [`NAME_WORD_BYTES`], that starts
    /// `window`; the bytes past it are covered by [`NAME_WORD_PAD`] before they are read.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    fn classify(&self, window: &[u8; NAME_WORD_BYTES], len: usize) -> FunctionName {
        debug_assert!(len <= NAME_WORD_BYTES);
        let (lo, hi) = window.split_at(8);
        let word = |half: &[u8]| u64::from_le_bytes(half.try_into().unwrap_or_default());
        let (lo, hi) = (word(lo), word(hi));
        let fold = tsv_lang::swar::ascii_lowercase_word;
        let lo = fold(pad_name_word(lo, len));
        let entry = &self.entries[Self::slot(lo)];
        if entry.word[0] != lo || usize::from(entry.len) != len {
            return FunctionName::Other;
        }
        if len > 8 && entry.word[1] != fold(pad_name_word(hi, len - 8)) {
            return FunctionName::Other;
        }
        entry.class
    }
}

/// The escaped tail of [`classify_function_name`]: is `name` an escape-spelled `calc`,
/// `type`, `url` or `var`? Outlined and cold, so the escape walk stays off every function
/// value's path. The walk compares the name as it decodes
/// (`escapes::decodes_to_ascii_ignore_case`) rather than decoding it into a `String`
/// first: the same verdict, with nothing allocated on a path no corpus reaches.
#[cold]
#[inline(never)]
fn classify_escaped_function_name(name: &str) -> FunctionName {
    let bytes = name.as_bytes();
    if !bytes.contains(&b'\\') {
        return FunctionName::Other;
    }
    [
        ("calc", FunctionName::Calc),
        ("type", FunctionName::Type),
        ("url", FunctionName::Url),
        ("var", FunctionName::EscapedVar),
    ]
    .into_iter()
    .find(|(kw, _)| {
        let kw = kw.as_bytes();
        bytes.len() > kw.len()
            && (bytes[0].eq_ignore_ascii_case(&kw[0]) || bytes[0] == b'\\')
            && crate::escapes::decodes_to_ascii_ignore_case(name, kw)
    })
    .map_or(FunctionName::Other, |(_, class)| class)
}

/// Is this member one of prettier's `value-word`s — the kind that makes an adjacent
/// operator take a space?
///
/// A named or hex colour is one: postcss gives `red` and `#fff` a `value-word` node and
/// only flags them, where tsv folds the flag into the node kind. An `rgb()` / `hsl()`
/// colour is a **function** there, so it answers [`is_func_member`] instead.
fn is_word_member(value: &CssValue) -> bool {
    matches!(
        value,
        CssValue::Identifier { .. }
            | CssValue::Color {
                color: Color::Named | Color::Hex,
                ..
            }
    )
}

/// Is this member one of prettier's `value-number`s, or a hex colour — the two the
/// colour-adjuster gate accepts after its head sign?
///
/// prettier asks `iNextNode.type === "value-number" || iNextNode.isHex`. A unit or a `%`
/// rides the number node there (`20%`, `5px` are both `value-number`, measured), which is
/// exactly what tsv's [`CssValue::Dimension`] is, and the `isHex` flag postcss puts on a
/// word is the [`Color::Hex`] tsv folds into the node kind.
fn is_number_or_hex_member(value: &CssValue) -> bool {
    matches!(
        value,
        CssValue::Dimension { .. }
            | CssValue::Color {
                color: Color::Hex,
                ..
            }
    )
}

/// Is this member one of prettier's `value-func`s?
///
/// ⚠️ A **nameless** group is not: postcss gives `(1.5)` a `value-paren_group`, a node
/// neither this nor [`is_word_member`] claims, and the whole of the operator-before-group
/// rule turns on that. A colour *function* is one, tsv having folded it into `Color`.
#[inline]
fn is_func_member(value: &CssValue, source: &str) -> bool {
    match value {
        CssValue::Function { name_span, .. } => !name_span.text(source).is_empty(),
        CssValue::Color {
            color: Color::Rgb { .. } | Color::Hsl { .. },
            ..
        } => true,
        CssValue::SupportsCondition { .. } => true,
        _ => false,
    }
}

/// Can this member break across lines — a function or a parenthesized group, the operand
/// [`Printer::value_gap_joins_operator`] folds its operator into? A nameless group counts
/// here where [`is_func_member`] declines it: the question is the doc's shape, not
/// prettier's node kind.
fn can_break_member(value: &CssValue) -> bool {
    matches!(
        value,
        CssValue::Function { .. }
            | CssValue::Color {
                color: Color::Rgb { .. } | Color::Hsl { .. },
                ..
            }
            | CssValue::SupportsCondition { .. }
    )
}

/// Could this member stand where a `font` shorthand's font-size does — prettier's
/// `isPossibleFontSize`, the operand its `/` carve-out keys on?
fn is_possible_font_size(value: &CssValue, source: &str) -> bool {
    match value {
        CssValue::Dimension { .. } => true,
        CssValue::Function { name_span, .. } => {
            let name = name_span.text(source);
            ["var", "calc", "min", "max", "clamp"]
                .iter()
                .any(|kw| name.eq_ignore_ascii_case(kw))
                || name.starts_with("--")
        }
        _ => false,
    }
}

/// Is this member one no arm of [`Printer::value_gap_is_glued`] reads as its own
/// trigger — not an operator, and not a one-byte word, which is what the lone `@` and
/// the `{` / `}` members are ([`is_word_spelled`])? Any other one-byte identifier
/// (`a`) answers `false` too and simply takes the full rule.
fn is_plain_operand(value: &CssValue) -> bool {
    match value {
        CssValue::Operator { .. } => false,
        CssValue::Identifier { span } => span.end - span.start != 1,
        _ => true,
    }
}

/// Is this member a word spelled exactly `text` — the `{`, `}` and lone `@` members
/// the run splitter emits, which postcss also carries as `value-word` nodes keyed on
/// their text (`isLeftCurlyBraceNode`, `isRightCurlyBraceNode`, the empty `atword`)?
fn is_word_spelled(value: &CssValue, source: &str, text: &str) -> bool {
    matches!(value, CssValue::Identifier { span } if span.text(source) == text)
}

/// Would gluing a head operator to the member after it change what the pair LEXES AS —
/// the refusal tsv puts on prettier's head rule?
///
/// The head rule is one sentence: an operator with nothing before it binds to the member
/// after it. Prettier's version reads the *node* beside the operator and never asks what
/// the two spell together, so it welds `- a` into `-a` and `+ 2.5` into `+2.5` — a
/// different token stream, not a different spacing, and in a custom property's value the
/// token sequence IS the value (css-variables-1 §"Custom Property Value Syntax"). tsv
/// keeps the gap wherever this answers `true`, which is a deliberate, cataloged
/// divergence (`css/values/operators/operator_head_weld_prettier_divergence`); where the
/// glue is lossless tsv glues exactly as prettier does
/// (`css/values/operators/operator_head_glue`).
///
/// A `*` is out of the head rule entirely, and a `/` is a `<delim-token>` beside
/// everything **but a `*`** — the one lexical merge a `/` can make, and the sharpest of
/// them all: css-syntax-3 §4.3.1 consumes comments (§4.3.2) ahead of every token, so the
/// glued pair is not two tokens at all but the opener of a comment that never closes.
/// Neither parser re-reads the result — Svelte's `parseCss` raises `Expected token */`
/// and tsv's own `Unterminated comment` — which is prettier's answer for the same input
/// and a divergence tsv takes rather than emit output it cannot itself parse
/// (`css/values/operators/slash_before_star_prettier_divergence`). The question is
/// asked of the member's own source text, the same document reading [`authored_glued`]
/// takes.
///
/// The `-` is answered by the lexer's [`hyphen_starts_own_token`] — css-syntax-3 §4.3.9's
/// ident and §4.3.10's number, the one reading the value-run splitter takes for the same
/// `-` at an operand position, so the parser and the printer cannot part on it. A `+`
/// opens no ident of its own, so only the number half can take it
/// ([`sign_starts_number`]).
fn operator_glue_merges(op: ValueOperator, next: &str) -> bool {
    match op {
        ValueOperator::Division => next.starts_with('*'),
        ValueOperator::Addition => sign_starts_number(b'+', next),
        ValueOperator::Subtraction => hyphen_starts_own_token(next),
        _ => false,
    }
}

/// Does the source hold nothing at all between these two members?
///
/// prettier's `hasEmptyRawBefore`, read off the document rather than off a `raws` field —
/// which is the whole of tsv's divergence at a parenthesized group, whose node prettier
/// synthesizes without one and therefore can only ever read as "not glued". See
/// [conformance_prettier_css.md §CSS: Values](../../../../docs/conformance_prettier_css.md#css-values).
fn authored_glued(prev: &CssValue, next: &CssValue) -> bool {
    prev.span().end == next.span().start
}

impl<'a> Printer<'a> {
    /// Is the function an unquoted url with an operator glued ahead of its name, whose text
    /// holds what would open a string, a group or a comment as an argument
    /// ([`url_holds_opener`])?
    #[inline]
    fn operator_led_url_is_opaque(&self, name_span: Span, span: Span) -> bool {
        let open = name_span.end_usize();
        self.source.as_bytes().get(open) == Some(&b'(')
            && opens_url(self.source, open)
            && url_holds_opener(self.source, open, span.end_usize())
    }

    /// Format a CSS value
    ///
    /// Uses the doc builder which handles source fidelity and proper formatting.
    ///
    /// A value whose doc is one source-span text — a verbatim identifier, an operator, an
    /// already-canonical dimension or colour, which is most declaration values — is its
    /// own source slice at any column, so it is appended directly instead of rendered:
    /// the render entry would measure the column, borrow the scratch and the work
    /// buffers, and copy the same bytes out. The audit seams the renderer hosts lose
    /// nothing by it: this printer builds no line-comment text and tags no comment doc
    /// (its comments are recorded where they are written), so a rendered value text only
    /// ever reached the swallow check as content after a `//` this printer cannot emit.
    pub(super) fn print_css_value(&mut self, value: &CssValue) {
        let doc = self.build_css_value_doc(value);
        if let Some(span) = self.arena.as_source_span_text(doc) {
            let source = self.source;
            #[cfg(debug_assertions)]
            {
                let mut rendered = String::new();
                tsv_lang::doc::arena_print_css_doc_into(
                    self.arena,
                    doc,
                    self.current_column(),
                    self.indent_level,
                    source,
                    &mut rendered,
                    false,
                );
                assert_eq!(
                    rendered,
                    span.text(source),
                    "a lone source-span value rendered as something other than its slice"
                );
            }
            self.write(span.text(source));
            return;
        }
        self.write_arena_doc(doc);
    }

    /// Format a nested value (function arg, list item)
    ///
    /// Alias for `print_css_value` - kept for semantic clarity in call sites.
    #[inline]
    pub(super) fn print_nested_value(&mut self, value: &CssValue) {
        self.print_css_value(value);
    }

    /// Emit a value leaf that prints as its own source slice, for a caller that has
    /// already PROVED the slice holds no byte the width depends on — no `\t`, no `\n`,
    /// nothing at or above `0x80` — so its width is its byte length and
    /// `DocArena::source_span_plain` need not measure it. Every caller knows it from a
    /// fact it already had: a test it ran for its own reasons, or the leaf's grammar.
    ///
    /// ⚠️ **A wrong claim is a SILENT width error** — nothing downstream re-derives the
    /// width, so it moves a fits verdict and changes no other observable. Every claim is
    /// therefore graded against the slice's own bytes in every debug build.
    fn plain_span_doc(&self, span: Span) -> DocId {
        debug_assert!(
            !span
                .text(self.source)
                .bytes()
                .any(tsv_lang::printing::is_width_relevant),
            "a CSS leaf claimed plain holds a width-relevant byte: {:?}",
            span.text(self.source)
        );
        self.d().source_span_plain(span)
    }

    //
    // Doc Builders - all formatting logic expressed as doc IR
    //

    /// Build a doc for a CSS value
    ///
    /// Main entry point for value formatting. Dispatches to specialized doc
    /// builders for each value type. Handles source fidelity by extracting
    /// from source where appropriate.
    pub(super) fn build_css_value_doc(&self, value: &CssValue) -> DocId {
        self.build_css_value_doc_in(value, self.value_ctx())
    }

    /// The value context the printer's own state supplies: the two declaration-scoped
    /// bits, with the function bits left for the recursion to set where it enters one.
    pub(super) fn value_ctx(&self) -> ValueCtx {
        ValueCtx {
            scope: self.value_scope,
            nearest: NearestFunction::Other,
            in_math: false,
            members: MemberList::Plain,
        }
    }

    /// [`Self::build_css_value_doc`] carrying the surroundings its separator rule reads
    /// ([`ValueCtx`]) — an enclosing `calc()` and the `font`/custom-property carve-out.
    /// Neither is a property of the value, so both ride down the recursion rather than
    /// being re-derived at each level.
    pub(super) fn build_css_value_doc_in(&self, value: &CssValue, ctx: ValueCtx) -> DocId {
        match value {
            CssValue::Identifier { span } => self.build_identifier_doc(*span),
            // The operator's single byte, verbatim. Whether a space stands beside it is
            // the enclosing list's question, never this node's (`value_gap_is_glued`).
            // The byte is one of `ValueOperator`'s ASCII spellings, so its width is 1.
            CssValue::Operator { span } => self.plain_span_doc(*span),
            CssValue::String { content, span } => self.build_string_doc(*content, *span),
            CssValue::Dimension { span } => self.build_dimension_doc(*span),
            CssValue::Color { color, span } => self.build_color_doc(color, *span),
            CssValue::Function {
                name_span,
                args,
                span,
            } => self.build_value_function_doc(*name_span, self.view.values(*args), *span, ctx),
            CssValue::SupportsCondition {
                name, condition, ..
            } => self.build_supports_condition_doc(self.view.text(*name), condition),
            CssValue::List { values, .. } => {
                self.build_value_list_doc(self.view.values(*values), ctx)
            }
            CssValue::CommaSeparated { values, span } => {
                let values = self.view.values(*values);
                let joined = self.build_separated_values_doc(values);
                // Joining N elements writes N-1 commas, so an authored closing comma —
                // one that terminated no element — is spelled back here.
                if super::declarations::list_has_closing_comma(
                    self.source,
                    values,
                    span.end_usize(),
                ) {
                    let d = self.d();
                    d.concat(&[joined, d.text(",")])
                } else {
                    joined
                }
            }
        }
    }

    /// Build a doc for an identifier value
    ///
    /// The ordinary leaf printer — everything the classifiers did not claim as a string,
    /// dimension, colour or function (`red`, `flex`, `100%`, 98.6% of identifier values on
    /// a real corpus). The text is source-extracted so escapes survive verbatim, with
    /// whitespace normalization for the interior runs of a token the value parser left
    /// opaque: a comment run, or a paren shell whose first `(` does not close at the value's
    /// end (`(a b c)(d)`). A *balanced* parenthesized group is not one of those — it parses
    /// as a nameless `CssValue::Function` (css-syntax-3's `()`-block) and prints through
    /// `build_value_function_doc`, so its members reach the ordinary value printers and its
    /// layout is the function group's.
    fn build_identifier_doc(&self, span: Span) -> DocId {
        let d = self.d();
        // The identifier text is recovered from source (escapes preserved verbatim).
        if span.end_usize() <= self.source.len() {
            let raw = span.text(self.source);
            if !raw.is_empty() {
                // The verbatim case first, asked of the document's word: a value holding no
                // byte the normalizer acts on — the overwhelmingly-common single-token
                // identifier (`red`, `flex`, `100%`), 98.6% of identifier values on a real
                // corpus — is emitted as a zero-allocation `DocText::SourceSpan` (the same
                // source borrow the number / dimension normalizers take) without the
                // normalizer's own byte-at-a-time scan-skip test over the bare slice.
                //
                // The same test is the width proof: a no-op byte is ASCII and none of `\t` /
                // `\n`, so the slice is one column a byte and is not measured again.
                if value_normalization::normalize_is_noop_in(self.source, span) {
                    return self.plain_span_doc(span);
                }
                if self.requotes_glued_string(raw) {
                    return self
                        .requoted_leaf_doc(value_normalization::normalize_css_whitespace(raw));
                }
                // Normalize whitespace for parenthesized expressions
                // (e.g., "(  100%  -  40px  )" → "(100% - 40px)").
                let normalized = value_normalization::normalize_css_whitespace(raw);

                return match normalized {
                    // Verbatim value the host-word test refused (it holds a control byte the
                    // normalizer keeps, `<VT>` and its kin): normalized == source[span], so
                    // the same zero-allocation `DocText::SourceSpan`.
                    Cow::Borrowed(_) => d.source_span(span, self.source),
                    Cow::Owned(s) => d.text_pooled(&s),
                };
            }
        }
        // Empty / whitespace-only span (the empty-identifier sentinel) or an
        // out-of-range span (never in practice — spans index the printer's source):
        // nothing to emit.
        d.text("")
    }

    /// Does this leaf, a run the splitter kept whole, hold a string to requote? One glued to
    /// another word, in a value that holds a comment.
    #[inline]
    fn requotes_glued_string(&self, raw: &str) -> bool {
        self.value_scope.holds_comment && raw.contains('"')
    }

    /// A leaf whose text is otherwise final, the quotes of its strings normalized.
    #[cold]
    #[inline(never)]
    fn requoted_leaf_doc(&self, text: Cow<'_, str>) -> DocId {
        self.d()
            .text_pooled(&value_normalization::requote_strings(&text))
    }

    /// [`Self::requoted_leaf_doc`] for a dimension, its number and unit already normalized.
    #[cold]
    #[inline(never)]
    fn requoted_dimension_doc(&self, normalized: &str) -> DocId {
        self.requoted_leaf_doc(crate::escapes::respace_hex_terminators(normalized))
    }

    /// Build a doc for a string value
    ///
    /// Source-extracts the raw string so escape sequences are preserved verbatim
    /// (`\a`, `\41`, `\\`, line continuations), normalizing only the quote char
    /// (`"` → `'`) to match prettier. Re-serializing the *decoded* `content` would
    /// corrupt escapes — e.g. emit `\a` as a literal newline (content loss). Mirrors
    /// `build_identifier_doc` and the string-valued declaration path
    /// (`print_decl_string`); the decoded `content` is only the fallback when the
    /// span is unavailable.
    fn build_string_doc(&self, content: StringCooked, span: Span) -> DocId {
        if span.end_usize() <= self.source.len() {
            let raw = span.text(self.source);
            // The span covers the full literal including quotes (see
            // `parse_string_literal`); strip them and re-emit with quote normalization.
            // The original quote is the first byte of the span (recovered from source,
            // not stored).
            if raw.len() >= 2 && (raw.starts_with('\'') || raw.starts_with('"')) {
                let quote = raw.as_bytes()[0] as char;
                let inner = &raw[1..raw.len() - 1];
                return self.d().text_pooled(&format_string_literal(inner, quote));
            }
        }
        // Fallback: span unavailable (never in practice — spans index the printer's
        // source). Re-emit the decoded content; a `Verbatim` value has no recoverable
        // text without its span, so emit nothing (mirrors `build_identifier_doc`).
        match content {
            StringCooked::Decoded(s) => self
                .d()
                .text_pooled(&format_string_literal(self.view.text(s), '\'')),
            StringCooked::Verbatim => self.d().text(""),
        }
    }

    /// Build a doc for a dimension value (number + unit)
    ///
    /// Normalizes trailing zeros and adds leading zeros, preserving source
    /// characteristics like leading zeros and signs. An already-canonical
    /// dimension (`10px`, `0.5rem`) borrows its source slice, so it emits a
    /// zero-allocation `source_span`; only a rewritten dimension allocates.
    /// Mirrors the TS literal path (`Printer::build_number_literal_doc`).
    ///
    /// The number half is ASCII by grammar, but the unit is an identifier, and an
    /// identifier can carry a non-ASCII code point or a hex escape's `\t` / `\n`
    /// terminator — so the slice's width is asked of its bytes here, a few of them
    /// (`px`, `rem`, `%`), in line rather than through `DocArena::source_span`'s
    /// outlined measure.
    fn build_dimension_doc(&self, span: Span) -> DocId {
        let raw = span.text(self.source);
        match value_normalization::normalize_dimension_from_source(raw) {
            Cow::Borrowed(_) => {
                // A string glued to the number shares the scan, so a plain dimension asks once.
                if raw
                    .bytes()
                    .any(|b| tsv_lang::printing::is_width_relevant(b) || b == b'"')
                {
                    if self.requotes_glued_string(raw) {
                        return self.requoted_dimension_doc(raw);
                    }
                    self.respaced_leaf_doc(span)
                } else {
                    self.plain_span_doc(span)
                }
            }
            Cow::Owned(s) => {
                if self.requotes_glued_string(raw) {
                    return self.requoted_dimension_doc(&s);
                }
                self.d()
                    .text_pooled(&crate::escapes::respace_hex_terminators(&s))
            }
        }
    }

    /// Build a doc for a color value
    ///
    /// Preserves color syntax (hex, rgb, hsl, etc.) from source.
    ///
    /// Kept out of line on purpose: inlined, the colour-function reconstruction lands in
    /// [`Self::build_css_value_doc_in`]'s frame, which the value recursion re-enters at
    /// every nested function (`calc(` inside `calc(`), and that frame is measurably
    /// larger for it — for a leaf most values never reach.
    #[inline(never)]
    fn build_color_doc(&self, color: &Color, span: Span) -> DocId {
        // A verbatim named color, and a hex color already in lowercase, come back
        // `Cow::Borrowed` (== source[span]) and are emitted as a zero-allocation
        // `DocText::SourceSpan`, like the identifier / dimension paths; the function
        // syntaxes own their reconstructed text. Both borrowed forms are ASCII by grammar —
        // a named color is a run of letters (`is_named_color`), a hex color `#` and hex
        // digits — so the slice is one column a byte and is not measured.
        match value_normalization::format_color_from_source(color, self.source, span) {
            Cow::Borrowed(_) => self.plain_span_doc(span),
            Cow::Owned(s) => self.d().text_pooled(&s),
        }
    }

    /// Build a flat (non-wrapping) `name(args_doc)` function doc.
    ///
    /// The shared `name(` … `)` envelope for the `url()` and `var(--a,)`
    /// empty-fallback paths, which are kept flat by design (opaque / no break
    /// points). Every other function goes through the wrapping path
    /// (`build_value_function_doc`'s `group(…softline…)` structure) so it can
    /// break when it exceeds width.
    fn flat_function_doc(&self, name_span: Span, args_doc: DocId) -> DocId {
        let d = self.d();
        d.concat(&[
            d.source_span(name_span, self.source),
            d.text("("),
            args_doc,
            d.text(")"),
        ])
    }

    /// Build a doc for a function value with automatic wrapping
    ///
    /// Uses proper doc structure with group/softline/indent so the renderer
    /// decides wrapping based on actual line position (like Prettier). Every
    /// function gets break points (a softline after `(` and before `)`), so a
    /// single over-width arg wraps onto its own line just like a multi-arg list
    /// — matching prettier's `parenthesized-value-group`.
    ///
    /// - Multi-arg functions: wrap each arg on its own line when exceeds width
    /// - Single-arg List (e.g., drop-shadow): wrap on space separators
    /// - Single-arg non-List (e.g., `fn(token)`): wrap the arg onto its own line
    ///   when it exceeds width
    /// - `url()` and the `var(--a,)` empty fallback: kept flat — handled before
    ///   this point
    /// - a blank argument region: closes flush (`f(  )` → `f()`)
    ///
    /// A **nameless** `name_span` is the parenthesized group (css-syntax-3's `()`-block,
    /// `value/mod.rs::extract_function_parts`), and it takes every rule above unchanged —
    /// the name simply emits nothing. It classifies as [`FunctionName::Other`], so no arm
    /// needs a clause for it.
    pub(super) fn build_value_function_doc(
        &self,
        name_span: Span,
        args: &[CssValue],
        span: Span,
        ctx: ValueCtx,
    ) -> DocId {
        let d = self.d();
        // `calc()` and `type()` are each the NEAREST `value-func` alone — prettier's
        // `insideValueFunctionNode` `findAncestor`s the closest one — so a named function
        // rewrites the bit, while a nameless group (a `value-paren_group`, no `value-func`
        // of its own) keeps its parent's; a colour adjuster is the PARENT alone, so a
        // nameless group clears it. Math context is nearest too, but an arbitrary
        // substitution function keeps it as a nameless group does: its fallback is
        // substituted into the math around it before that math is parsed. One
        // classification ([`FunctionName`]) answers the context and the `url` arm below.
        let name = name_span.text(self.source);
        let (ctx, class) = if name.is_empty() {
            let nearest = match ctx.nearest {
                NearestFunction::ColorAdjuster => NearestFunction::Other,
                kept => kept,
            };
            (
                ctx.within_function(nearest, ctx.in_math),
                FunctionName::Other,
            )
        } else {
            let class = classify_function_name(self.source, name_span);
            (
                ctx.within_function(class.nearest(), class.in_math(ctx.in_math)),
                class,
            )
        };
        // `url` is opaque whether or not its content was parsed, so it answers first and
        // in one place — the prelude path leaves `@import url(a.css)` unparsed (empty
        // args) while a declaration value parses them, and both want the same verbatim
        // form. Matched ASCII-case-insensitively (css-syntax): `URL(…)` is a url too, so
        // it takes the same path (casing preserved via `span`) rather than generic-function
        // normalization — which would space an interior `/*` in the now-lexed `URL(x/*y)`
        // url-token.
        if class == FunctionName::Url {
            // Quoted url(): its string goes through the normal string path, so the quote is
            // normalized (`"x"` → `'x'`), matching prettier. A *leading* comment cannot reach
            // here at all — it makes `url(` an opaque `<url-token>`, which lands on the
            // verbatim arm below.
            if let [arg @ CssValue::String { .. }, rest @ ..] = args {
                let closing_comma = super::declarations::list_has_closing_comma(
                    self.source,
                    args,
                    span.end_usize() - 1,
                );
                // The string alone, which is every `url()` in a stylesheet, spends no list.
                let interior = if rest.is_empty() && !closing_comma {
                    self.build_css_value_doc(arg)
                } else {
                    self.build_url_arguments_doc(args, closing_comma)
                };
                return self.flat_function_doc(name_span, interior);
            }
            // Unquoted url() — the content is opaque. Emit the raw source verbatim,
            // stripping only the whitespace right after `url(` and right before `)`
            // (prettier's `printer-postcss.js` url handling). Rejoining parsed args
            // would drop empty/trailing comma segments (`url(a,b,)` → `url(a,b)`),
            // silently changing the URL — the comma is part of the resource ref — so
            // raw text wins over the args even when it isn't parenthesized at all (which
            // a parsed function's span cannot be; the arm is defensive).
            //
            // Deliberately pooled, not `source_span`: this arm is hot on CSS corpora
            // (every `url(...)`) and the span form's render-time resolution hop measured
            // +0.07% instructions there for no allocation win (the pool is amortized).
            // TODO: re-measure that verdict — it predates the render's inlined `resolve_text`,
            // and TWO span moves have since read no hop at all: the selector leaf
            // (`span_leaf_doc`, ~12-byte slices, −0.34%) and this function's own name, whose
            // `name_span` retired both a copy and the guard that had made the site a wash.
            // A url is longer than either, so the copy it spends is larger. Only the
            // `None` arm here needs the pool; `trim_url_raw`'s `Borrowed` arm is the
            // document's own bytes and would take the span form directly.
            if span.end_usize() <= self.source.len() {
                let raw = span.text(self.source);
                return match trim_url_raw(raw) {
                    Some(trimmed) => d.text_pooled(&trimmed),
                    None => d.text_pooled(raw),
                };
            }
            // Fallback (span unavailable): rejoin args with no space after commas.
            let args_doc = d.join(args.iter().map(|arg| self.build_css_value_doc(arg)), ",");
            return self.flat_function_doc(name_span, args_doc);
        }

        // An unquoted url with an operator glued ahead of it (`b/url(…)`, `+url(…)`) carries
        // the operator in its name, so it is printed as the function prettier takes it for.
        // Not where its text holds a quote, a `(` or a `/*`, which as an argument would be read
        // as a string, a group or a comment (`b/url(i/*.png)`).
        if matches!(class, FunctionName::Other | FunctionName::Substitution)
            && self.operator_led_url_is_opaque(name_span, span)
        {
            let raw = span.text(self.source);
            return d.text_pooled(&trim_url_raw(raw).unwrap_or(Cow::Borrowed(raw)));
        }

        // No argument came out of the region between the parens, which happens two ways.
        //
        // The region held nothing but whitespace — `parse_function_arguments` trims it away
        // with the same `trim_start_css` / `trim_end_preserving_escape` pair `escapes::trim_css`
        // composes, so the parser's verdict and the test below cannot disagree — and there is
        // then nothing to print, so the call closes flush: `f(  )` → `f()`,
        // `layer(  )` → `layer()`, and the nameless group `(  )` → `()`. That is the same
        // gap collapse every other value interior takes, and it is one rule for all three
        // (before the group parsed, its collapse came from the identifier path's whitespace
        // normalizer instead).
        //
        // Or the region was never parsed at all: an `@import` prelude consumes an unknown
        // function's argument opaquely (`scope((.a) to (.b))` — `preludes::consume_function_args`),
        // leaving real content behind no argument. That text is the only record of it, so it
        // stays verbatim.
        if args.is_empty() && span.end_usize() <= self.source.len() {
            let raw = span.text(self.source);
            if let Some(interior) = function_paren_interior(raw, name_span, span)
                && crate::escapes::trim_css(interior).is_empty()
            {
                return self.flat_function_doc(name_span, d.text(""));
            }
            return d.text_pooled(raw);
        }

        // A comma **closing** the argument list (`rgb(1, 2, 3,)`, `var(--a,)`,
        // `linear-gradient(red, ,)`) terminated no argument, so joining the args would
        // drop it. `extract_function_parts` requires the closing paren to be the value's
        // last byte, which is what bounds the list at `span.end - 1`.
        let closing_comma = super::declarations::list_has_closing_comma(
            self.source,
            args,
            span.end_usize().saturating_sub(1),
        );

        // var()'s empty fallback (`var(--a,)`, `var(--a, ,)`) is kept flat: the generic
        // path below spells the same closing comma, but wraps the argument list in a
        // breakable group, and prettier never breaks a `var()`. `var(--a, red)` has no
        // closing comma and takes the generic path with the normal `, ` separator. The name
        // is classified again here rather than carried from the top: a closing comma is
        // rare, and a classification held live across the calls above would widen this
        // recursive function's frame.
        if closing_comma
            && matches!(
                classify_function_name(self.source, name_span),
                FunctionName::Var | FunctionName::EscapedVar
            )
        {
            let args_doc = d.join(args.iter().map(|arg| self.build_css_value_doc(arg)), ", ");
            let comma = d.text(",");
            return self.flat_function_doc(name_span, d.concat(&[args_doc, comma]));
        }

        // Build with group/softline structure for automatic wrapping
        // Structure: name(
        //   arg1,
        //   arg2,
        //   arg3
        // )
        // When flat: name(arg1, arg2, arg3)
        let mut inner_parts = DocBuf::new();
        for (i, arg) in args.iter().enumerate() {
            // For List args (space-separated values like calc math expressions),
            // use fill with line() separators so content can break at operators.
            // Matches prettier's group(indent(fill(parts))) pattern.
            if let CssValue::List { values, .. } = arg {
                inner_parts.push(self.build_space_fill_value_doc(self.view.values(*values), ctx));
            } else {
                inner_parts.push(self.build_css_value_doc_in(arg, ctx));
            }
            if i < args.len() - 1 {
                inner_parts.push(d.text(","));
                inner_parts.push(d.line()); // space when flat, newline when broken
            }
        }
        // The closing comma the args' own separators can't spell: `red, ` is a ONE-argument
        // list, so `linear-gradient(red,,)` would lose its empty argument — and with it the
        // reason the UA drops the declaration — while `rgb(1, 2, 3,)` would lose the comma
        // that makes it invalid in the first place. `var()` takes its own flat form above.
        // The comma joins the last argument rather than standing as its own part, so the
        // group's break can never strand it on a line of its own.
        if closing_comma && let Some(last) = inner_parts.pop() {
            inner_parts.push(d.concat(&[last, d.text(",")]));
        }

        let name_doc = d.source_span(name_span, self.source);
        let inner = d.concat(&inner_parts);
        d.group(d.concat(&[
            name_doc,
            d.text("("),
            d.indent(d.concat(&[d.softline(), inner])),
            d.softline(),
            d.text(")"),
        ]))
    }

    /// Build a doc for space-separated values inside a function argument
    ///
    /// Uses fill with line() separators so the renderer can break at space boundaries
    /// when content exceeds print width. Wrapped in group(indent(fill(...))) to match
    /// prettier's CSS value group pattern — continuation lines get extra indent.
    ///
    /// Example: `calc(0.5 * (100vw - var(--a)))` breaks as:
    /// ```text
    /// calc(
    ///   0.5 *
    ///     (100vw - var(--a))
    /// )
    /// ```
    pub(super) fn build_space_fill_value_doc(&self, values: &[CssValue], ctx: ValueCtx) -> DocId {
        self.space_fill_value_doc(&self.build_space_fill_parts(values, ctx))
    }

    /// The shape [`Self::build_space_fill_value_doc`] gives parts already built.
    pub(super) fn space_fill_value_doc(&self, parts: &[DocId]) -> DocId {
        let d = self.d();
        d.group(d.indent(d.fill(parts)))
    }

    /// Put `end` — the text that follows a fill on its last line — inside the fill's last item.
    ///
    /// Inside the item, not a part of its own: a fill reads its parts as alternating items and
    /// separators, so another part would land in a separator's place. And not behind the fill:
    /// the fill does measure its last item with what follows, which decides whether the item
    /// starts a line, but it then renders the item in a sub-render of its own, where a group's
    /// measure ends with the item. A function alone on its line opens its parens for text in
    /// the item, and would carry text behind the fill past the print width.
    pub(super) fn append_to_last_item(&self, parts: &mut [DocId], end: DocId) {
        debug_assert!(!parts.is_empty(), "a fill that holds its tail has an item");
        if let Some(last) = parts.last_mut() {
            *last = self.d().concat(&[*last, end]);
        }
    }

    /// The members of a space-separated value list, each gap decided on its own, with
    /// `separator` standing in every gap that takes one.
    ///
    /// **One walk for both shapes**: a flat list spends a `" "` and a wrapping fill spends
    /// a `line` (`wraps`), and that is the whole of the difference. Spelled twice, the two
    /// would drift on which gaps exist — the hazard the call-argument printers already paid
    /// for — and a gap that is a separator in one and glue in the other is a formatter that
    /// contradicts itself across the print-width boundary. The operator join
    /// ([`Self::value_gap_joins_operator`]) is read by the wrapping shape alone: its space
    /// is the flat shape's separator already, so both spell the same text.
    ///
    /// The parts ALTERNATE — an item, a separator, an item — which is what a fill reads by
    /// position, so a glued gap may not simply contribute nothing: its members would shift
    /// every part behind them across that parity, a member measured as a separator and a
    /// `line` as content, and where the value wraps would then depend on how many members
    /// the run before it holds (`100%- var(…) * 2` kept an over-wide `var(…)` flat that
    /// `100% - var(…) * 2` breaks). The members a glued gap joins fold into ONE item
    /// instead ([`Self::glued_run_doc`]), so a glued run travels whole whatever it holds —
    /// plain operands (`1px+2px`, `12px/1.5`), a sign on its group, alone or behind
    /// another operator (`-(…)`, `1px+-(…)`), or a function (`100%-var(…)`) — and a
    /// function or group in it that no line holds breaks inside its own parens, glued to
    /// the members before it.
    ///
    /// No glued gap is a wrap point, because a break in one changes what the run IS
    /// rather than how it is spaced: `1px+2px` is a dimension and a signed dimension;
    /// `1px-2px` is a single dimension whose unit is `px-2px`, split by whitespace on
    /// either side of the `-`; `fn(a)-webkit-x` holds a `-` an ident takes as its own
    /// first code point once whitespace stands ahead of it; `-var(` is a single
    /// `<function-token>` (css-syntax-3 §"Consume an ident-like token"), so `100%-var(…)`
    /// holds no `var()` function until a break makes one — a declaration a browser drops
    /// at parse time becoming one it accepts; and a sign parted from its group is a bare
    /// operator ending a line, which reads back as a different run on the next pass.
    fn build_value_member_parts(
        &self,
        values: &[CssValue],
        ctx: ValueCtx,
        separator: DocId,
        wraps: bool,
    ) -> DocBuf {
        let mut parts = DocBuf::with_capacity(values.len() * 2);
        // Where the item being built opens in `parts`, and whether a glued gap joined it.
        let mut item_start = 0;
        let mut item_glued = false;
        let commented = wraps && ctx.scope.holds_comment;
        // Whether every member so far is a comment ([`Self::behind_leading_comment`]). A grid's
        // comments are rows of their own, so there none opens an item.
        let mut in_leading_run = commented && ctx.members != MemberList::GridRows;
        for (i, value) in values.iter().enumerate() {
            if commented {
                in_leading_run = in_leading_run && self.is_comment_member(value);
                let behind = if in_leading_run {
                    self.behind_leading_comment(separator)
                } else {
                    separator
                };
                if self
                    .push_commented_member(&mut parts, item_start, item_glued, value, ctx, behind)
                {
                    item_start = parts.len() - 1;
                    item_glued = false;
                }
            } else {
                parts.push(self.build_css_value_doc_in(value, ctx));
            }
            let last = i + 1 == values.len();
            let glued = !last && self.value_gap_is_glued(values, i, ctx);
            if glued {
                item_glued = true;
                continue;
            }
            // Only the wrapping spelling asks: in the flat one every open gap is a space
            // already, so the join would change nothing but the doc's size.
            if wraps
                && matches!(values.get(i + 1), Some(CssValue::Operator { .. }))
                && self.value_gap_joins_operator(values, i, ctx)
            {
                parts.push(self.d().text(" "));
                continue;
            }
            self.close_fill_item(&mut parts, item_start, item_glued);
            item_glued = false;
            if !last {
                parts.push(if in_leading_run {
                    self.behind_leading_comment(separator)
                } else if self.value_gap_holds_hex_terminator(value, &values[i + 1], ctx) {
                    self.behind_hex_terminator(separator)
                } else {
                    separator
                });
            }
            item_start = parts.len();
        }
        if commented
            && self.is_lone_value_behind_leading_comment(values, ctx.members)
            && let Some(value) = parts.pop()
        {
            parts.push(self.lone_value_behind_leading_comment(value));
        }
        parts
    }

    /// Do these members spell one value and, ahead of it, the comment run that opens the item
    /// they make? A run that opens the declaration's whole value is not among them, the colon's
    /// line taking it: a comma list's first item is then the value alone, and a value that is no
    /// list opens no item.
    #[cold]
    #[inline(never)]
    fn is_lone_value_behind_leading_comment(
        &self,
        values: &[CssValue],
        members: MemberList,
    ) -> bool {
        values.split_last().is_some_and(|(_, run)| {
            (members == MemberList::CommaItem || !run.is_empty())
                && run.iter().all(|member| self.is_comment_member(member))
        })
    }

    /// Fold the members pushed since `item_start` into the one item they make.
    #[expect(
        clippy::inline_always,
        reason = "measured: with a second caller it stayed an out-of-line call in the member loop"
    )]
    #[inline(always)]
    fn close_fill_item(&self, parts: &mut DocBuf, item_start: usize, glued: bool) {
        if parts.len() - item_start > 1 {
            // A run a glued gap joined is a group ([`Self::glued_run_doc`]); one only
            // operator joins made is a plain concat, prettier's own `[item, " ", op]`.
            let item = if glued {
                self.glued_run_doc(&parts[item_start..])
            } else {
                self.d().concat(&parts[item_start..])
            };
            parts.truncate(item_start);
            parts.push(item);
        }
    }

    /// Push one member of a value that holds a comment. Answers whether it opened an item of
    /// its own: the comments glued in one member are an item each, `behind` between them, the
    /// first in the item open since `item_start`.
    #[cold]
    #[inline(never)]
    fn push_commented_member(
        &self,
        parts: &mut DocBuf,
        mut item_start: usize,
        mut glued: bool,
        value: &CssValue,
        ctx: ValueCtx,
        behind: DocId,
    ) -> bool {
        if !self.is_comment_member(value) {
            parts.push(self.build_css_value_doc_in(value, ctx));
            return false;
        }
        let mut run = value.span();
        let mut split = false;
        while let Some(len) = crate::comments::leading_comment_end(run.text(self.source))
            && len < run.range().len()
        {
            let comment = Span::new(run.start, run.start + len as u32);
            parts.push(self.build_identifier_doc(comment));
            self.close_fill_item(parts, item_start, glued);
            parts.push(behind);
            item_start = parts.len();
            glued = false;
            split = true;
            run.start = comment.end;
        }
        parts.push(self.build_identifier_doc(run));
        split
    }

    /// The separator behind a comment of the run that opens a comma list's item or a
    /// function's argument: where it breaks, what follows lines up with the comment.
    ///
    /// The run annotates the item, so the item stands beneath it rather than on a
    /// continuation of it; past the run the rest wraps one level in, as in any item, but for
    /// one value alone ([`Self::lone_value_behind_leading_comment`]). A
    /// declaration's own value is no such item, its opening run belonging to the colon's line
    /// (`print_decl_with_comments`). The indent this takes back is the item's own
    /// ([`Self::space_fill_value_doc`]). Prettier's rule, which it skips under an at-rule
    /// (`css/values/lists/comma_leading_comment_in_atrule_long_prettier_divergence`).
    pub(super) fn behind_leading_comment(&self, separator: DocId) -> DocId {
        self.d().dedent(separator)
    }

    /// The one value behind the comment run that opens an item, with nothing after it: laid out
    /// as it is where the item holds no comment, so a function's `)` stands under its name.
    ///
    /// Without the comment the item is that value and no fill, and takes no indent; behind one
    /// it is the fill's last item, whose indent this takes back, as
    /// [`Self::behind_leading_comment`] does for the line it starts on. One VALUE, not one fill
    /// item: a run glued from several (`100%-fn(…)`) is a fill of its own without the comment,
    /// and wraps one level in either way, as an item with words behind the function does
    /// (`css/values/lists/comma_leading_comment_function_long_prettier_divergence`).
    pub(super) fn lone_value_behind_leading_comment(&self, value: DocId) -> DocId {
        self.d().dedent(value)
    }

    /// Is this member a comment, or a run of them?
    fn is_comment_member(&self, value: &CssValue) -> bool {
        matches!(value, CssValue::Identifier { span }
            if crate::comments::is_comment_start(self.source.as_bytes(), span.start_usize()))
    }

    /// Does the gap between two members open on a hex escape's terminator, so that its
    /// separator needs a space of its own (`\31  2s`)? Not ahead of a member that needs no gap
    /// ([`needs_no_gap`](crate::escapes::needs_no_gap)), but for a word in an item of a broken
    /// comma list (`b, a\31  =c`): there the gap is what made the item two words and broke the
    /// list, so with one space the list would read back as one that does not break.
    ///
    /// Only a leaf's text can end in an escape, and the one byte that tells the ordinary gap
    /// apart is read here, inline: what stands one past the gap's first byte is no whitespace
    /// where the gap is a single space.
    #[inline]
    pub(super) fn value_gap_holds_hex_terminator(
        &self,
        prev: &CssValue,
        next: &CssValue,
        ctx: ValueCtx,
    ) -> bool {
        let (CssValue::Identifier { span } | CssValue::Dimension { span }) = prev else {
            return false;
        };
        let end = span.end_usize();
        self.source
            .as_bytes()
            .get(end + 1)
            .is_some_and(|&b| b <= b' ')
            && self.wide_gap_holds_hex_terminator(end, next, ctx)
    }

    /// [`Self::value_gap_holds_hex_terminator`] past its one-byte gate.
    #[inline(never)]
    fn wide_gap_holds_hex_terminator(&self, end: usize, next: &CssValue, ctx: ValueCtx) -> bool {
        if !crate::escapes::hex_terminator_then_gap(self.source, end) {
            return false;
        }
        let text = next.span().text(self.source);
        // An operator and a comment are members of their own whatever stands ahead of them.
        let is_word = !matches!(next, CssValue::Operator { .. }) && !text.starts_with("/*");
        !crate::escapes::needs_no_gap(text) || (ctx.members == MemberList::CommaItem && is_word)
    }

    /// Does the gap between members `i` and `i + 1` — one [`Self::value_gap_is_glued`]
    /// leaves open — take a plain space that is no wrap point, folding the operator after it
    /// into the member before it?
    ///
    /// prettier's `isNextMathOperator` arm (`parts.push([parts.pop(), " "])`), the last
    /// before the default `line`: the gap BEFORE a math operator is a space inside the
    /// item, so the operator always ends its operand's line. Read where the operand is a
    /// FUNCTION or a parenthesized GROUP — something that can break instead — so a group
    /// that breaks keeps the operator on its closing line (`)⏎* 1ms` → `) *⏎1ms`) and a
    /// function whose operator would reach column 101 opens its parens.
    ///
    /// ⚠️ After a LEAF operand — a word, number or dimension — tsv keeps the separator, a
    /// deliberate divergence: the leaf cannot break, so joining it to its operator could
    /// only push the operator past the width, where prettier overruns
    /// (`css/values/operators/operator_after_leaf_operand_long_prettier_divergence`). The
    /// fill already keeps the operator on the leaf's line wherever it fits.
    ///
    /// A grid property's top-level members are out ([`MemberList::GridRows`]): prettier's
    /// grid arm answers every gap there before its operator arm is reached.
    fn value_gap_joins_operator(&self, values: &[CssValue], i: usize, ctx: ValueCtx) -> bool {
        let Some(next) = values.get(i + 1) else {
            return false;
        };
        // The operand's kind first: a tag test, and a leaf operand — the common case —
        // never reaches the span read below.
        can_break_member(&values[i])
            && ctx.members != MemberList::GridRows
            && matches!(
                ValueOperator::of(next, self.source),
                Some(
                    ValueOperator::Division
                        | ValueOperator::Multiplication
                        | ValueOperator::Addition
                        | ValueOperator::Subtraction
                )
            )
    }

    /// The one item a glued run's member docs make.
    ///
    /// A group, so the run measures as a whole wherever it is rendered: when it does not
    /// fit, its members are laid out in break mode, and each function or parenthesized
    /// group in it then stays flat when the run fits up to the next one's opening paren —
    /// the LAST one that has to break is the one that does (`var(--a)-fn(⏎…⏎)`). Laid out
    /// flat-and-remeasured instead, as a fill renders its final item, the first group
    /// would measure the whole rest of the run and break for it.
    pub(super) fn glued_run_doc(&self, members: &[DocId]) -> DocId {
        let d = self.d();
        d.group(d.concat(members))
    }

    /// Build a doc for a space-separated value list — the **flat** spelling of
    /// [`Self::build_value_member_parts`].
    fn build_value_list_doc(&self, values: &[CssValue], ctx: ValueCtx) -> DocId {
        let d = self.d();
        let parts = self.build_value_member_parts(values, ctx, d.text(" "), false);
        d.concat(&parts)
    }

    /// The same members as `line`-separated fill parts — the **wrapping** spelling.
    ///
    /// `[val1, line, val2, line, val3]`, suitable for `DocArena::fill`, used by both
    /// declaration wrapping and function-argument wrapping.
    pub(super) fn build_space_fill_parts(&self, values: &[CssValue], ctx: ValueCtx) -> DocBuf {
        let d = self.d();
        self.build_value_member_parts(values, ctx, d.line(), true)
    }

    /// Does the gap between members `i` and `i + 1` take **no** separator?
    ///
    /// prettier's `printCommaSeparatedValueGroup` loop, transcribed for the `css` parser:
    /// every arm below is one of its `continue`s, in its order, and anything that reaches
    /// the end takes the default `line`. Its SCSS/Less arms (control directives, `~`,
    /// property lookups) are dropped — none of those nodes can exist here, where a lone `@`
    /// and the `{` / `}` words can and keep theirs — as is the `url()` arm, whose interior
    /// tsv keeps opaque, and the `grid` arm, which tsv answers with its own row plan
    /// (`grid_multirow_plan`).
    ///
    /// ⚠️ It diverges on purpose. One place is [`authored_glued`]: prettier asks
    /// `hasEmptyRawBefore`, a field its parser never sets on a synthesized
    /// `value-paren_group`, so an operator before a group can only ever read as
    /// un-glued there. tsv asks the document instead, so `1.5/(2.5)` keeps the glue
    /// `(1.5)/2.5` already keeps. Another is [`operator_glue_merges`], the refusal to
    /// glue two tokens into one: prettier's arms read the node beside the operator and never
    /// ask what the two spell together, so its sign arm welds `- a` into the single
    /// `<ident -a>`. A lone `@` glues to the member after it only as authored, where prettier
    /// always welds it. And a `+` / `-` gap prints as authored in every math function
    /// ([`ValueCtx::in_math`]), where prettier does so under the nearest `calc()` alone. All
    /// are cataloged in `docs/conformance_prettier_css.md` §CSS: Values.
    ///
    /// Every arm that glues reads an operator on one side of the gap, or a word spelled
    /// `@`, `{` or `}` there — so a gap between two members that are neither
    /// ([`is_plain_operand`]) takes the separator, and is answered before any of the
    /// arms' source reads. That is most gaps: a value list is mostly operands.
    pub(super) fn value_gap_is_glued(&self, values: &[CssValue], i: usize, ctx: ValueCtx) -> bool {
        if let Some(next) = values.get(i + 1)
            && is_plain_operand(&values[i])
            && is_plain_operand(next)
        {
            debug_assert!(
                !self.value_gap_is_glued_by_rule(values, i, ctx),
                "a gap between two plain operands was glued by an arm"
            );
            return false;
        }
        self.value_gap_is_glued_by_rule(values, i, ctx)
    }

    /// [`Self::value_gap_is_glued`]'s arms, in prettier's order — the whole rule, which
    /// the gate in front of it answers for a gap no arm can glue.
    fn value_gap_is_glued_by_rule(&self, values: &[CssValue], i: usize, ctx: ValueCtx) -> bool {
        let source = self.source;
        let current = &values[i];
        let Some(next) = values.get(i + 1) else {
            return true;
        };
        let previous = i.checked_sub(1).map(|p| &values[p]);
        let next_next = values.get(i + 2);

        let current_op = ValueOperator::of(current, source);
        let next_op = ValueOperator::of(next, source);

        // "Ignore colon": the loop contributes no separator on either side of a `:`, and
        // prettier's `value-colon` node then prints `[":", line]` — so the space belongs
        // to the colon, not to the gap. ⚠️ The two arms are ORDERED: read the other way
        // round, a `:` followed by a `:` (`f(a::b)` → `f(a: : b)`) would lose the first
        // one's space to the second one's "nothing before a colon".
        if current_op == Some(ValueOperator::Colon) {
            return false;
        }
        if next_op == Some(ValueOperator::Colon) {
            return true;
        }

        // "Ignore `@` in Less (i.e. `@@var;`)": an EMPTY `@`-word — a lone `@` — glues to
        // the member after it. ⚠️ tsv glues it only where the author did: prettier's arm
        // welds `@ a` into `@a`, turning a `<delim-token>` and an `<ident-token>` into
        // one `<at-keyword-token>`, which in a custom property's value is a different
        // token sequence, not a different spacing
        // (`css/values/operators/atword_empty_gap_prettier_divergence`). A non-empty
        // `@`-word has no glued arm at all — the one that looks like it,
        // `isAtWordPlaceholderNode`, requires prettier's own template placeholder — so
        // `@a(2.5)` takes the ordinary member gap below like `(1.5)(2.5)` does.
        if is_word_spelled(current, source, "@") && authored_glued(current, next) {
            return true;
        }

        // "Ignore spaces after `{` and before `}`" (prettier's SCSS-interpolation arms,
        // which run for a `{` / `}` word in plain CSS too — reachable in a custom
        // property's value): a brace is always glued to the block's interior, and to the
        // member outside it only as authored. ⚠️ The **whole-value** block's own pair is
        // the exception, spaced as authored on both faces (`ValueScope::whole_value_block`).
        let inward = is_word_spelled(current, source, "{") || is_word_spelled(next, source, "}");
        let outward = is_word_spelled(next, source, "{") || is_word_spelled(current, source, "}");
        let whole = ctx.scope.whole_value_block;
        let on_whole_block_face = whole.is_some_and(|w| {
            (current.span().start == w.start && is_word_spelled(current, source, "{"))
                || (next.span().end == w.end && is_word_spelled(next, source, "}"))
        });
        if (inward && !on_whole_block_face)
            || ((inward || outward) && authored_glued(current, next))
        {
            return true;
        }

        // ⚠️ The would-merge refusal, read ahead of every arm that can GLUE: gluing the
        // operator to the member after it must not rewrite the author's two tokens into
        // one ([`operator_glue_merges`]) — a `<number-token>` or an `<ident-token>` at the
        // sign arm below, and at a `/` the sharpest of them, the `/*` that opens a comment
        // that never closes. It withholds only glue a rule would INTRODUCE: where the
        // author glued the pair already, the merge is the source's and spelling the bytes
        // back is what preserves it (`1.5+2.5`, `1.5-2.5`). Three arms ask it — the head
        // `/` below, the sign arm, and the `font` carve-out at the end, which is a glue
        // like any other and reached the same `/*` through its own door
        // (`css/values/operators/slash_before_star_prettier_divergence`).
        let introduces_merge = !authored_glued(current, next)
            && current_op.is_some_and(|op| operator_glue_merges(op, next.span().text(source)));

        // "Prevent the addition of a space inside type() declarations that include an +
        // operator": a `+` the author glued to the member before it, anywhere inside a
        // `type()`, is a `<syntax-multiplier>` (`type(<length>+)`), which css-values-5
        // allows no whitespace before ([`NearestFunction::Type`]). `#`, the other multiplier,
        // never reaches a gap: it lexes into the word before it.
        if ctx.nearest == NearestFunction::Type
            && next_op == Some(ValueOperator::Addition)
            && authored_glued(current, next)
        {
            return true;
        }

        // A `/` with nothing before it binds to what follows (prettier's
        // `!iPrevNode && isDivisionNode(iNode)`, written for `-fb-url(/abs/path/)`).
        if previous.is_none() && current_op == Some(ValueOperator::Division) && !introduces_merge {
            return true;
        }

        let is_word = |v: Option<&CssValue>| v.is_some_and(is_word_member);
        let is_func = |v: Option<&CssValue>| v.is_some_and(|v| is_func_member(v, source));
        let require_space_before = is_func(next_next)
            || is_word(next_next)
            || is_func(Some(current))
            || is_word(Some(current));
        let require_space_after =
            is_func(Some(next)) || is_word(Some(next)) || is_func(previous) || is_word(previous);

        // "Ignore Tailwind `@utility` directive": a word followed by `*` is glued there,
        // which is the one place a `*` takes no space (`--value(--tab-size-*)`).
        if ctx.scope.in_utility_at_rule
            && next_op == Some(ValueOperator::Multiplication)
            && is_word_member(current)
        {
            return true;
        }

        // "Print spaces before and after addition and subtraction math operators as is in
        // `calc` function": a `+` / `-` gap in a math expression prints as authored
        // ([`ValueCtx::in_math`]). Read ahead of the sign arm below, which would otherwise
        // glue a spaced head sign (`min(- 1px)`) into a valid `-1px`. ⚠️ Prettier asks it of
        // the nearest `calc()` alone; tsv of every math function
        // (`css/values/functions/math_function_sum_gap_prettier_divergence`).
        if ctx.in_math
            && (current_op.is_some_and(ValueOperator::is_sum)
                || next_op.is_some_and(ValueOperator::is_sum))
        {
            return authored_glued(current, next);
        }

        // "Formatting `/`, `+`, `-` sign". A `*` on either side takes the rule out, and so
        // does `calc()`, the nearest function only ([`NearestFunction::Calc`]).
        //
        // So does prettier's `isColorAdjusterNode`, the conjunct the arm opens on: a head
        // `+` / `-` the author SPACED from a number or a hex, inside one of the colour
        // ADJUSTER functions ([`FunctionName::ColorAdjuster`]), is an adjustment rather
        // than an operator and keeps the author's gap
        // (`prettier/tests/format/css/color/color-adjuster.css`,
        // `css/values/functions/color_adjuster_sign`). ⚠️ Its three positional
        // conjuncts are each a bound the fixture pins: the adjuster is the group's OWN
        // function (`path.grandparent`, so a nameless group inside one clears the bit),
        // `i === 0` is asked per COMMA GROUP — which is what a tsv function argument's
        // member list already is — and `!hasEmptyRawBefore` leaves an authored glue
        // glued. At a NUMBER the arm below reaches the same answer by a different road
        // (the merge refusal), so only a hex ever showed the absence.
        let is_color_adjuster_node = ctx.nearest == NearestFunction::ColorAdjuster
            && previous.is_none()
            && matches!(
                current_op,
                Some(ValueOperator::Addition | ValueOperator::Subtraction)
            )
            && is_number_or_hex_member(next)
            && !authored_glued(current, next);

        let beside_multiplication = current_op == Some(ValueOperator::Multiplication)
            || next_op == Some(ValueOperator::Multiplication);
        let sign_keeps_its_gap = (next_op == Some(ValueOperator::Division)
            && !require_space_before)
            || (current_op == Some(ValueOperator::Division) && !require_space_after)
            || (next_op == Some(ValueOperator::Addition) && !require_space_before)
            || (current_op == Some(ValueOperator::Addition) && !require_space_after)
            || next_op == Some(ValueOperator::Subtraction)
            || current_op == Some(ValueOperator::Subtraction);
        // A run of operators is glued from its first onward even where the author spaced
        // it — prettier's second disjunct, which reads the operator's own neighbours.
        let glued = authored_glued(current, next)
            || (current_op.is_some()
                && previous.is_none_or(|p| ValueOperator::of(p, source).is_some()));
        // …unless the glue would MERGE the pair into one token (`introduces_merge` above)
        // — the one place tsv does not follow the arm.
        if !beside_multiplication
            && ctx.nearest != NearestFunction::Calc
            && !is_color_adjuster_node
            && sign_keeps_its_gap
            && glued
            && !introduces_merge
        {
            return true;
        }

        // The `font` shorthand and a custom property keep a glued `/` beside a font-size
        // operand (prettier's §"Formatting `font` property"). ⚠️ The second arm reads the
        // gap on the operator's OWN left, not this gap — so it is the one arm that carries
        // a glue ACROSS a gap the author left open, and it takes `introduces_merge` for
        // that reason: `font: 12px/ * 2` reached `12px/* 2`, output neither parser reads
        // back, through a door the head rule's own refusal does not stand in.
        if ctx.scope.font_shorthand && !introduces_merge {
            if next_op == Some(ValueOperator::Division)
                && authored_glued(current, next)
                && is_possible_font_size(current, source)
            {
                return true;
            }
            if current_op == Some(ValueOperator::Division)
                && previous.is_some_and(|p| authored_glued(p, current))
                && previous.is_some_and(|p| is_possible_font_size(p, source))
            {
                return true;
            }
        }

        false
    }

    /// Build a doc for a comma-separated value list (`CssValue::CommaSeparated`).
    fn build_separated_values_doc(&self, values: &[CssValue]) -> DocId {
        self.d()
            .join(values.iter().map(|v| self.build_css_value_doc(v)), ", ")
    }

    /// What a quoted `url()` holds when that is more than its string: the arguments behind it,
    /// a comma where the author wrote one, or a comment (`url('a.css' /* c */)`), which joins
    /// single-spaced as comments do everywhere (prettier freezes the authored spacing —
    /// conformance_prettier_css.md §CSS: Comments). Never broken over lines, as no `url()` is.
    #[cold]
    #[inline(never)]
    fn build_url_arguments_doc(&self, args: &[CssValue], closing_comma: bool) -> DocId {
        let d = self.d();
        let mut parts = DocBuf::with_capacity(args.len() * 2);
        for (i, arg) in args.iter().enumerate() {
            if let Some(before) = i.checked_sub(1) {
                let gap = &self.source[args[before].span().end_usize()..arg.span().start_usize()];
                let comma = crate::escapes::trim_start_css(gap).starts_with(',');
                parts.push(d.text(if comma { ", " } else { " " }));
            }
            parts.push(self.build_css_value_doc(arg));
        }
        if closing_comma {
            parts.push(d.text(","));
        }
        d.concat(&parts)
    }
}

/// The text between a function's parentheses, read off `raw` — the function's own source
/// slice (`span`), whose last byte the value parser guarantees is the closing `)`.
///
/// The opening paren is found past the **name**, never from the start of `raw`: a name may
/// carry an escaped one (`a\(b(…)` is refused as a name, but `a\28 b(…)` is the name `a(b`),
/// and a `(` inside the name opens no argument list. `None` when the shape isn't
/// `<name>(<interior>)` at all, which is the defensive case the sole caller keeps verbatim.
fn function_paren_interior(raw: &str, name_span: Span, span: Span) -> Option<&str> {
    let after_name = raw.get(name_span.end_usize().checked_sub(span.start_usize())?..)?;
    after_name
        .strip_suffix(')')?
        .split_once('(')
        .map(|(_, i)| i)
}

#[cfg(test)]
mod tests {
    use super::{FunctionName, NearestFunction, ValueOperator, operator_glue_merges};
    use tsv_lang::Span;

    /// [`super::classify_function_name`] over a name that is its whole host — the window
    /// copied out of line for every name shorter than the word, the host read in place for
    /// one exactly as long.
    fn classify_function_name(name: &str) -> FunctionName {
        super::classify_function_name(name, Span::new(0, name.len() as u32))
    }

    /// The plain-operand gate against the rule it stands in front of.
    ///
    /// `value_gap_is_glued` asserts, in debug builds, that a gap its gate answers is one
    /// the full rule would not have glued. This drives every pair of members, followed
    /// by a word, an operator and a one-byte word — each operand kind, each operator, the
    /// three one-byte words the arms key on, and a one-byte identifier that is none of
    /// them — glued and spaced, through every scope the rule reads (a plain value, `font`,
    /// a custom property, `calc()`, another math function, a substitution fallback inside
    /// `calc()`, a colour adjuster, a nameless group, Tailwind's `@utility`), so the
    /// assertion sees each arm with a plain operand on either side.
    ///
    /// The grading is the debug assertion, so this test proves nothing in a build without
    /// debug assertions; the fixtures hold the gate's own answer.
    #[test]
    fn the_plain_operand_gate_never_overrides_an_arm() {
        let members = [
            "ab", "a", "1.5", "12px", "#fff", "'s'", "f(a)", "(a)", "/", "*", "+", "-", ":", "@",
            "{", "}",
        ];
        let scopes: [fn(&str) -> String; 9] = [
            |v| format!("a{{x:{v}}}"),
            |v| format!("a{{font:{v}}}"),
            |v| format!("a{{--x:{v}}}"),
            |v| format!("a{{x:calc({v})}}"),
            |v| format!("a{{x:min({v})}}"),
            |v| format!("a{{x:calc(var(--y,{v}))}}"),
            |v| format!("a{{x:color-mod({v})}}"),
            |v| format!("a{{x:({v})}}"),
            |v| format!("@utility u{{x:--value({v})}}"),
        ];
        let mut formatted = 0u32;
        for first in members {
            for second in members {
                for third in ["ab", "/", "@"] {
                    for (gap1, gap2) in [("", ""), (" ", ""), ("", " "), (" ", " ")] {
                        let value = format!("{first}{gap1}{second}{gap2}{third}");
                        for scope in scopes {
                            // A value the parser refuses reaches no gap; the rest are
                            // graded by the assertion inside the rule.
                            formatted += u32::from(crate::format(&scope(&value)).is_ok());
                        }
                    }
                }
            }
        }
        assert!(formatted > 10_000, "{formatted} values formatted");
    }

    /// The would-merge refusal, cell by cell: gluing a head `-` or `+` to the member
    /// after it must be refused exactly where css-syntax-3 reads the pair as one token.
    #[test]
    fn a_head_sign_merges_only_where_the_pair_is_one_token() {
        let minus = |next| operator_glue_merges(ValueOperator::Subtraction, next);
        let plus = |next| operator_glue_merges(ValueOperator::Addition, next);

        // §4.3.9's first bullet: an ident-start code point — an ASCII letter, `_`, and
        // every non-ASCII code point (tsv's lexer's set, §4.2's two holes at U+00D7 / U+00F7
        // included)
        assert!(minus("a"));
        assert!(minus("f(2.5)"));
        assert!(minus("_a"));
        assert!(minus("é"));
        assert!(minus("×a"));
        assert!(minus("÷a"));
        // …and its second and third: another `-`, and a valid escape whatever it spells
        assert!(minus("-a"));
        assert!(minus(r"\61"));
        assert!(minus(r"\?"));
        assert!(minus(r"\31"));
        // §4.3.10: a number, which can open at a `.`
        assert!(minus("2.5"));
        assert!(minus(".5"));
        assert!(plus("2.5"));
        assert!(plus(".5"));

        // the lossless glues, which tsv takes exactly as prettier does: none of these
        // bytes can continue the operator's token
        for next in ["@a", "(2.5)", "[a]", "'x'", "+a", "*", "/"] {
            assert!(!minus(next), "{next:?} does not merge with a `-`");
        }
        // a `+` starts no ident, so only its number half ever refuses
        for next in ["a", "_a", "é", "-a", r"\61", "@a", "(2.5)", "[a]", "'x'"] {
            assert!(!plus(next), "{next:?} does not merge with a `+`");
        }
        // a `\` that starts no escape at all (§4.3.8) leaves the pair two tokens
        assert!(!minus("\\\n"));
        // a `/` merges with one thing only: a `*`, where the pair opens a comment
        let slash = |next| operator_glue_merges(ValueOperator::Division, next);
        assert!(slash("*"));
        assert!(slash("*2.5"));
        for next in [
            "2.5", "a", "/2.5", "@a", "(2.5)", "[a]", "'x'", "-a", "+a", "",
        ] {
            assert!(!slash(next), "{next:?} does not merge with a `/`");
        }
        // and the operators the rule never asks about
        assert!(!operator_glue_merges(ValueOperator::Multiplication, "2.5"));
        assert!(!operator_glue_merges(ValueOperator::Colon, "2.5"));
        // a member that is nothing at all merges with nothing
        assert!(!minus(""));
    }

    /// The answers the function printer read before it classified a name once, restated
    /// as it asked them: four escape-resolving keyword asks and three verbatim set probes.
    mod reference {
        pub(super) const COLOR_ADJUSTERS: &[&str] = &[
            "red",
            "green",
            "blue",
            "alpha",
            "a",
            "rgb",
            "hue",
            "h",
            "saturation",
            "s",
            "lightness",
            "l",
            "whiteness",
            "w",
            "blackness",
            "b",
            "tint",
            "shade",
            "blend",
            "blenda",
            "contrast",
            "hsl",
            "hsla",
            "hwb",
            "hwba",
        ];
        pub(super) const MATH: &[&str] = &[
            "min",
            "max",
            "clamp",
            "round",
            "mod",
            "rem",
            "sin",
            "cos",
            "tan",
            "asin",
            "acos",
            "atan",
            "atan2",
            "pow",
            "sqrt",
            "hypot",
            "log",
            "exp",
            "abs",
            "sign",
            "progress",
            "random",
            "calc-mix",
            "calc-interpolate",
        ];
        pub(super) const SUBSTITUTION: &[&str] =
            &["var", "env", "attr", "if", "inherit", "random-item"];

        /// Is `name` the grammar keyword `kw`, ASCII case aside and escapes resolved?
        pub(super) fn name_is(name: &str, kw: &str) -> bool {
            let (name_bytes, kw_bytes) = (name.as_bytes(), kw.as_bytes());
            if name_bytes.len() == kw_bytes.len() {
                return name_bytes.eq_ignore_ascii_case(kw_bytes);
            }
            name_bytes.len() > kw_bytes.len()
                && (name_bytes[0].eq_ignore_ascii_case(&kw_bytes[0]) || name_bytes[0] == b'\\')
                && name_bytes.contains(&b'\\')
                && crate::escapes::decodes_to_ascii_ignore_case(name, kw_bytes)
        }

        fn in_set(set: &[&str], name: &str) -> bool {
            set.iter().any(|kw| kw.eq_ignore_ascii_case(name))
        }

        pub(super) fn is_color_adjuster(name: &str) -> bool {
            in_set(COLOR_ADJUSTERS, name)
        }

        pub(super) fn is_math(name: &str) -> bool {
            in_set(MATH, name)
        }

        pub(super) fn is_substitution(name: &str) -> bool {
            name.starts_with("--") || in_set(SUBSTITUTION, name)
        }
    }

    /// One classification answers every question the function printer asked of a named
    /// function's name, exactly as the separate asks did: the nearest-function bit, math
    /// under both parent contexts, and the `url` and `var` arms — over every keyword in
    /// several casings, its near-misses, escape-spelled names (which only the four grammar
    /// keywords resolve), `--dashed` names, and names past the folding buffer.
    #[test]
    fn classifying_a_function_name_answers_as_the_separate_asks_did() {
        use std::fmt::Write as _;

        let check = |name: &str| {
            let class = classify_function_name(name);
            let nearest = if reference::name_is(name, "calc") {
                NearestFunction::Calc
            } else if reference::name_is(name, "type") {
                NearestFunction::Type
            } else if reference::is_color_adjuster(name) {
                NearestFunction::ColorAdjuster
            } else {
                NearestFunction::Other
            };
            assert!(class.nearest() == nearest, "{name:?}: nearest, {class:?}");
            for parent_in_math in [false, true] {
                let in_math = nearest == NearestFunction::Calc
                    || reference::is_math(name)
                    || (parent_in_math && reference::is_substitution(name));
                assert_eq!(
                    class.in_math(parent_in_math),
                    in_math,
                    "{name:?}: in_math under {parent_in_math}, {class:?}"
                );
            }
            assert_eq!(
                class == FunctionName::Url,
                reference::name_is(name, "url"),
                "{name:?}: url, {class:?}"
            );
            assert_eq!(
                matches!(class, FunctionName::Var | FunctionName::EscapedVar),
                reference::name_is(name, "var"),
                "{name:?}: var, {class:?}"
            );
        };

        let keywords = ["calc", "type", "url", "var"]
            .into_iter()
            .chain(reference::COLOR_ADJUSTERS.iter().copied())
            .chain(reference::MATH.iter().copied())
            .chain(reference::SUBSTITUTION.iter().copied());
        for keyword in keywords {
            check(keyword);
            check(&keyword.to_ascii_uppercase());
            let mut mixed = keyword.to_string();
            mixed[..1].make_ascii_uppercase();
            check(&mixed);
            check(&format!("{keyword}x"));
            check(&keyword[1..]);
            check(&keyword[..keyword.len() - 1]);
            check(&format!("-{keyword}"));
            check(&format!("--{keyword}"));
            check(&format!("{keyword}-"));
            check(&format!("{keyword}/"));
            for i in 0..keyword.len() {
                let mut near = keyword.as_bytes().to_vec();
                near[i] = if near[i] == b'z' { b'a' } else { near[i] + 1 };
                check(std::str::from_utf8(&near).unwrap());
            }
            // the first letter escape-spelled, as a hex escape (upper- and lowercase
            // digits, with and without its terminating space) and as an identity escape
            let (first, rest) = (keyword.as_bytes()[0], &keyword[1..]);
            check(&format!("\\{first:x} {rest}"));
            check(&format!("\\{first:X} {rest}"));
            check(&format!("\\{first:06x}{rest}"));
            check(&format!("\\{}{rest}", char::from(first)));
            // and a later letter
            if keyword.len() > 1 {
                let (head, tail) = keyword.split_at(1);
                let (second, tail) = (tail.as_bytes()[0], &tail[1..]);
                check(&format!("{head}\\{second:x} {tail}"));
                check(&format!("{}\\{second:x} {tail}", head.to_ascii_uppercase()));
            }
            // every letter escape-spelled, past the folding buffer
            let mut spelled = String::new();
            for b in keyword.bytes() {
                write!(spelled, "\\{b:06x}").unwrap();
            }
            check(&spelled);
        }
        for name in [
            "",
            "-",
            "--",
            "--x",
            "--X",
            "---",
            "-x",
            r"--\61",
            r"--x\62",
            "\\",
            r"url\",
            r"--\75 rl",
            r"\63",
            r"\75 r",
            r"\75 rlx",
            r"\76 ar ",
            "u/rl",
            "url/",
            "c\\",
            "é",
            "càlc",
            "calc-interpolatex",
            "random-itemx",
            "linear-gradient",
            "translate",
            "translatex",
            "cubic-bezier",
            "color-mix",
            "rgba",
            "selector",
            "attr2",
            // a keyword then NUL bytes: the length compare refuses each, and the 0xFF pad
            // could not spell a NUL besides
            "a\0",
            "var\0",
            "calc\0\0",
            "calc-interpolat\0",
            "\0",
            // the bytes beside the letter ranges, which a case fold must leave alone
            "@",
            "[",
            "`",
            "{",
            "v@r",
            "v`r",
            "var[",
            "var{",
            "\u{80}",
            "var\u{80}",
            "\u{c1}",
            "v\u{e1}r",
            "ÿ",
            // every position's case, at and around the word boundary
            "CALC-INTERPOLATE",
            "Calc-Interpolate",
            "calc-interpolatE",
            "calc-intErpolate",
            "calC-interpolate",
            "RANDOM-ITEM",
            "random-iteM",
            "SaTuRaTiOn",
            "saturatioN",
            "PROGRESS",
            "progresS",
            "abcdefghijklmnop",
            "calc-interpolatf",
            "dalc-interpolate",
        ] {
            check(name);
        }
        check(&"a".repeat(40));
        check(&format!("--{}", "a".repeat(40)));
        check(&format!("calc{}", "a".repeat(40)));
    }

    /// Does `multiplier` send every verbatim keyword's first word to a slot of its own?
    fn multiplier_separates_every_keyword(multiplier: u64) -> bool {
        use super::{NAME_WORD_KEYWORDS, NameWordTable};
        let mut taken = [false; NameWordTable::SLOTS];
        NAME_WORD_KEYWORDS
            .iter()
            .flat_map(|(_, list)| list.split(' '))
            .map(|keyword| NameWordTable::keyword_word(keyword.as_bytes(), 0, keyword.len())[0])
            .all(|word| {
                !std::mem::replace(
                    &mut taken[NameWordTable::slot_under(word, multiplier)],
                    true,
                )
            })
    }

    /// The committed multiplier separates the keywords — what the table's build refuses on
    /// outside a test build, asked here where that build tolerates a collision.
    #[test]
    fn the_committed_multiplier_separates_every_keyword() {
        assert!(
            multiplier_separates_every_keyword(super::NameWordTable::MULTIPLIER),
            "run `cargo test -p tsv_css --lib draw_name_word_multiplier -- --ignored \
             --nocapture` and paste the multiplier it prints into `NameWordTable::MULTIPLIER`"
        );
    }

    /// Draws [`super::NameWordTable::MULTIPLIER`]: the first draw of a `splitmix64` stream
    /// seeded at zero, each OR'd with 1, under which every keyword's first word takes a slot
    /// of its own. Run it after a keyword change the build refuses —
    /// `cargo test -p tsv_css --lib draw_name_word_multiplier -- --ignored --nocapture` — and
    /// paste what it prints. It gives up after a bounded number of draws: past that the table
    /// is too full for its keywords, and `SLOT_BITS` is what to raise.
    #[test]
    #[ignore = "draws a new multiplier; run by hand when the keyword table refuses to build"]
    fn draw_name_word_multiplier() {
        const DRAWS: u64 = 1 << 24;
        let mut state = 0u64;
        for draw in 1..=DRAWS {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            let multiplier = (z ^ (z >> 31)) | 1;
            if multiplier_separates_every_keyword(multiplier) {
                println!("draw {draw}: MULTIPLIER = {multiplier:#018x}");
                println!("committed:   {:#018x}", super::NameWordTable::MULTIPLIER);
                return;
            }
        }
        panic!(
            "no multiplier in {DRAWS} draws separates the keywords: raise \
             `NameWordTable::SLOT_BITS` and draw again"
        );
    }

    /// The name read in place from its host answers as the name alone does: every keyword
    /// in three casings and its near-misses, and the inputs a case fold or a pad could get
    /// wrong, at every offset into a host that carries bytes past the name — so the lanes
    /// the pad covers held something else first — and again with the name ending its host
    /// at every distance from the window's reach.
    #[test]
    fn a_name_read_from_its_host_answers_as_the_name_alone() {
        let mut names: Vec<String> = Vec::new();
        let keywords = ["calc", "type", "url", "var"]
            .into_iter()
            .chain(reference::COLOR_ADJUSTERS.iter().copied())
            .chain(reference::MATH.iter().copied())
            .chain(reference::SUBSTITUTION.iter().copied());
        for keyword in keywords {
            names.push(keyword.to_string());
            names.push(keyword.to_ascii_uppercase());
            names.push(format!("{keyword}x"));
            names.push(format!("{keyword}\0"));
            names.push(keyword[..keyword.len() - 1].to_string());
            names.push(format!("--{keyword}"));
            names.push(format!("\\{:x} {}", keyword.as_bytes()[0], &keyword[1..]));
        }
        names.extend(
            [
                "a\0",
                "@",
                "[",
                "`",
                "{",
                "\u{80}",
                "\u{c1}",
                "ÿ",
                "abcdefghijklmnop",
                "é",
                "-x",
            ]
            .map(String::from),
        );
        for name in &names {
            let alone = classify_function_name(name);
            for prefix in ["", "a", "Ab:", "\u{c1}xyzw!"] {
                for suffix in [
                    "",
                    "(",
                    "(1px)",
                    "ZZZZZZZZZZZZZZZZ",
                    "\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
                    "ÿÿÿÿÿÿÿÿ",
                ] {
                    let host = format!("{prefix}{name}{suffix}");
                    let span = Span::new(prefix.len() as u32, (prefix.len() + name.len()) as u32);
                    assert_eq!(
                        super::classify_function_name(&host, span),
                        alone,
                        "{name:?} in {host:?}"
                    );
                }
            }
        }
    }
}
