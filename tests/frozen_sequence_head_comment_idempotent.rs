//! A format-ignore directive in the grouping parens of the first operand of a `throw` / `return`
//! sequence (`throw (⏎(⏎// prettier-ignore⏎(⏎// c⏎b  ||  c).d), z)`) freezes that operand, and a
//! comment inside the frozen operand prints from its slice alone. The slice is copied verbatim,
//! so a comment the hanging parens claimed as well would gain a copy on every pass.
//!
//! Not a fixture: prettier keeps the parens the author wrote around the frozen operand. The form
//! with the directive ahead of the whole sequence is one, `operand_prettier_ignore_sequence_paren_comment`.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

fn assert_one_pass(source: &str, expected: &str) {
    assert_eq!(format(source), expected, "one-pass convergence");
    assert_eq!(
        format(expected),
        expected,
        "the target form must be a fixed point"
    );
}

#[test]
fn throw_operand_line_comment_prints_once() {
    assert_one_pass(
        "throw (\n(\n// prettier-ignore\n(\n// c\nb  ||  c).d), z);\n",
        "throw (\n\t// prettier-ignore\n\t(\n// c\nb  ||  c).d,\n\tz\n);\n",
    );
}

#[test]
fn return_operand_block_comment_prints_once() {
    assert_one_pass(
        "function f() {\n\treturn (\n(\n/* prettier-ignore */\n(\n/* c */\nb  ||  c).d), z);\n}\n",
        "function f() {\n\treturn (\n\t\t/* prettier-ignore */\n\t\t(\n/* c */\nb  ||  c).d,\n\t\tz\n\t);\n}\n",
    );
}

/// `yield*` takes a newline before its operand, so a directive can sit ahead of the hanging
/// parens, where it freezes nothing: the comment is the parens' to print.
#[test]
fn yield_star_directive_ahead_of_the_parens_keeps_the_operand_comment() {
    assert_one_pass(
        "function* g() {\n\tyield*\n\t\t// prettier-ignore\n\t\t((\n\t\t\t// c3\n\t\t\ta  ||  b), z);\n}\n",
        "function* g() {\n\tyield* (\n\t\t// prettier-ignore\n\t\t// c3\n\t\ta || b, z\n\t);\n}\n",
    );
}
