// Expression-specific lookahead helpers for arrow function and type argument disambiguation
//
// These functions scan raw bytes to disambiguate syntactic constructs that
// look similar initially but parse differently:
// - Arrow functions vs parenthesized expressions: `(x) => y` vs `(x)`
// - Generic arrow functions vs comparison: `<T>() => x` vs `a < b`
// - Type arguments vs comparison chain: `foo<T>()` vs `foo < a`
//
// All functions operate on byte slices for performance (no tokenization needed).

use super::expression_type_args::TypeArgScan;
use super::scan::{
    identifier_starts_at, is_word_at, skip_identifier, skip_numeric_literal,
    skip_trivia_in_grammar, skip_whitespace_and_comments,
};
use crate::lexer::{KeywordKind, is_es_line_terminator_at, keyword_at};
use std::cell::{Cell, RefCell};
use tsv_lang::source_scan::{
    OperandAnchor, PAREN_HOP_NEEDLES, ScanWalk, is_hop_needle, skip_regex_literal,
};

/// `<` at `pos` is `<=` comparison operator, not an angle bracket open
#[inline]
pub(super) fn is_less_equal_op(bytes: &[u8], pos: usize) -> bool {
    pos + 1 < bytes.len() && bytes[pos + 1] == b'='
}

/// `>` at `pos` is preceded by `=`, making it part of `=>` arrow operator
#[inline]
pub(super) fn is_arrow_close(bytes: &[u8], pos: usize) -> bool {
    pos > 0 && bytes[pos - 1] == b'='
}

/// `>` at `pos` is a `>=` token rather than a type-argument close — every `>` an `=`
/// follows, as tsc's re-scan reads it (`reScanGreaterToken`), so `f<T>==c` closes no list
/// (`f < T >= = c`, a syntax error to tsc and to acorn-typescript alike). The one carve-out
/// is `>=>`, a close glued to an arrow (`<T>(x): A<B>=> x`), which keeps its `>` as the
/// close the type parser needs.
#[inline]
pub(super) fn is_greater_equal_op(bytes: &[u8], pos: usize) -> bool {
    pos + 1 < bytes.len()
        && bytes[pos + 1] == b'='
        && !(pos + 2 < bytes.len() && bytes[pos + 2] == b'>')
}

/// A matched arrow head's byte extents, built by the parser's three head
/// predicates and read by the consequent-context rule
/// ([`super::Parser::parse_arrow_or_rewind`]) — which asks two questions of it,
/// both keyed on what the match already found so neither re-walks the head.
#[derive(Clone, Copy)]
pub(super) struct ArrowHead {
    /// The `(` opening the parameter list — `None` for a `<T>(…)` head. tsc's
    /// `isParenthesizedArrowFunctionExpressionWorker` answers `Tristate.Unknown`
    /// for every `<` outside JSX, so a generic head never commits; keeping the
    /// fact HERE rather than at the site that must not ask means a fourth head
    /// site cannot forget it.
    paren: Option<usize>,
    /// The `)` closing the parameter list.
    close: usize,
}

impl ArrowHead {
    /// The head opening at the `(` at `paren` — a plain `(a) =>` head, or the
    /// `(` an `async` precedes, which tsc classifies by the same rules.
    pub(super) fn at_paren(bytes: &[u8], paren: usize) -> Option<Self> {
        scan_arrow_head_close(bytes, paren).map(|close| Self {
            paren: Some(paren),
            close,
        })
    }

    /// The head whose type parameters open at the `<` at `lt` — a plain `<T>(a) =>` head,
    /// or the `<` an `async` precedes. Never commits — see [`ArrowHead::paren`].
    pub(super) fn at_type_parameters(bytes: &[u8], lt: usize) -> Option<Self> {
        let close = type_parameters_close(bytes, lt + 1)?;
        // `(...) =>` stands behind the `>` (comments allowed: `<T> /* comment */ () =>`)
        let paren = skip_whitespace_and_comments(bytes, close + 1);
        scan_arrow_head_close(bytes, paren).map(|close| Self { paren: None, close })
    }

    /// Whether the head carries a return-type annotation — a `:` right after its
    /// `)`. The consequent-context rule needs this AHEAD of the parse: a head that
    /// then fails to parse as an arrow is rewound only when annotated, so the
    /// parser's own record of a return type (written after the parameters) comes
    /// too late for the head whose parameters were the failure.
    pub(super) fn has_return_type(self, bytes: &[u8]) -> bool {
        bytes.get(skip_whitespace_and_comments(bytes, self.close + 1)) == Some(&b':')
    }

    /// Whether tsc reads this head as a signature without asking — its
    /// `Tristate.True` (see [`paren_head_commits_to_signature`]).
    pub(super) fn commits_to_signature(self, bytes: &[u8]) -> bool {
        self.paren
            .is_some_and(|paren| paren_head_commits_to_signature(bytes, paren))
    }
}

/// tsc's `isModifierKind` set, minus `async` — the words that may open a
/// parameter-property parameter (`(public a)`). `async` is excluded because it is
/// the arrow's own modifier, and because `(async a)` reads as two names.
///
/// Order is alphabetical for reading only; the lookup is a linear compare over fourteen
/// short words on a cold path.
const PARAM_MODIFIERS: &[&[u8]] = &[
    b"abstract",
    b"accessor",
    b"const",
    b"declare",
    b"default",
    b"export",
    b"in",
    b"out",
    b"override",
    b"private",
    b"protected",
    b"public",
    b"readonly",
    b"static",
];

/// Whether the parameter list opening at the `(` at `paren` is one tsc reads as a
/// signature **without asking** — `Tristate.True` from
/// `isParenthesizedArrowFunctionExpressionWorker`, where
/// `tryParseParenthesizedArrowFunctionExpression` parses committed and passes
/// `allowReturnTypeInArrowFunction: true`.
///
/// The distinction is load-bearing for the consequent-context rule, and in BOTH
/// directions. tsc's `true` reaches the arrow's **body**, so an annotated head
/// inside a committed arrow's body keeps its own annotation and the conditional
/// runs out of `:`; speculating on such a head instead truncates the body, finds
/// the `:` the inner annotation would have taken, and keeps the outer arrow — a
/// reading neither tsc nor acorn has. And the converse: a head tsc leaves
/// `Unknown` (`(a)`, `(a, b)`, `(a = 1)`, `([a])`, `({a})`, every `<T>(…)`) has a
/// parenthesized-expression reading, so committing it would reject a program tsc
/// accepts.
///
/// Each arm below is one of tsc's, in its order — a `)`, a binding-pattern open, a
/// rest `...`, a parameter property, then the first name's follower. One
/// deliberate deviation: this reads any identifier-shaped word where tsc asks
/// `isIdentifier()`, so a **reserved** word (`(if: T)`, `(true?: T)`) commits here
/// and does not there. That cannot move a verdict — `(<reserved> :` and
/// `(<reserved> ?` spell no parenthesized expression either, so both readings
/// reject — and it keeps a keyword table out of a byte scan. `this` needs no such
/// argument: tsc admits it explicitly.
fn paren_head_commits_to_signature(bytes: &[u8], paren: usize) -> bool {
    debug_assert_eq!(bytes.get(paren), Some(&b'('));
    let second = skip_whitespace_and_comments(bytes, paren + 1);
    match bytes.get(second) {
        // `()` — a signature when a return type, the `=>` or an error-recovery
        // body brace follows.
        Some(b')') => {
            let third = skip_whitespace_and_comments(bytes, second + 1);
            matches!(bytes.get(third), Some(b':' | b'{')) || bytes[third..].starts_with(b"=>")
        }
        // `([` / `({` — a binding pattern, or a parenthesized array/object.
        Some(b'[' | b'{') => false,
        // `(...` — a rest parameter, which no expression spells.
        Some(b'.') => bytes[second..].starts_with(b"..."),
        Some(_) if identifier_starts_at(bytes, second) => {
            let name = &bytes[second..skip_identifier(bytes, second)];
            let after_name = skip_whitespace_and_comments(bytes, second + name.len());
            // `(public a` — a parameter property. A modifier NOT followed by a
            // name is just a name (`(readonly)`), and an `as` after it makes the
            // pair an assertion on one (`(public as B)`).
            if PARAM_MODIFIERS.contains(&name) && identifier_starts_at(bytes, after_name) {
                return !is_word_at(bytes, after_name, b"as");
            }
            match bytes.get(after_name) {
                // `(a:` — an annotated parameter.
                Some(b':') => true,
                // `(a?` — optional only when `:`, `,`, `=` or `)` follows; any
                // other follower makes the `?` a conditional's own (`(a ? b : c)`,
                // `(a ?? b)`). The `=` must be the assignment token, not the head
                // of `==` or `=>`.
                Some(b'?') => {
                    let past = skip_whitespace_and_comments(bytes, after_name + 1);
                    match bytes.get(past) {
                        Some(b':' | b',' | b')') => true,
                        Some(b'=') => !matches!(bytes.get(past + 1), Some(b'=' | b'>')),
                        _ => false,
                    }
                }
                // `(a,` / `(a=` / `(a)` — could be either; ask by parsing.
                _ => false,
            }
        }
        _ => false,
    }
}

/// Scan an arrow head's parameter list from the `(` at `start`, returning the `)`
/// that closes it when `=>` follows — `None` where the pattern does not hold.
///
/// Handles nested parentheses, the strings / templates / comments / regexes a
/// `(` or `)` can hide inside ([`matching_paren_close`]), and an optional
/// return-type annotation after the `)` (so both `(...) =>` and `(...): type =>`
/// match).
pub(super) fn scan_arrow_head_close(bytes: &[u8], start: usize) -> Option<usize> {
    matching_paren_close(bytes, start).filter(|&close| check_arrow_after_paren(bytes, close + 1))
}

