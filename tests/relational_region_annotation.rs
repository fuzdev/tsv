//! A comment written directly inside a pair a comma-list region keeps, a bundler annotation
//! (`/* @__PURE__ */`) and a plain one alike, at every position such a pair can stand: it prints
//! once, and the output is a fixed point.

/// Positions a region can keep a pair at, `@` standing for the pair behind an open `<`.
const PAIR_POSITIONS: &[&str] = &[
    // Elements of a list.
    "fn(a < b, @);",
    "fn(a < b, @, e);",
    "fn(a < b, @, () => {\n\tg();\n});",
    "o.p(e).fn(a < b, @).z();",
    "fn?.(a < b, @);",
    "foo()(a < b, @, () => {});",
    "new C(a < b, @);",
    "import(a < b, @);",
    "class A extends B {\n\tconstructor() {\n\t\tsuper(a < b, @);\n\t}\n}",
    "x = [a < b, @];",
    "a < b, @;",
    "x = (a < b, @);",
    "x = (a < b, @, e);",
    "for (a < b, @; ; ) {}",
    "for (; a < b, @; ) {}",
    "for (; ; a < b, @) {}",
    "for (const y of (a < b, @)) {}",
    "if ((a < b, @)) {}",
    "while ((a < b, @)) {}",
    "do {} while ((a < b, @));",
    "switch ((a < b, @)) {\n\tcase (a < b, @):\n}",
    "const y = (a < b, @);",
    "export default (a < b, @);",
    "function f() {\n\treturn a < b, @;\n}",
    "function f() {\n\tthrow a < b, @;\n}",
    "function* f() {\n\tyield (a < b, @);\n}",
    // Values.
    "fn(a < b, { p: @ });",
    "fn(a < b, { p: @, q: 1 });",
    "fn(a < b, { [@]: 1 });",
    "fn(a < b, { ...@ });",
    "fn(a < b, ...@);",
    "x = [a < b, ...@];",
    "fn(a < b, `${@}`);",
    "fn(a < b, t`${@}`);",
    "fn(a < b, () => @);",
    "fn(a < b, () => () => @);",
    "fn(a < b, async (q) => @, e);",
    "fn(a < b, (q = @) => q);",
    "fn(a < b, ({ q = @ }) => q);",
    "fn(a < b, ([q = @]) => q);",
    "fn(a < b, (x = @));",
    "fn(a < b, (x += @));",
    "fn(a < b, (x = y = @));",
    // Behind a run of the position's own.
    "fn(a < b, (x = /* m\n */ @));",
    "fn(a < b, (x = /* c */\n@));",
    "fn(a < b, /* m\n */ @);",
    "fn(a < b, /* c */\n@);",
    "fn(a < b, { p: /* m\n */ @ });",
    "fn(a < b, () => /* c */\n@);",
    "fn(a < b, y ? /* c */\n@ : z);",
    // Operands.
    "fn(a < b, @ ? y : z);",
    "fn(a < b, y ? @ : z);",
    "fn(a < b, y ? z : @);",
    "fn(a < b, y ? z : w ? @ : v);",
    "fn(a < b, () => (@ ? y : z));",
    "fn(a < b, @ + 1);",
    "fn(a < b, 1 + @);",
    "fn(a < b, @ && y);",
    "fn(a < b, y && @);",
    "fn(a < b, y || @ || z);",
    "fn(a < b, y ?? @);",
    "fn(a < b, x && y === @);",
    "x = (a < b) < @;",
    "fn(a < b, !@);",
    "fn(a < b, -@);",
    "fn(a < b, typeof @);",
    "fn(a < b, void @);",
    "async () => fn(a < b, await @);",
    "function* f() {\n\tfn(a < b, yield @);\n}",
    "function* f() {\n\tfn(a < b, yield* @);\n}",
    "fn(a < b, <T>@);",
    "fn(a < b, @ as T);",
    "fn(a < b, @ satisfies T);",
    "fn(a < b, @!);",
    "fn(a < b, new @());",
    "fn(a < b, new (@.m)());",
    "fn(a < b, @.m);",
    "fn(a < b, @[0]);",
    "fn(a < b, @.m().n);",
    "fn(a < b, g[@]);",
    "fn(a < b, @());",
    "fn(a < b, @`t`);",
    "fn(a < b, g(@));",
    "fn(a < b, g(@, 1));",
    "fn(a < b, class extends @ {});",
    // Under a prefix operator, whose own shell stays beside the pair the `!` keeps.
    "fn(a < b, typeof ((@!).m));",
    "fn(a < b, -((@!)()));",
];

