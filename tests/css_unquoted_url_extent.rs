//! Where an unquoted `url(…)` opens and ends, read off the formatted output: nothing after
//! one is dropped or torn, and nothing inside one is rewritten.
//!
//! css-syntax-3 §4.3.6 makes an unquoted url one token, so a `/*`, a quote or a comma in it is
//! its text. Every scanner that walks a value asks `tsv_css`'s `url` module for its extent, and
//! a scanner that did not would show here as a comment whose `*/` is parted, a value cut short,
//! or a url with a space it was not written with.
//!
//! **Why a test rather than a fixture.** Prettier has no such token: it throws on some of these
//! (`u\72l(a/*b)`), keeps others on one line because it reads the `/*` as a comment, and glues
//! an operator to a comment tsv spaces. What it can hold is in the fixtures
//! `css/values/functions/url_comment_chars_siblings`, `css/values/functions/url_unbalanced_paren`
//! and `css/tokens/comments/value_comment_close_paren`.

/// Format each declaration in `a { … }`, check it against the lines expected, and check the
/// output is its own fixed point.
fn check(cases: &[(&str, &str)]) {
    for (declaration, expected) in cases {
        let source = format!("a {{\n\t{declaration}\n}}\n");
        let expected = format!("a {{\n\t{expected}\n}}\n");
        let output = tsv_css::format(&source).unwrap_or_else(|e| panic!("{declaration}: {e:?}"));
        assert_eq!(output, expected, "{declaration}");
        let again = tsv_css::format(&output).unwrap_or_else(|e| panic!("{output}: {e:?}"));
        assert_eq!(again, output, "a second pass moved {declaration}");
    }
}

/// A `/*` in a url opens no comment, so the real one behind it is found, and is kept whole.
#[test]
fn a_comment_behind_a_url_is_whole() {
    check(&[
        (
            "background: red, url(a/*b)//* c */ red;",
            "background:\n\t\tred,\n\t\turl(a/*b) / /* c */ red;",
        ),
        (
            "background: red, url(a/*b)//* { */ red;",
            "background:\n\t\tred,\n\t\turl(a/*b) / /* { */ red;",
        ),
        (
            "transition: red 1px, fn(gn(/* ( */ url(a/*b))//* c */ d);",
            "transition:\n\t\tred 1px,\n\t\tfn(gn(/* ( */ url(a/*b)) / /* c */ d);",
        ),
        (
            "transition: red 1px, fn(gn(/* it's */ url(a/*b)) url(c));",
            "transition:\n\t\tred 1px,\n\t\tfn(gn(/* it's */ url(a/*b)) url(c));",
        ),
        (
            "transition: red 1px, fn(url(a/*b) /* ) */, c);",
            "transition:\n\t\tred 1px,\n\t\tfn(url(a/*b) /* ) */, c);",
        ),
        (
            "transition: red 1px, fn(\\ url(/* ) */ a), b);",
            "transition:\n\t\tred 1px,\n\t\tfn(\\ url(/* ) */ a), b);",
        ),
    ]);
}

/// The value around a url holding a `/*` lays out and normalizes as it does around any other:
/// its list breaks, its row ends, its numbers are canonical.
#[test]
fn a_value_around_a_url_is_formatted() {
    let (a, b) = ("a".repeat(50), "b".repeat(50));
    check(&[
        (
            "background: fn(url(a/*b), .5px);",
            "background: fn(url(a/*b), 0.5px);",
        ),
        (
            "transition: red 1px, fn(aa, url(a/*b)), url(c*/d);",
            "transition:\n\t\tred 1px,\n\t\tfn(aa, url(a/*b)),\n\t\turl(c*/d);",
        ),
        (
            "grid-template-columns:\n\t\t1fr\n\t\tfn(aa, url(a/*b))\n\t\t2fr;",
            "grid-template-columns:\n\t\t1fr\n\t\tfn(aa, url(a/*b))\n\t\t2fr;",
        ),
        (
            "--p: a [url(a/*b)]+(.50px);",
            "--p: a [url(a/*b)] + (0.5px);",
        ),
        (
            &format!("width: fn(url(a/*b), /* c */ {a}, {b});"),
            &format!("width: fn(\n\t\turl(a/*b),\n\t\t/* c */ {a},\n\t\t{b}\n\t);"),
        ),
    ]);
}

/// A url is never broken over lines, however wide and whatever its text looks like.
#[test]
fn a_wide_url_stays_on_its_line() {
    let (a, b) = ("a".repeat(60), "b".repeat(50));
    let value = format!("width: url({a} (c) /* d */, {b});");
    check(&[(&value, &value)]);
}