/// Find the `)` closing the `(` at `start`, stepping over every literal a `(` or `)`
/// can hide inside — strings, templates, comments, and **regex literals**.
///
/// The regex step is what separates this from
/// [`matching_delimiter_close`]: that walk leaves a `/…/`
/// significant, so a pattern holding an unescaped `)` (`/\)=>/`) hands it a close the
/// source does not have. Every caller that acts on the `)` ALONE — with no follow-token
/// filter behind it to refuse a false one — must use this walk, because a false close
/// picks up whatever byte follows it as if it were the group's own
/// ([`paren_list_arrow_end`]'s `=>`).
pub(super) fn matching_paren_close(bytes: &[u8], start: usize) -> Option<usize> {
    if start >= bytes.len() || bytes[start] != b'(' {
        return None;
    }

    let end = bytes.len();
    let mut pos = start;
    let mut depth = 0;
    // The regex-vs-division anchor, rebuilt where a `/` asks for it rather than
    // maintained per byte; `OperandAnchor` owns the rule.
    let mut anchor = OperandAnchor::new(start);
    // The grammar's walk of this group, advanced by each ask.
    let mut walk = ScanWalk::default();
    while pos < end {
        // Only `PAREN_HOP_NEEDLES` can move this scan; every other byte reaches
        // the `_ => {}` arm below and was stepped over one at a time, so the walk
        // hops between them a word at a time instead of reading each one
        // (`swar::next_byte_of`, the byte-scan ladder's top rung). The hop is
        // invisible to `anchor` for the same reason it is at
        // `source_scan::scan_to_matching_brace`: `OperandAnchor` resolves lazily
        // and *backwards* from the `/` that asks, so the crossed bytes were never
        // its to see.
        //
        // Per pass over 1,666 TypeScript files this crosses 320,445 inert bytes
        // in runs averaging 5.4, 95% of them in runs of eight or more — but **74%
        // of its hops are adjacent**, past `tsv_css`'s `string_end`, so the hop
        // alone pays the entry cost three times in four for nothing. Measured, it
        // is a REGRESSION without `is_hop_needle` in front of it: +0.015% of the
        // wire run, and it moved the TypeScript format run by −0.046 points where
        // the pre-tested form moves it by −0.174. **The pre-test is not a
        // refinement of this hop; it is the whole of it.**
        if !is_hop_needle(bytes[pos], PAREN_HOP_NEEDLES) {
            pos = tsv_lang::swar::next_byte_of(&bytes[..end], pos, PAREN_HOP_NEEDLES);
            if pos >= end {
                break;
            }
        }
        // Strings, templates, and comments are opaque — a `(`/`)` inside one is
        // not a real delimiter. The shared cursor skips all three in one place
        // (including backtick templates, which this scan historically missed).
        if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
            if bytes[pos] == b'`' && past < end {
                walk.skipped_template(pos, past);
            }
            anchor.skipped_trivia(
                bytes,
                pos,
                past,
                start,
                crate::__private::OPERAND_GRAMMAR,
                &mut walk,
            );
            pos = past;
            continue;
        }
        // Regex literals are the one trivia kind the cursor leaves significant
        // (it needs previous-token context). Skip a real regex so a `)`/`(`
        // inside its pattern isn't counted — e.g. a param default `(a = /\)/)`. A `/`
        // the grammar cannot read (after a `}` it cannot place) ends the scan, as the end
        // of the input does, so no answer depends on what follows the group.
        if bytes[pos] == b'/' {
            let regex = anchor.starts_regex(
                bytes,
                pos,
                start,
                crate::__private::OPERAND_GRAMMAR,
                &mut walk,
            )?;
            if regex && let Some(past) = skip_regex_literal(bytes, pos, end) {
                pos = past;
                anchor.skipped_operand(pos);
                continue;
            }
        }
        match bytes[pos] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(pos);
                }
            }
            _ => {}
        }
        pos += 1;
    }
    None
}

/// Check if `=>` follows (possibly with type annotation `: type`)
#[inline]
fn check_arrow_after_paren(bytes: &[u8], pos: usize) -> bool {
    let pos = skip_whitespace_and_comments(bytes, pos);
    // Check for => directly
    if pos + 1 < bytes.len() && bytes[pos] == b'=' && bytes[pos + 1] == b'>' {
        return true;
    }
    // Check for type annotation: ): type =>
    if pos < bytes.len() && bytes[pos] == b':' {
        return scan_for_arrow(bytes, pos);
    }
    false
}

/// Whether the return-type annotation opening at the `:` at `colon` is followed
/// **immediately** by `=>` — the signal that the `(…)` before it was an arrow's
/// parameter list, not a parenthesized expression.
///
/// Mirrors tsc's rule (`parseParenthesizedArrowFunctionExpression`): scan exactly
/// ONE type, then require `=>` right after it. Hunting for any `=>` at bracket
/// depth 0 is not enough, and tsc's own source names the counterexample —
/// "`a ? (b): c` will have `(b):` parsed as a signature with a return type
/// annotation". That counterexample's other half — `a ? (b) : c => d`, where the
/// one type IS followed by `=>` and the `:` is still the conditional's — is not
/// this scan's to settle: it needs the arrow's whole extent, so the parser asks it
/// by speculation (`Parser::parse_arrow_or_rewind`), as tsc does. Two shapes put a
/// stray `=>` within reach of such a scan, and in neither is the `:` a return-type
/// colon:
///
/// - a depth-0 `?`, which in a type is only a conditional type's `?` and so
///   requires an `extends` before it (`a ? (b, c) : d ? (p) => 1 : e`)
/// - a `=>` belonging to a **function type** in the annotation, which is the
///   type's own arrow and not the signature's (`a ? (b, c) : (p) => 1`)
///
/// What cannot stand at the top level of a type ends the scan, so an assignment
/// (`d = …`), a non-null assertion (`d! ? …`) or a regex body containing `=>` stops
/// it rather than being scanned through. So does a word behind a complete type,
/// which opens the next statement or clause: a `case` clause's test is a
/// parenthesized expression before a `:` as well (`case (a): fn(b)` ⏎ `c => d`,
/// `case (a): case b => c:`).
fn scan_for_arrow(bytes: &[u8], colon: usize) -> bool {
    let end = bytes.len();
    let mut pos = colon + 1;
    // A `?` is type syntax only inside a conditional type, which is introduced by
    // `extends`. Tracked as a flag rather than a count: an undercount would
    // reject a valid annotation, and the whole point of this scan is to stop
    // over-rejecting.
    let mut saw_extends = false;
    let mut position = TypePos::Full;
    // Whether the atom just ended is an `asserts` where a type starts: a predicate's
    // modifier, with the parameter's name behind it, as readily as a type's name.
    let mut behind_asserts = false;
    // Whether a return type starts at the next token: this annotation's, or a nested
    // function type's behind its `=>`. A predicate about a parameter stands nowhere else.
    let mut return_type_ahead = true;

    while pos < end {
        let gap = pos;
        pos = skip_whitespace_and_comments(bytes, pos);
        if pos >= end {
            break;
        }
        let starts_return_type = std::mem::take(&mut return_type_ahead);

        // Strings and templates are opaque (comments were consumed above) and,
        // as literal types, are atoms.
        if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
            position = TypePos::Atom;
            pos = past;
            continue;
        }

        // Consume whole identifiers in one step, so a name's bytes can never be
        // read as operators and so a keyword is matched as a word (never as the
        // opening of an `extendsFoo`).
        if identifier_starts_at(bytes, pos) {
            // A conditional type's `extends` stands behind the type it tests. Anywhere else the
            // word is a type's name (`extends<B[]>`, `A.extends`).
            let extends = position == TypePos::Atom && is_word_at(bytes, pos, b"extends");
            // A predicate's `is` stands behind the parameter it names. Anywhere else the
            // word is a type's name (`is<B[]>`, `a is is`).
            let predicate = position == TypePos::Atom && is_word_at(bytes, pos, b"is");
            // Behind a complete type only a conditional type's `extends` continues it, and on
            // the type's own line a predicate's `is` or the name an `asserts` takes. On a line
            // of its own either is the next statement's first word.
            if position == TypePos::Atom
                && !extends
                && (!(predicate || behind_asserts) || has_line_terminator_between(bytes, gap, pos))
            {
                return false;
            }
            behind_asserts = position == TypePos::Full && is_word_at(bytes, pos, b"asserts");
            position = if extends {
                // The extends-type and both branches are full types.
                saw_extends = true;
                TypePos::Full
            } else if predicate {
                // A predicate's type is a full type: `x is (p: P) => R`.
                TypePos::Full
            } else if matches!(position, TypePos::Atom | TypePos::Name) {
                TypePos::Atom
            } else if starts_return_type && names_predicate_parameter(bytes, pos) {
                // `unique is B`: the parameter, not a type operator with `is` as its operand.
                TypePos::Atom
            } else if opens_construct_type(bytes, pos) {
                TypePos::Full
            } else if TYPE_PREFIX_WORDS.iter().any(|w| is_word_at(bytes, pos, w)) {
                TypePos::Operand
            } else {
                TypePos::Atom
            };
            pos = skip_identifier(bytes, pos);
            continue;
        }

        // A numeric literal type (`-1` included, via the `-` arm below).
        if bytes[pos].is_ascii_digit() {
            pos = skip_numeric_literal(bytes, pos);
            position = TypePos::Atom;
            continue;
        }

        match bytes[pos] {
            b'(' => {
                // A `(` after a complete atom is not type syntax — the type
                // already ended, so the `:` was never a return-type colon
                // (`d as (p) => T`, `async (p) => 1`).
                if position == TypePos::Atom {
                    return false;
                }
                let Some(close) = matching_delimiter_close(bytes, pos) else {
                    return false;
                };
                // At a full-type position the `(` may open a function type's
                // parameter list, whose `=>` belongs to the TYPE and must not be
                // mistaken for the signature's. At an operand position the
                // grammar has no function type, so it is a parenthesized type
                // and a following `=>` is the enclosing arrow's.
                if position == TypePos::Full && paren_starts_function_type(bytes, pos) {
                    let after = skip_whitespace_and_comments(bytes, close + 1);
                    if bytes.get(after) == Some(&b'=') && bytes.get(after + 1) == Some(&b'>') {
                        // The function type's return type is itself a full type.
                        pos = after + 2;
                        position = TypePos::Full;
                        return_type_ahead = true;
                        continue;
                    }
                }
                pos = close + 1;
                position = TypePos::Atom;
            }
            // An object or tuple/array type, or an index/array suffix on an atom.
            b'{' | b'[' => {
                let Some(close) = matching_delimiter_close(bytes, pos) else {
                    return false;
                };
                pos = close + 1;
                position = TypePos::Atom;
            }
            b'<' => {
                // At a full-type position `<…>` is a generic function type's type
                // parameters, whose parameter list follows; anywhere else it is a
                // type-argument list, which completes an atom.
                let close = if position == TypePos::Full {
                    type_parameters_close(bytes, pos + 1)
                } else {
                    position = TypePos::Atom;
                    matching_angle_close(bytes, pos + 1, TypeArgScan::Parse)
                };
                let Some(close) = close else {
                    return false;
                };
                pos = close + 1;
            }
            // The type ended here, so this `=>` is the signature's arrow.
            b'=' if bytes.get(pos + 1) == Some(&b'>') => return true,
            // Union / intersection constituents and a negative literal type's sign
            // take a higher-precedence operand, never a bare function type.
            b'|' | b'&' | b'-' => {
                position = TypePos::Operand;
                pos += 1;
            }
            b'.' => {
                position = TypePos::Name;
                pos += 1;
            }
            // A conditional type's `?` and `:` each introduce a branch, which is
            // a full type.
            b'?' => {
                if !saw_extends {
                    return false;
                }
                position = TypePos::Full;
                pos += 1;
            }
            b':' => {
                position = TypePos::Full;
                pos += 1;
            }
            // Anything else cannot be type syntax, so the type ended without an
            // arrow: a statement or list boundary (`;`, `,`), an operator
            // (`d = …`, `d! ? …`, a `/…/` regex whose body holds a `=>`), or an
            // unbalanced `)`/`]`/`}` closing the group this scan started inside.
            _ => return false,
        }
    }
    false
}

