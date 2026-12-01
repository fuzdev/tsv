// CSS number grammar — the single source of truth for how a numeric token is
// scanned, shared by the lexer (token spans), the parser (dimension classification),
// and the printer (value/prelude normalization). Pure functions over `&str`;
// no allocation, no AST. Formatting (leading-zero/trailing-zero normalization)
// lives in `printer::value_normalization`, not here — this module is grammar only.

use std::ops::Range;

/// Can `ch` continue a dimension unit / CSS identifier?
///
/// Used to decide whether a trailing `.` belongs to the number: a unit char
/// after the dot (`1.px`, `1.png`) means the dot is not a number terminator.
///
/// Every non-ASCII char continues one, so the question is ASCII-only and never needs
/// `char::is_alphabetic`'s Unicode table ([`continues_unit_byte`] asks it of a UTF-8
/// lead byte).
#[inline]
pub(crate) fn continues_unit(ch: char) -> bool {
    !ch.is_ascii() || continues_unit_byte(ch as u8)
}

/// [`continues_unit`] asked of the first byte of the text after the dot — exact, since
/// every byte at or above 0x80 leads (or continues) a non-ASCII char.
#[inline]
const fn continues_unit_byte(b: u8) -> bool {
    b >= 0x80 || b.is_ascii_alphabetic() || matches!(b, b'_' | b'-' | b'\\')
}

/// Byte length of a scientific-notation exponent at the start of `s`
/// (`[eE][+-]?\d+`), or 0 if none. Tells `1e10` (exponent) apart from `1em`
/// (a unit): an exponent requires a digit after the optional sign.
pub(crate) fn exponent_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.is_empty() || (bytes[0] != b'e' && bytes[0] != b'E') {
        return 0;
    }
    let mut i = 1;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    if i >= bytes.len() || !bytes[i].is_ascii_digit() {
        return 0;
    }
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    i
}

/// Does `bytes` open with a number's DIGITS — a digit, or a `.` then a digit? The head
/// [`number_part_len`] accepts past its optional sign, and all of css-syntax-3 §4.3.10's
/// "Would start a number" past the sign: every longer shape (an exponent, a trailing `.`)
/// extends a prefix that already qualified.
#[inline]
fn opens_number_digits(bytes: &[u8]) -> bool {
    match bytes.first() {
        Some(b) if b.is_ascii_digit() => true,
        Some(b'.') => bytes.get(1).is_some_and(u8::is_ascii_digit),
        _ => false,
    }
}

/// Does `s` open with a number — `number_part_len(s) > 0`, answered from its first
/// three bytes at most (an optional sign, then [`opens_number_digits`]) rather than by
/// scanning the number to its end. For the callers that need only the classification
/// (is this leaf a dimension? can an operator stand here?); the length stays
/// [`number_part_len`]'s.
#[inline]
pub(crate) fn starts_number(s: &str) -> bool {
    let bytes = s.as_bytes();
    let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let answer = opens_number_digits(&bytes[sign..]);
    debug_assert_eq!(answer, number_part_len(s) > 0, "starts_number({s:?})");
    answer
}

/// css-syntax-3 §4.3.10 "Would start a number", asked of a `sign` and the text after it:
/// [`starts_number`] over the pair, whose sign is already in hand.
///
/// The sign and `after`'s head are asked together because neither answers alone: `-.5`
/// is a number where `.5`'s own reading says nothing about the pair.
#[inline]
pub(crate) fn sign_starts_number(sign: u8, after: &str) -> bool {
    debug_assert!(matches!(sign, b'+' | b'-'), "a sign, not {sign:?}");
    opens_number_digits(after.as_bytes())
}

/// Byte length of the numeric prefix of `s`, or 0 if it doesn't start with a
/// number. Mirrors prettier's `\d*\.\d+ | \d+\.?` plus a scientific-notation
/// exponent (`[eE][+-]?\d+`) and an optional leading sign. A bare trailing `.`
/// is part of the number only before a terminator or exponent (`1.`, `1.e1`),
/// not before a unit char, so `1.png` keeps the `.` with the unit.
pub(crate) fn number_part_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0;

    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let has_integer_digits = i > int_start;
    let mut has_fraction_digits = false;

    if i < bytes.len() && bytes[i] == b'.' {
        let after_dot = &s[i + 1..];
        if i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            has_fraction_digits = true;
        } else if exponent_len(after_dot) > 0 {
            // Trailing dot before an exponent: `1.e1`.
            i += 1;
        } else if has_integer_digits
            && after_dot
                .as_bytes()
                .first()
                .is_none_or(|&b| !continues_unit_byte(b) && b != b'.')
        {
            // Trailing dot before a number terminator / EOF: `1.` → `1`. A *second*
            // dot (`1..`) is excluded (`b != b'.'`): consuming this dot would strip it
            // (`1.` → `1`) and re-glue the leftover onto the next token
            // (`1..e-10` → `1.e-10`, `1..` → `1.`), which re-parses as a number and
            // normalizes again — an F1 non-idempotency. A malformed consecutive-double-
            // dot number is instead left verbatim (like `..5` / `1.5.5` / `1.px`
            // already are; prettier normalizes `1..` → `1`, a cataloged divergence).
            i += 1;
        }
    }

    if !has_integer_digits && !has_fraction_digits {
        return 0; // Just a sign and/or a lone dot — not a number.
    }

    i + exponent_len(&s[i..])
}