/// A url in any spelling of its name is kept as written, its text included.
#[test]
fn an_escaped_url_is_kept() {
    check(&[
        (
            r"background: u\72l(a/*b) /* c */;",
            r"background: u\72l(a/*b) /* c */;",
        ),
        (
            r"--p: red 1px, u\72l(a/*b), fn(c);",
            r"--p: red 1px, u\72l(a/*b), fn(c);",
        ),
        (
            r"--p: \75 \72 \6c (a,b) /* c */;",
            r"--p: \75 \72 \6c (a,b) /* c */;",
        ),
        (
            r#"background: "x"u\72l(a/*b);"#,
            r#"background: "x"u\72l(a/*b);"#,
        ),
    ]);
    let source = ":foo(a, u\\72l(b,{)) {\n\tc: d;\n}\n";
    assert_eq!(tsv_css::format(source).expect("it parses"), source);
}

/// An operator glued ahead of the name makes prettier take the url for a function and space its
/// text as arguments. What would open a string, a group or a comment there is left alone, and
/// so is the rest of the value.
#[test]
fn a_url_behind_a_glued_operator_is_not_torn() {
    check(&[
        ("background: b/url(i/*.png);", "background: b/url(i/*.png);"),
        (
            "background: b/url( i/*.png ) /* c */;",
            "background: b/url(i/*.png) /* c */;",
        ),
        (
            "transition: red 1px, %url(a/*b), fn(it, /*'*/ c);",
            "transition:\n\t\tred 1px,\n\t\t%url(a/*b),\n\t\tfn(it, /*'*/ c);",
        ),
        (
            "background: red, %url(it's) /*'*/ c;",
            "background:\n\t\tred,\n\t\t%url(it's) /*'*/ c;",
        ),
        (
            "background: --b/url(i/*.png);",
            "background: --b/url(i/*.png);",
        ),
        ("background: b/url(i,j);", "background: b/url(i, j);"),
    ]);
}

/// A quote in a url spelled with an escape opens no string, for the comment and the string
/// behind it too.
#[test]
fn a_quote_in_an_escaped_url_opens_no_string() {
    check(&[
        (
            r#"width: u\72l(it's) "a" /*'*/;"#,
            r"width: u\72l(it's) 'a' /*'*/;",
        ),
        (
            r#"width: u\72l(it's) /*'*/ "a";"#,
            r"width: u\72l(it's) /*'*/ 'a';",
        ),
    ]);
}

/// A paren the author left open in a url takes nothing behind the url with it.
#[test]
fn what_follows_an_unbalanced_url_is_kept() {
    check(&[
        (
            "background: url(a(b) /* c */ red;",
            "background: url(a(b) /* c */ red;",
        ),
        (
            "background: url(a(b)/* ) */c) red;",
            "background: url(a(b)/* ) */c) red;",
        ),
        (
            "transition: red 1px, fn(url(a(b), /* ) */ c);",
            "transition:\n\t\tred 1px,\n\t\tfn(url(a(b), /* ) */ c);",
        ),
        (
            "transition: red 1px, url(a(b), blue;",
            "transition:\n\t\tred 1px,\n\t\turl(a(b),\n\t\tblue;",
        ),
    ]);
    for source in [
        "@import url(a(b) print;\n",
        "@import url(a(b)) print;\n",
        "@import url(a/*b) print;\n",
    ] {
        assert_eq!(tsv_css::format(source).expect("it parses"), source);
    }
}

/// An author's own parens in a url are its own, however many urls with some stand inside it.
#[test]
fn a_url_with_parens_holds_another() {
    check(&[
        (
            "background: url(a(1) url(b(2)).png) c;",
            "background: url(a(1) url(b(2)).png) c;",
        ),
        (
            "background: url(x(1) url(y(2))  1.50,z) c;",
            "background: url(x(1) url(y(2))  1.50,z) c;",
        ),
        (
            "background: url(a(b), url(c(d)));",
            "background: url(a(b), url(c(d)));",
        ),
        // braces in a value are the url's text too
        (
            "--p: url(a(b) {c  1.50}.png)  d;",
            "--p: url(a(b) {c  1.50}.png) d;",
        ),
    ]);
}

/// An escape naming no code point (a surrogate, one past U+10FFFF, zero) is a character of the
/// name, so the name is not `url` and the `/*` behind its paren opens a comment.
#[test]
fn an_escape_of_no_code_point_is_part_of_the_name() {
    check(&[
        (
            r"transition: \d800url(/* ) */ aa), b;",
            r"transition: \d800url(/* ) */ aa), b;",
        ),
        (
            r"transition: \110000url(/* ) */ aa), b;",
            r"transition: \110000url(/* ) */ aa), b;",
        ),
        (
            r"transition: \0 url(/* ) */ aa), b;",
            r"transition: \0 url(/* ) */ aa), b;",
        ),
    ]);
}