/// Where the type scan stands in the type grammar — which shapes the next token
/// may legally take. The `Full`/`Operand` split is the byte-scan form of the
/// type parser's own `fn_type_disallowed` flag; the two encode the same rule and
/// must move together.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TypePos {
    /// A complete type may start here, function and construct types included.
    Full,
    /// A higher-precedence operand (a union/intersection constituent, a
    /// `keyof`/`typeof` operand): a `(` is a parenthesized type, never a
    /// function type's parameter list.
    Operand,
    /// The next part of a qualified name (`A.is`, `A.keyof<B>`), where every word is a
    /// name, whatever it says elsewhere.
    Name,
    /// A type atom just ended; only suffixes (`[]`, `<…>`, `.`) and operators
    /// may follow.
    Atom,
}

/// Type-level prefix keywords that take an operand of their own, so a `(` right
/// after one still belongs to the type (`keyof (A | B)`, `typeof import('m')`)
/// rather than ending it.
///
/// A type predicate's `asserts` is not one: a parameter's name stands behind it, and
/// `(a): asserts (a) => b` is no arrow function.
const TYPE_PREFIX_WORDS: &[&[u8]] = &[
    b"import",
    b"infer",
    b"keyof",
    b"readonly",
    b"typeof",
    b"unique",
];

/// Whether the word at `pos`, where a return type starts, is the parameter of a type
/// predicate: a name a binding may take, with the predicate's `is` on its line. Most of
/// [`TYPE_PREFIX_WORDS`] are such names (`unique is B`, `keyof is B`). `typeof` is not, so its
/// `is` is the operand (`typeof is<B[]>`).
fn names_predicate_parameter(bytes: &[u8], pos: usize) -> bool {
    let word_end = skip_identifier(bytes, pos);
    let next = skip_whitespace_and_comments(bytes, word_end);
    is_word_at(bytes, next, b"is")
        && !has_line_terminator_between(bytes, word_end, next)
        && keyword_at(bytes, pos, word_end - pos).is_none_or(KeywordKind::can_be_binding_name)
}

/// Whether the word at `pos` opens a construct type, behind which a *whole* type may start,
/// function and construct types included (the [`TypePos::Full`] counterpart of
/// [`TYPE_PREFIX_WORDS`]): a `new`, whose `(params) =>` is the function-type shape, or the
/// `abstract` ahead of one. Any other `abstract` is a type's name.
fn opens_construct_type(bytes: &[u8], pos: usize) -> bool {
    if is_word_at(bytes, pos, b"new") {
        return true;
    }
    if !is_word_at(bytes, pos, b"abstract") {
        return false;
    }
    let next = skip_whitespace_and_comments(bytes, pos + b"abstract".len());
    is_word_at(bytes, next, b"new")
}

/// Whether the `(` at `paren` opens a **function type**'s parameter list rather
/// than a parenthesized type — acorn-typescript's
/// `tsIsUnambiguouslyStartOfFunctionType`, which decides whether a following
/// `=>` belongs to the type (`(b: B) => C`) or terminates it (`(B | C) => …`,
/// where the `=>` is the enclosing arrow's).
///
/// True for `()`, `(...`, and a parameter start (identifier, `this`, or a
/// balanced `{…}`/`[…]` pattern) followed by `:`, `,`, `?`, `=`, or by `) =>`.
///
/// Three callers ask it, for three different `(`s, because it is one question about
/// one shape:
///
/// - the return-type scan above, deciding whether a `=>` past the group is the type's
///   own or the enclosing arrow's;
/// - the type-argument head
///   ([`is_type_arguments_start`](super::Parser::is_type_arguments_start)'s `(` arm),
///   where a parameter list behind the `<` makes every byte to the region's own `>` the
///   function type's;
/// - the type parser's own `(` (`Parser::parse_parenthesized_or_function_type`), at a
///   full-type position: a parameter list, or else a parenthesized type whatever its
///   first token is.
///
/// **tsc's `isUnambiguouslyStartOfFunctionType` admits one shape more**: it runs
/// `parseModifiers` ahead of the parameter start, so `(readonly a: T) => U` and
/// `(public a: T) => U` are function types to the compiler. acorn-typescript's
/// `tsSkipParameterStart` has no modifier step and rejects both outright, so this —
/// the rule the AST wire answers to — is acorn's. tsc's extra step is spelled
/// separately, for the one site that owes it an answer
/// ([`paren_starts_modified_parameter_list`]).
pub(super) fn paren_starts_function_type(bytes: &[u8], paren: usize) -> bool {
    parameter_list_starts_at(bytes, skip_whitespace_and_comments(bytes, paren + 1))
}

/// [`paren_starts_function_type`] with tsc's MODIFIER step ahead of the parameter
/// start — `parseModifiers` in `skipParameterStart`, which is what makes
/// `(readonly a: T) => U` and `(public a: T) => U` function types to the compiler.
///
/// Only the type-argument head asks it, and for one reason: a parameter property is
/// a *grammar* error rather than a parse failure, so the compiler and prettier both
/// read `f<(readonly a: T) => U>(x)` as a generic call and complain about the
/// modifier. Reading the region as a comparison instead would print a different
/// program, so tsv claims it too and lets the type parse produce the rejection.
/// acorn-typescript rejects the input outright, so there is no wire to match and
/// nothing is lost by taking tsc's shape here.
///
/// A modifier is only one where a parameter start follows it (tsc's
/// `canFollowModifier`): everywhere else the same word is the parameter's own NAME,
/// which is what keeps `(readonly: T)`, `(readonly)` and `(readonly, b)` reading
/// exactly as [`paren_starts_function_type`] reads them, and `(readonly + 1)` /
/// `(readonly.a)` out of this arm entirely. At least one modifier must be consumed,
/// so every plain parameter list is the other predicate's alone.
pub(super) fn paren_starts_modified_parameter_list(bytes: &[u8], paren: usize) -> bool {
    let mut pos = skip_whitespace_and_comments(bytes, paren + 1);
    let mut modified = false;
    while identifier_starts_at(bytes, pos) {
        let word = &bytes[pos..skip_identifier(bytes, pos)];
        if !PARAM_MODIFIERS.contains(&word) {
            break;
        }
        let after = skip_whitespace_and_comments(bytes, pos + word.len());
        if !identifier_starts_at(bytes, after) && !matches!(bytes.get(after), Some(b'{' | b'[')) {
            break;
        }
        modified = true;
        pos = after;
    }
    modified && parameter_list_starts_at(bytes, pos)
}

/// The body of [`paren_starts_function_type`], asked at the first significant byte
/// INSIDE the `(` rather than at the paren — so the modifier step can re-ask it past
/// the modifiers it consumed.
fn parameter_list_starts_at(bytes: &[u8], first: usize) -> bool {
    let mut pos = first;
    match bytes.get(pos) {
        // `()` and `(...` are unambiguous.
        None => return false,
        Some(b')') => return true,
        Some(b'.') if bytes[pos..].starts_with(b"...") => return true,
        _ => {}
    }
    // A parameter start: an identifier (covers `this` and contextual keywords),
    // or a destructuring pattern, which is skipped as a balanced group rather
    // than parsed — a malformed one only fails the follow-token check below.
    pos = if identifier_starts_at(bytes, pos) {
        skip_identifier(bytes, pos)
    } else if matches!(bytes[pos], b'{' | b'[') {
        match matching_delimiter_close(bytes, pos) {
            Some(close) => close + 1,
            None => return false,
        }
    } else {
        return false;
    };
    pos = skip_whitespace_and_comments(bytes, pos);
    match bytes.get(pos) {
        // `( xxx :` and `( xxx ,`
        Some(b':' | b',') => true,
        // `( xxx ?` — the optional-parameter marker, not `?.` or `??`
        Some(b'?') => !matches!(bytes.get(pos + 1), Some(b'.' | b'?')),
        // `( xxx =` — a default value, not `=>` (an arrow) or `==` (equality)
        Some(b'=') => !matches!(bytes.get(pos + 1), Some(b'>' | b'=')),
        // `( xxx ) =>`
        Some(b')') => {
            let after = skip_whitespace_and_comments(bytes, pos + 1);
            bytes.get(after) == Some(&b'=') && bytes.get(after + 1) == Some(&b'>')
        }
        _ => false,
    }
}

