//! A value lays out alike with and without a comment in it.
//!
//! A value holding a comment is printed from its text, any other from its AST. Each case is
//! formatted twice, `wwwwww` standing in one as that word and in the other as a comment of the
//! same width, and the two must break at the same places.

const WORD: &str = "wwwwww";
const COMMENT: &str = "/*ww*/";

fn format(source: &str) -> String {
    let formatted = tsv_css::format(source).expect("the case parses");
    let again = tsv_css::format(&formatted).expect("the output parses");
    assert_eq!(formatted, again, "{source:?} takes a second pass");
    formatted
}

/// `declarations` with `A` and `B` spelled as words of 60 columns.
fn check(declarations: &[&str]) {
    for declaration in declarations {
        let wide = declaration
            .replace('A', &"a".repeat(60))
            .replace('B', &"b".repeat(60));
        let word = format(&format!("a {{\n{wide};\n}}\n"));
        let comment = format(&format!("a {{\n{};\n}}\n", wide.replace(WORD, COMMENT)));
        assert!(word.lines().count() > 3, "{declaration} fits on one line");
        assert_eq!(comment.replace(COMMENT, WORD), word, "{declaration}");
    }
}

#[test]
fn a_function_opens_alike() {
    check(&[
        "width: 1px fn(A, B) wwwwww",
        "width: fn(A, B) wwwwww 1px",
        "width: 1px fn(A, wwwwww B) 2px",
        "width: 1px fn(A wwwwww, B)",
        "width: 1px (A, B) wwwwww",
        "width: 1px f\\)n(A, B) wwwwww",
        "width: 1px f\\28 n(A, B) wwwwww",
        "width: 1px gn(fn(A, B), 1px) wwwwww",
        "width: 1px gn(fn(A) 1px, B) wwwwww",
        "width: 1px fn(A,B, c ,d) wwwwww",
        "width: 1px fn(A, B,) wwwwww",
        "--p: 1px fn(A,, B) wwwwww",
        "--p: 1px fn(,A, B) wwwwww",
        "width: 1px fn() A fn(  ) B wwwwww",
        "transition: a wwwwww, 1px fn(A, B), c",
        "width: 1px fn(A, B) wwwwww !important",
    ]);
}

/// What opens no function, or keeps one on its line.
#[test]
fn a_function_stays_flat_alike() {
    check(&[
        "width: 1px url(A,B) A wwwwww",
        "width: 1px url('A,B') A wwwwww",
        "width: 1px URL('A,B') A wwwwww",
        "width: 1px var(--AB,) wwwwww",
        "width: 1px v\\61r(--AB,) wwwwww",
        "width: 1px ABfn() wwwwww",
        "width: 1px var(--A, B) A wwwwww",
        "width: 1px 'fn(A, B)' A wwwwww",
        "width: 1px a\\(A b\\) B wwwwww",
        "width: 1px f\\(n(A, B) wwwwww",
    ]);
}

/// Text beside a function belongs to its word.
#[test]
fn a_glued_run_opens_alike() {
    check(&[
        "width: 1px -fn(A, B) wwwwww",
        "width: 1px fn(A, B)-c wwwwww",
        "width: 1px fn(A)-gn(A, B) wwwwww",
        "width: 1px fn(A, B)-gn(A, B)-c wwwwww",
        "width: 1px wwwwww fn(c)-gn(A, B)",
    ]);
}

#[test]
fn an_operator_behind_a_paren_stays_on_its_line() {
    check(&[
        "width: 1px fn(A, B) * 2 wwwwww",
        "width: 1px fn(A, B) / 2 wwwwww",
        "width: 1px calc(fn(A, B) + 2 wwwwww)",
        "width: 1px calc(fn(A, B) - 2 wwwwww)",
        "width: A url(bbbbbbbbbbbbbbbbbbbbbbbbb) / 1px wwwwww",
        "grid: 1px fn(A, B) / 2 wwwwww",
        "grid: A fn(bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb) / 1px wwwwww",
    ]);
}

