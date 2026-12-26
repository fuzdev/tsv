//! A block comment ahead of a `//` between a callee and its argument list keeps its width,
//! and the `//` takes none: the `=` breaks where the callee and the block pass the print
//! width together, and not where only the `//` does.
//!
//! Not a fixture: a line that ends in a `//` behind a block, over the print width, is a shape
//! of line no fixture holds, and the width audit reads a new one as a layout bug. The fixture
//! `calls/callee_line_comment_width_long_prettier_divergence` pins the gap without the block.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

fn assert_fixed_point(authored: &str, fixed_point: &str) {
    assert_eq!(format(authored), fixed_point, "for {authored:?}");
    assert_eq!(format(fixed_point), fixed_point, "and it stays there");
}

#[test]
fn block_ahead_of_a_callee_line_comment_keeps_its_width() {
    let comment = "c".repeat(90);
    for (open, args) in [("(", "y"), ("(", ""), ("?.(", "y")] {
        assert_fixed_point(
            &format!("v = x.a /* b */ // {comment}\n{open}{args});\n"),
            &format!("v = x.a /* b */ // {comment}\n\t{open}{args});\n"),
        );
        // `… = x.a /* b */` at 100, then at 101
        let fits = "v".repeat(86);
        assert_fixed_point(
            &format!("{fits} = x.a /* b */ // c\n{open}{args});\n"),
            &format!("{fits} = x.a /* b */ // c\n\t{open}{args});\n"),
        );
        let over = "v".repeat(87);
        assert_fixed_point(
            &format!("{over} = x.a /* b */ // c\n{open}{args});\n"),
            &format!("{over} =\n\tx.a /* b */ // c\n\t\t{open}{args});\n"),
        );
    }
}
