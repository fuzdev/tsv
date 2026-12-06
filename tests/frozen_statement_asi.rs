//! A statement frozen by a format-ignore directive and ended by ASI gets its `;` back, so a
//! next statement that prints a `(` its source did not have cannot read as a call on it.
//!
//! The authorings whose next statement prettier reads alike are pinned by
//! `typescript/syntax/asi/prettier_ignore_asi_invented_paren`; these are the followers whose
//! prettier output does not parse, which no fixture can carry.

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

/// Assert `source` formats to `expected` in one pass and `expected` is a fixed point.
fn assert_formats(source: &str, expected: &str) {
    assert_eq!(format(source), expected);
    assert_eq!(format(expected), expected, "fixed point");
}

#[test]
fn an_arrow_with_a_bare_parameter_follows() {
    for (next, printed) in [
        ("y => 1", "(y) => 1;"),
        ("y => 1, z", "((y) => 1, z);"),
        ("/* c */ y => 1", "/* c */ (y) => 1;"),
        ("/* c\n c */ y => 1", "/* c\n c */ (y) => 1;"),
        ("// c\ny => 1", "// c\n(y) => 1;"),
    ] {
        for host in [
            "a  = x",
            "export =  a",
            "export default  a",
            "export const a  = x",
        ] {
            assert_formats(
                &format!("// prettier-ignore\n{host}\n{next}\n"),
                &format!("// prettier-ignore\n{host};\n{printed}\n"),
            );
        }
    }
}

#[test]
fn the_frozen_statement_is_a_body() {
    assert_formats(
        "if (a)\n// prettier-ignore\nfn( b )\ny => 1\n",
        "if (a)\n\t// prettier-ignore\n\tfn( b );\n(y) => 1;\n",
    );
    assert_formats(
        "switch (a) {\n\tcase 1:\n\t\t// prettier-ignore\n\t\tfn( b )\n\t\ty => 1;\n}\n",
        "switch (a) {\n\tcase 1:\n\t\t// prettier-ignore\n\t\tfn( b );\n\t\t(y) => 1;\n}\n",
    );
}

#[test]
fn a_return_and_a_throw() {
    for keyword in ["return", "throw"] {
        assert_formats(
            &format!("function f() {{\n\t// prettier-ignore\n\t{keyword}  a\n\ty => 1\n}}\n"),
            &format!("function f() {{\n\t// prettier-ignore\n\t{keyword}  a;\n\t(y) => 1;\n}}\n"),
        );
    }
}

/// A slice that holds its authored `;` takes no second one.
#[test]
fn the_slice_holds_its_terminator() {
    let source = "// prettier-ignore\na  = x // c\n;\n(y) => 1;\n";
    assert_formats(source, source);
}

/// A statement the next one's `(` could not continue stays as written.
#[test]
fn nothing_to_continue() {
    for host in [
        "type A  = typeof b",
        "class A  {}",
        "export default class  {}",
    ] {
        let source = format!("// prettier-ignore\n{host}\n(y) => 1;\n");
        assert_formats(&source.replace("(y)", "y"), &source);
    }
    // a kind that always carries a terminator takes it back whatever follows
    for host in ["do {  } while ( a )", "import  a from 'a'"] {
        let source = format!("// prettier-ignore\n{host}\ny => 1;\n");
        assert_formats(
            &source,
            &format!("// prettier-ignore\n{host};\n(y) => 1;\n"),
        );
    }
}
