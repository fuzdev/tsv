//! A `//` in the grouping shell of a value's leftmost operand leads the whole value, which
//! hangs under the `=` whichever line terminator ends the comment: read at `\n` alone, the
//! value printed flush under the operator and moved again on the next pass.
//!
//! Not a fixture: the terminator prints as `\n`, and the rows are one rule read at every one.

#[test]
fn a_line_comment_in_a_leftmost_shell_hangs_the_value_at_every_terminator() {
    for end in ["\n", "\u{2028}", "\u{2029}"] {
        for (source, expected) in [
            (
                format!("x = ( // c1{end}a // c2{end})[b];\n"),
                "x =\n\t// c1\n\ta // c2\n\t\t[b];\n",
            ),
            (
                format!("x = ( // c1{end}await a)[b];\n"),
                "x =\n\t// c1\n\t(await a)[b];\n",
            ),
            (
                format!("let x = ( // c1{end}a + b).c;\n"),
                "let x =\n\t// c1\n\t(a + b).c;\n",
            ),
        ] {
            let once = tsv_ts::format(&source).expect("format failed");
            assert_eq!(once, expected, "{source:?}");
            assert_eq!(
                tsv_ts::format(&once).expect("reformat failed"),
                once,
                "{source:?} is not idempotent"
            );
        }
    }
}
