//! Where the text of a frozen declaration ends: the shapes no fixture can hold.
//!
//! Svelte's parser rejects a block-valued custom property, and prettier drops the space a `\`
//! escapes at the end of a value, so neither has an input both agree on. The rest is
//! `css/syntax/comments/prettier_ignore_semicolon`.

/// A rule's block, a nested rule's, and an at-rule's, each around the frozen declaration.
const HOSTS: [&str; 4] = [
    "a {\n\t{D}\n}\n",
    "a {\n\tb {\n\t\t{D}\n\t}\n}\n",
    "a {\n\t@media (b) {\n\t\t{D}\n\t}\n}\n",
    "@font-face {\n\t{D}\n}\n",
];

fn assert_frozen(authored: &str, kept: &str) {
    for directive in ["/* prettier-ignore */", "/* format-ignore */"] {
        for host in HOSTS {
            let indent = &host[host[..host.find("{D}").unwrap()].rfind('\n').unwrap() + 1
                ..host.find("{D}").unwrap()];
            let source = host.replace("{D}", &format!("{directive}\n{indent}{authored}"));
            let expected = host.replace("{D}", &format!("{directive}\n{indent}{kept}"));
            let out = tsv_css::format(&source).expect("stylesheet should format");
            assert_eq!(out, expected, "{source:?}");
            assert_eq!(
                tsv_css::format(&out).expect("output should re-format"),
                out,
                "{source:?}: formatting must be a fixed point"
            );
            let folded = tsv_css::format(&source.replace('\n', "\r\n"))
                .expect("a <CR><LF> stylesheet should format");
            assert_eq!(folded, expected, "{source:?} with <CR><LF>");
        }
    }
}

/// A `;` inside the value ends nothing.
#[test]
fn a_block_value_keeps_its_own_semicolons() {
    for frozen in [
        "--b:   { c: d; e: f }  ;",
        "--b:   { c: d; e: f }",
        "--b:   { c: d;  }\n;",
        "--b:   { c: d; e: f } /* ; */ ;",
    ] {
        assert_frozen(frozen, frozen);
    }
}

/// The space a `\` escapes is the value's last character, not whitespace ahead of the `}`.
#[test]
fn an_escaped_space_ends_the_value() {
    for frozen in ["b:  c\\ ", "b:  c\\ ;", "b:  c\\  ;", "--b:  c\\ "] {
        assert_frozen(frozen, frozen);
    }
}

/// A block's last declaration, with no `;`: none is added, and the whitespace ahead of the
/// `}` is the block's.
#[test]
fn an_unterminated_declaration_ends_at_its_last_token() {
    for (authored, kept) in [
        ("--b:   ", "--b:"),
        ("--b:\n\n", "--b:"),
        ("--b: \u{c}\n", "--b:"),
        // A vertical tab is no CSS whitespace, so it is the value's own.
        ("--b: \u{b}\n", "--b: \u{b}"),
        ("--b: \u{b} ", "--b: \u{b}"),
        ("b:   c  !important \u{b}", "b:   c  !important \u{b}"),
        ("--b:   /* c */   ", "--b:   /* c */"),
        ("b:   c   ", "b:   c"),
        ("b:   c  !important   ", "b:   c  !important"),
        ("b:   c  !important /* d */  ", "b:   c  !important /* d */"),
    ] {
        assert_frozen(authored, kept);
    }
}
