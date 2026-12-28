//! A blank line the author wrote between two comments of a `case` stays where the last `;` of
//! the body, which is not printed, stands past the second comment. The forms whose first
//! comment trails the label are the
//! `statements/switch/case_empty_statement_between_comment_prettier_divergence` fixture. Behind
//! a statement prettier reaches the same form on its second pass, so the fixture leaves these
//! out. A blank line above a `;` that is not printed goes with the `;`.

/// Each pair is (authoring, the single-pass fixed point).
const CASES: &[(&str, &str)] = &[
    (
        "switch (a) {\n\tcase 1:\n\t\tf(); // x\n\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(); // x\n\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf(); /* x */\n\n\t\t/* y */\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(); /* x */\n\n\t/* y */\n\tcase 2:\n}\n",
    ),
    // with no blank line in the source, none appears
    (
        "switch (a) {\n\tcase 1:\n\t\tf(); // x\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(); // x\n\t// y\n\tcase 2:\n}\n",
    ),
    // a blank above a `;` that is not printed goes with it
    (
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t\t;\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf()\n\n\t\t;\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1: ;\n\n\t\t;\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1: {}\n\n\t\t;\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1: {\n\t}\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf();\n\t\t;\n\n\t\t;;\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t\t;// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\t// y\n\tcase 2:\n}\n",
    ),
    // one below the last of them stays, and a `;` in a comment is none of them
    (
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t\t;\n\t\t;\n\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf(); /* ; */\n\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(); /* ; */\n\n\t// y\n\tcase 2:\n}\n",
    ),
    (
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t\t/* ; */\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf();\n\n\t/* ; */\n\t// y\n\tcase 2:\n}\n",
    ),
    // nor is a blank line inside a comment
    (
        "switch (a) {\n\tcase 1:\n\t\tf(); /* x\n\nz */\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tf(); /* x\n\nz */\n\t// y\n\tcase 2:\n}\n",
    ),
    // a `;` that ends the statement itself stands past the comment
    (
        "switch (a) {\n\tcase 1:\n\t\tbreak\n\n\t\t// y\n\t\t;\n\tcase 2:\n}\n",
        "switch (a) {\n\tcase 1:\n\t\tbreak;\n\n\t// y\n\tcase 2:\n}\n",
    ),
];

#[test]
fn a_blank_ahead_of_a_comment_of_a_case_survives_its_dropped_semicolons() {
    for (authored, fixed_point) in CASES {
        let once = tsv_ts::format(authored).expect("the case parses");
        assert_eq!(once, *fixed_point, "{authored:?}");
        let twice = tsv_ts::format(&once).expect("the output reparses");
        assert_eq!(twice, once, "{authored:?} must settle in one pass");
    }
}