/// Positions a sequence whose first operand is the pair stands at, the region its own.
const SEQUENCE_POSITIONS: &[&str] = &[
    "@;",
    "x = @;",
    "x += @;",
    "const y = @;",
    "export default @;",
    "function f() {\n\treturn @;\n}",
    "function f() {\n\tthrow @;\n}",
    "function* f() {\n\tyield @;\n}",
    "function* f() {\n\tyield* @;\n}",
    "function* f() {\n\tx = yield @;\n}",
    "async () => await @;",
    "x = !@;",
    "x = typeof @;",
    "x = <T>@;",
    "x = @ as T;",
    "x = @ satisfies T;",
    "x = @!;",
    "x = @.m;",
    "x = @();",
    "x = new @();",
    "x = g[@];",
    "x = `${@}`;",
    "x = [@];",
    "x = [...@];",
    "x = { ...@ };",
    "x = { p: @ };",
    "x = { [@]: 1 };",
    "x = () => @;",
    "x = (q = @) => q;",
    "x = @ ? y : z;",
    "x = y ? @ : z;",
    "x = y ? z : @;",
    "x = @ + 1;",
    "x = 1 + @;",
    "x = @ && y;",
    "x = y && @;",
    "fn(@);",
    "fn(1, @);",
    "new C(@);",
    "import(@);",
    "for (@; ; ) {}",
    "for (; @; ) {}",
    "for (; ; @) {}",
    "for (const y of @) {}",
    "for (const y in @) {}",
    "if (@) {}",
    "while (@) {}",
    "do {} while (@);",
    "switch (@) {\n\tcase @:\n}",
    "class A extends @ {}",
    "class A {\n\tp = @;\n}",
    "enum E {\n\tA = @\n}",
];

/// The runs a comment stands in ahead of its call.
const RUNS: &[&str] = &[
    "/* @__PURE__ */ ",
    "/* @__PURE__ */\n",
    "/* k */ /* @__PURE__ */ ",
    "/* k */\n/* @__PURE__ */ ",
    "/* k */\n/* @__PURE__ */\n",
    "/* @__PURE__ */ /* k */ ",
    "/* @__PURE__ */\n/* k */\n",
    "/* k */ ",
    "/* k */\n",
];

/// Calls that open on a token no annotation binds to, or that a pair's operand opens on.
const TARGETS: &[&str] = &[
    "(f, g)() > c",
    "(() => 1)().m > c",
    "h(c > d) || e",
    "(f, g)() ? c > d : e",
    "(f, g)(c > d)",
    "(x) => c > d",
    CURRIED,
];

/// The curried chain an assignment's value lays out itself.
const CURRIED: &str = "(x) => (y) => c > d";

/// Every shape whose comment moves once more on the second pass: positions, the indices into
/// [`RUNS`], the tails, and the target if only one does. No kept pair plays a part but a
/// curried value's: elsewhere the comment settles in two passes outside a region as well.
const TWO_PASS: &[TwoPass] = &[
    // An annotation ahead of the call that opens a `new` callee, moved ahead of the callee's
    // pair.
    (
        &["fn(a < b, new (@.m)());"],
        &[0, 2, 5],
        &["", " /* t */"],
        Some("(f, g)(c > d)"),
    ),
    // The trailing comment, moved behind the statement's `;`.
    (
        &["function f() {\n\tthrow a < b, @;\n}"],
        &[0, 1, 2, 3, 4, 5, 6, 7, 8],
        &[" /* t */"],
        None,
    ),
    // A run whose first comment ends its line.
    (
        &["fn(a < b, new (@.m)());"],
        &[1, 3, 4, 6],
        &["", " /* t */"],
        None,
    ),
    (
        &["fn(a < b, () => (@ ? y : z));"],
        &[4, 6],
        &["", " /* t */"],
        None,
    ),
    // A run ahead of a curried value, whose chain takes it into its own pair.
    (
        &[
            "fn(a < b, (x = @));",
            "fn(a < b, (x += @));",
            "fn(a < b, (x = y = @));",
        ],
        &[1, 3, 8],
        &["", " /* t */"],
        Some(CURRIED),
    ),
    (
        &["fn(a < b, (x = /* c */\n@));"],
        &[0, 1, 2, 3, 5, 7, 8],
        &["", " /* t */"],
        Some(CURRIED),
    ),
    (
        &[
            "export default @;",
            "x = g[@];",
            "x = { [@]: 1 };",
            "x = (q = @) => q;",
            "x = y ? @ : z;",
            "x = y ? z : @;",
            "for (const y of @) {}",
            "for (const y in @) {}",
            "switch (@) {\n\tcase @:\n}",
            "class A extends @ {}",
            "enum E {\n\tA = @\n}",
        ],
        &[1, 3, 4, 6, 8],
        &["", " /* t */"],
        None,
    ),
    (
        &[
            "async () => await @;",
            "x = <T>@;",
            "x = new @();",
            "x = @ ? y : z;",
        ],
        &[1, 3, 4, 6],
        &["", " /* t */"],
        None,
    ),
    (
        &["x = @ as T;", "x = @ satisfies T;", "x = () => @;"],
        &[1, 3, 4, 6, 8],
        &[" /* t */"],
        None,
    ),
    (
        &["x = [...@];", "x = { ...@ };"],
        &[1, 3, 8],
        &["", " /* t */"],
        None,
    ),
    // A run on the sequence's own line, moved ahead of its pair.
    (&["x = !@;", "x = typeof @;"], &[0, 2, 5], &[""], None),
    (
        &[
            "function* f() {\n\tyield @;\n}",
            "function* f() {\n\tyield* @;\n}",
            "function* f() {\n\tx = yield @;\n}",
            "async () => await @;",
        ],
        &[0, 2, 5, 7],
        &[" /* t */"],
        None,
    ),
];