/// Check whether an `=>` follows the identifier that ends at `ident_end`
///
/// Detects single-parameter arrow functions without parentheses: `x => expr`
/// Returns `true` if pattern `identifier =>` is found (with optional whitespace/comments).
///
/// `ident_end` is the END of the name, not its start: the caller is positioned on a
/// token the lexer has already scanned and delimited, so the name's extent is a fact
/// the parser holds rather than one this scan re-derives. Re-deriving it would walk the
/// whole name a second time, on the hottest path of this lookahead, and through a class
/// that is deliberately **wider** than the lexer's (`skip_identifier` steps over any
/// multi-byte sequence rather than validating `ID_Continue`, see its module). The two
/// agree on every name the lexer accepts and can differ only where the next byte is a
/// non-ASCII non-identifier one, i.e. only where the source is already a lex error.
/// Taking the token's own end is the narrower answer as well as the free one.
pub(super) fn scan_arrow_after_identifier(bytes: &[u8], ident_end: usize) -> bool {
    // **Almost every call on real code has nothing to skip**, so the byte right after the
    // name usually settles the question on its own — the byte-scan ladder's bottom rung,
    // where a pair of compares beats entering a walk whose first act is an L1 table
    // load on the branch's critical path.
    match bytes.get(ident_end) {
        // `x=>1` — the arrow is glued to the name.
        Some(b'=') => bytes.get(ident_end + 1) == Some(&b'>'),
        // Only whitespace or a comment can separate a name from its arrow, and every
        // whitespace byte is `<= 0x20` (ECMAScript `WhiteSpace` ∪ `LineTerminator`
        // has no other ASCII member) while a comment opens with `/`. So a printable
        // ASCII byte that is neither answers `false` outright: the walk would return
        // `ident_end` unmoved and the test below would read this same byte. Non-ASCII
        // falls through — the five bytes that can lead `<NBSP>`/`<ZWNBSP>`/`Zs`/LS/PS
        // are whitespace only after a decode, which is the walk's job, not this test's.
        Some(&b) if b > b' ' && b < 0x80 && b != b'/' => false,
        _ => {
            // Skip whitespace and comments after identifier: `a /* comment */ =>`
            let pos = skip_whitespace_and_comments(bytes, ident_end);

            // Check for =>
            pos + 1 < bytes.len() && bytes[pos] == b'=' && bytes[pos + 1] == b'>'
        }
    }
}

/// Find the `>` closing the type-parameter list opened just before `pos` (the first byte
/// after its `<`), or `None` where an unbalanced `)`, `]` or `}`, or a `;`, stands ahead of
/// it.
///
/// Every angle bracket at the list's own level is type grammar, which is what parts this walk
/// from [`matching_angle_close`], whose `<` may be the operator:
///
/// - A `>` closes whatever follows it. The `=` in `<T extends A<B>= C>` opens a default, and
///   the type parser takes the `>` alone, where that walk reads a `>=`
///   ([`is_greater_equal_op`]). Only the `>` of a `=>` closes nothing.
/// - A bracketed group is stepped over whole. A computed key inside one holds an expression,
///   whose `<` and `>` are operators (`<T extends { [a > b]: A }>`).
///
/// `None` too where an element is headed as no type parameter is
/// ([`type_parameter_head_end`]), asked ahead of walking it. Behind an `async` the `<` is the
/// operator as readily, and there the head is what keeps the walk off the text past a
/// comparison: `async < b ? c > (d) : e => f` holds a `>` with an arrow function's tail
/// behind it, and `[async < a, async < a, …]` would walk the rest of the array from each
/// element. `None` for a default among type ARGUMENTS too, which take none: the elements of
/// `f(async < a, b = async < a, b = …)` are headed as parameters are, and each walk is off
/// them at the second `=`.
pub(super) fn type_parameters_close(bytes: &[u8], pos: usize) -> Option<usize> {
    let end = bytes.len();
    let mut pos = type_parameter_head_end(bytes, pos)?;
    // The open lists, the innermost last: whether each holds type arguments, as one behind a
    // type does, or type parameters.
    let mut lists: smallvec::SmallVec<[bool; 8]> = smallvec::smallvec![false];
    // Whether a type stands right ahead, so that a `<` here opens its arguments.
    let mut behind_type = false;

    while pos < end {
        pos = skip_whitespace_and_comments(bytes, pos);
        if pos >= end {
            break;
        }
        // Strings and templates are opaque (comments were consumed above): an angle inside
        // one isn't significant. No regex skip is needed (unlike `matching_paren_close`): a
        // type holds no regex literal.
        if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
            pos = past;
            continue;
        }
        if identifier_starts_at(bytes, pos) {
            // Behind these words a `<` opens a generic function type's parameters.
            let words: [&[u8]; 3] = [b"extends", b"new", b"is"];
            behind_type = !words.iter().any(|w| is_word_at(bytes, pos, w));
            pos = skip_identifier(bytes, pos);
            continue;
        }
        let was_behind_type = std::mem::take(&mut behind_type);
        match bytes[pos] {
            b'(' | b'[' | b'{' => {
                pos = matching_delimiter_close(bytes, pos)?;
                // `import('m')<T>`
                behind_type = true;
            }
            b')' | b']' | b'}' | b';' => return None,
            b',' if lists.len() == 1 => {
                pos = skip_whitespace_and_comments(bytes, pos + 1);
                // a trailing comma's `>` is the close
                if bytes.get(pos) != Some(&b'>') {
                    pos = type_parameter_head_end(bytes, pos)?;
                }
                continue;
            }
            b'<' => lists.push(was_behind_type),
            b'=' if bytes.get(pos + 1) != Some(&b'>') && lists.last() == Some(&true) => {
                return None;
            }
            b'>' if !is_arrow_close(bytes, pos) => {
                lists.pop();
                if lists.is_empty() {
                    return Some(pos);
                }
            }
            _ => {}
        }
        pos += 1;
    }
    None
}

/// Where the head of the type parameter at `pos` ends — its modifiers and its name — if one
/// stands there: a name a binding may take, with the list's end, the next element, a
/// constraint or a default behind it. `None` for every other text, which a list that parses
/// never holds.
///
/// tsc asks the first half of this ahead of its speculative parse
/// (`isParenthesizedArrowFunctionExpressionWorker` turns away a `<` with neither an
/// identifier nor a `const` behind it) and leaves the follower to that parse.
fn type_parameter_head_end(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut word = skip_whitespace_and_comments(bytes, pos);
    loop {
        if !identifier_starts_at(bytes, word) {
            return None;
        }
        let word_end = skip_identifier(bytes, word);
        let next = skip_whitespace_and_comments(bytes, word_end);
        // A modifier is one only ahead of a name: `<out>`, `<out = A>` and `<out` ⏎
        // `extends A>` name a parameter `out`. On one line the last is an error to every
        // parser, the type parser's to report.
        if is_type_parameter_modifier(bytes, word)
            && identifier_starts_at(bytes, next)
            && !is_word_at(bytes, next, b"extends")
        {
            word = next;
            continue;
        }
        // `await` is a name where the goal and the context make it one, the parser's to say.
        let names = keyword_at(bytes, word, word_end - word)
            .is_none_or(|kw| kw.can_be_binding_name() || kw == KeywordKind::Await);
        let follows = match bytes.get(next)? {
            b',' | b'>' => true,
            b'=' => !matches!(bytes.get(next + 1), Some(b'=' | b'>')),
            _ => is_word_at(bytes, next, b"extends"),
        };
        return (names && follows).then_some(next);
    }
}

/// Whether the word at `pos` is one of the modifiers a type parameter takes ahead of its name.
fn is_type_parameter_modifier(bytes: &[u8], pos: usize) -> bool {
    let modifiers: [&[u8]; 3] = [b"const", b"in", b"out"];
    modifiers.iter().any(|m| is_word_at(bytes, pos, m))
}

/// Whether the element at `pos` of a `<` list is a type with an `extends` behind its first
/// name: a type parameter with a constraint (`T extends A`, `const T extends A`), or a
/// conditional type among type arguments (`A<B, C extends D ? E : F>`). No expression reads
/// this way, whatever stands ahead of the element, so the list is type grammar beyond doubt:
/// only a `class` stands directly ahead of an `extends` behind a `<` or a comma (the name in
/// `class A extends B` is no element's head).
fn element_takes_constraint(bytes: &[u8], pos: usize) -> bool {
    let mut word = skip_whitespace_and_comments(bytes, pos);
    while identifier_starts_at(bytes, word) {
        let next = skip_whitespace_and_comments(bytes, skip_identifier(bytes, word));
        if is_word_at(bytes, next, b"extends") {
            return !is_word_at(bytes, word, b"class");
        }
        if !is_type_parameter_modifier(bytes, word) {
            return false;
        }
        word = next;
    }
    false
}

/// The regex literals an [`angle_close_walk`] passed as plain bytes, read as far as an ask
/// needs and resumed at the next, so one walk reads its text once more at most.
struct PassedRegexes {
    /// Where the reading starts: a position an operand starts at.
    from: usize,
    pos: usize,
    anchor: OperandAnchor,
    walk: ScanWalk,
    /// The start and end of each regex read, in source order.
    spans: Vec<(usize, usize)>,
}

impl PassedRegexes {
    #[cold]
    fn new(from: usize) -> Self {
        Self {
            from,
            pos: from,
            anchor: OperandAnchor::new(from),
            walk: ScanWalk::default(),
            spans: Vec::new(),
        }
    }

    /// Whether the byte ahead of `at`, a `<` or a comma, stands inside a regex. A `/` the
    /// grammar cannot read is taken for a division.
    #[cold]
    fn cover(&mut self, bytes: &[u8], at: usize) -> bool {
        let grammar = crate::__private::OPERAND_GRAMMAR;
        let end = bytes.len();
        while self.pos < at {
            let pos = self.pos;
            if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
                if bytes[pos] == b'`' && past < end {
                    self.walk.skipped_template(pos, past);
                }
                self.anchor
                    .skipped_trivia(bytes, pos, past, self.from, grammar, &mut self.walk);
                self.pos = past;
            } else if bytes[pos] == b'/'
                && self
                    .anchor
                    .starts_regex(bytes, pos, self.from, grammar, &mut self.walk)
                    == Some(true)
                && let Some(past) = skip_regex_literal(bytes, pos, end)
            {
                self.spans.push((pos, past));
                self.anchor.skipped_operand(past);
                self.pos = past;
            } else {
                self.pos += 1;
            }
        }
        let next = self.spans.partition_point(|&(start, _)| start < at);
        next > 0 && at <= self.spans[next - 1].1
    }
}

