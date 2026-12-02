//! A type-argument list holding an intersection with an object type after its first member,
//! or a member after the first that holds one (`{…} & { x: 1 }`, `{…} & Partial<{ x: 1 }>`),
//! keeps a plain group when an object breaks inside it, so the member chain around it holds
//! the form its first pass prints.
//!
//! Prettier's first pass expands the chain and breaks the later object for width (an object
//! type takes no `line` from the `&` beside it); its second pass reads that break as
//! authored, propagates it, and collapses the chain onto one line with the `<…>` broken.
//! Reading the break as forced here too would make tsv follow that second pass, so its own
//! first pass would not be a fixed point. tsv keeps the expanded chain, a fixed point of its
//! own, at every depth the intersection can sit in the list.
//!
//! The fixture `type_arg_later_object_intersection_long_prettier_divergence` pins the expanded
//! chain as a fixed point. This test pins what the fixture cannot: that the flat authoring
//! lands on it in one pass. No variant marker records a form both formatters take to an input
//! prettier itself does not keep.

fn format(source: &str) -> String {
    tsv_ts::format(source).expect("formats")
}

fn literal(width: usize) -> String {
    format!("{{ id: string; {}: Date }}", "k".repeat(width))
}

/// Each case is (flat authoring, the expanded chain both passes print).
fn cases() -> Vec<(String, String)> {
    vec![
        (
            format!(
                "const rows = db.where(filter).select<{} & {{ x: 1 }}>(columns);\n",
                literal(67)
            ),
            format!(
                "const rows = db\n\t.where(filter)\n\t.select<\n\t\t{} & {{\n\t\t\tx: 1;\n\t\t}}\n\t>(columns);\n",
                literal(67)
            ),
        ),
        (
            format!(
                "const rows = db.where(filter).select<Promise<{} & {{ x: 1 }}>>(columns);\n",
                literal(65)
            ),
            format!(
                "const rows = db\n\t.where(filter)\n\t.select<\n\t\tPromise<\n\t\t\t{} & {{\n\t\t\t\tx: 1;\n\t\t\t}}\n\t\t>\n\t>(columns);\n",
                literal(65)
            ),
        ),
        (
            format!(
                "const rows = db.where(filter).select<(a: {} & {{ x: 1 }}) => void>(columns);\n",
                literal(62)
            ),
            format!(
                "const rows = db\n\t.where(filter)\n\t.select<\n\t\t(\n\t\t\ta: {} & {{\n\t\t\t\tx: 1;\n\t\t\t}}\n\t\t) => void\n\t>(columns);\n",
                literal(62)
            ),
        ),
        (
            format!(
                "const rows = db.where(filter).select<{} & Partial<{{ x: 1 }}>>(columns);\n",
                literal(58)
            ),
            format!(
                "const rows = db\n\t.where(filter)\n\t.select<\n\t\t{} & Partial<{{\n\t\t\tx: 1;\n\t\t}}>\n\t>(columns);\n",
                literal(58)
            ),
        ),
    ]
}

#[test]
fn later_object_intersection_type_arg_chain_is_a_fixed_point() {
    for (authored, expanded) in cases() {
        let once = format(&authored);
        assert_eq!(once, expanded, "first pass for {authored:?}");
        assert_eq!(format(&once), expanded, "second pass for {authored:?}");
    }
}
