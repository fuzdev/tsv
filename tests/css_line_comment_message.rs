//! A `//` where CSS expects a rule, a declaration, a selector or a block's `{` is reported
//! as what it most likely is — a comment from another language (SCSS, Less, JavaScript) —
//! at the `//` itself, rather than as whatever the parser meets once it has read past it.
//!
//! CSS has one comment syntax, `/* … */` (css-syntax-3 §4.3.2); `//` is two delim tokens.
//! Read past, the comment's text parses as whatever follows it: `// c⏎color: red` as a
//! nested rule whose selector holds `c color:`, reported at the colon a line below the
//! comment, and `//x: y;` as the live declaration `x: y`, which a browser drops. A `//` in a
//! declaration block is therefore rejected even where Svelte's `parseCss` reads it as a
//! declaration's property — the sanctioned divergence
//! `tests/fixtures/css/comments/line_comment_declaration_svelte_divergence/` pins.
//!
//! Every case is graded as a `.css` file and as the body of a Svelte `<style>`, by its
//! message and its byte position.

/// The dedicated message every case reports.
const MESSAGE: &str = "CSS has no '//' comments; use '/* ... */'";

/// The error a stylesheet `source` raises, parsed as a `.css` file and as the body of a
/// Svelte `<style>`: its message and its byte position in the source handed over.
fn errors(source: &str) -> [(String, Option<usize>); 2] {
    let css = tsv_css::__private::parse(source).expect_err("the stylesheet must not parse");
    let component = format!("<style>{source}</style>");
    let svelte =
        tsv_svelte::__private::parse(&component).expect_err("the component must not parse");
    [
        (css.message(), css.position()),
        (
            svelte.message(),
            svelte.position().map(|p| p - "<style>".len()),
        ),
    ]
}

/// One case's failure line: what tsv reported against what the case expects.
fn failure(host: &str, source: &str, message: &str, position: Option<usize>, at: usize) -> String {
    let expected = format!("{MESSAGE:?} at {at}");
    format!(
        "{host} {source:?}\n    tsv:      {message:?} at {position:?}\n    expected: {expected}"
    )
}

/// Every `source` reports [`MESSAGE`] at its first `//`, in both hosts; failures collected
/// so one run names them all.
#[track_caller]
fn check_line_comment(sources: &[&str]) {
    let failures: Vec<String> = sources
        .iter()
        .flat_map(|&source| {
            let at = source.find("//").expect("the case holds a `//`");
            errors(source)
                .into_iter()
                .zip(["css", "svelte"])
                .filter_map(move |((message, position), host)| {
                    (message != MESSAGE || position != Some(at))
                        .then(|| failure(host, source, &message, position, at))
                })
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{} case(s) differ:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

#[test]
fn line_comment_at_a_rule_start_is_named() {
    check_line_comment(&[
        // the stylesheet's first item, and an item after a rule
        "// c\na { color: red; }",
        "a { color: red; }\n// c\nb { color: red; }",
        "a { color: red; } // c\n",
        // an at-rule block's item
        "@media screen {\n\t// c\n\ta { color: red; }\n}",
    ]);
}

#[test]
fn line_comment_in_a_selector_is_named() {
    check_line_comment(&[
        // after a selector list's comma, and after a compound
        "a, // c\nb { color: red; }",
        "a // c\n{ color: red; }",
        // glued to the compound: like the spaced one, it stands where the rule's `{` is due
        "a// c\n{ color: red; }",
    ]);
}

#[test]
fn line_comment_in_a_declaration_block_is_named() {
    check_line_comment(&[
        // on its own line ahead of a declaration, and trailing one
        "a {\n\t// c\n\tcolor: red;\n}",
        "a {\n\tcolor: red; // c\n}",
        // between two declarations, and the block's first item on the `{` line
        "a {\n\tcolor: red; // c\n\tmargin: 0;\n}",
        "a { // c\n\tcolor: red;\n}",
        // inside a nested rule
        "a {\n\tb {\n\t\t// c\n\t\tcolor: red;\n\t}\n}",
    ]);
}

/// The `//` spellings whose text, read past, would parse as a declaration or as nothing —
/// rejected and named like the others.
#[test]
fn line_comment_the_block_reads_past_is_named() {
    check_line_comment(&[
        "a {\n\tcolor: red; //\n}",
        "a {\n\t//\n\tcolor: red;\n}",
        "a {\n\t//x: y;\n}",
        "a {\n\tcolor: red; // c: d;\n}",
        "a {\n\t// c\n\tb { color: red; }\n}",
        "a { color: red; //\n}",
    ]);
}

/// What the dedicated message does not claim: a `//` inside a declaration's value, a string,
/// a `url(…)` or an attribute selector's value is part of that construct, which both
/// parsers keep, and a lone `/` and an SCSS variable keep the messages they have.
#[test]
fn values_and_scss_variables_keep_their_readings() {
    for source in [
        "a { color: red // c\n; }",
        "a { background: url(//x); }",
        "a { content: \"//\"; }",
        "@import url(//x);",
        "a[href^=\"//\"] { color: red; }",
    ] {
        assert!(
            tsv_css::__private::parse(source).is_ok(),
            "css {source:?} must parse"
        );
        let component = format!("<style>{source}</style>");
        assert!(
            tsv_svelte::__private::parse(&component).is_ok(),
            "svelte {source:?} must parse"
        );
    }
    // a lone `/` is no comment: the rule keeps its missing-`{` message
    let [(css, _), (svelte, _)] = errors("a / b { color: red; }");
    assert_eq!(css, "Expected '{', found '/'");
    assert_eq!(svelte, "Expected '{', found '/'");
    let [(css, _), (svelte, _)] = errors("$primary: red;");
    assert_eq!(css, "Expected pseudo-class or pseudo-element name");
    assert_eq!(svelte, "Expected pseudo-class or pseudo-element name");
}