/// Does the text right behind a number join it to what follows — a `.`, or a second exponent
/// (`5e0` + `e1`)?
///
/// Such a number must keep its bytes. Its canonical form can end short of where the
/// author's did — a trimmed fraction, a dropped zero exponent — and then the text behind it is
/// read as the missing half: `1.0.0` (the numbers `1.0` and `.0`, css-syntax-3 §4.3.12) as
/// `1` + `.0`, one number; `5e0e1` as `5` + `e1`. A lone `.` behind it is the same hazard one
/// pass later (`5.0.` → `5.` → `5`). Only invalid runs, and the custom-property text that can
/// hold any run (`--v: 1.10.0`), put one there: a valid number's own `.` or exponent is inside
/// [`number_part_len`]'s extent already.
#[inline]
pub(crate) fn joins_number(after: &str) -> bool {
    match after.as_bytes().first() {
        Some(b'.') => true,
        Some(b'e' | b'E') => exponent_len(after) > 0,
        _ => false,
    }
}

/// The run `after` opens, where `after` is the text right behind a number it joins
/// ([`joins_number`]): the dots, numbers and unit letters up to the first byte that is none of
/// them. A `-` ends it, the sign or operator of what follows, unless it is an exponent's.
#[derive(Clone, Copy)]
pub(crate) struct JoinedRun {
    /// The run's byte length.
    pub(crate) len: usize,
    /// Where its last number begins — a lone `.` counts as one — and where the unit behind that
    /// number does. Both 0 where the run holds no `.`: it is then a unit of the number ahead.
    number: usize,
    unit: usize,
}

impl JoinedRun {
    /// Where the last number of the whole run `head` + `after` stands, `head` the number ahead of
    /// it: the unit behind that number opens at the range's end.
    pub(crate) fn last_number(&self, head: Range<usize>) -> Range<usize> {
        if self.unit == 0 {
            head
        } else {
            head.end + self.number..head.end + self.unit
        }
    }
}

/// Walk the run `after` opens ([`JoinedRun`]) — the one walk over numbers that abut.
pub(crate) fn joined_run(after: &str) -> JoinedRun {
    let bytes = after.as_bytes();
    let (mut i, mut number, mut unit) = (0, 0, 0);
    while let Some(&b) = bytes.get(i) {
        match b {
            b'.' => {
                number = i;
                i += number_part_len(&after[i..]).max(1);
                unit = i;
            }
            // a unit's own digits, up to a `.`
            b'0'..=b'9' => {
                let len = number_part_len(&after[i..]).max(1);
                if let Some(dot) = bytes[i..i + len].iter().position(|&b| b == b'.') {
                    number = i + dot;
                    unit = i + len;
                }
                i += len;
            }
            b'_' | b'a'..=b'z' | b'A'..=b'Z' | 0x80.. => i += 1,
            _ => break,
        }
    }
    JoinedRun {
        len: i,
        number,
        unit,
    }
}

/// Is `unit` one `e` behind `number`, as it is written, that has no exponent of its own? A
/// signed digit behind the pair is then read as that exponent (css-syntax-3 §4.3.12).
pub(crate) fn unit_opens_exponent(number: &str, unit: &str) -> bool {
    unit.eq_ignore_ascii_case("e") && !number.contains(['e', 'E'])
}

