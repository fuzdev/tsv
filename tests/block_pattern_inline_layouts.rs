//! A block binding pattern in a head that may not wrap stays on one line however wide it is:
//! the `{#each}` head glued behind a tag at the root, a `{:then}` tag, and the `then` clause of
//! an `{#await}` head. Only a pattern in a head that wraps opens its delimiters for width.
//!
//! Not a fixture: each output is a line over the print width that the layout keeps on
//! purpose, and a fixture holding one is a new kind for the width ratchet, which grades
//! fixtures only and would then be blind to every over-width block head. Each case pins the
//! exact output and that it is its own fixed point.

fn format(source: &str) -> String {
    tsv_svelte::format(source).expect("svelte format")
}

fn assert_formats(source: &str, expected: &str) {
    let out = format(source);
    assert_eq!(out, expected, "first pass of:\n{source}");
    assert_eq!(
        format(&out),
        out,
        "the output must be its own fixed point:\n{out}"
    );
}

/// An `{#each}` head glued behind a tag at the root may not wrap, so its pattern stays shut.
#[test]
fn glued_each_head_keeps_its_pattern_inline() {
    let d = "d".repeat(50);
    let head = format!("{{a}}{{#each items as {{ a, b: c, {d} }}, index (a ?? index)}}");
    assert_formats(
        &format!("{head}x{{/each}}\n"),
        &format!("{head}\n\tx\n{{/each}}\n"),
    );
}

/// A `{:then}` tag's pattern stays on the tag's line.
#[test]
fn then_tag_keeps_its_pattern_inline() {
    let (a, b) = ("a".repeat(38), "b".repeat(54));
    let source = format!("{{#await p}}\n\tx\n{{:then {{ {a}, {b} }}}}\n\ty\n{{/await}}\n");
    assert_formats(&source, &source);
}

/// An `{#await … then}` head breaks before `then` and keeps the pattern on that line.
#[test]
fn await_then_clause_keeps_its_pattern_inline() {
    let (a, b) = ("a".repeat(38), "b".repeat(54));
    assert_formats(
        &format!("{{#await p then {{ {a}, {b} }}}}\n\ty\n{{/await}}\n"),
        &format!("{{#await p\nthen {{ {a}, {b} }}}}\n\ty\n{{/await}}\n"),
    );
}
