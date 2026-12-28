// the TS object-type literals (`{x:1}`) are source-under-test, not format placeholders
#![expect(clippy::literal_string_with_formatting_args)]

//! The format-ignore placement classification's TRAILING edges whose authored forms
//! normalize with a token move (a dropped `|`, a relocated line join), so the
//! `unformatted_*` fixture rules can't pin them — the normalized fixed point is asserted
//! here directly.
//!
//! The classification (docs/conformance_prettier_ignore.md §Format-ignore directive) is
//! exception-free: a directive alone on its line freezes the following member;
//! any other placement — trailing, glued, after a delimiter or head — is inert.
//!
//! It also holds the authored gaps a U+2028 or U+2029 ends, which print as `\n`.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

/// Head-trailing directive with an authored leading `|`: inert, so the value reformats —
/// the single-member-style `|` drops (a token move, excluded from `unformatted_*` rules)
/// and the interior formats. The result must be the head-trailing fixed point.
#[test]
fn head_trailing_authored_pipe_normalizes_inert() {
    let source = "type T = // prettier-ignore\n\t| {x:1} | b;\n";
    let expected = "type T = // prettier-ignore\n\t{ x: 1 } | b;\n";
    let pass1 = format(source);
    assert_eq!(pass1, expected, "head-trailing directive must be inert");
    assert_eq!(format(&pass1), pass1, "inert form must be a fixed point");
}

/// An end-of-line block directive between members (`a | /* d */⏎ member`) is trailing →
/// inert: the member reformats and the union joins flat, landing the directive glued
/// before the now-formatted member — also an inert placement, so the flat form is an
/// ordinary-comment fixed point.
#[test]
fn trailing_block_end_of_line_normalizes_to_glued_fixed_point() {
    let source = "type T = a | /* prettier-ignore */\n\t{x:1} | b;\n";
    let expected = "type T = a | /* prettier-ignore */ { x: 1 } | b;\n";
    let pass1 = format(source);
    assert_eq!(
        pass1, expected,
        "end-of-line block directive must be inert (member reformats)"
    );
    assert_eq!(
        format(&pass1),
        pass1,
        "flat glued form must be a fixed point"
    );
}

/// A directive before the separator (`{a:1} /* d */ | b`) is trailing — the `|` breaks
/// the glue — so both members reformat and the placement is preserved as a fixed point.
#[test]
fn pre_separator_directive_inert() {
    let source = "type T = {a:1} /* prettier-ignore */ | {x:1};\n";
    let expected = "type T = { a: 1 } /* prettier-ignore */ | { x: 1 };\n";
    let pass1 = format(source);
    assert_eq!(pass1, expected, "pre-separator directive must be inert");
    assert_eq!(format(&pass1), pass1, "inert form must be a fixed point");
}

/// A comment below an own-line directive leaves it alone on its line whichever character
/// the author put behind that comment: a `//` may end at U+2028 or U+2029, and any JS
/// whitespace may stand ahead of the `|`. The kept `|` needs the pair the composite takes in
/// print, or the output does not reparse.
#[test]
fn directive_above_a_comment_ended_by_any_line_terminator_freezes() {
    let expected = "type T = A &\n\t(\n\t\t// prettier-ignore\n\t\t// c\n\t\t| {x:1}\n\t);\n";
    for gap in ["\n", "\u{2028}", "\u{2029}", "\n\u{a0}", "\n\u{feff}"] {
        let source = format!("type T = A & (\n// prettier-ignore\n// c{gap}| {{x:1}}\n);\n");
        let pass1 = format(&source);
        assert_eq!(pass1, expected, "{source:?}");
        assert_eq!(
            format(&pass1),
            pass1,
            "the frozen form must be a fixed point"
        );
    }
}
