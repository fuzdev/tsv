//! A `//` between a parenthesized optional chain and its empty argument list, in an awaited
//! assigned value: the pair decides which line the head takes.
//!
//! A plain call keeps the pair, so the callee is no link of the chain and the value hangs under
//! the `=`. An optional call drops the pair, so the callee is a member of the chain and the head
//! stays on the `=` line, as it does where the author wrote no pair.
//!
//! Not a fixture: prettier takes two passes over an optional call's dropped pair. The fixture
//! `calls/callee_line_comment_empty_args_prettier_divergence` pins the kept one.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

fn assert_fixed_point(authored: &str, fixed_point: &str) {
    assert_eq!(format(authored), fixed_point, "for {authored:?}");
    assert_eq!(format(fixed_point), fixed_point, "and it stays there");
}

#[test]
fn kept_pair_hangs_the_value() {
    assert_fixed_point(
        "v = await (a?.b) // c\n();\n",
        "v =\n\tawait (a?.b) // c\n\t\t();\n",
    );
}

#[test]
fn dropped_pair_keeps_the_head_on_the_operator_line() {
    let fixed_point = "v = await a?.b // c\n\t?.();\n";
    assert_fixed_point("v = await (a?.b) // c\n?.();\n", fixed_point);
    assert_fixed_point("v = await (a?.b)?. // c\n();\n", fixed_point);
    assert_fixed_point("v = await a?.b // c\n?.();\n", fixed_point);
}