/// Scan for closing `>` at angle depth 0, tracking all delimiter depths.
///
/// Used by `is_type_arguments_start` to verify that a sequence like `<T | U>`
/// or `<T, (x: number) => void>` is actually type arguments (finds matching `>`).
///
/// Returns `true` if a matching `>` is found before hitting an unbalanced
/// `)`, `]`, `}`, or `;` at depth 0, and the close isn't followed by a token
/// that refuses the list: a `>`-led token (`>`, `>>`, `>>>`, `>>=`, `>>>=`, a lone
/// `>=` only when glued), an `=` glued to the close (see
/// [`type_args_close_is_joined_or_gt_followed`]), or an expression-starting token on the
/// same line (`/=` included, as a regular expression's head).
///
/// The follower half is the one the two readings disagree on. [`TypeArgScan::Relex`] asks
/// about the REGION alone and stops at the matching `>`: past a line terminator the
/// [`TypeArgScan::Parse`] arm below commits the list ahead of any expression, and whether the
/// printer puts a break there is unknowable where the question is asked. (Which followers
/// commit, for tsc and for acorn-typescript, is stated in `docs/conformance_prettier_ts.md`
/// §Relational chain type-argument parens; where tsc refuses one this parse commits on,
/// [`TypeArgScan`]'s soundness property is why the pair still stands.) The `>`-led token is
/// NOT part of that half — a `>>` / `>>=` is one token the printer can never split, so both
/// readings reject it.
pub(super) fn scan_for_closing_angle_bracket(bytes: &[u8], pos: usize, scan: TypeArgScan) -> bool {
    match matching_angle_close(bytes, pos, scan) {
        None => false,
        Some(close) => {
            let after = skip_whitespace_and_comments(bytes, close + 1);
            if type_args_close_is_joined_or_gt_followed(bytes, close + 1, after) {
                return false;
            }
            // Past the `>`-led run, the follower is the half [`TypeArgScan::Relex`] skips.
            !scan.reads_source_as_written()
                || !expression_follows_type_args_close(bytes, close + 1, after)
        }
    }
}

/// Whether the token at `after` — the first past a type-argument list whose closing `>`
/// ends at `close_end` — refuses the list by joining or following that `>`. Two rules,
/// both tsc's:
///
/// - A `>` or `=` GLUED to the close means the close was never one: in an expression the
///   longest punctuator swallows it (`reScanGreaterToken`), so `a<b>>c` is `a < (b >> c)` —
///   acorn re-reads it the same way — `f<T>>= c` is `f < T >>= c`, a comparison assigned
///   to, and `f<() => U>=c` leaves `() => U` nothing to be. The glued `=` reaches here only
///   from a head that committed its list before the follower was read (a function type) or
///   through `>=>`; [`is_greater_equal_op`] keeps every other `>=` from closing at all.
/// - Past a gap, any `>`-led token disqualifies the list
///   (`canFollowTypeArgumentsInExpression` — the close and the `>` would be ambiguous with
///   a re-scanned `>>`): `f<T> > c`, `f<T> >> c`, `f<T> >>= c`, `f<T> >>>= c`.
///
/// The one exception is a spaced lone `>=`: acorn-typescript reads `f<T> >= c` as
/// `(f<T>) >= c` where tsc refuses the list, and tsv keeps acorn's reading (the printer
/// repairs it to the pair every parser reads alike). acorn also reads the list ahead of a
/// spaced `>>=` / `>>>=`, but refuses that as an assignment target except inside a paren
/// or a call argument list, where it skips the check; tsv follows tsc there.
fn type_args_close_is_joined_or_gt_followed(bytes: &[u8], close_end: usize, after: usize) -> bool {
    if after == close_end {
        return matches!(bytes.get(after), Some(b'>' | b'='));
    }
    bytes.get(after) == Some(&b'>') && bytes.get(after + 1) != Some(&b'=')
}

/// Whether the token at `after`, the first past a type-argument list that ended at
/// `close_end`, makes the list's `>` a comparison operator: a token that can start an
/// expression, with no line break before it (acorn's
/// `tokenCanStartExpression && !hasPrecedingLineBreak` bail). `(` (call), a template
/// (tagged template), and other non-expression tokens (`;`, `,`, `)`, `.`, an operator…)
/// continue the instantiation — and across a line break an expression-starting token
/// leaves the `<…>` an instantiation too, whether it then begins a new statement via ASI
/// (`x<y>⏎c`) or continues as an operand (`x<y>⏎++c`). This is acorn-typescript's rule but
/// for one pair of words, which tsc keeps the list ahead of and acorn does not: a same-line
/// `as` or `satisfies` ([`is_assertion_keyword_at`]). The followers tsc refuses beyond it —
/// a `<` on any line, a `+` / `-` past a line break — are asked of the list once it is
/// read ([`type_args_follower_refused_by_tsc_alone`]). The whole follower split, tsc's
/// beside acorn's, is in `docs/conformance_prettier_ts.md` §Relational chain type-argument
/// parens.
fn expression_follows_type_args_close(bytes: &[u8], close_end: usize, after: usize) -> bool {
    after < bytes.len()
        && starts_expression_after_type_args(bytes, after)
        && !is_assertion_keyword_at(bytes, after)
        && !has_line_terminator_between(bytes, close_end, after)
}

/// Whether `as` or `satisfies` stands at `pos`: a binary operator to tsc, whose
/// `canFollowTypeArgumentsInExpression` keeps the list ahead of one (`f<T> as T` asserts
/// over the instantiation), where acorn-typescript lexes either as a plain name that
/// starts an expression and reads the close as a comparison. tsv follows tsc, so a
/// spelling both parse (`f<T> as [T]`, `f<T> as -1`) is tsc's assertion, and `f<T> as;`
/// is rejected as tsc rejects it.
fn is_assertion_keyword_at(bytes: &[u8], pos: usize) -> bool {
    is_word_at(bytes, pos, b"as") || is_word_at(bytes, pos, b"satisfies")
}

/// Whether the token at `after`, the first past a type-argument list whose closing `>`
/// ends at `close_end`, is one tsc's `canFollowTypeArgumentsInExpression` refuses and
/// acorn-typescript does not: a lone `<` on any line, or a lone `+` / `-` past a line
/// terminator.
///
/// tsc turns `<`, `>`, `+` and `-` away BEFORE it asks about a line break — a list
/// followed by `<` never makes sense to it, a `>` would be ambiguous with a re-scanned
/// `>>`, and in that position `+` and `-` are unary operators. acorn-typescript refuses
/// the `>`-led run too ([`type_args_close_is_joined_or_gt_followed`]) and, on the list's
/// own line, the `+` / `-` ([`expression_follows_type_args_close`]); what it keeps is a `<`
/// on any line and a `+` / `-` past a line break (`f<T><U>(z)` is its call
/// `(f<T>)<U>(z)`, `f<T>⏎+c` its sum `(f<T>) + c`). Those are what this answers, so the
/// lookahead keeps acorn's verdict and the parser asks this of a list it has read
/// (`Parser::parse_type_arguments_or_rewind`), taking tsc's comparison only where it
/// parses. `<<`, `<=`, `++`, `--`, `+=` and `-=` are other tokens, past which tsc keeps the
/// list (`f<T>⏎++c` is an instantiation and a new statement, `f<T> <= c` an instantiation
/// compared).
pub(super) fn type_args_follower_refused_by_tsc_alone(
    bytes: &[u8],
    close_end: usize,
    after: usize,
) -> bool {
    let Some(&token) = bytes.get(after) else {
        return false;
    };
    let lone = !matches!(bytes.get(after + 1), Some(&next) if next == token || next == b'=');
    lone && match token {
        b'<' => true,
        b'+' | b'-' => has_line_terminator_between(bytes, close_end, after),
        _ => false,
    }
}

/// Whether the token at `after` REFUSES the type-argument list that ended at `close_end` —
/// the follower half of [`scan_for_closing_angle_bracket`]'s [`TypeArgScan::Parse`]
/// reading, for the parser to ask once the list is parsed and its close is known.
///
/// Every head but one has been asked already: its lookahead reached the close and read this
/// follower before committing. A FUNCTION-TYPE head commits without it
/// (`is_type_arguments_start`'s `(` and `<` arms), because `(…) =>` behind a `<` has no
/// comparison reading to fall back to — so where the follower refuses, no reading is left
/// at all and the parser rejects (`f<(a: T) => U> + 1`, `f<() => U> >> c`), as tsc and
/// acorn-typescript both do.
///
/// A same-line `as` / `satisfies` continues the instantiation here as on every head
/// (`f<(a: T) => U> as C`), tsc's reading ([`is_assertion_keyword_at`]).
pub(super) fn type_args_follower_refuses(bytes: &[u8], close_end: usize, after: usize) -> bool {
    if type_args_close_is_joined_or_gt_followed(bytes, close_end, after) {
        return true;
    }
    expression_follows_type_args_close(bytes, close_end, after)
}

/// Where a generic function type's RETURN begins — the byte past its `=>` — if `pos` (the
/// first byte after an inner `<` that directly follows a type-argument-opening `<`)
/// begins one's type-parameter list: the only type that can start with `<`, so the only
/// valid reading of a `<<` at a type-argument position (`f<<T>(v: T) => void>()`). `Some`
/// iff the list's matching `>` is followed by a parenthesized parameter list whose
/// matching `)` is followed by `=>`. The `=>` requirement is what separates
/// the split from a shift-comparison chain whose right operand is
/// parenthesized (`a << b > (c)`): an arrow can never be a relational
/// operand, so real shift code never has `(…) =>` after the would-be close.
///
/// A generic CONSTRUCT type has the same tail behind its `new`
/// ([`construct_type_arrow_end`]), where `pos` is the first byte after that `<`.
///
/// The `<` behind a shift is an operator as readily, so a `>=` ahead of the close is read as
/// the comparison unless it ends a type parameter's constraint, with a default's `=` behind it
/// (`f<<T extends A<B>= C>(v: T) => void>()`). [`matching_angle_close`] reads that of every
/// element but the first, whose constraint is asked for here ([`element_takes_constraint`]).
pub(super) fn generic_function_type_arrow_end(bytes: &[u8], pos: usize) -> Option<usize> {
    let close = if element_takes_constraint(bytes, pos) {
        type_parameters_close(bytes, pos)?
    } else {
        matching_angle_close(bytes, pos, TypeArgScan::Parse)?
    };
    let after = skip_whitespace_and_comments(bytes, close + 1);
    if bytes.get(after) != Some(&b'(') {
        return None;
    }
    paren_list_arrow_end(bytes, after)
}

