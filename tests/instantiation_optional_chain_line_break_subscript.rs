//! A subscript past a line break after a bare instantiation of an optional chain.
//!
//! tsc's `canFollowTypeArgumentsInExpression` accepts a `[` on the next line, so `a?.b<T>⏎[0]`
//! keeps its type argument list; and tsc's `ExpressionWithTypeArguments` carries no
//! `OptionalChain` flag, so the optional chain ENDS at the instantiation and the subscript
//! indexes its result: `(a?.b)[0]` at runtime. acorn-typescript extends the chain past the
//! instantiation instead (`ChainExpression` over the subscript), so the `?.` short-circuits
//! the subscript too: `a?.b[0]`. The two trees are different runtime programs. tsv's wire
//! follows tsc, and so does the formatter: it prints `(a?.b<T>)[0]`, prettier's fixed point
//! too, the one spelling every parser reads as tsc reads the input. The input is no format
//! fixed point, so no fixture holds it; the tree and the printed form are asserted here. The
//! catalog entry is `docs/conformance_svelte_ts.md` §TypeScript Corrections.

use serde_json::Value;

fn parse_json(source: &str) -> Value {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(&program, source))
}

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

fn str_at<'a>(json: &'a Value, pointer: &str) -> Option<&'a str> {
    json.pointer(pointer).and_then(Value::as_str)
}

/// Asserts the statement's expression is a computed member over an instantiation over the
/// optional chain — tsc's reading, the chain ending before the type arguments.
fn assert_subscript_outside_chain(source: &str) {
    let json = parse_json(source);
    assert_eq!(
        str_at(&json, "/body/0/expression/type"),
        Some("MemberExpression"),
        "the subscript is outside the chain: {source:?} {json}"
    );
    assert_eq!(
        json.pointer("/body/0/expression/computed"),
        Some(&Value::Bool(true)),
        "{source:?} {json}"
    );
    assert_eq!(
        str_at(&json, "/body/0/expression/object/type"),
        Some("TSInstantiationExpression"),
        "{source:?} {json}"
    );
    assert_eq!(
        str_at(&json, "/body/0/expression/object/expression/type"),
        Some("ChainExpression"),
        "the chain ends at the instantiation: {source:?} {json}"
    );
}

#[test]
fn a_subscript_past_a_line_break_is_outside_the_chain() {
    for source in ["a?.b<T>\n[0];", "a?.[0]<T>\n[1];", "a?.b.c<T>\n[0];"] {
        assert_subscript_outside_chain(source);
    }
}

#[test]
fn the_printer_pairs_the_chain_and_its_instantiation() {
    for (source, expected) in [
        ("a?.b<T>\n[0];", "(a?.b<T>)[0];\n"),
        ("a?.[0]<T>\n[1];", "(a?.[0]<T>)[1];\n"),
        ("a?.b.c<T>\n[0];", "(a?.b.c<T>)[0];\n"),
        ("x = a?.b<T>\n[0];", "x = (a?.b<T>)[0];\n"),
    ] {
        let output = format(source);
        assert_eq!(output, expected, "{source:?}");
        // The printed form reads as the input does, and is a fixed point.
        assert_subscript_outside_chain(output.trim_start_matches("x = "));
        assert_eq!(format(&output), output, "{source:?}");
    }
}

/// On one line the `[` is no follower tsc accepts, so the same text is a comparison chain.
#[test]
fn the_same_line_spelling_is_a_comparison() {
    let json = parse_json("a?.b<T>[0];");
    assert_eq!(
        str_at(&json, "/body/0/expression/type"),
        Some("BinaryExpression"),
        "{json}"
    );
    assert_eq!(
        str_at(&json, "/body/0/expression/operator"),
        Some(">"),
        "{json}"
    );
}
