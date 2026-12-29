//! The printed text of a Svelte document is read in the language the document was
//! (`docs/conformance_prettier_svelte.md` §Svelte: the spelling that decides the document's
//! language), but for the documents no form of the print keeps.
//!
//! Svelte takes that language from a regex over the raw text, so a spelling decides it. The
//! fixtures `svelte/script/lang_*_prettier_divergence` and `svelte/script/ordering/lang` pin the
//! printed forms of the usual shapes. Held here are the rest, one a document.

use tsv_ts::__private::Dialect;

fn dialect(source: &str) -> Dialect {
    tsv_svelte::__private::parse(source)
        .unwrap_or_else(|e| panic!("{source:?} should parse: {}", e.message()))
        .root
        .dialect
}

fn format(source: &str) -> String {
    tsv_svelte::format(source)
        .unwrap_or_else(|e| panic!("{source:?} should format: {}", e.message()))
}

/// Documents whose ordinary print names the other language, each with the text it keeps.
const KEPT: &[(&str, &str)] = &[
    ("<script lang=ts\n></script>", "<script lang=ts\n>"),
    (
        "<script lang=ts\n\tmodule></script>",
        "<script lang=ts\n\tmodule>",
    ),
    ("<script lang= \"ts\"></script>", "<script lang= \"ts\">"),
    (
        "<div><script lang = \"ts\">let a = 1;</script></div>",
        "<script lang = \"ts\">",
    ),
    (
        "<div><script lang=ts\n>let a = 1;</script></div>",
        "<script lang=ts\n\t>",
    ),
    (
        "<script lang=\"js\" data-lang=ts\n></script>",
        "<script lang=\"js\" data-lang=ts\n>",
    ),
    ("{'<script lang=\\'ts\\'>'}", "'<script lang=\\'ts\\'>'"),
    (
        "<div><script>let a = '<script lang=\\'ts\\'>';</script></div>",
        "let a = '<script lang=\\'ts\\'>';",
    ),
    (
        "{\"<script lang=\\\"ts\\\">\"}",
        "\"<script lang=\\\"ts\\\">\"",
    ),
    (
        "<p title={\"<script lang=\\\"ts\\\">\"}></p>",
        "\"<script lang=\\\"ts\\\">\"",
    ),
    (
        "{'<script ' + a + 'lang=\\'ts\\'>'}",
        "'<script ' + a + 'lang=\\'ts\\'>'",
    ),
    (
        "{['<script ', \"lang=\\\"ts\\\"\", '>']}",
        "['<script ', \"lang=\\\"ts\\\"\", '>']",
    ),
    (
        "{`${\"<script \" + \"lang=\\\"ts\\\">\"}`}",
        "`${\"<script \" + \"lang=\\\"ts\\\">\"}`",
    ),
    (
        "<p title=\"<script \" lang = \"ts\"></p>",
        "<p title=\"<script \" lang = \"ts\">",
    ),
    (
        "<p title=\"<script \" lang=ts\n></p>",
        "<p title=\"<script \" lang=ts\n>",
    ),
    (
        "<pre title=\"<script \" lang=ts\n>x</pre>",
        "<pre title=\"<script \" lang=ts\n\t>",
    ),
    (
        "<svelte:element this = 'p' title=\"<script \" lang = \"ts\">x</svelte:element>",
        "<svelte:element this = 'p' title=\"<script \" lang = \"ts\">",
    ),
    (
        "<Comp title=\"<script \" lang = \"ts\" /* c */ />",
        "<Comp title=\"<script \" lang = \"ts\" /* c */ />",
    ),
    (
        "<input title=\"<script \" lang = \"ts\" />",
        "<input title=\"<script \" lang = \"ts\" />",
    ),
    (
        "<style>a{content:'<script lang=\\'ts\\'>'}</style>",
        "a{content:'<script lang=\\'ts\\'>'}",
    ),
    (
        "<div><style>a{content:'<script lang=\\'ts\\'>'}</style></div>",
        "a{content:'<script lang=\\'ts\\'>'}",
    ),
];

#[test]
fn a_spelling_that_decides_the_language_is_kept() {
    for (source, kept) in KEPT {
        assert_eq!(dialect(source), Dialect::Js, "{source:?}");
        let output = format(source);
        assert!(output.contains(kept), "{source:?} printed {output:?}");
        assert_eq!(
            dialect(&output),
            Dialect::Js,
            "{source:?} printed {output:?}"
        );
        assert_eq!(format(&output), output, "{source:?}: a second format moves");
    }
}