/// A grid value that wraps is rows to the next pass, which spells every operator of the value
/// rule, so the pass that wraps it does too.
#[test]
fn a_wrapped_grid_value_settles_at_once() {
    let (a, b) = ("a".repeat(60), "b".repeat(60));
    for (value, row) in [
        (format!("{a} 1fr*2 /* c */ {b}"), "1fr * 2 /* c */"),
        (format!("{a} c */ d /* c */ {b}"), "c * / d /* c */"),
        (format!("/* c */ {a} fn(1*2) {b}"), "fn(1 * 2)"),
        (
            format!("/* c */ /* d */ {a} {b}"),
            "grid: /* c */ /* d */\n\t\ta",
        ),
        (
            format!("/* c *//* d */ {a} {b}"),
            "grid: /* c */ /* d */\n\t\ta",
        ),
        (format!("\"a\"/ 1fr /* c */ {a} {b}"), "'a'/ 1fr /* c */"),
        (format!("\"a\"\"b\" /* c */ {a} {b}"), "'a''b' /* c */"),
        (format!("50%[x]\"a\" /* c */ {a} {b}"), "50%[x]'a' /* c */"),
        (
            format!("/* c */ \"a\"\"b\" fn(1*2) {a} {b}"),
            "grid: /* c */\n\t\t'a''b' fn(1 * 2)",
        ),
        (format!("1px \"a\"fn({a}, {b}) /* c */"), "1px\n\t\t'a'fn(a"),
        (format!("[x]1.50PX /* c */ {a} {b}"), "[x]1.50PX /* c */"),
        (format!("\"a\"1.50PX /* c */ {a} {b}"), "'a'1.50PX /* c */"),
        (format!("\"/*\"x /* c */ {a} {b}"), "'/*'x /* c */"),
        (
            format!("fn(\"a\" 1*2) /* c */ {a} {b}"),
            "fn('a' 1 * 2) /* c */",
        ),
    ] {
        let once = format(&format!("a {{\ngrid: {value};\n}}\n"));
        assert!(once.contains(row), "{once}");
        assert_eq!(format(&once), once, "{value}");
    }
}

/// A grid value that fits is printed from its text, as on any property.
#[test]
fn a_grid_value_that_fits_is_kept() {
    let source = "a {\n\tgrid: 1fr*2 /* c */;\n}\n";
    assert_eq!(format(source), source);
}

/// A value that holds a comment has every string requoted, glued to another word or not and
/// wherever it stands. A number the string is glued to keeps its own rule.
#[test]
fn a_commented_value_is_requoted_throughout() {
    let wide = format!("{} {}", "a".repeat(58), "b".repeat(33));
    for (value, printed) in [
        (
            "transition: a 1s /* c */, \"b\"\"c\", \"b\"\"c\" 2s",
            "a 1s /* c */,\n\t\t'b''c',\n\t\t'b''c' 2s;",
        ),
        (
            "transition: .5\"q\" /* c */ 1s, .5\"q\"",
            "0.5'q' /* c */ 1s,\n\t\t0.5'q';",
        ),
        (
            "transition: a 1s /* c */, .5\"q\"\\31 (b)",
            "0.5'q'\\31 (b);",
        ),
        ("transition: a 1s /* c */, 5\"q\"\\31\t(b)", "5'q'\\31 (b);"),
        (
            "transition: a 1s /* \"c\" */, fn(\"b\"x, 1px)",
            "a 1s /* \"c\" */,\n\t\tfn('b'x, 1px);",
        ),
        (
            "grid: fn(\"a\"x) \"a\"x /* c */ WIDE",
            "fn('a'x) 'a'x /* c */",
        ),
        (
            "grid: repeat(2, [\"a\"]) [\"a\"] /* c */ WIDE",
            "repeat(2, ['a']) ['a'] /* c */",
        ),
        (
            "grid-template: \"a a\" 1.50PX\"b b\"2fr /* \"c\" */ WIDE",
            "'a a' 1.5PX'b b'2fr /* \"c\" */",
        ),
    ] {
        let output = format(&format!("a {{\n{};\n}}\n", value.replace("WIDE", &wide)));
        assert!(output.contains(printed), "{output}");
    }
}

