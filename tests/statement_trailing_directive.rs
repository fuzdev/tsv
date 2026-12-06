//! A directive trailing a statement freezes it (`typescript/syntax/comments/prettier_ignore_trailing_*`):
//! the readings a fixture cannot hold, because the source is not LF text or prettier diverges on
//! a shape no one writes twice.

fn format(source: &str) -> String {
    tsv_ts::format(source).expect("parse failed")
}

/// Assert `source` formats to `expected` in one pass and `expected` is a fixed point.
fn assert_formats(source: &str, expected: &str) {
    assert_eq!(format(source), expected);
    assert_eq!(format(expected), expected, "fixed point");
}

#[test]
fn line_terminators_and_a_bom() {
    assert_formats(
        "a  = `\r\n  x`; // prettier-ignore\r\nb( 1 );\r\n",
        "a  = `\n  x`; // prettier-ignore\nb(1);\n",
    );
    assert_formats(
        "\u{feff}a( 1 ); // prettier-ignore\nb( 1 );\n",
        "a( 1 ); // prettier-ignore\nb(1);\n",
    );
}

#[test]
fn the_terminator_gap() {
    // Ahead of the `;`: the gap's comments move past it, as they do unfrozen.
    assert_formats(
        "a  = x /* c */ // prettier-ignore\n;\nb( 1 );\n",
        "a  = x; /* c */ // prettier-ignore\nb(1);\n",
    );
    // The first of two directives decides, so the gap's own stays the list's.
    assert_formats(
        "a  = x /* prettier-ignore */; // prettier-ignore\nb( 1 );\n",
        "a  = x; /* prettier-ignore */ // prettier-ignore\nb(1);\n",
    );
    // A comment glued ahead of the statement is the slice's to print.
    assert_formats(
        "/* c */ fn( a ) // prettier-ignore\n;\nb( 1 );\n",
        "/* c */ fn( a ); // prettier-ignore\nb(1);\n",
    );
    // Past it: they stay in the slice, as they do under a directive above.
    assert_formats(
        "a  = x /* c */; // prettier-ignore\nb( 1 );\n",
        "a  = x /* c */; // prettier-ignore\nb(1);\n",
    );
    assert_formats(
        "// prettier-ignore\na  = x // prettier-ignore\n;\nb( 1 );\n",
        "// prettier-ignore\na  = x // prettier-ignore\n;\nb(1);\n",
    );
    // A `//` ahead of it pushes it to a line of its own, where it is no longer behind `a`.
    assert_formats(
        "a  = x // c\n; // prettier-ignore\nb( 1 );\n",
        "a = x; // c\n// prettier-ignore\nb(1);\n",
    );
    // A kind that prints its own gap keeps that `//` in the slice.
    assert_formats(
        "type A  = B // c\n; // prettier-ignore\nb( 1 );\n",
        "type A  = B // c\n; // prettier-ignore\nb(1);\n",
    );
    assert_formats(
        "for (  ;;  ) // c\n; // prettier-ignore\nb( 1 );\n",
        "for (  ;;  ) // c\n; // prettier-ignore\nb(1);\n",
    );
    assert_formats(
        "switch (a) {\n\tcase 1:\n\t\tfor (  ;;  ) // c\n; // prettier-ignore\n\t\tb( 1 );\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tfor (  ;;  ) // c\n; // prettier-ignore\n\t\tb(1);\n}\n",
    );
    // An author blank below the gap is kept once.
    assert_formats(
        "a  = x // prettier-ignore\n\n;\n\nb( 1 );\n",
        "a  = x; // prettier-ignore\n\nb(1);\n",
    );
}

#[test]
fn a_statement_ended_by_asi_before_an_invented_paren() {
    for directive in ["// prettier-ignore", "/* prettier-ignore */"] {
        for (next, printed) in [
            ("await fn( ) || c( )", "(await fn()) || c();"),
            ("y => 1", "(y) => 1;"),
        ] {
            assert_formats(
                &format!("fn( a ) {directive}\n{next}\n"),
                &format!("fn( a ); {directive}\n{printed}\n"),
            );
            assert_formats(
                &format!(
                    "switch (k) {{\n\tcase 1:\n\t\tfn( a ) {directive}\n\t\t{next};\n\t\tw();\n}}\n"
                ),
                &format!(
                    "switch (k) {{\n\tcase 1:\n\t\tfn( a ); {directive}\n\t\t{printed}\n\t\tw();\n}}\n"
                ),
            );
        }
        // any other follower too: the frozen expression statement takes its `;` back
        assert_formats(
            &format!("fn( a ) {directive}\nb( 1 )\n"),
            &format!("fn( a ); {directive}\nb(1);\n"),
        );
    }
}