/// Behind a script that names the language, or in the language it already has, the same text
/// decides nothing.
#[test]
fn a_spelling_that_decides_nothing_prints_as_usual() {
    for (source, printed) in [
        (
            "<script lang=ts></script>",
            "<script lang=\"ts\"></script>\n",
        ),
        (
            "<script lang=js\n></script>",
            "<script lang=\"js\"></script>\n",
        ),
        (
            "<script lang=\"ts\"></script>\n{'<script lang=\\'ts\\'>'}",
            "<script lang=\"ts\"></script>\n\n{\"<script lang='ts'>\"}\n",
        ),
        (
            "<script lang=\"js\"></script>\n{'<script lang=\\'ts\\'>'}",
            "<script lang=\"js\"></script>\n\n{\"<script lang='ts'>\"}\n",
        ),
        ("{'<script lang=\\'js\\'>'}", "{\"<script lang='js'>\"}\n"),
    ] {
        assert_eq!(format(source), printed, "{source:?}");
    }
}

/// Only the text that decides is kept: the rest of the document prints as usual.
#[test]
fn the_text_around_a_kept_spelling_prints_as_usual() {
    assert_eq!(
        format(
            "<script  module>let a='b'</script>\n{'<script lang=\\'ts\\'>'}\n<style>a{color:red}</style>"
        ),
        "<script module>\n\tlet a = 'b';\n</script>\n\n{'<script lang=\\'ts\\'>'}\n\n<style>\n\ta {\n\t\tcolor: red;\n\t}\n</style>\n"
    );
}

/// A tag that names another language than its `lang` does, or none, can stand ahead of one that
/// names `ts`.
#[test]
fn a_tag_ahead_of_a_typescript_one_keeps_what_it_names() {
    for source in [
        "<div><script lang = \"js\"></script><script lang=\"ts\"></script></div>",
        "<div><script lang=\"{'ts'}\"></script><script lang=\"ts\"></script></div>",
    ] {
        assert_eq!(dialect(source), Dialect::Ts, "{source:?}");
        let output = format(source);
        assert_eq!(
            dialect(&output),
            Dialect::Ts,
            "{source:?} printed {output:?}"
        );
        assert_eq!(format(&output), output, "{source:?}: a second format moves");
    }
}

/// The order of the sections is chosen by the text they print, which the next pass reads again.
#[test]
fn the_order_that_keeps_the_language_is_the_next_pass_s_too() {
    for source in [
        "<script lang=\"ts\">let a</script>\n<script module>const tag = \"<script lang=\\\"ts\\\">\"</script>",
        "<script lang=\"ts\">let a</script>\n<script lang=ts\n module>let b</script>",
        "<div><script lang=\"ts\"></script></div>\n<script lang=ts\n>let a</script>",
        "<style>/* <script lang=\"ts\"> */</style>\n<script lang=ts\n>let a</script>",
        "<p title='<script lang=\"ts\">'></p>\n<script lang=ts\n>let a</script>",
        "<style>a{content:\"<script a=\"}</style>{x + \" lang='ts'>\"}",
        "<script lang=\"ts\">let a</script>\n<script module lang=\"js\">let b</script>",
        "<script lang=ts\n>let a</script>\n<script module lang=\"ts\">let b</script>",
    ] {
        let output = format(source);
        assert_eq!(
            dialect(&output),
            dialect(source),
            "{source:?} printed {output:?}"
        );
        assert_eq!(format(&output), output, "{source:?}: a second format moves");
    }
}

/// A tag printed as written ends in the layout's own `>` or `/>`, and a comment that ends its
/// list keeps every byte: a block comment glued to the `>` puts its own `/` where a self-closing
/// tag has one.
#[test]
fn a_comment_at_the_end_of_a_kept_tag_stays_whole() {
    let script = "<script>\n\tconst t = '<script lang=\\'ts\\'>';\n</script>\n\n";
    let tags = [
        ("", "<nav lang=\"en\"", "</nav>", ""),
        ("", "<pre lang=\"en\"", "</pre>", ""),
        ("", "<Comp lang=\"en\"", "</Comp>", ""),
        (
            "",
            "<svelte:element this=\"p\" lang=\"en\"",
            "</svelte:element>",
            "",
        ),
        (
            "",
            "<svelte:component this={C} lang=\"en\"",
            "</svelte:component>",
            "",
        ),
        ("<div>", "<script lang=\"en\"", "</script>", "</div>"),
        ("<div>", "<style lang=\"en\"", "</style>", "</div>"),
        (
            "",
            "<svelte:options customElement=\"x-lang\"",
            "</svelte:options>",
            "",
        ),
    ];
    let ends = [
        ("/* c */>", "/* c */", false),
        ("/* c */ >", "/* c */", false),
        ("/* c */\n>", "/* c */", false),
        ("/* b *//* c */>", "/* c */", false),
        ("/* c *//>", "/* c */", true),
        ("/* c */ />", "/* c */", true),
        ("// c\n>", "// c\n", false),
        ("// c /\n>", "// c /\n", false),
        ("// c\n/>", "// c\n", true),
        ("// c /\n/>", "// c /\n", true),
    ];
    for (before, tag, close, after) in tags {
        for (end, comment, closes_itself) in ends {
            let close = if closes_itself { "" } else { close };
            let source = format!("{script}{before}{tag} {end}{close}{after}");
            let output = format(&source);
            assert_eq!(
                dialect(&output),
                Dialect::Js,
                "{source:?} printed {output:?}"
            );
            assert_eq!(
                output.matches(comment).count(),
                1,
                "{source:?} printed {output:?}"
            );
            assert_eq!(format(&output), output, "{source:?}: a second format moves");
        }
    }
}

