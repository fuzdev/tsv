//! A bare comma sequence where the grammar takes an AssignmentExpression is rejected, on the
//! comma.
//!
//! Three positions read one: the `export default` value (`export default [lookahead ∉
//! {function, async function, class}] AssignmentExpression ;`), a for-of iterable
//! (`for ( … of AssignmentExpression )`, `for await` included), and TypeScript's `export =`
//! value (tsc's `parseExportAssignment`, `parseAssignmentExpressionOrHigher`). Accepting the
//! comma would not be harmless: the formatter prints the sequence in the pair every sequence
//! takes, and `export default (a, b);` is a valid program exporting something else. A for-in
//! object is a full Expression, so its bare sequence parses.
//!
//! The rejections themselves are fixtures (`default_sequence_invalid/`,
//! `of_sequence_invalid/`, `export_equals_sequence_svelte_divergence/` under
//! `tests/fixtures/typescript/`); what a fixture cannot hold is WHERE and with WHAT message
//! they report, and that every TypeScript surface refuses, not only the parse the fixture
//! validator runs.

use tsv_ts::StripError;

/// Each bare sequence, with the message its error opens with.
const SEQUENCES: &[(&str, &str)] = &[
    ("export default a, b;", "Expected ';'"),
    ("export = a, b;", "Expected ';'"),
    ("for (const x of a, b) {}", "Expected ')'"),
    ("for (x of a, b) {}", "Expected ')'"),
    ("for (let [x] of a, b) {}", "Expected ')'"),
    (
        "async function f() { for await (const x of a, b) {} }",
        "Expected ')'",
    ),
];

/// The rendered error's `(line, column, message)`, read back off the caret form.
fn error_at(source: &str) -> (usize, usize, String) {
    let err = tsv_ts::__private::parse(source).expect_err("the input must not parse");
    let rendered = format!("{err:#}");
    let mut lines = rendered.lines();
    let message = lines
        .next()
        .expect("a rendered error opens with its message")
        .to_string();
    let located = lines
        .next()
        .expect("a rendered error carries a `line:col source` line");
    let (position, _) = located.split_once(' ').unwrap_or((located, ""));
    let (line, column) = position
        .split_once(':')
        .expect("the located line is `line:col`");
    (
        line.parse().expect("line number"),
        column.parse().expect("column number"),
        message,
    )
}

#[test]
fn a_bare_sequence_reports_on_its_comma() {
    for &(source, expected) in SEQUENCES {
        let (line, column, message) = error_at(source);
        assert_eq!(line, 1, "single-line source: {source}");
        assert!(
            message.starts_with(expected),
            "{source}: expected {expected:?}, got {message:?}"
        );
        assert_eq!(
            column,
            source.rfind(',').expect("a comma") + 1,
            "the caret must sit on the comma: {source}"
        );
    }
}

/// The parse is shared, but each surface reaches it by its own entry, and `format` and the
/// type strip retry a failed module parse at the script goal: none of them may answer.
#[test]
fn every_typescript_surface_refuses_a_bare_sequence() {
    for &(source, _) in SEQUENCES {
        assert!(tsv_ts::parse_to_json(source).is_err(), "parse: {source}");
        assert!(tsv_ts::format(source).is_err(), "format: {source}");
        assert!(
            matches!(tsv_ts::strip(source), Err(StripError::Parse(_))),
            "strip: {source}"
        );
        assert!(tsv_ts::parse_imports(source).is_err(), "imports: {source}");
    }
}

/// The controls: each position's parenthesized sequence, and a for-in object's bare one,
/// which prints in parens.
#[test]
fn a_parenthesized_sequence_and_a_for_in_object_still_parse() {
    for (source, formatted) in [
        ("export default (a, b);\n", "export default (a, b);\n"),
        ("export = (a, b);\n", "export = (a, b);\n"),
        ("for (x of (a, b)) f();\n", "for (x of (a, b)) f();\n"),
        ("for (x in a, b) f();\n", "for (x in (a, b)) f();\n"),
        (
            "for (const k in a, b) f();\n",
            "for (const k in (a, b)) f();\n",
        ),
    ] {
        let output =
            tsv_ts::format(source).unwrap_or_else(|e| panic!("{source:?} must format: {e}"));
        assert_eq!(output, formatted, "{source:?}");
    }
}
