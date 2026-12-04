//! Where Svelte parse errors point when tsv's own choice of offset could differ: a duplicate
//! top-level `<script>` / `<style>`, a directive whose value is a quoted string rather than an
//! expression, and a `<svelte:element>` / `<svelte:component>` without a usable `this`.
//!
//! `input_invalid_*` asserts only that both parsers reject, so no fixture holds the position.
//! The offsets below are Svelte's own, read from its `parse()` errors
//! (`1-parse/state/element.js`).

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

/// A missing `this` points at the element's `<`, for both tags that require one.
#[test]
fn a_missing_this_points_at_the_open_angle() {
    let element = "`<svelte:element>` must have a 'this' attribute with a value";
    assert_error_at("<svelte:element></svelte:element>", element, 0);
    assert_error_at("<div><svelte:element /></div>", element, 5);
    assert_error_at(
        "<div>\n\t<svelte:element>foo</svelte:element>\n</div>",
        element,
        7,
    );
    let component = "`<svelte:component>` must have a 'this' attribute";
    assert_error_at("<svelte:component></svelte:component>", component, 0);
    assert_error_at("<p>x</p><svelte:component />", component, 8);
}

/// A valueless `this` on `<svelte:element>` points at the attribute; on `<svelte:component>`
/// it is the other error, `svelte_component_invalid_this`, at the attribute too.
#[test]
fn a_valueless_this_points_at_the_attribute() {
    let element = "`<svelte:element>` must have a 'this' attribute with a value";
    assert_error_at("<svelte:element this></svelte:element>", element, 16);
    assert_error_at("<svelte:element class=\"a\" this />", element, 26);
    assert_error_at(
        "<div>\n\t<svelte:element this>foo</svelte:element>\n</div>",
        element,
        23,
    );
    let component = "Invalid component definition — must be an `{expression}`";
    assert_error_at("<svelte:component this />", component, 18);
    assert_error_at("<svelte:component this=\"\" />", component, 18);
}

/// The controls: an empty string and an expression both parse.
#[test]
fn a_this_with_a_value_parses() {
    for source in [
        "<svelte:element this=\"\"></svelte:element>",
        "<svelte:element this={x}></svelte:element>",
        "<svelte:component this={x} />",
    ] {
        assert!(
            tsv_svelte::__private::parse(source).is_ok(),
            "{source:?} must parse"
        );
    }
}