/// Does a `sign` right behind a dimension — a `number` and its `unit` — join the number after
/// it, so that the number's canonical form would read as something else?
///
/// Two ways. A `-` is an ident code point, so behind a unit ending in ident content
/// (`unit_ends_ident`) it is the unit's own next character (css-syntax-3 §4.3.9), and so are
/// the digits behind it: `1px-.50` is the dimension `1px-` and the number `.50`, and a number
/// whose canonical form moves that boundary is joined ([`canonical_form_moves_head`]). And a unit
/// that is one `e` takes a signed digit as an exponent ([`unit_opens_exponent`], of the canonical
/// number, which a zero exponent is dropped from): `1e+.50` is the dimension `1e` and the number
/// `+.50`, where `1e+0.5` is the number `1e+0` and the number `.5`.
pub(crate) fn sign_joins_unit(
    number: &str,
    unit: &str,
    unit_ends_ident: bool,
    sign: u8,
    after: &str,
) -> bool {
    if !opens_number_digits(after.as_bytes()) {
        return false;
    }
    // the unit first: the number's own scan is behind it
    (unit.eq_ignore_ascii_case("e") && unit_opens_exponent(without_zero_exponent(number), unit))
        || (sign == b'-' && unit_ends_ident && canonical_form_moves_head(after))
}

/// `number` without an exponent that is zero, which its canonical form drops.
fn without_zero_exponent(number: &str) -> &str {
    match number.split_once(['e', 'E']) {
        Some((mantissa, exponent)) if exponent.trim_start_matches(['+', '-', '0']).is_empty() => {
            mantissa
        }
        _ => number,
    }
}

/// Can the canonical form of the unsigned number `s` opens hold other leading digits than `s`
/// does, which a name ahead of it would take in: a fraction with no integer part (a leading
/// zero), an all-zero one (`1.0`, dropped with its `.`), or an exponent straight behind the
/// digits (`5e0`, dropped)? A lone trailing `.` is dropped wherever it stands, and is no
/// fraction.
fn canonical_form_moves_head(s: &str) -> bool {
    let bytes = s.as_bytes();
    let digits = |from: usize| {
        let run = bytes[from..].iter().take_while(|b| b.is_ascii_digit());
        run.count()
    };
    let integer = digits(0);
    match bytes.get(integer) {
        Some(b'.') => {
            let fraction = integer + 1;
            let len = digits(fraction);
            integer == 0
                || exponent_len(&s[fraction..]) > 0
                || (len > 0 && bytes[fraction..fraction + len].iter().all(|&b| b == b'0'))
        }
        _ => exponent_len(&s[integer..]) > 0,
    }
}