/// An unquoted value can end on a `/`, and a `>` glued to that closes the tag: the printed `>`
/// stays apart from it, and the content stays inside the tag.
#[test]
fn a_kept_value_that_ends_on_a_slash_closes_no_tag() {
    let script = "<script>\n\tconst t = '<script lang=\\'ts\\'>';\n</script>\n\n";
    let tags = [
        ("nav", "nav"),
        ("pre", "pre"),
        ("textarea", "textarea"),
        ("Comp", "Comp"),
        ("svelte:element this=\"p\"", "svelte:element"),
    ];
    for (tag, name) in tags {
        for (value, end) in [
            ("/a/", " >"),
            ("/a/", "\n>"),
            ("/a/", "  >"),
            ("/", ">"),
            ("/", " >"),
        ] {
            let source = format!("{script}<{tag} lang=\"en\" href={value}{end}x</{name}>");
            let output = format(&source);
            assert!(
                output.contains(&format!("href={value}\n")),
                "{source:?} printed {output:?}"
            );
            assert!(
                output.contains(&format!("</{name}")) && !output.contains("/>"),
                "{source:?} printed {output:?}"
            );
            assert_eq!(format(&output), output, "{source:?}: a second format moves");
        }
    }
}

/// The limit: two tokens name the language together, which no spelling of a string or an
/// attribute can undo.
#[test]
fn a_language_named_across_tokens_can_change() {
    let source = "<script>let lang, s = '<script ';lang=\"ts\";a > b;</script>";
    assert_eq!(dialect(source), Dialect::Ts);
    let output = format(source);
    assert_eq!(dialect(&output), Dialect::Js, "{output:?}");
    assert_eq!(format(&output), output);
}

/// A label that says TypeScript makes its own `<script>` that, wherever it stands and however it is
/// quoted, and leaves the document's language and the template's alone.
#[test]
fn a_script_labelled_typescript_is_read_as_typescript() {
    let body = "\n\tlet s = writable<A | null>(null);\n\tlet m = new Map<string, number>();\n";
    let template = "\n\n{f(a < b, c > (d))}\n";
    for label in [
        "lang=\"typescript\"",
        "type=\"text/typescript\"",
        "type=\"text/ts\"",
        "lang=\"text/ts\"",
        "lang=\" ts \"",
    ] {
        for spelling in [label.to_string(), label.replace('"', "'")] {
            let source = format!("<script {spelling}>{body}</script>{template}");
            let expected = format!("<script {label}>{body}</script>\n\n{{f(a < b, c > d)}}\n");
            assert_eq!(dialect(&source), Dialect::Js, "{source:?}");
            assert_eq!(format(&source), expected, "{source:?}");
            assert_eq!(
                format(&expected),
                expected,
                "{source:?}: a second format moves"
            );
        }
        // another script's `lang`, ahead of it or behind it, says nothing about it
        let js = "<script module lang=\"js\">\n\tf(a < b, c > d);\n</script>";
        let own = format!("<script {label}>{body}</script>");
        let expected = format!("{js}\n\n{own}\n");
        assert_eq!(format(&expected), expected);
        assert_eq!(format(&format!("{own}\n{js}\n")), expected);
    }
    // names tsv formats nothing under: the body is refused no more than TypeScript refuses it
    for label in [
        "lang=\"tsx\"",
        "lang=\"TS\"",
        "type=\"application/typescript\"",
    ] {
        let source = format!("<script {label}>{body}</script>\n");
        assert_eq!(format(&source), source);
    }
    // a `lang="ts"` that comes behind the one the document's language is read off
    let source = format!(
        "<script module lang=\"js\">\n\tf(a < b, c > d);\n</script>\n\n<script lang=\"ts\">{body}</script>\n\n{{f(a < b, c > d)}}\n"
    );
    assert_eq!(dialect(&source), Dialect::Js);
    assert_eq!(format(&source), source);
    let source = format!("<script lang=ts\n>{body}</script>\n\n{{f(a < b, c > d)}}\n");
    assert_eq!(dialect(&source), Dialect::Js);
    assert!(format(&source).contains(body), "{}", format(&source));
    // `lang="js"` and no label keep the document's reading
    for tag in [
        "<script>",
        "<script lang=\"js\">",
        "<script type=\"module\">",
    ] {
        let source = format!("{tag}\n\tf(a < b, c > (d));\n</script>\n");
        assert_eq!(format(&source), source.replace("(d)", "d"));
    }
}
