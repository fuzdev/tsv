//! A token that starts nothing a block can hold — a stray — is rejected at the token itself,
//! in a style rule's block as in an at-rule's, rather than read past; a stray `;` is the one
//! exception, an empty declaration both block kinds discard.
//!
//! A style rule's block holds declarations, nested rules and at-rules. Read past, a stray
//! leaves what follows it to parse as a declaration: `/ color: red;` the live `color: red`,
//! `%top: 1px` the live `top: 1px` — items a browser drops whole (css-syntax-3 §consume a
//! block's contents), made live by a formatter that prints the tree. Svelte's `parseCss`
//! reads the stray as a declaration's property instead, which is the sanctioned divergence
//! `tests/fixtures/css/declarations/stray_token_svelte_divergence/` pins.
//!
//! A `;` where a block expects an item is an empty declaration: css-syntax-3 discards it, and
//! prettier drops it. Both block kinds skip it, so `a {};` inside `@media` parses as it does
//! inside a style rule — `tests/fixtures/css/at_rules/block_stray_semicolon/` pins the
//! formatted result.
//!
//! Every case is graded as a `.css` file and as the body of a Svelte `<style>`, by its
//! message and its byte position.

/// What one host makes of a case: `Ok` when it parses, else the error's message and its byte
/// position in the source handed over.
type Outcome = Result<(), (String, Option<usize>)>;

/// A case's source and the outcome both hosts must agree on.
type Case = (String, Outcome);

/// The message a stray in a style rule's block reports.
const RULE_MESSAGE: &str = "Unexpected token in rule block";

/// The placeholder a template's stray token replaces; its offset in the template is the
/// stray's offset in the case, so every stray is written ahead of anything it could shift.
const STRAY: &str = "STRAY";

/// What a stylesheet `source` parses to, as a `.css` file and as the body of a Svelte
/// `<style>`.
fn outcomes(source: &str) -> [Outcome; 2] {
    let css = tsv_css::__private::parse(source)
        .map(|_| ())
        .map_err(|e| (e.message(), e.position()));
    let component = format!("<style>{source}</style>");
    let svelte = tsv_svelte::__private::parse(&component)
        .map(|_| ())
        .map_err(|e| (e.message(), e.position().map(|p| p - "<style>".len())));
    [css, svelte]
}

/// The failure lines for one case: each host whose outcome is not `expected`.
fn mismatches(source: &str, expected: &Outcome) -> Vec<String> {
    outcomes(source)
        .into_iter()
        .zip(["css", "svelte"])
        .filter(|(outcome, _)| outcome != expected)
        .map(|(outcome, host)| {
            format!("{host} {source:?}\n    tsv:      {outcome:?}\n    expected: {expected:?}")
        })
        .collect()
}

/// Every `(source, expected)` case agrees in both hosts; failures collected so one run
/// names them all.
#[track_caller]
fn check(cases: &[Case]) {
    let failures: Vec<String> = cases
        .iter()
        .flat_map(|(source, expected)| mismatches(source, expected))
        .collect();
    assert!(
        failures.is_empty(),
        "{} case(s) differ:\n  {}",
        failures.len(),
        failures.join("\n  ")
    );
}

/// The rejection `message` at the template's [`STRAY`] offset.
fn rejected_at(template: &str, message: &str) -> Outcome {
    let at = template
        .find(STRAY)
        .expect("the template holds the placeholder");
    Err((message.to_string(), Some(at)))
}

/// Every `token` in every `template`, each expected to reject with `message` at the token.
fn stray_cases(templates: &[&str], tokens: &[&str], message: &str) -> Vec<Case> {
    templates
        .iter()
        .flat_map(|&template| {
            tokens.iter().map(move |&token| {
                (
                    template.replacen(STRAY, token, 1),
                    rejected_at(template, message),
                )
            })
        })
        .collect()
}

/// The cases that must parse, in both hosts.
fn parses(sources: &[&str]) -> Vec<Case> {
    sources
        .iter()
        .map(|&source| (source.to_string(), Ok(())))
        .collect()
}

