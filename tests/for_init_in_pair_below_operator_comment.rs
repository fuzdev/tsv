//! An `in` that is the value of an assignment in a `for` header's init keeps its pair below a
//! `//` that trails the assignment's target or its operator (`for (x // c⏎= (a in b), d; ;)`).
//! Bare, the header reads the `in` as its own separator and the output does not parse.
//!
//! Not a fixture: prettier moves the comment behind the `=`. The rest of the family is one,
//! `statements/for/init_in_operator_assignment_value`.

/// (authored, the single-pass fixed point) pairs.
const CASES: &[(&str, &str)] = &[
    (
        "for (x // c\n= (a in b), d; ;) {}\n",
        "for (\n\tx // c\n\t\t= (a in b),\n\t\td;\n\t;\n) {}\n",
    ),
    (
        "for (x // c\n=\n// prettier-ignore\n(a  in  b), d; ;) {}\n",
        "for (\n\tx // c\n\t\t=\n\t\t// prettier-ignore\n\t\t(a  in  b),\n\t\td;\n\t;\n) {}\n",
    ),
    (
        "for (x = // c\n(a in b), d; ;) {}\n",
        "for (\n\tx = // c\n\t\t(a in b),\n\t\td;\n\t;\n) {}\n",
    ),
    (
        "for (x = y = // c\n(a in b), d; ;) {}\n",
        "for (\n\tx = y = // c\n\t\t(a in b),\n\t\td;\n\t;\n) {}\n",
    ),
];

#[test]
fn for_init_in_keeps_its_pair_below_an_operator_comment() {
    for (authored, fixed_point) in CASES {
        let once = tsv_ts::format(authored).expect("the case formats");
        assert_eq!(once, *fixed_point, "one pass for {authored:?}");
        let twice = tsv_ts::format(&once).expect("the output parses");
        assert_eq!(twice, *fixed_point, "a fixed point for {authored:?}");
    }
}
