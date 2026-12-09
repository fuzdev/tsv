//! `??` (nullish coalescing) mixed with `||` / `&&` without parentheses is rejected, on the
//! second operator.
//!
//! The grammar never lets the two meet bare: a `CoalesceExpression` joins a
//! `CoalesceExpressionHead` (itself a `CoalesceExpression` or a `BitwiseORExpression`) and a
//! `BitwiseORExpression`, and a `LogicalORExpression` / `LogicalANDExpression` is neither
//! (ecma262 §13.13 Binary Logical Operators). acorn and Svelte reject every mix. tsc's parser
//! accepts it and its checker reports TS5076, but the rule is a production, so the spec's
//! layering decides (docs/conformance_tsc.md §The reject-vs-defer line). Accepting it would
//! not be harmless either: the formatter prints a tree, and a tree for `a ?? b || c` prints
//! as a parenthesized program the author never wrote.
//!
//! The rejections themselves are fixtures
//! (`tests/fixtures/typescript/expressions/logical/nullish_mix_invalid/`); what a fixture
//! cannot hold is WHERE and with WHAT message they report, and that every TypeScript surface
//! refuses, not only the parse the fixture validator runs.

use tsv_ts::StripError;

/// Every bare mix, with the operator pair its message names in source order — the second one
/// the operator acorn's error sits on.
const MIXES: &[(&str, &str, &str)] = &[
    ("a ?? b || c;", "??", "||"),
    ("a || b ?? c;", "||", "??"),
    ("a && b ?? c;", "&&", "??"),
    ("a ?? b && c;", "??", "&&"),
    ("a?.b ?? c || d;", "??", "||"),
    ("a ?? b || c && d;", "??", "||"),
    ("a || b && c ?? d;", "||", "??"),
    ("a ?? b as T || c;", "??", "||"),
    ("f(a ?? b || c);", "??", "||"),
    ("(a ?? b || c);", "??", "||"),
    ("x = a ?? b && c;", "??", "&&"),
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

/// The 1-indexed column of the last `needle` on a single-line source — the second operator
/// of a mix is the later one.
fn column_of_last(source: &str, needle: &str) -> usize {
    source.rfind(needle).expect("the needle is in the source") + 1
}

#[test]
fn a_bare_mix_reports_on_its_second_operator() {
    for &(source, first, operator) in MIXES {
        let (line, column, message) = error_at(source);
        assert_eq!(line, 1, "single-line source: {source}");
        assert_eq!(
            message,
            format!("`{first}` and `{operator}` operations cannot be mixed without parentheses"),
            "{source}"
        );
        assert_eq!(
            column,
            column_of_last(source, operator),
            "the caret must sit on the `{operator}` that makes the mix: {source}"
        );
    }
}

/// The parse is shared, but each surface reaches it by its own entry, and `format` and the
/// type strip retry a failed module parse at the script goal: none of them may answer.
#[test]
fn every_typescript_surface_refuses_a_bare_mix() {
    for &(source, _, _) in MIXES {
        assert!(tsv_ts::parse_to_json(source).is_err(), "parse: {source}");
        assert!(tsv_ts::format(source).is_err(), "format: {source}");
        assert!(
            matches!(tsv_ts::strip(source), Err(StripError::Parse(_))),
            "strip: {source}"
        );
        assert!(tsv_ts::parse_imports(source).is_err(), "imports: {source}");
    }
}

/// A Svelte template expression is the same expression parse.
#[test]
fn a_svelte_template_mix_is_refused() {
    for source in [
        "<p>{x ?? y || z}</p>",
        "<p title={x ?? y && z}></p>",
        "{#if x || y ?? z}{/if}",
    ] {
        assert!(
            tsv_svelte::parse_to_json(source).is_err(),
            "parse: {source}"
        );
        assert!(tsv_svelte::format(source).is_err(), "format: {source}");
    }
}

/// The controls: a parenthesized mix, a same-operator chain, a bitwise operand and a
/// conditional test parse, and format to themselves.
#[test]
fn what_is_no_bare_mix_still_parses() {
    for stable in [
        "(a ?? b) || c;\n",
        "a ?? (b || c);\n",
        "(a || b) ?? c;\n",
        "(a && b) ?? c;\n",
        "a ?? (b && c);\n",
        "(a ?? b) && c;\n",
        "a ?? b ?? c;\n",
        "a || b || c;\n",
        "a && b && c;\n",
        "a || (b && c);\n",
        "a ?? b | c;\n",
        "a | b ?? c;\n",
        "(a ?? b) ? c : d;\n",
        "a || b ? c : d;\n",
        "(a ?? (b as T)) || c;\n",
    ] {
        let formatted =
            tsv_ts::format(stable).unwrap_or_else(|e| panic!("{stable:?} must format: {e}"));
        assert_eq!(formatted, stable, "a fixed point: {stable:?}");
    }
}