/// A token of every kind that starts no block child, spaced from what follows it — the
/// numbers among them led by a sign and by a `.`, which is otherwise a nested rule's start.
/// `{` and `//` are graded on their own below; `||` is no stray but a nested rule's leading
/// combinator.
const SPACED_TOKENS: [&str; 20] = [
    "/", "(", ")", "]", ",", "<", "=", "%", "^", "?", "$", "|", "!", "'x'", "\"x\"", "1", "1px",
    ".5", "-1px", "url(x)",
];

/// Every place in a style rule's block a stray can stand: the block's first item, after a
/// declaration, before the `}`, inside a nested rule, after a nested rule, inside a style rule
/// an at-rule's block holds, after a nested at-rule, after a block comment, as the block's
/// only item, after a legacy `<!-- -->` marker, and inside a rule an at-rule nested in a rule
/// holds.
const POSITIONS: [&str; 11] = [
    "a { STRAY color: red; }",
    "a { color: red; STRAY margin: 0; }",
    "a { color: red; STRAY }",
    "a { b { STRAY color: red; } }",
    "a { b { color: red; } STRAY margin: 0; }",
    "@media x { a { STRAY color: red; } }",
    "a { @media x { color: red; } STRAY margin: 0; }",
    "a { /* c */ STRAY color: red; }",
    "a { STRAY }",
    "a { <!-- x --> STRAY color: red; }",
    "a { @media x { b { STRAY color: red; } } }",
];

#[test]
fn spaced_stray_in_a_rule_block_is_rejected_at_the_token() {
    check(&stray_cases(&POSITIONS, &SPACED_TOKENS, RULE_MESSAGE));
}

/// The glued spellings — a stray in front of a property name, the shape of the IE hacks —
/// reject the same way: read past, each leaves the live declaration `top: 1px`. A glued `$`
/// is no stray: `$top` lexes as one identifier, the property name both parsers keep.
#[test]
fn glued_stray_before_a_property_is_rejected_at_the_token() {
    check(&stray_cases(
        &[
            "a { STRAYtop: 1px; }",
            "a { color: red; STRAYtop: 1px; }",
            "a { b { STRAYtop: 1px; } }",
        ],
        &[
            "/", "(", ")", "]", ",", "<", "=", "%", "^", "?", "|", "!", "'x'",
        ],
        RULE_MESSAGE,
    ));
}

/// A `{` opening a block where an item belongs is a stray too, reported at the `{` rather
/// than at the `}` that later closes nothing.
#[test]
fn stray_block_in_a_rule_block_is_rejected_at_its_brace() {
    check(&stray_cases(
        &[
            "a { STRAY color: red; } }",
            "a { color: red; STRAY margin: 0; } }",
            "a { STRAY} color: red; }",
            "a { b { STRAY color: red; } } }",
        ],
        &["{"],
        RULE_MESSAGE,
    ));
}

/// An at-rule's block reports a stray with a message naming the at-rule.
#[test]
fn stray_in_an_at_rule_block_keeps_its_message() {
    check(&[
        (
            "@media x { / a { color: red; } }".to_string(),
            rejected_at(
                "@media x { STRAY a { color: red; } }",
                "Unexpected token in @media block",
            ),
        ),
        (
            "@font-face { / font-family: x; }".to_string(),
            rejected_at(
                "@font-face { STRAY font-family: x; }",
                "Unexpected token in @font-face block",
            ),
        ),
        (
            "a { @media x { / color: red; } }".to_string(),
            rejected_at(
                "a { @media x { STRAY color: red; } }",
                "Unexpected token in @media block",
            ),
        ),
    ]);
}

/// A `//` keeps its dedicated message in a rule block, ahead of the general one.
#[test]
fn line_comment_keeps_its_message() {
    check(&stray_cases(
        &[
            "a { STRAY c\n\tcolor: red; }",
            "a { color: red; STRAY c\n}",
            "a { b { STRAY c\n} }",
            "@media x { STRAY c\n\ta { color: red; } }",
        ],
        &["//"],
        "CSS has no '//' comments; use '/* ... */'",
    ));
}