/// Byte length of the run a number abutting a `<unicode-range>` opens, `after` the text right
/// behind the range — zero where none does. A `.` ends no range, so the pair is no range at all
/// to the default tokenizer (`U+1.50` is the ident `U` and the number `+1.50`), and the run is
/// the numbers and signs behind it (`U+1.0+.50`, `U+1-.50`).
pub(crate) fn range_abutted_len(after: &str) -> usize {
    let bytes = after.as_bytes();
    let opens = usize::from(bytes.first() == Some(&b'-'));
    if bytes.get(opens) != Some(&b'.') || !opens_number_digits(&bytes[opens..]) {
        return 0;
    }
    let mut i = opens;
    loop {
        i += joined_run(&after[i..]).len;
        // what stopped the run is the sign of a number, or no part of one
        if !starts_number(&after[i..]) {
            return i;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dot_or_a_second_exponent_joins_a_number() {
        for joins in [".", ".0", ".5px", "..5", ".px", "e1", "E+1", "e-5x"] {
            assert!(joins_number(joins), "{joins:?}");
        }
        for ends in [
            "", " .5", "px", "em", "ex", "e", "e-", "%.5", "-.5", "/.5", "x.5",
        ] {
            assert!(!joins_number(ends), "{ends:?}");
        }
    }

    #[test]
    fn a_joined_run_reaches_its_last_number_and_unit() {
        for (after, run) in [
            (".0", ".0"),
            (".0.10px)", ".0.10px"),
            ("..5 1", "..5"),
            (".5e-3px,", ".5e-3px"),
            (".0-beta.10", ".0"),
            (".0-1.0", ".0"),
            ("e1.50/2", "e1.50"),
            (".0\u{e9}.5 ", ".0\u{e9}.5"),
            (". x", "."),
            (".0_.5", ".0_.5"),
            (".0PX.50", ".0PX.50"),
        ] {
            assert_eq!(&after[..joined_run(after).len], run, "{after:?}");
        }
    }

    #[test]
    fn a_sign_joins_a_unit_where_the_canonical_form_would_move_the_boundary() {
        let joins = |unit: &str, sign: char, after: &str| {
            sign_joins_unit("1", unit, !matches!(unit, "" | "%"), sign as u8, after)
        };
        for after in [
            ".5", ".50px", "1.0", "0.0px", "1.00", "1.0e3", "5e0", "1e3", "1.e1",
        ] {
            assert!(joins("px", '-', after), "px-{after}");
            // `%` is no ident content, and a `+` none either
            assert!(!joins("%", '-', after), "%-{after}");
            assert!(!joins("px", '+', after), "px+{after}");
        }
        for after in [
            "1", "1px", "1.50px", "1.05", "10.10", "1.", "1.5e0", "x", ".", ".x", "-.5",
        ] {
            assert!(!joins("px", '-', after), "px-{after}");
        }
        for after in [".5", "1", "1.50", "1e3"] {
            for sign in ['-', '+'] {
                assert!(joins("e", sign, after), "e{sign}{after}");
                assert!(joins("E", sign, after), "E{sign}{after}");
                assert!(!joins("", sign, after), "{sign}{after}");
            }
        }
    }

    #[test]
    fn a_lone_e_opens_an_exponent_behind_a_number_without_one() {
        for (number, opens) in [
            ("1", true),
            ("1.0", true),
            (".0", true),
            (".", true),
            ("5e0", true),
            ("5E-00", true),
            ("1e3", false),
            (".5e-1", false),
        ] {
            for sign in [b'-', b'+'] {
                let joins = sign_joins_unit(number, "e", false, sign, ".50");
                assert_eq!(joins, opens, "{number}");
            }
        }
        assert!(!unit_opens_exponent("5e0", "e") && !unit_opens_exponent("1", "em"));
    }

    #[test]
    fn a_joined_run_names_its_last_number_and_unit() {
        for (after, number, unit) in [
            (".0e", ".0", "e"),
            (".0.10px)", ".10", "px"),
            ("..5E", ".5", "E"),
            (".e", ".", "e"),
            (".5e3e", ".5e3", "e"),
            (".5px.5", ".5", ""),
            (".0", ".0", ""),
            ("e+1", "5e0", "e"),
            ("e1.0e", ".0", "e"),
        ] {
            let text = format!("5e0{after}");
            let run = joined_run(after);
            let last = run.last_number(0..3);
            assert_eq!(&text[last.clone()], number, "{after:?}");
            assert_eq!(&text[last.end..3 + run.len], unit, "{after:?}");
        }
    }

    #[test]
    fn a_range_abutted_run_takes_the_signs_of_its_numbers() {
        for (after, run) in [
            (".0.0", ".0.0"),
            (".50px, 1", ".50px"),
            ("-.50", "-.50"),
            (".0+.50", ".0+.50"),
            (".0-1.0+2 x", ".0-1.0+2"),
            (".0+x", ".0"),
            (".0*2", ".0"),
            ("", ""),
            ("+.50", ""),
            ("/.5", ""),
            ("x.5", ""),
            (".x", ""),
            ("-x", ""),
            ("--.5", ""),
        ] {
            assert_eq!(&after[..range_abutted_len(after)], run, "{after:?}");
        }
    }

    /// Every string of up to three characters over all of ASCII plus a few non-ASCII
    /// leads (two two-byte ones, a three-byte and a four-byte one): [`starts_number`] is
    /// exactly `number_part_len > 0`, and [`sign_starts_number`] exactly that over the
    /// sign and what follows it. Three characters is all either head reads.
    #[test]
    fn starts_number_is_number_part_len_nonzero() {
        let alphabet: Vec<char> = (0u8..0x80)
            .map(char::from)
            .chain(['\u{a0}', '\u{e9}', '\u{3000}', '\u{1f4a9}'])
            .collect();
        let mut s = String::new();
        let check = |s: &str| {
            let expected = number_part_len(s) > 0;
            assert_eq!(starts_number(s), expected, "starts_number({s:?})");
            if let Some(rest) = s.strip_prefix(['+', '-']) {
                let sign = s.as_bytes()[0];
                assert_eq!(sign_starts_number(sign, rest), expected, "sign {s:?}");
            }
        };
        check("");
        for &a in &alphabet {
            for &b in &alphabet {
                for &c in &alphabet {
                    s.clear();
                    s.extend([a, b, c]);
                    check(&s);
                }
                s.clear();
                s.extend([a, b]);
                check(&s);
            }
            s.clear();
            s.push(a);
            check(&s);
        }
    }

    /// [`continues_unit`] is the Unicode-aware reading it replaced, on every char, and
    /// [`continues_unit_byte`] agrees with it on each char's UTF-8 lead byte.
    #[test]
    fn continues_unit_is_its_unicode_reading() {
        for ch in (0..=0x10_FFFF).filter_map(char::from_u32) {
            let unicode =
                ch.is_alphabetic() || ch == '_' || ch == '-' || ch == '\\' || !ch.is_ascii();
            assert_eq!(continues_unit(ch), unicode, "{ch:?}");
            let mut lead = [0u8; 4];
            let lead = ch.encode_utf8(&mut lead).as_bytes()[0];
            assert_eq!(continues_unit_byte(lead), unicode, "{ch:?}");
        }
    }

    #[test]
    fn number_part_len_basics() {
        assert_eq!(number_part_len("1"), 1);
        assert_eq!(number_part_len("123"), 3);
        assert_eq!(number_part_len("1.5"), 3);
        assert_eq!(number_part_len(".5"), 2);
        assert_eq!(number_part_len("-1.5"), 4);
        assert_eq!(number_part_len("+.5"), 3);
        assert_eq!(number_part_len("1.50"), 4);
    }

    #[test]
    fn number_part_len_excludes_unit() {
        // The unit is not part of the number.
        assert_eq!(number_part_len("1px"), 1);
        assert_eq!(number_part_len("1.5px"), 3);
        // `em`/`ex` are units, not exponents (no digit after `e`).
        assert_eq!(number_part_len("1em"), 1);
        assert_eq!(number_part_len("2ex"), 1);
    }

    #[test]
    fn number_part_len_exponents() {
        assert_eq!(number_part_len("1e1"), 3);
        assert_eq!(number_part_len("1e+1"), 4);
        assert_eq!(number_part_len("1.5e10"), 6);
        assert_eq!(number_part_len("1.5E10"), 6);
        assert_eq!(number_part_len("1.5e-0010"), 9);
        // Trailing dot before an exponent belongs to the number.
        assert_eq!(number_part_len("1.e1"), 4);
        // `1e3px` is a dimension: `1e3` number, `px` unit.
        assert_eq!(number_part_len("1e3px"), 3);
    }

    #[test]
    fn number_part_len_trailing_dot() {
        // Trailing dot before a terminator/EOF is part of the number.
        assert_eq!(number_part_len("1."), 2);
        assert_eq!(number_part_len("10."), 3);
        // Before a unit char the dot stays with the unit (`1.px` → `1` + `.px`).
        assert_eq!(number_part_len("1.px"), 1);
        assert_eq!(number_part_len("1.foo"), 1);
    }

    #[test]
    fn number_part_len_non_numbers() {
        assert_eq!(number_part_len(""), 0);
        assert_eq!(number_part_len("abc"), 0);
        assert_eq!(number_part_len("."), 0);
        assert_eq!(number_part_len("+"), 0);
        assert_eq!(number_part_len("-px"), 0);
    }

    #[test]
    fn exponent_len_distinguishes_units() {
        assert_eq!(exponent_len("e1"), 2);
        assert_eq!(exponent_len("E+10"), 4);
        assert_eq!(exponent_len("e-5"), 3);
        assert_eq!(exponent_len("em"), 0); // unit, not exponent
        assert_eq!(exponent_len("e"), 0);
        assert_eq!(exponent_len("px"), 0);
    }

    #[test]
    fn number_part_len_malformed_boundaries() {
        // A second dot terminates the number.
        assert_eq!(number_part_len("1.2.3"), 3);
        // A consecutive double dot is not absorbed into the number: only the
        // integer part is taken, so the malformed run is left verbatim rather than
        // trimmed one dot per pass (F1). `1..`/`1..e-10`/`1..5` → `1` + `..…`.
        assert_eq!(number_part_len("1.."), 1);
        assert_eq!(number_part_len("1..e-10"), 1);
        assert_eq!(number_part_len("1..5"), 1);
        // A single trailing dot is still consumed (`1.` → `1`), and a trailing dot
        // before an exponent (`1.e1`) too — those stay idempotent.
        assert_eq!(number_part_len("1."), 2);
        assert_eq!(number_part_len("1.e1"), 4);
        // Only the first exponent is consumed.
        assert_eq!(number_part_len("5e10e10"), 4);
        // Leading-dot fraction plus exponent.
        assert_eq!(number_part_len(".5e3"), 4);
        // A lone dot before an exponent (no int/fraction digit) is not a number.
        assert_eq!(number_part_len(".e3"), 0);
        // An incomplete exponent (sign, no digit) is rejected — just the `1`.
        assert_eq!(number_part_len("1e+"), 1);
        // Underscore is not a CSS number char.
        assert_eq!(number_part_len("1_000"), 1);
    }
}