/// A url is one node of its list, whatever stands behind the paren the author closed in it.
#[test]
fn a_url_with_parens_is_one_node_of_a_list() {
    check(&[
        (
            "transition: url(+(').p\n),b, /* c */;",
            "transition: url(+(').p), b, /* c */;",
        ),
        (
            "transition: url((q) x), b, /* c */;",
            "transition: url((q) x), b, /* c */;",
        ),
        (
            "transition: url((q) x) y, b, /* c */;",
            "transition:\n\t\turl((q) x) y,\n\t\tb,\n\t\t/* c */;",
        ),
    ]);
    // laid out as a url with no parens in it is, a word glued behind it too
    for behind in ["", "y", " y", "/y"] {
        let format = |url: &str| {
            tsv_css::format(&format!("a {{ transition: {url}{behind}, b, /* c */; }}"))
                .expect("it parses")
        };
        assert_eq!(
            format("url(q(1))").replace("url(q(1))", "url(q)"),
            format("url(q)"),
            "{behind:?}"
        );
    }
}

/// A url in a function of an `@import`, or in an `@supports` condition, ends where one in a
/// declaration does, so the function ends at its own paren. Where the author's parens leave the
/// function open, the url gives them up and the rule still parses.
#[test]
fn a_prelude_group_holds_a_url_with_parens() {
    for (source, expected) in [
        (
            "@import 'x' supports(background: url(a(1).png)) screen;\n",
            "@import 'x' supports(background: url(a(1).png)) screen;\n",
        ),
        (
            "@import 'x' supports(background: url(a(1) 1.50,b:c)) screen;\n",
            "@import 'x' supports(background: url(a(1) 1.50,b:c)) screen;\n",
        ),
        (
            "@import 'x' supports((a: url(b(1).png)) and (c: url(d(2).png))) screen;\n",
            "@import 'x' supports((a: url(b(1).png)) and (c: url(d(2).png))) screen;\n",
        ),
        (
            "@import 'x' layer(url(a(1).png)) screen;\n",
            "@import 'x' layer(url(a(1).png)) screen;\n",
        ),
        (
            "@import 'x' scope(url(a(1).png)) screen;\n",
            "@import 'x' scope(url(a(1).png)) screen;\n",
        ),
        // the url's own paren is all that closes the function
        (
            "@import 'x' supports(background: url(a(1)) screen;\n",
            "@import 'x' supports(background: url(a(1)) screen;\n",
        ),
        (
            "@import 'x' layer(url(a(1)) screen;\na {\n\tb: c);\n}\n",
            "@import 'x' layer(url(a(1)) screen;\na {\n\tb: c);\n}\n",
        ),
        (
            "@supports (a:url(b(1).png,c:d)) and (e:f) {\n}\n",
            "@supports (a: url(b(1).png,c:d)) and (e: f) {\n}\n",
        ),
        // a `;` or a `{` in a string or in the url ends no prelude
        (
            "@import 'x' supports(a: url((1)\";\".png) c) screen;\n",
            "@import 'x' supports(a: url((1)\";\".png) c) screen;\n",
        ),
        (
            "@import 'x' supports(background:url(data:image/svg;x(1).png)) screen;\n",
            "@import 'x' supports(background: url(data:image/svg;x(1).png)) screen;\n",
        ),
        (
            "@supports ((a:url(b(1).png)) and (content:\"{\")) {\n}\n",
            "@supports ((a: url(b(1).png)) and (content: '{')) {\n}\n",
        ),
        // a container query is kept as written behind such a url
        (
            "@container (a:url(b(1).png)) {\n}\n",
            "@container (a:url(b(1).png)) {\n}\n",
        ),
    ] {
        let output = tsv_css::format(source).unwrap_or_else(|e| panic!("{source}: {e:?}"));
        assert_eq!(output, expected, "{source}");
        let again = tsv_css::format(&output).unwrap_or_else(|e| panic!("{output}: {e:?}"));
        assert_eq!(again, output, "a second pass moved {source}");
    }
}

/// A `:` in a url ends no media feature's name, and a url in the name keeps the name's case.
#[test]
fn a_url_in_a_media_feature_keeps_its_case() {
    for prelude in ["(WIDTH >= url(HTTP://X/Y))", "(A url(B:C) D: 1px)"] {
        let source = format!("@media {prelude} {{\n\ta {{\n\t\tb: c;\n\t}}\n}}\n");
        assert_eq!(tsv_css::format(&source).expect("it parses"), source);
    }
}

/// A media feature behind a url holding a `/*` still folds its name.
#[test]
fn a_media_feature_behind_a_url_is_read() {
    let format = |source: &str| tsv_css::format(source).expect("it parses");
    assert_eq!(
        format("@media (A: url(b/*C)) and (MIN-WIDTH: 1px) {\n\ta {\n\t\tb: c;\n\t}\n}\n"),
        "@media (a: url(b/*C)) and (min-width: 1px) {\n\ta {\n\t\tb: c;\n\t}\n}\n"
    );
    assert_eq!(
        format("@media url(a/*b) and (MIN-WIDTH: 1px) {\n\ta {\n\t\tb: c;\n\t}\n}\n"),
        "@media url(a/*b) and (min-width: 1px) {\n\ta {\n\t\tb: c;\n\t}\n}\n"
    );
}