/// A `;` is an empty declaration in a style rule's block: leading, doubled, after a nested
/// rule or at-rule, and alone. The legacy `<!-- -->` markers a style rule's block steps
/// between items are no strays either.
#[test]
fn semicolon_in_a_rule_block_parses() {
    check(&parses(&[
        "a { ; color: red; }",
        "a { color: red;; }",
        "a { color: red;; margin: 0; }",
        "a { ;; }",
        "a { b { color: red; }; margin: 0; }",
        "a { b { color: red; };; }",
        "a { @media x { color: red; }; }",
        "a { color: red; /* c */ ; }",
        "a { <!-- x --> color: red; }",
        "a { color: red; <!-- x --> }",
    ]));
}

/// A leading `||` is a relative selector's column combinator, not a stray: it opens a
/// nested rule, in a style rule's block as in an at-rule's.
#[test]
fn leading_column_combinator_opens_a_nested_rule() {
    check(&parses(&[
        "a { || b { color: red; } }",
        "a { b { || c {} } }",
        "a { || b:hover {} }",
        "@media x { || b { color: red; } }",
        "a { @media x { || b {} } }",
        "@scope (.a) { || b {} }",
    ]));
}

/// A `;` is an empty declaration in an at-rule's block too: a rule-list block, a
/// declaration block, a block nested in a style rule, and an at-rule nested in another.
#[test]
fn semicolon_in_an_at_rule_block_parses() {
    check(&parses(&[
        "@media x { ; a { color: red; } }",
        "@media x { a { color: red; }; }",
        "@media x { a { color: red; };; b { color: blue; } }",
        "@media x { a { color: red; } ; }",
        "@media x { ;; }",
        "@media x { @media y { a { color: red; }; }; }",
        "@supports (display: grid) { a { color: red; }; }",
        "@layer x { a { color: red; }; }",
        "@scope (.a) { b { color: red; }; }",
        "@keyframes k { from { color: red; }; to { color: blue; } }",
        "@font-face { ; font-family: x; }",
        "@font-face { font-family: x;; }",
        "@font-face { font-family: x;; src: url(a); ; }",
        "@page { margin: 0;; }",
        "a { @media x { ; color: red;; } }",
        "a { @media x { b { color: red; }; } }",
        "@media x { /* c */ ; a { color: red; } }",
        "@page { @top-left { content: x;; } }",
        "@font-feature-values f { @swash { a: 1;; } }",
    ]));
}

/// The run a `;` leaves in an at-rule's block is a boundary run: a JS-`\s` character after
/// it (`<NBSP>`) is trivia, as after a declaration's own `;`, not the head of the next name.
#[test]
fn semicolon_in_an_at_rule_block_steps_a_boundary_run() {
    for source in [
        "@font-face { a: b;;\u{a0}src: x; }",
        "@font-face { ;\u{a0}src: x; }",
    ] {
        let json = tsv_css::parse_to_json(source).expect("the block parses");
        assert!(json.contains(r#""property":"src""#), "{source:?}: {json}");
    }
}

/// What the stray rule does not claim: a token inside a declaration's value, a selector's
/// or a prelude's position is part of that construct, and keeps its reading; so does a
/// `$`-led property name, one identifier token.
#[test]
fn value_position_tokens_keep_their_readings() {
    check(&parses(&[
        "a { color: red / ; }",
        "a { color: ) red; }",
        "a { color: red !; }",
        "a { color: red ?x; }",
        "a { color: red, blue; }",
        "a { color: (red); }",
        "a { $top: 1px; }",
        "@media / x { a { color: red; } }",
    ]));
    // a stray between a selector and its `{`, or a `}` closing no block, keeps its message
    check(&[
        (
            "a / b { color: red; }".to_string(),
            Err(("Expected '{', found '/'".to_string(), Some(2))),
        ),
        (
            "a {} }".to_string(),
            Err(("Unexpected token in selector: '}'".to_string(), Some(5))),
        ),
    ]);
}
