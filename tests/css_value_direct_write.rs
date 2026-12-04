//! A declaration value whose doc is a single source-span text is appended to the output
//! as its own slice rather than rendered (`Printer::print_css_value`). The slice is taken
//! whole whatever bytes it holds, so each input here is a value that takes that path while
//! holding a byte a narrower reading of it could mishandle — a tab, a
//! non-ASCII character, a control byte, a trailing space that is an escape's payload —
//! and each must come back from `format` exactly as written.
//!
//! The values are assembled from named characters, never spelled as escapes inside one
//! literal, so what the formatter is handed is unambiguous in this file.

const BACKSLASH: char = '\\';
const TAB: char = '\t';
const LINE_FEED: char = '\n';

/// `a { color: <value>; }` in the formatter's own layout.
fn declaration(value: &str) -> String {
    format!("a {{{LINE_FEED}{TAB}color: {value};{LINE_FEED}}}{LINE_FEED}")
}

/// `(label, value)` — each value prints as one verbatim source-span leaf.
fn cases() -> Vec<(&'static str, String)> {
    let vertical_tab = char::from(0x0b_u8);
    vec![
        (
            "a dimension whose unit holds a hex escape terminated by a space",
            format!("1px{BACKSLASH}41 b"),
        ),
        (
            "a dimension whose unit holds an escaped tab",
            format!("1p{BACKSLASH}{TAB}x"),
        ),
        (
            "a dimension whose unit holds a non-ASCII character",
            String::from("10p\u{e9}"),
        ),
        (
            "an identifier holding a vertical tab",
            format!("a{vertical_tab}b"),
        ),
        (
            "a dimension ending in an escaped space",
            format!("50px{BACKSLASH} "),
        ),
    ]
}

#[test]
fn a_verbatim_leaf_value_is_its_own_fixed_point() {
    for (label, value) in cases() {
        let source = declaration(&value);
        let formatted = tsv_css::format(&source)
            .unwrap_or_else(|e| panic!("{label}: {source:?} failed to parse: {e}"));
        assert_eq!(formatted, source, "{label}");
    }
}

/// A hex escape's terminator is the escape's own whitespace, so which character it was is
/// layout: in a dimension's unit, as in a name, it prints as one space.
#[test]
fn a_dimensions_hex_terminator_is_one_space() {
    for terminator in [LINE_FEED, TAB] {
        for number in ["1", ".5"] {
            let spelled = |number: &str, terminator: char| {
                declaration(&format!("{number}px{BACKSLASH}41{terminator}b"))
            };
            let canonical = if number == ".5" { "0.5" } else { number };
            let formatted = tsv_css::format(&spelled(number, terminator)).expect("parses");
            assert_eq!(
                formatted,
                spelled(canonical, ' '),
                "{number} {terminator:?}"
            );
        }
    }
}

/// Ahead of an operator a dimension's terminator is the gap's, and the gap's line break lays out
/// a grid row. A `-` is no operator there but the name's own next character, so the same newline
/// is the escape's and opens no row.
#[test]
fn a_dimensions_hex_terminator_is_no_gap_ahead_of_a_hyphen() {
    for (behind, expected) in [("/ b", "5\\31\n\t\t/ b"), ("-b", "5\\31 -b")] {
        let source = format!("a {{ grid-template: 'd'\n5\\31\n{behind}; }}");
        let formatted = tsv_css::format(&source).expect("parses");
        assert!(formatted.contains(expected), "{source:?}: {formatted:?}");
    }
}

/// In an item of a broken comma list the whitespace behind a hex escape's terminator separates
/// two words however the second opens, a doubled delimiter included; prettier's printer reads
/// that one as the start of a line comment, so no fixture holds it.
#[test]
fn a_comma_items_hex_separator_is_kept_ahead_of_a_doubled_delimiter() {
    let formatted = tsv_css::format("a { b: d, e\\31  //c; }").expect("parses");
    assert!(formatted.contains("\te\\31  //c;"), "{formatted:?}");
    assert_eq!(tsv_css::format(&formatted).expect("parses"), formatted);
}
