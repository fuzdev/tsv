//! The language a source is read in, `tsv_ts::Dialect`: one text can be valid in JS
//! and in TypeScript and mean different things, so each public entry point that takes an
//! options struct reads the text in the language the options name, both attempts of the
//! module-then-script fallback included.

use tsv_ts::Dialect;
use tsv_ts::{
    ErrorKind, FormatOptions, Formatter, Goal, ImportsOptions, JsonOptions, format, format_with,
    parse_imports_with, parse_to_json, parse_to_json_with,
};

/// Two comparisons in JS, a generic call in TypeScript.
const TWO_READINGS: &str = "f(a < (x | y), c > (d));\n";

fn js() -> FormatOptions {
    FormatOptions::new().dialect(Dialect::Js)
}

#[test]
fn a_format_reads_the_language_named() {
    assert_eq!(
        format_with(TWO_READINGS, js()).as_deref(),
        Ok("f(a < (x | y), c > d);\n")
    );
    for ts in [
        FormatOptions::new(),
        FormatOptions::new().dialect(Dialect::Ts),
    ] {
        assert_eq!(
            format_with(TWO_READINGS, ts).as_deref(),
            Ok("f(a<x | y, c>(d));\n")
        );
    }
    assert_eq!(
        format_with(TWO_READINGS, FormatOptions::new()),
        format(TWO_READINGS)
    );
}

/// A pair TypeScript's reading alone needs is printed in TypeScript and not in JS.
#[test]
fn a_pair_typescript_needs_is_not_printed_in_js() {
    for (source, as_js, as_ts) in [
        (
            "new (import.meta.A)();\n",
            "new import.meta.A();\n",
            "new (import.meta.A)();\n",
        ),
        (
            "class A extends ({}).b {}\n",
            "class A extends {}.b {}\n",
            "class A extends ({}.b) {}\n",
        ),
    ] {
        assert_eq!(format_with(source, js()).as_deref(), Ok(as_js));
        assert_eq!(format(source).as_deref(), Ok(as_ts));
    }
}

/// The goal and the language are set apart, in either order.
#[test]
fn a_named_goal_keeps_the_language() {
    for goal in [Goal::Module, Goal::Script] {
        for options in [
            js().goal(goal),
            FormatOptions::new().goal(goal).dialect(Dialect::Js),
        ] {
            assert_eq!(
                format_with(TWO_READINGS, options).as_deref(),
                Ok("f(a < (x | y), c > d);\n"),
                "{goal:?}"
            );
        }
    }
}

#[test]
fn the_formatter_reads_the_language_named() {
    let mut formatter = Formatter::new();
    for options in [js(), FormatOptions::new(), js()] {
        assert_eq!(
            formatter.format_with(TWO_READINGS, options),
            format_with(TWO_READINGS, options),
            "{options:?}"
        );
    }
}

/// A `>` that ends a type argument list in TypeScript, which then refuses the operand after it,
/// is a comparison in JS.
#[test]
fn a_text_that_is_js_alone_is_refused_as_typescript() {
    let source = "f(a < b, c >\n d);\n";
    assert_eq!(
        format_with(source, js()).as_deref(),
        Ok("f(a < b, c > d);\n")
    );
    assert!(format_with(source, FormatOptions::new()).is_err());
}

/// TypeScript that is no JS still parses as JS.
#[test]
fn an_annotation_is_accepted_in_both() {
    for options in [js(), FormatOptions::new()] {
        assert_eq!(
            format_with("let q: T = 1", options).as_deref(),
            Ok("let q: T = 1;\n"),
            "{options:?}"
        );
    }
}

/// The script retry reads the language the module attempt did.
#[test]
fn the_script_retry_keeps_the_language() {
    let source = "with (a) f(a < (x | y), c > (d));\n";
    assert_eq!(
        format_with(source, js()).as_deref(),
        Ok("with (a) f(a < (x | y), c > d);\n")
    );
    assert_eq!(
        format(source).as_deref(),
        Ok("with (a) f(a<x | y, c>(d));\n")
    );
    assert!(format_with(source, js().goal(Goal::Module)).is_err());
}

/// A source too deep for the parser is refused as that in JS too.
#[test]
fn a_depth_refusal_is_the_error_in_js() {
    let source = format!("a = {}{};\n", "[".repeat(5_000), "]".repeat(5_000));
    let kind =
        tsv_ts::run_with_stack(move || format_with(&source, js()).map_err(|error| error.kind()))
            .expect("the thread starts");
    assert_eq!(kind, Err(ErrorKind::TooDeep));
}

#[test]
fn the_wire_follows_the_language() {
    let ts = parse_to_json(TWO_READINGS).expect("TypeScript");
    let js = parse_to_json_with(TWO_READINGS, JsonOptions::new().dialect(Dialect::Js)).expect("JS");
    assert!(ts.contains("TSTypeParameterInstantiation"), "{ts}");
    assert!(!js.contains("TSTypeParameterInstantiation"), "{js}");
    assert!(js.contains(r#""operator":"<""#), "{js}");
    // the parse has no retry in JS either
    let options = JsonOptions::new().dialect(Dialect::Js);
    assert!(parse_to_json_with("with (a) b;", options).is_err());
    assert!(parse_to_json_with("with (a) b;", options.goal(Goal::Script)).is_ok());
}

/// An `import()` inside what TypeScript reads as a type is a type's, and a call in JS.
#[test]
fn the_import_records_follow_the_language() {
    let source = "f(a < import('b'), c > (d));\n";
    let records = |dialect| {
        parse_imports_with(source, ImportsOptions::new().dialect(dialect))
            .map(|imports| imports.records.iter().map(|r| r.kind).collect::<Vec<_>>())
    };
    assert_ne!(records(Dialect::Js), records(Dialect::Ts));
    assert_eq!(
        records(Dialect::Js),
        Ok(vec![tsv_ts::ImportRecordKind::Dynamic])
    );
    let script = "with (a) import('b');\n";
    assert!(parse_imports_with(script, ImportsOptions::new().dialect(Dialect::Js)).is_ok());
}
