//! `keyof` and `unique` as VALUE names on the right of a `<`, ahead of a lone `|` or `&`.
//!
//! The operator takes a type below the union level, so a bar behind the keyword opens no
//! union of its operand: tsc parses `keyof` over a missing type there, and its list then
//! needs a `>` straight after the union the bar continues. Where a binary operator, a `?`
//! or anything else but the list's `>` ends that union, the `<` is the less-than operator
//! to tsc and to acorn-typescript alike, and tsv reads the same chain. Where the `>` does
//! follow, tsc claims the list and reports the missing type (TS1110), and tsv rejects the
//! line with it.
//!
//! Spelling a type operator as a value is not realistic code, so the cells live here
//! rather than in a fixture: each accepted one is asserted to print, and then to stay, as
//! written, and each claimed one to stay rejected.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

/// `source` prints as `printed`, and `printed` is a fixed point.
fn assert_prints_fixed(source: &str, printed: &str) {
    let out = format(source);
    assert_eq!(out, printed, "printed from {source:?}");
    assert_eq!(format(&out), out, "a fixed point: {source:?}");
}

#[test]
fn a_bar_the_list_does_not_close_leaves_a_comparison() {
    for (source, printed) in [
        (
            "x = n < keyof | t && m > (k ?? 0);\n",
            "x = (n < keyof) | t && m > (k ?? 0);\n",
        ),
        (
            "x = n < unique & t && m > (k ?? 0);\n",
            "x = (n < unique) & t && m > (k ?? 0);\n",
        ),
        (
            "x = n < keyof | T + m > (k);\n",
            "x = (n < keyof) | (T + m > k);\n",
        ),
        (
            "x = n < keyof | T ? a : b > (k);\n",
            "x = (n < keyof) | T ? a : b > k;\n",
        ),
        // A doubled bar is the logical operator, never a leading one.
        ("x = n < keyof || m > (k);\n", "x = n < keyof || m > k;\n"),
        ("x = n < unique && m > (k);\n", "x = n < unique && m > k;\n"),
    ] {
        assert_prints_fixed(source, printed);
    }
}

#[test]
fn a_bar_the_list_closes_stays_claimed() {
    for source in [
        "x = n < keyof | T > (k);\n",
        "f<keyof | A>(x);\n",
        "f<unique & A>(x);\n",
    ] {
        assert!(
            tsv_ts::__private::parse(source).is_err(),
            "tsc claims the list over a missing operand: {source:?}"
        );
    }
}