/// Where the RETURN type begins — the byte past the `=>` — if the `(` at `paren` opens a
/// parameter list whose matching `)` is followed by `=>`: the tail shared by a plain
/// function type (`(params) =>`), a generic function type's split (`<…>(params) =>`) and a
/// construct type (`new (params) =>`). `paren` must point at the `(`; comments between `)`
/// and `=>` are skipped. The `=>` is the signal that separates these types from a
/// shift/comparison chain or a `new Foo()` value (neither of which has `(…) =>`).
///
/// The offset is for the callers that GRADE the return rather than commit on the arrow
/// alone — a function or construct type inside an index, where an arrow function is as
/// well-formed; every other caller reads only whether there is one.
///
/// The close comes from [`matching_paren_close`], the REGEX-AWARE walk, because the
/// `=>` this reads is whatever byte follows the `)` — so a pattern holding an
/// unescaped `)` (`a < (b, /\)=>/) > c`, a comparison chain to both oracles) would
/// otherwise hand it a close inside the literal and an arrow that is the pattern's own
/// text.
#[inline]
pub(super) fn paren_list_arrow_end(bytes: &[u8], paren: usize) -> Option<usize> {
    let paren_close = matching_paren_close(bytes, paren)?;
    let after_params = skip_whitespace_and_comments(bytes, paren_close + 1);
    (bytes.get(after_params) == Some(&b'=') && bytes.get(after_params + 1) == Some(&b'>'))
        .then_some(after_params + 2)
}

/// Where a construct-signature type's RETURN begins — the byte past its `=>` — if `pos`
/// begins one, `new (params) => R` or the generic `new <T>(params) => R`: the
/// `new`-prefixed sibling of [`paren_starts_function_type`]. `Some` iff a whole-word `new`
/// is followed by a parenthesized parameter list — behind a type-parameter list or not —
/// whose matching `)` is followed by `=>`. The `=>` is what separates the construct TYPE
/// from a `new Foo()` value expression, so `a < new Foo() > (c)` stays a comparison while
/// `f<new () => T>(x)` is a generic call — the same [`paren_list_arrow_end`] tail the
/// plain and generic function-type heads require, the second of which
/// ([`generic_function_type_arrow_end`]) reads the generic form here too: a `new` takes no
/// `<` behind it in an expression, so `new <T>(…) =>` has no other reading. At a
/// type-argument list's own level callers still gate on the closing-`>` follow-token
/// scan, so a construct type only reads as type arguments when a call/tagged-template/end
/// token actually follows the `>`. `pos` may point at `new` directly or (for
/// `abstract new`) past the `abstract` keyword.
pub(super) fn construct_type_arrow_end(bytes: &[u8], pos: usize) -> Option<usize> {
    // Whole-word `new` (not an identifier like `newType`).
    if pos >= bytes.len() || !is_word_at(bytes, pos, b"new") {
        return None;
    }
    let after_new = skip_whitespace_and_comments(bytes, pos + b"new".len());
    match bytes.get(after_new)? {
        b'(' => paren_list_arrow_end(bytes, after_new),
        b'<' => generic_function_type_arrow_end(bytes, after_new + 1),
        _ => None,
    }
}

/// Find the `>` closing the angle-bracket list opened just before `pos`
/// (`pos` is the first byte after the `<`), or `None` if an unbalanced `)`,
/// `]`, `}`, or a top-level `;` intervenes.
///
/// The walk is O(distance to the enclosing delimiter) — it stops at no `,` and no line end —
/// and the parser asks it at every `<` after an operand, so a list of `<` / `<<` siblings
/// (a flag enum's `A = 1 << 2,` members, `f(a < b, …)`, `[a < b, …]`) re-walked the rest of
/// the list from each one: quadratic. Under [`TypeArgScan::Parse`] the answers are memoized
/// per parse ([`AngleCloseMemo`]): the walk from one `<` passes every later top-level `<`
/// inside it, and each of those is a walk of its own over the same bytes from the same
/// state, so its answer is read off this one. [`TypeArgScan::Relex`] re-levels an unbalanced
/// `)`, which a nested walk would not, so it is never memoized.
///
/// Operator disambiguation: `<=` and `>=` are comparison operators (not angle
/// brackets) and `=>` is an arrow operator (not a closing bracket). The `>` of a `>=` is a close
/// where it ends the constraint of a type parameter, with a default's `=` behind it
/// ([`closes_ahead_of_a_default`]). Of the list's own elements that is read behind a comma
/// alone: the ask may start past the first one's head.
///
/// The unbalanced `)` is the one stop the two readings split on. Under
/// [`TypeArgScan::Relex`] a `)` the region did not open is a **paren shell the printer
/// strips**, and the question is about the PRINTED bytes, where it is absent — so it does
/// not end the region and the scan reads on. Without that, the pair this reading exists to
/// justify would erase itself on the next pass: `(a < b) > c` re-read as source stops the
/// scan at its own `)` and prints back out as `a < b > c`. `]`, `}` and a top-level `;`
/// stop both readings — a bracket or brace is never a shell the printer strips, and a `;`
/// ends the statement in either spelling.
pub(super) fn matching_angle_close(bytes: &[u8], pos: usize, scan: TypeArgScan) -> Option<usize> {
    let memoized = scan.reads_source_as_written();
    // The common ask reads one cell: the live parser has recorded nothing (almost no walk
    // passes a nested `<`, the only kind recorded), so the plain walk answers.
    if memoized && memo_may_answer(bytes) {
        return memoized_angle_close(bytes, pos, scan);
    }
    let mut nested = false;
    let answer = angle_close_walk(bytes, pos, scan, &mut nested);
    if memoized && nested {
        record_angle_close(bytes, pos, scan, answer);
    }
    answer
}

/// [`matching_angle_close`] over a memo that holds answers for `bytes`.
#[inline(never)]
fn memoized_angle_close(bytes: &[u8], pos: usize, scan: TypeArgScan) -> Option<usize> {
    if let Some(close) = AngleCloseMemo::lookup(bytes, pos) {
        let answer = (close != NO_CLOSE).then_some(close as usize);
        #[cfg(debug_assertions)]
        assert_eq!(
            answer,
            angle_close_walk(bytes, pos, scan, &mut false),
            "a memoized angle close disagrees with its walk at {pos}"
        );
        return answer;
    }
    let mut nested = false;
    let answer = angle_close_walk(bytes, pos, scan, &mut nested);
    if nested {
        record_angle_close(bytes, pos, scan, answer);
    }
    answer
}

/// Records a walk that passed a nested top-level `<` — the one kind a later ask can start
/// inside — by walking it again with the log on ([`AngleCloseMemo::record`]). Every other
/// walk keeps the plain loop: a logged walk on every ask slowed real code.
#[cold]
#[inline(never)]
fn record_angle_close(bytes: &[u8], pos: usize, scan: TypeArgScan, answer: Option<usize>) {
    // A host's scan of its whole document (Svelte's template, full of tags) passes many a
    // `<` over bytes no live parser reads: settle that before walking again.
    if owner_of(bytes).is_none() || super::scan::templates_open() {
        return;
    }
    let mut log = AngleCloseLog::new();
    angle_close_walk(bytes, pos, scan, &mut log);
    AngleCloseMemo::record(bytes, pos, answer, &log);
}

/// [`matching_angle_close`]'s answers for the innermost live parser's source, keyed by the
/// walk's start ([`memo_key`]; `u32::MAX` for no close).
///
/// An answer is a pure function of the bytes and the start, so the hazards are all about
/// WHICH bytes. Every [`Parser`](super::Parser) names itself the thread's current memo owner
/// for its own slice while it lives ([`AngleCloseMemoGuard`]) and hands the name back when it
/// drops, and only the current owner's slice is answered: a walk over any other slice — a
/// truncated re-walk, a host scanning the whole document between its island parses, any walk
/// once no parser is live — bypasses the memo, so no answer outlives the parser whose bytes
/// it was taken from (a later buffer at the same address and length included). The one map
/// is reused: answers recorded under another owner are cleared at the next owner's first
/// record, and a map grown past [`MEMO_KEPT_ENTRIES`] is dropped rather than kept.
struct AngleCloseMemo {
    /// The parser whose answers `closes` holds.
    owner: u64,
    closes: tsv_lang::FxHashMap<u32, u32>,
}

/// The live parser the memo answers for: its id and its slice ([`slice_key`]), id 0 for none,
/// and whether it has recorded an answer — the one cell the common ask reads.
#[derive(Clone, Copy, PartialEq, Eq)]
struct MemoOwner {
    id: u64,
    source: (usize, usize),
    recorded: bool,
}

const NO_OWNER: MemoOwner = MemoOwner {
    id: 0,
    source: (0, 0),
    recorded: false,
};

/// The most answers a cleared map keeps the capacity for (about 1 MiB of entries): a parse of
/// a larger list leaves its map to be dropped, not parked on the thread.
const MEMO_KEPT_ENTRIES: usize = 1 << 16;

thread_local! {
    static MEMO_OWNER: Cell<MemoOwner> = const { Cell::new(NO_OWNER) };
    static MEMO_NEXT_ID: Cell<u64> = const { Cell::new(1) };
    static ANGLE_CLOSE_MEMO: RefCell<AngleCloseMemo> = RefCell::new(AngleCloseMemo {
        owner: 0,
        closes: tsv_lang::FxHashMap::default(),
    });
}

const NO_CLOSE: u32 = u32::MAX;

fn slice_key(bytes: &[u8]) -> (usize, usize) {
    (bytes.as_ptr() as usize, bytes.len())
}

/// A walk's start as the memo keys it: the first byte at or past `pos` the walk does not
/// step over as a no-op — a delimiter, an angle, a `,`, a `;`, or a byte that may open trivia
/// ([`skip_trivia_in_grammar`]'s fast test). Every byte before it falls through the walk
/// unread, so the walks from both positions are one walk: the start the log records one
/// past a `<` and the one a caller asks at after grading that `<`'s first operand
/// (`a < b, …` asks from behind `b`) are one entry.
#[expect(clippy::cast_possible_truncation, reason = "a source is under 4 GiB")]
fn memo_key(bytes: &[u8], pos: usize) -> u32 {
    let skipped = bytes.get(pos..).map_or(0, |rest| {
        rest.iter()
            .position(|&b| {
                matches!(
                    b,
                    b'<' | b'>'
                        | b'('
                        | b')'
                        | b'['
                        | b']'
                        | b'{'
                        | b'}'
                        | b','
                        | b';'
                        | b'"'
                        | b'\''
                        | b'`'
                        | b'/'
                )
            })
            .unwrap_or(rest.len())
    });
    (pos + skipped) as u32
}

