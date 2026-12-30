//! A blank line is one that holds spaces and tabs alone. A form feed is whitespace to the lexer
//! and still makes its line a written one, as prettier reads it, so the line is no blank to
//! keep. A dropped `;` below a blank line hides it from nothing behind it.

/// Each pair is (authoring, the single-pass fixed point).
const CASES: &[(&str, &str)] = &[
    // a form feed on the line between two statements, with a comment further down
    ("a();\n\x0C\nb();\n// c\n", "a();\nb();\n// c\n"),
    ("a();\n\nb();\n// c\n", "a();\n\nb();\n// c\n"),
    // between two arguments: on the empty line, and on the comma's own
    ("f(a,\n\x0C\nb);\n", "f(a, b);\n"),
    ("f(a,\x0C\n\nb);\n", "f(a, b);\n"),
    ("f(a,\n\nb);\n", "f(\n\ta,\n\n\tb\n);\n"),
    // a blank ahead of a `;` on its own line, then a comment
    ("{\na()\n\n;\n// l\n}\n", "{\n\ta();\n\n\t// l\n}\n"),
];

#[test]
fn a_blank_line_holds_spaces_and_tabs_alone() {
    for (authored, fixed_point) in CASES {
        let once = tsv_ts::format(authored).expect("the case parses");
        assert_eq!(once, *fixed_point, "{authored:?}");
        let twice = tsv_ts::format(&once).expect("the output reparses");
        assert_eq!(twice, once, "{authored:?} must settle in one pass");
    }
}
