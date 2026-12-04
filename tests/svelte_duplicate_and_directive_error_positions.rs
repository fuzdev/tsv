//! Where two Svelte parse errors point: a duplicate top-level `<script>` / `<style>`, and a
//! directive whose value is a quoted string rather than an expression.
//!
//! `input_invalid_*` asserts only that both parsers reject, so no fixture holds the position.
//! Svelte's parser reports both at the construct's start (`1-parse/state/element.js`): a
//! duplicate at the repeated element's `<`, a non-expression directive value at the
//! value's first byte inside its quote. The offsets below are Svelte's own, read from its
//! `parse()` errors.

#[track_caller]
fn assert_error_at(source: &str, message: &str, position: usize) {
    let error = tsv_svelte::__private::parse(source).expect_err("the source must not parse");
    let text = error.to_string();
    assert!(
        text.contains(message),
        "expected {message:?} for {source:?}, got: {text}"
    );
    assert_eq!(
        error.position(),
        Some(position),
        "position for {source:?} ({text})"
    );
}

#[test]
fn a_duplicate_instance_script_points_at_its_open_angle() {
    assert_error_at(
        "<script>\n\tlet foo;\n</script>\n\n<script>\n\tlet bar;\n</script>",
        "Duplicate instance script",
        30,
    );
    assert_error_at(
        "<script>a</script><div>x</div><script>b</script>",
        "Duplicate instance script",
        30,
    );
}

#[test]
fn a_duplicate_module_script_points_at_its_open_angle() {
    assert_error_at(
        "<script module>\n\tlet foo;\n</script>\n\n<script module>\n\tlet bar;\n</script>",
        "Duplicate module script",
        37,
    );
    assert_error_at(
        "<script context=\"module\">a</script> <script module>b</script>",
        "Duplicate module script",
        36,
    );
}

#[test]
fn a_duplicate_style_points_at_its_open_angle() {
    assert_error_at(
        "<style>a{}</style><p></p><style>b{}</style>",
        "Duplicate style tag",
        25,
    );
    assert_error_at(
        "<div on:click={a}></div><style>a{}</style>\n<style>b{}</style>",
        "Duplicate style tag",
        43,
    );
}

/// The value's first byte inside the quote — also where an empty value would start.
#[test]
fn a_quoted_non_expression_directive_value_points_inside_its_quote() {
    let message = "Quoted directive value must contain a single expression";
    assert_error_at("<div on:click=\"invalid\"></div>", message, 15);
    assert_error_at("<div on:click='x{y}'></div>", message, 15);
    assert_error_at("<div on:click=\"{a}{b}\"></div>", message, 15);
    assert_error_at("<div on:click=\"{a} \"></div>", message, 15);
    assert_error_at("<div on:click=\" {a}\"></div>", message, 15);
    assert_error_at("<div on:click=\"\"></div>", message, 15);
    assert_error_at("<div bind:value=\"x\"></div>", message, 17);
}

/// The unquoted form already points at the value's start.
#[test]
fn an_unquoted_non_expression_directive_value_points_at_its_start() {
    assert_error_at(
        "<div on:click=invalid></div>",
        "Directive value must be an expression wrapped in {}",
        14,
    );
}