/// A live parser's claim on [`matching_angle_close`]'s memo, handed back on drop. Parsers
/// nest strictly (a host's island parse, the driver's retry), so each drop restores the claim
/// its parser displaced.
pub(super) struct AngleCloseMemoGuard {
    own: MemoOwner,
    displaced: MemoOwner,
}

impl AngleCloseMemoGuard {
    /// Claims the memo for `bytes`, the source a parser is about to read.
    pub(super) fn open(bytes: &[u8]) -> Self {
        let id = MEMO_NEXT_ID
            .try_with(|next| {
                let id = next.get();
                next.set(id + 1);
                id
            })
            .unwrap_or(0);
        let own = MemoOwner {
            id,
            source: slice_key(bytes),
            recorded: false,
        };
        // id 0 (the thread's locals are gone) claims nothing: every walk bypasses.
        let displaced = if id == 0 {
            NO_OWNER
        } else {
            MEMO_OWNER
                .try_with(|owner| owner.replace(own))
                .unwrap_or(NO_OWNER)
        };
        Self { own, displaced }
    }
}

impl Drop for AngleCloseMemoGuard {
    fn drop(&mut self) {
        if self.own.id == 0 {
            return;
        }
        let Ok(current) = MEMO_OWNER.try_with(|owner| {
            let current = owner.get();
            // Out of order (never, today): the displaced owner may be gone, so restore none
            // rather than revive a dead parser's claim on bytes that may since have changed.
            owner.set(if current.id == self.own.id {
                self.displaced
            } else {
                NO_OWNER
            });
            current
        }) else {
            return;
        };
        debug_assert!(
            current.id == self.own.id,
            "parsers drop in the order they were made"
        );
        // A map the parse grew past the kept size goes with it rather than staying parked.
        if current.recorded {
            let _ = ANGLE_CLOSE_MEMO.try_with(|memo| {
                if let Ok(mut memo) = memo.try_borrow_mut()
                    && memo.owner == self.own.id
                    && memo.closes.capacity() > MEMO_KEPT_ENTRIES
                {
                    memo.closes = tsv_lang::FxHashMap::default();
                }
            });
        }
    }
}

/// The live owner, when it reads `bytes`.
fn owner_of(bytes: &[u8]) -> Option<MemoOwner> {
    let owner = MEMO_OWNER.try_with(Cell::get).ok()?;
    (owner.id != 0 && owner.source == slice_key(bytes)).then_some(owner)
}

/// Whether the live parser reads `bytes` and has recorded an answer — else no ask can hit.
#[inline]
fn memo_may_answer(bytes: &[u8]) -> bool {
    MEMO_OWNER
        .try_with(|owner| {
            let owner = owner.get();
            owner.recorded && owner.source == slice_key(bytes)
        })
        .unwrap_or(false)
}

impl AngleCloseMemo {
    /// The answer the live owner recorded for the walk from `pos`, if any ([`NO_CLOSE`] for
    /// a walk that finds no close). A walk inside an
    /// open template skip reads the thread's template nesting count, not the bytes alone, so
    /// it is never answered from (nor recorded into) the memo.
    fn lookup(bytes: &[u8], pos: usize) -> Option<u32> {
        let owner = owner_of(bytes)?;
        if super::scan::templates_open() {
            return None;
        }
        ANGLE_CLOSE_MEMO
            .try_with(|memo| {
                let memo = memo.borrow();
                if memo.owner != owner.id {
                    return None;
                }
                memo.closes.get(&memo_key(bytes, pos)).copied()
            })
            .ok()
            .flatten()
    }

    /// Records the walk from `pos` and every nested walk its log settled — only a walk that
    /// passed a nested top-level `<` ([`record_angle_close`]): a later ask can start inside no
    /// other, so the rest are asked again at a cost bounded by their own length.
    #[expect(clippy::cast_possible_truncation, reason = "a source is under 4 GiB")]
    fn record(bytes: &[u8], pos: usize, answer: Option<usize>, log: &AngleCloseLog) {
        let Some(owner) = owner_of(bytes) else {
            return;
        };
        let _ = MEMO_OWNER.try_with(|cell| {
            cell.set(MemoOwner {
                recorded: true,
                ..owner
            });
        });
        let _ = ANGLE_CLOSE_MEMO.try_with(|memo| {
            let mut memo = memo.borrow_mut();
            if memo.owner != owner.id {
                memo.owner = owner.id;
                if memo.closes.capacity() > MEMO_KEPT_ENTRIES {
                    memo.closes = tsv_lang::FxHashMap::default();
                } else {
                    memo.closes.clear();
                }
            }
            let encode = |close: Option<usize>| close.map_or(NO_CLOSE, |c| c as u32);
            memo.closes.insert(memo_key(bytes, pos), encode(answer));
            for &(start, close) in &log.settled {
                memo.closes.insert(memo_key(bytes, start as usize), close);
            }
            // A walk that found no close leaves every nested walk still open: each of those
            // reads on to the same stop and finds none either.
            if answer.is_none() {
                let operands = log.operands.iter().map(|(end, _)| end);
                let open = log.open.iter().filter(|&&start| start != NOT_LOGGED);
                for &start in open.chain(operands) {
                    memo.closes
                        .insert(memo_key(bytes, start as usize), NO_CLOSE);
                }
            }
        });
    }
}

/// The nested walks one [`angle_close_walk`] passes: the start of every top-level `<` it
/// opens (one past it), settled with its `>` when that closes. A nested walk starts in the
/// state the outer one is in there — every delimiter depth 0, its own angle depth 1 — and
/// reads the same bytes, so it ends where the outer one's count returns below that `<`.
/// The one exception is a `>` closing ahead of a default's `=`
/// ([`closes_ahead_of_a_default`]), which the head of the constrained element tells: a walk that
/// starts past that head, or at a list whose first element it is, cannot read it and takes a
/// `>=` there. Those starts are not logged.
///
/// A walk may start past the first operand of its list too, and where that is a group or a
/// string no `<` marks the place (`a < (b) < c, …` asks from behind the `)`). So the end of
/// each in a list's first element is a start with the list's answer.
struct AngleCloseLog {
    open: smallvec::SmallVec<[u32; 8]>,
    /// The end of each group or string passed in an open list's first element, with the count
    /// of open lists there.
    operands: smallvec::SmallVec<[(u32, u32); 8]>,
    settled: smallvec::SmallVec<[(u32, u32); 8]>,
}

/// An open walk [`AngleCloseLog`] holds the place of and logs no answer for.
const NOT_LOGGED: u32 = u32::MAX;

impl AngleCloseLog {
    fn new() -> Self {
        Self {
            open: smallvec::SmallVec::new(),
            operands: smallvec::SmallVec::new(),
            settled: smallvec::SmallVec::new(),
        }
    }

    /// Takes the last operand passed in the innermost open list off the log.
    fn pop_operand(&mut self) -> Option<u32> {
        let &(end, lists) = self.operands.last()?;
        if lists as usize != self.open.len() {
            return None;
        }
        self.operands.pop();
        Some(end)
    }
}

/// What [`angle_close_walk`] tells its caller of the nested top-level `<`s it passes: the plain
/// walk's `bool` only that it passed one, the [`AngleCloseLog`] each one's start and close.
trait WalkLog {
    /// A top-level `<` opened, its nested walk starting at `start`.
    fn opened(&mut self, start: usize);
    /// A group or a string in the first element of the innermost open walk ended just before
    /// `end`.
    fn passed_operand(&mut self, end: usize);
    /// The innermost open nested walk closed at `at`.
    fn closed(&mut self, at: usize);
    /// The innermost open nested walk closed ahead of a default's `=`, in the `first` element of
    /// the enclosing one or in a later one.
    fn closed_ahead_of_a_default(&mut self, first: bool);
}

impl WalkLog for bool {
    #[inline]
    fn opened(&mut self, _start: usize) {
        *self = true;
    }

    #[inline]
    fn passed_operand(&mut self, _end: usize) {}

    #[inline]
    fn closed(&mut self, _at: usize) {}

    #[inline]
    fn closed_ahead_of_a_default(&mut self, _first: bool) {}
}

impl WalkLog for AngleCloseLog {
    #[expect(clippy::cast_possible_truncation, reason = "a source is under 4 GiB")]
    fn opened(&mut self, start: usize) {
        self.open.push(start as u32);
    }

    #[expect(clippy::cast_possible_truncation, reason = "a source is under 4 GiB")]
    fn passed_operand(&mut self, end: usize) {
        if self.open.last().is_some_and(|&start| start != NOT_LOGGED) {
            self.operands.push((end as u32, self.open.len() as u32));
        }
    }

    #[expect(clippy::cast_possible_truncation, reason = "a source is under 4 GiB")]
    fn closed(&mut self, at: usize) {
        while let Some(end) = self.pop_operand() {
            self.settled.push((end, at as u32));
        }
        if let Some(start) = self.open.pop()
            && start != NOT_LOGGED
        {
            self.settled.push((start, at as u32));
        }
    }

    fn closed_ahead_of_a_default(&mut self, first: bool) {
        while self.pop_operand().is_some() {}
        self.open.pop();
        if first {
            while self.pop_operand().is_some() {}
            if let Some(list) = self.open.last_mut() {
                *list = NOT_LOGGED;
            }
        }
    }
}

/// A list an [`angle_close_walk`] has open: the one it starts in, and each nested one.
struct OpenList {
    /// Where its current element starts, one past the `<` or the last comma. `None` for the
    /// first element of the walk's own list, whose head the walk may have started past.
    element: Option<usize>,
    /// Whether that is its first element.
    first: bool,
}

/// Whether the innermost of the `open` lists is on its first element.
#[inline]
fn in_first_element(open: &[OpenList]) -> bool {
    open.last().is_some_and(|list| list.first)
}