/// A comment a stripped pair defers stays inside the slice, so the directive keeps its line.
#[test]
fn a_shell_comment_stays_in_the_slice() {
    assert_formats(
        "switch (a) {\n\tcase 1:\n\t\tb  && ( c // c\n\t\t); // prettier-ignore\n\t\td( 1 );\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tb  && ( c // c\n\t\t); // prettier-ignore\n\t\td(1);\n}\n",
    );
}

/// The run stops at the list's own end, so a directive behind it freezes nothing inside.
#[test]
fn behind_the_end_of_the_list() {
    assert_formats(
        "if (q) { /* c */ fn( 1 ) } // prettier-ignore\nelse b( 1 );\n",
        "if (q) {\n\t/* c */ fn(1);\n} // prettier-ignore\nelse b(1);\n",
    );
    assert_formats(
        "if (q) switch (a) { default: fn( 0 ); /* c */ fn( 1 ) } // prettier-ignore\nelse b( 1 );\n",
        "if (q)\n\tswitch (a) {\n\t\tdefault:\n\t\t\tfn(0);\n\t\t\t/* c */ fn(1);\n\t} // prettier-ignore\nelse b(1);\n",
    );
}

/// A comment glued ahead of the next label leads that case, and one ahead of the last
/// statement's `;` trails the statement alone.
#[test]
fn a_case() {
    assert_formats(
        "switch (a) {\n\tcase  1: {  f( 1 )  } // prettier-ignore\n\t;\n}\n",
        "switch (a) {\n\tcase 1: {  f( 1 )  } // prettier-ignore\n}\n",
    );
    assert_formats(
        "switch (a) {\n\tcase 1: f( 1 ); /* prettier-ignore */ case 2: g( 1 );\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(1);\n\t/* prettier-ignore */ case 2:\n\t\tg(1);\n}\n",
    );
    assert_formats(
        "switch (a) {\n\tcase  1: f( 1 ) // prettier-ignore\n\t;\n\tcase  2: f( 1 ) // c\n\t; // prettier-ignore\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf( 1 ); // prettier-ignore\n\tcase  2: f( 1 ) // c\n\t; // prettier-ignore\n}\n",
    );
}

/// A `static` block is a class member, which nothing freezes from behind; the statements in it
/// are a statement list.
#[test]
fn a_static_block() {
    assert_formats(
        "class A {\n\tstatic { f( 1 ); } // prettier-ignore\n\tstatic { f( 1 ); // prettier-ignore\n\t}\n}\n",
        "class A {\n\tstatic {\n\t\tf(1);\n\t} // prettier-ignore\n\tstatic {\n\t\tf( 1 ); // prettier-ignore\n\t}\n}\n",
    );
}

/// A comment sharing the next statement's line leads it, whatever that statement opens on.
#[test]
fn ahead_of_the_next_statement() {
    assert_formats(
        "fn( 1 ); /* prettier-ignore */ let b = 1;\n",
        "fn(1);\n/* prettier-ignore */ let b = 1;\n",
    );
    assert_formats(
        "switch (a) {\n\tcase 1:\n\t\tfn( 1 ); /* prettier-ignore */ let b = 1;\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tfn(1);\n\t\t/* prettier-ignore */ let b = 1;\n}\n",
    );
}

#[test]
fn a_statement_before_the_last_of_a_case() {
    assert_formats(
        "switch (a) {\n\tcase 1:\n\t\tfn( 1 ) /* c */; // prettier-ignore\n\t\tfn( 2 )\n\t\t; // prettier-ignore\n\t\tfn( 3 );\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tfn( 1 ) /* c */; // prettier-ignore\n\t\tfn( 2 ); // prettier-ignore\n\t\tfn(3);\n}\n",
    );
}
