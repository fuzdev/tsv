//! A function argument under an angle-bracket assertion with an ARROW inside —
//! `fn(<T>((e) => {…}))` — hugs the call as the `as` / `satisfies` spellings do: prettier's
//! `couldExpandArg` looks through `<T>`, and the member chain's single-argument classifier
//! takes the cast-wrapped arm ahead of its own cast recursion, which would read the arrow's
//! body kind. A `.svelte` fixture cannot carry this spelling — acorn-typescript, Svelte's
//! parser, reads `<T>((e) => …)` as a generic arrow — so the `.ts` outputs are pinned here,
//! each prettier's fixed point.

fn format(source: &str) -> String {
    tsv_ts::format(source).expect("formats")
}

/// Each pair is (authoring, the single-pass fixed point).
const CASES: &[(&str, &str)] = &[
    (
        "fn(<T>((e) => {\n\ta(e);\n}));\n",
        "fn(<T>((e) => {\n\ta(e);\n}));\n",
    ),
    (
        "fn(a, <T>((e) => {\n\ta(e);\n}));\n",
        "fn(a, <T>((e) => {\n\ta(e);\n}));\n",
    ),
    (
        "new Fn(<T>((e) => {\n\ta(e);\n}));\n",
        "new Fn(<T>((e) => {\n\ta(e);\n}));\n",
    ),
    (
        "a.b(a, <T>((e) => {\n\ta(e);\n}));\n",
        "a.b(a, <T>((e) => {\n\ta(e);\n}));\n",
    ),
    (
        "a.b(<T>((a) => fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc)));\n",
        "a.b(<T>(\n\t((a) => fn1(a, bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccccccccccccccccc))\n));\n",
    ),
    (
        "a.b(<T>((a) => (a ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : cccccccccccccccccccccccccccccccccccc)));\n",
        "a.b(<T>(\n\t((a) => (a ? bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb : cccccccccccccccccccccccccccccccccccc))\n));\n",
    ),
];

#[test]
fn angle_assertion_arrow_arguments_reach_the_fixed_point_in_one_pass() {
    for (authored, fixed_point) in CASES {
        let once = format(authored);
        assert_eq!(
            once, *fixed_point,
            "one pass must reach the fixed point for {authored:?}"
        );
        assert_eq!(format(&once), once, "not idempotent for {authored:?}");
    }
}