/// Whether the `>` of a `>=` met with `open` lists is a close with a default's `=` behind it
/// (`U extends A<B>= C`) rather than the comparison. The list it closes ends the constraint of
/// the element the enclosing list is on: no default follows a `>` any other way, and no
/// expression holds such an element ([`element_takes_constraint`]), whatever the text ahead of
/// it reads as. A `<` or a comma inside a regex starts none, which `in_regex` answers for the
/// start of the element.
fn closes_ahead_of_a_default(
    bytes: &[u8],
    open: &[OpenList],
    in_regex: impl FnOnce(usize) -> bool,
) -> bool {
    let [.., list, _] = open else {
        return false;
    };
    list.element
        .is_some_and(|element| element_takes_constraint(bytes, element) && !in_regex(element))
}

fn angle_close_walk(
    bytes: &[u8],
    mut pos: usize,
    scan: TypeArgScan,
    log: &mut impl WalkLog,
) -> Option<usize> {
    let mut paren_depth: i32 = 0;
    let mut bracket_depth: i32 = 0;
    let mut brace_depth: i32 = 0;
    // The open lists, the walk's own first.
    let mut open: smallvec::SmallVec<[OpenList; 8]> = smallvec::smallvec![OpenList {
        element: None,
        first: true,
    }];
    // Whether a `/` that opens no comment was passed, the first place known to start an operand,
    // and what was read from there: what [`closes_ahead_of_a_default`] asks of a regex.
    let mut slash = false;
    let mut operand = bytes[..pos].trim_ascii_end().ends_with(b"<").then_some(pos);
    let mut regexes: Option<PassedRegexes> = None;
    let end = bytes.len();

    while pos < end {
        // Strings, templates, and comments are opaque (the shared cursor skips
        // all three); a `<`/`>`/`;` inside one isn't significant. No regex skip is
        // needed (unlike `matching_paren_close`): this verifies a type-argument
        // sequence `<…>`, where a `/…/` regex literal can't appear.
        // TODO: the caller that grades the tail after a `<<`
        // (`generic_function_type_arrow_end`) is the exception, since that text may be a
        // shift's right operand: `c << />(x)=>/.source` is over-rejected. Skip a regex there.
        if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
            let own_level = paren_depth == 0 && bracket_depth == 0 && brace_depth == 0;
            if bytes[pos] != b'/' && own_level && in_first_element(&open) {
                log.passed_operand(past);
            }
            pos = past;
            continue;
        }
        match bytes[pos] {
            b'<' if is_less_equal_op(bytes, pos) => pos += 1,
            // Angle depth only tracks at delimiter depth 0 — `<`/`>` inside a
            // balanced `(…)`, `[…]`, or `{…}` (e.g. `<[T<A>]>`) pair up within
            // that delimiter and must not leak into the outer angle count.
            b'<' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                log.opened(pos + 1);
                operand = operand.or(Some(pos + 1));
                open.push(OpenList {
                    element: Some(pos + 1),
                    first: true,
                });
            }
            b',' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                if let Some(list) = open.last_mut() {
                    list.element = Some(pos + 1);
                    list.first = false;
                }
                operand = operand.or(Some(pos + 1));
            }
            b'/' => slash = true,
            b'>' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                if is_arrow_close(bytes, pos) {
                    // `=>` arrow operator, not a closing angle bracket
                } else {
                    let greater_equal = is_greater_equal_op(bytes, pos);
                    let in_regex = |element| {
                        slash
                            && regexes
                                .get_or_insert_with(|| {
                                    PassedRegexes::new(operand.unwrap_or(element))
                                })
                                .cover(bytes, element)
                    };
                    if greater_equal && !closes_ahead_of_a_default(bytes, &open, in_regex) {
                        pos += 2; // the `=` too
                        continue;
                    }
                    open.pop();
                    let Some(enclosing) = open.last() else {
                        return Some(pos);
                    };
                    // The `>` closing the innermost open `<`: the log's open starts are the
                    // nested lists open before this `>`, one each.
                    if greater_equal {
                        log.closed_ahead_of_a_default(enclosing.first);
                    } else {
                        log.closed(pos);
                    }
                }
            }
            b'(' => paren_depth += 1,
            b')' => {
                paren_depth -= 1;
                if paren_depth < 0 {
                    if scan.reads_source_as_written() {
                        return None; // Unbalanced - hit call/group end
                    }
                    // A shell the printer strips is not in the form this reading grades;
                    // re-level and read on (see the doc above).
                    paren_depth = 0;
                }
                let own_level = paren_depth == 0 && bracket_depth == 0 && brace_depth == 0;
                if own_level && in_first_element(&open) {
                    log.passed_operand(pos + 1);
                }
            }
            b'[' => bracket_depth += 1,
            b']' => {
                bracket_depth -= 1;
                if bracket_depth < 0 {
                    return None; // Unbalanced - hit array end
                }
                let own_level = paren_depth == 0 && bracket_depth == 0 && brace_depth == 0;
                if own_level && in_first_element(&open) {
                    log.passed_operand(pos + 1);
                }
            }
            b'{' => brace_depth += 1,
            b'}' => {
                brace_depth -= 1;
                if brace_depth < 0 {
                    return None; // Unbalanced - hit block end
                }
                let own_level = paren_depth == 0 && bracket_depth == 0 && brace_depth == 0;
                if own_level && in_first_element(&open) {
                    log.passed_operand(pos + 1);
                }
            }
            // Statement end — but only at the top level. Inside a balanced `{…}` a `;`
            // is an object-type member separator (`<{ a: number; b: string }>`).
            b';' if paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => return None,
            _ => {}
        }
        pos += 1;
    }
    None
}

/// Find the `)`/`]`/`}` closing the `(`/`[`/`{` at `open`, or `None` if a
/// different delimiter closes unbalanced first or the input ends. Strings,
/// templates, and comments are opaque, like `matching_angle_close` (and like it,
/// no regex skip — a `)` inside a regex parameter default could close early,
/// which only fails toward the shift/comparison reading).
pub(super) fn matching_delimiter_close(bytes: &[u8], open: usize) -> Option<usize> {
    // paren, bracket, brace
    let target = match bytes.get(open)? {
        b'(' => 0,
        b'[' => 1,
        b'{' => 2,
        _ => return None,
    };
    let mut depths = [0i32; 3];
    let end = bytes.len();
    let mut pos = open;

    while pos < end {
        if let Some(past) = skip_trivia_in_grammar(bytes, pos, end) {
            pos = past;
            continue;
        }
        let slot = match bytes[pos] {
            b'(' | b')' => Some(0),
            b'[' | b']' => Some(1),
            b'{' | b'}' => Some(2),
            _ => None,
        };
        if let Some(slot) = slot {
            if matches!(bytes[pos], b'(' | b'[' | b'{') {
                depths[slot] += 1;
            } else {
                depths[slot] -= 1;
                if slot == target && depths[slot] == 0 {
                    return Some(pos);
                }
                if depths[slot] < 0 {
                    return None; // Unbalanced - a different group ended here
                }
            }
        }
        pos += 1;
    }
    None
}

/// Whether the token starting at `pos` can begin an expression and therefore
/// turns a would-be type-argument `<…>` into a relational chain (acorn's
/// `tokenCanStartExpression` bail): identifier (covers keyword operands like
/// `typeof`), numeric literal (including `.5`), string, `[`, `{`, or a prefix
/// operator. The question is about the TOKEN, not its first byte: `!=`, `+=` and
/// `-=` share a byte with a prefix operator but start nothing. `(` (call) and
/// `` ` `` (tagged template) continue the instantiation instead and are
/// deliberately excluded; a `/`-led regex is excluded because acorn also rejects
/// `x < y > /a/` (a `/` there is the division operator to both parsers) — except one
/// opening `/=`, the head tsc's `isStartOfExpression` counts, since an assignment
/// operator never continues a list the way a binary one does.
pub(super) fn starts_expression_after_type_args(bytes: &[u8], pos: usize) -> bool {
    if identifier_starts_at(bytes, pos) {
        // A word starts an expression unless it is a keyword that begins none
        // (`KeywordKind::starts_expression`, the parser's own set): the binary keyword
        // operators `in` / `instanceof` (`f<T> in x` is `(f<T>) in x`) and the statement and
        // clause keywords — acorn's keyword tokens without `startsExpr`, where tsc's
        // `isStartOfExpression` agrees — so a Svelte head's `catch` keeps the list
        // (`{#await f<T> catch e}`). Every other word starts an expression, `as` /
        // `satisfies` included (acorn lexes those as plain names, and a type assertion's
        // operand may be one); the follower check after a close lets those two through
        // as binary operators (`is_assertion_keyword_at`).
        let len = skip_identifier(bytes, pos) - pos;
        return keyword_at(bytes, pos, len).is_none_or(KeywordKind::starts_expression);
    }
    let b = bytes[pos];
    // `!`, `+` and `-` start an expression only as a prefix operator — negation (`!x`),
    // a unary sign (`+x`) or a prefix update (`++x`; acorn's `tt.prefix` / `tt.plusMin` /
    // `tt.incDec`, all `startsExpr`). Followed by `=` each is instead an operator that
    // starts nothing — `!=` / `!==` equality, `+=` / `-=` assignment — so a would-be close
    // followed by one continues the instantiation (`f<T> != c` is `(f<T>) != c`,
    // `f<T> += c` assigns to `f<T>`).
    if matches!(b, b'!' | b'+' | b'-') {
        return bytes.get(pos + 1) != Some(&b'=');
    }
    // `/=` is the one assignment operator that can also START an expression — as the head
    // of a regular expression literal — so on the same line it refuses the list, as tsc's
    // `isStartOfExpression` does (`f<T> /= c/g` is `(f < T) > /= c/g`, and `f<T> /= c` an
    // unterminated literal). A bare `/` is a binary operator and continues the list.
    if b == b'/' {
        return bytes.get(pos + 1) == Some(&b'=');
    }
    b.is_ascii_digit()
        || matches!(b, b'\'' | b'"' | b'[' | b'{' | b'~')
        || (b == b'.' && pos + 1 < bytes.len() && bytes[pos + 1].is_ascii_digit())
}

/// Whether the byte range contains an ECMAScript line terminator (LF, CR,
/// U+2028, U+2029 — the latter two as UTF-8 `e2 80 a8`/`a9`).
pub(super) fn has_line_terminator_between(bytes: &[u8], from: usize, to: usize) -> bool {
    let mut pos = from;
    while pos < to && pos < bytes.len() {
        if is_es_line_terminator_at(bytes, pos) {
            return true;
        }
        pos += 1;
    }
    false
}
