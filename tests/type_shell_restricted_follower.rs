//! Whether the token behind a redundant type pair keeps it around a multi-line block comment.
//!
//! A `[` may not follow a line terminator (`[no LineTerminator here]`), so the pair stays
//! where one follows its `)` on the same line. A line terminator between the two already
//! ends the type, and the `[` starts a statement of its own: the pair then strips. The `=>`
//! behind a crossed `)` belongs to a function type whose parameter list keeps its own pair,
//! so the shell inside it strips too.
//!
//! Not a fixture: a line terminator other than `\n` prints as `\n`, and the rows here are one
//! rule read at every terminator.

fn format(source: &str) -> String {
    tsv_ts::format(source).expect("format failed")
}

#[track_caller]
fn assert_formats(source: &str, expected: &str) {
    let once = format(source);
    assert_eq!(once, expected, "{source:?}");
    assert_eq!(format(&once), once, "{source:?} is not idempotent");
}

/// The control: the `[` on the shell's own line is its suffix.
#[test]
fn a_bracket_on_the_closers_line_keeps_the_pair() {
    assert_formats(
        "type Q = (A /* c\nd */)[b];\n",
        "type Q = (\n\tA /* c\nd */\n)[b];\n",
    );
}

#[test]
fn a_bracket_behind_any_line_terminator_strips_the_pair() {
    for end in ["\n", "\u{2028}", "\u{2029}"] {
        assert_formats(
            &format!("type Q = (A /* c\nd */){end}[b];\n"),
            "type Q = A /* c\nd */;\n[b];\n",
        );
        assert_formats(
            &format!("type Q = (A /* c\nd */) // e{end}[b];\n"),
            "type Q = A /* c\nd */; // e\n[b];\n",
        );
    }
}

#[test]
fn an_arrow_behind_a_parameter_list_strips_the_pair_inside_it() {
    assert_formats(
        "type Q = (a: (A /* c\nd */)) => B;\n",
        "type Q = (\n\ta: A /* c\nd */\n) => B;\n",
    );
}