/// A comment beside the property is not the value's.
#[test]
fn a_comment_beside_the_property_requotes_nothing() {
    let source = "a {\n\tcontent /* c */ : \"a\"x\"b\" 1;\n}\n";
    assert_eq!(format(source), source);
}

/// The comments of a grid value that holds nothing else are its rows, all on one level.
#[test]
fn a_grid_value_of_comments_is_rows() {
    let [a, b, c] = ["a", "b", "c"].map(|letter| format!("/* {} */", letter.repeat(58)));
    for (value, rows) in [
        (format!("{a} {b}"), format!("{a}\n\t\t{b}")),
        (format!("{a}{b}"), format!("{a}\n\t\t{b}")),
        (
            format!("{a} {b} {c} !important"),
            format!("{a}\n\t\t{b}\n\t\t{c} !important"),
        ),
    ] {
        let once = format(&format!("a {{\ngrid: {value};\n}}\n"));
        assert_eq!(once, format!("a {{\n\tgrid:\n\t\t{rows};\n}}\n"));
    }
}

/// Glued comments wrap apart, as spaced ones do.
#[test]
fn glued_comments_wrap_as_spaced_ones() {
    let (c, d) = ("c".repeat(54), "d".repeat(54));
    for value in [
        "grid: 1fr C D 2fr",
        "grid: 1fr -C D 2fr",
        "width: 1px C D 2px",
        "transition: a 1s, C D b 2s",
        "transition: a 1s, b C D 2s",
        "transition: a 1s, -C D 2s",
        "transition: a 1s, X -C D Y",
        "width: fn(1px, C D 2px)",
    ] {
        let of = |value: &str| {
            let value = value
                .replace('C', &format!("/* {c} */"))
                .replace('D', &format!("/* {d} */"))
                .replace('X', &c)
                .replace('Y', &d);
            format(&format!("a {{\n{value};\n}}\n"))
        };
        assert_eq!(of(&value.replace("C D", "CD")), of(value), "{value}");
    }
}

/// A paren that closes no group is a character of its word, and the operator behind it wraps as
/// behind any word.
#[test]
fn an_operator_behind_an_escaped_paren_wraps() {
    for columns in 18..=34 {
        let word = "c".repeat(columns);
        check(&[
            &format!("width: A {word}\\) / 1px B wwwwww"),
            &format!("width: A f\\(n({word}) / 1px B wwwwww"),
            &format!("width: A fn(c)-{word} / 1px B wwwwww"),
            &format!("width: A fn(a)-gn({word}) / 1px B wwwwww"),
        ]);
    }
}

/// A url in a glued run keeps its interior, which is one token's text.
#[test]
fn a_url_in_a_glued_run_is_kept() {
    let url = format!("url({},{})", "a".repeat(60), "b".repeat(60));
    let output = format(&format!("a {{\nwidth: 1px fn(c)/{url} /* c */;\n}}\n"));
    assert!(output.contains(&url), "{output}");
}

/// A function that fits is written as it stands, its commas included.
#[test]
fn a_function_that_fits_is_kept() {
    let value = format!("1px fn(a,, b,) fn() {} /* c */ 2px", "a".repeat(90));
    let output = format(&format!("a {{\nwidth: {value};\n}}\n"));
    let joined = output.replace("\n\t\t", " ");
    assert!(joined.contains(&value), "{output}");
}

/// A comma behind an argument, or behind an item, takes a column of its line.
#[test]
fn a_comma_counts_alike() {
    for columns in 24..=32 {
        let word = "c".repeat(columns);
        check(&[
            &format!("width: fn(gn(A, {word}), 1px wwwwww)"),
            &format!("width: fn(gn(A, {word}) wwwwww, 1px B)"),
            &format!("width: fn(1px gn(A, {word}), B wwwwww)"),
            &format!("width: 1px fn(gn(A, {word}), 1px wwwwww)"),
            &format!("transition: gn(A, {word}), 1px fn(B) wwwwww"),
        ]);
    }
}