/// A row of [`TWO_PASS`].
type TwoPass = (
    &'static [&'static str],
    &'static [usize],
    &'static [&'static str],
    Option<&'static str>,
);

/// One cell of the census: a source, and whether [`TWO_PASS`] lists it.
struct Cell {
    source: String,
    two_pass: bool,
}

/// The cells of `positions`, each holding a pair `pairs` builds from a run and a tail, beside
/// the target it leads.
fn cells<'c>(
    positions: &'c [&'c str],
    pairs: impl Fn(&str, &str) -> Vec<(String, &'static str)> + 'c,
) -> impl Iterator<Item = Cell> + 'c {
    positions.iter().flat_map(move |position| {
        let mut cells = Vec::new();
        for (index, run) in RUNS.iter().enumerate() {
            for tail in ["", " /* t */"] {
                cells.extend(pairs(run, tail).into_iter().map(|(pair, target)| Cell {
                    source: position.replace('@', &pair),
                    two_pass: TWO_PASS.iter().any(|(positions, runs, tails, only)| {
                        positions.contains(position)
                            && runs.contains(&index)
                            && tails.contains(&tail)
                            && only.is_none_or(|only| only == target)
                    }),
                }));
            }
        }
        cells
    })
}

#[test]
fn a_comment_in_a_kept_pair_prints_once_at_every_position() {
    let pairs = cells(PAIR_POSITIONS, |run, tail| {
        TARGETS
            .iter()
            .map(|&target| (format!("({run}{target}{tail})"), target))
            .collect()
    });
    let heads = cells(SEQUENCE_POSITIONS, |run, tail| {
        vec![(format!("(({run}(f, g)() < b), c > d{tail})"), "(f, g)()")]
    });
    let (mut miscounted, mut moved, mut settled) = (Vec::new(), Vec::new(), Vec::new());
    for Cell { source, two_pass } in pairs.chain(heads) {
        let first = tsv_ts::format(&source).unwrap_or_else(|error| panic!("{source:?}: {error:?}"));
        let comments = |text: &str| {
            [
                text.matches("@__PURE__").count(),
                text.matches("/* k */").count(),
                text.matches("/* c */").count(),
                text.matches("/* m").count(),
                text.matches("/* t */").count(),
            ]
        };
        if comments(&first) != comments(&source) {
            miscounted.push(format!("{source:?} -> {first:?}"));
        }
        let fixed = tsv_ts::format(&first).as_deref() == Ok(first.as_str());
        if !fixed && !two_pass {
            moved.push(format!("{source:?} -> {first:?}"));
        } else if fixed && two_pass {
            settled.push(source);
        }
    }
    assert!(
        miscounted.is_empty(),
        "a comment dropped or repeated:\n{}",
        miscounted.join("\n")
    );
    assert!(moved.is_empty(), "no fixed point:\n{}", moved.join("\n"));
    assert!(
        settled.is_empty(),
        "a fixed point `TWO_PASS` still lists:\n{}",
        settled.join("\n")
    );
}

#[test]
fn a_comment_in_a_kept_pair_of_a_bind_prints_once() {
    // A `bind:` value of two functions is a list its host prints without a sequence's pair.
    for target in [
        "(v) => set(v > c)",
        CURRIED,
        "(f, g)() > c",
        "h(c > d) || e",
    ] {
        for run in RUNS {
            let source = format!("<input bind:value={{() => a < b, ({run}{target})}} />\n");
            let output = tsv_svelte::format(&source).unwrap();
            for comment in ["/* @__PURE__ */", "/* k */"] {
                assert_eq!(
                    output.matches(comment).count(),
                    source.matches(comment).count(),
                    "{source} -> {output}"
                );
            }
            assert_eq!(tsv_svelte::format(&output).unwrap(), output, "{source}");
        }
    }
}
