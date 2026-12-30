//! The authored pair a comma list keeps around an element holding a `<` / `<<`, and around
//! every node holding one inside it, when a later element holds a binary the parser flagged
//! as able to close the type-argument region the `<` opens, and the pair it keeps around every
//! node holding that closer (`Printer::mark_relational_sibling_authored_pairs`,
//! `docs/conformance_prettier_ts.md` §Relational chain type-argument parens, "An authored pair
//! around an earlier comma sibling" and "An authored pair around the closer").
//!
//! The carrier sweep, the width boundary and the comment placements around the kept pair are
//! fixture claims
//! (`expressions/binary/relational_{sibling,region_closer}_authored_pair*_prettier_divergence`).
//! What is pinned here is what a fixture would carry only as a pile of near-identical cells:
//! the owner walk's boundaries one shape per rule, each comment placement at each kind of
//! list, a frozen element, the plain-JS reading, and the realistic lines the rule exists for;
//! and the chains a fixture must not hold, since `paren:audit` would splice a second pair into
//! prettier's bare spelling and find it kept (`docs/audits.md`). Every case is a fixed point
//! whose reparse keeps the program the source wrote, save the flattened chains, which are the
//! author's value in another tree.

use serde_json::Value;

/// The span-free wire of `source`, so a reparse must keep the same program.
fn tree(source: &str) -> Value {
    fn strip(node: &mut Value) {
        match node {
            Value::Object(map) => {
                for key in ["start", "end", "loc", "name_loc"] {
                    map.remove(key);
                }
                // A number's `raw` is its spelling (`1`, `1.`).
                if map.get("value").is_some_and(Value::is_number) {
                    map.remove("raw");
                }
                map.values_mut().for_each(strip);
            }
            Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let program = tsv_ts::__private::parse(source).expect("the case parses");
    let mut value =
        tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(&program, source));
    strip(&mut value);
    value
}

/// `source` formatted, asserted a fixed point whose reparse is the program `source` wrote.
#[track_caller]
fn stable(source: &str) -> String {
    let output = tsv_ts::format(source).expect("the case formats");
    assert_eq!(
        tsv_ts::format(&output).expect("the output formats"),
        output,
        "not a fixed point: {source}"
    );
    assert_eq!(tree(source), tree(&output), "the program changed: {source}");
    output.trim_end().to_owned()
}

#[test]
fn every_comma_list_owner_keeps_the_pair() {
    for source in [
        // The call family: plain, `new`, optional, a method, a chain head, a decorator.
        "fn((a < b), c > (d, e));",
        "new Cls((a < b), c > (d, e));",
        "fn?.((a < b), c > (d, e));",
        "obj.fn((a < b), c > (d, e));",
        "obj.fn((a < b), c > (d, e)).then(x);",
        "@dec((a < b), c > (d, e))\nclass A {}",
        // `import()`'s two arguments are a list too: the source holds the pair, the options
        // the closer.
        "import((a < b), c > (d, e));",
        // An array element, a sequence statement, a `for` header's clause, and a sequence in
        // a template substitution.
        "const a1 = [(a < b), c > (d, e)];",
        "((a < b), c > (d, e));",
        "for ((a < b), c > (d, e); ;) {}",
        "const a2 = `${((a < b), c > (d, e))}`;",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn the_pair_and_its_closer_stand_anywhere_in_the_list() {
    for source in [
        // An element ahead of the pair, between it and the closer, behind the closer.
        "fn(x, (a < b), c > (d, e));",
        "fn((a < b), y, c > (d, e));",
        "fn((a < b), c > (d, e), y);",
        // Two paired elements ahead of one closer each keep their own.
        "fn((a < b), (c < d), e > (f, g));",
        // A `<<` opens a region a `>>` closes, and a `<` chain's two regions one `>>`.
        "fn((a << b), c >> (d, e));",
        "fn((a < b < c), d >> (e, f));",
        // The closer deeper in its element: an arrow's concise body, an array, an object.
        "fn((a < b), (c) => c > (d - e) * 2);",
        "fn((a < b), [c > (d, e)]);",
        "fn((a < b), { p: c > (d, e) });",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn a_pair_is_kept_and_only_ahead_of_a_flagged_closer() {
    for (source, expected) in [
        // A doubled pair prints once; a redundant pair inside the closer still strips.
        ("fn(((a < b)), c > d);", "fn((a < b), c > d);"),
        ("fn((a < b), c > (d));", "fn((a < b), c > d);"),
        // No later closer: `c`, an arrow, `>=`, and a closer only AHEAD of the comparison.
        ("fn((a < b), c);", "fn(a < b, c);"),
        ("fn((a < b), () => c);", "fn(a < b, () => c);"),
        ("fn((a < b), c >= d);", "fn(a < b, c >= d);"),
        ("fn(c > (d, e), (a < b));", "fn(c > (d, e), a < b);"),
        // No region opened: `<=`, arithmetic, a `<` a nested call's `)` already closes.
        ("fn((a <= b), c > (d, e));", "fn(a <= b, c > (d, e));"),
        ("fn((a + b), c > (d, e));", "fn(a + b, c > (d, e));"),
        ("fn((g(a < b)), c > (d, e));", "fn(g(a < b), c > (d, e));"),
        // A `>>` closes two regions, so one `<` leaves it open.
        ("fn((a < b), c >> (d, e));", "fn(a < b, c >> (d, e));"),
        // The LAST element is never paired: a trailing comma prints away, so the index
        // decides, not the byte behind the element.
        ("fn((a < b),);", "fn(a < b);"),
        ("fn((a < b), c > (d, e),);", "fn((a < b), c > (d, e));"),
        // With no arrow function's body ahead of the closer nothing is synthesized, and a
        // generic call written as one stays one.
        ("fn(a < b + 1, c > (d, e));", "fn(a < b + 1, c > (d, e));"),
        ("fn(a<b, c>(d, e));", "fn(a<b, c>(d, e));"),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn an_element_that_prints_its_own_pair_takes_no_second() {
    for (source, expected) in [
        // An assignment's clarity pair and a sequence's own pair already end the element.
        ("fn((a = b), c > (d, e));", "fn((a = b), c > (d, e));"),
        ("fn(((a, b)), c > (d, e));", "fn((a, b), c > (d, e));"),
        // A sequence holding the comparison anywhere in the region keeps its one pair.
        ("fn((a < b, c), d > (e, f));", "fn((a < b, c), d > (e, f));"),
        (
            "fn(x = (a < b, c), d > (e, f));",
            "fn(x = (a < b, c), d > (e, f));",
        ),
        (
            "fn(y + (a < b, c), d > (e, f));",
            "fn(y + (a < b, c), d > (e, f));",
        ),
        (
            "fn(y ? (a < b, c) : z, d > (e, f));",
            "fn(y ? (a < b, c) : z, d > (e, f));",
        ),
        // A `for` header's `[~In]` pair around the element is the kept pair, printed once.
        (
            "for (a, (x < y || p in q), c > (d, e); ;) {}",
            "for (a, (x < y || (p in q)), c > (d, e); ;) {}",
        ),
        (
            "for (import((x < y || p in q), c > (d, e)); ;) {}",
            "for (import((x < y || (p in q)), c > (d, e)); ;) {}",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_body_ends_the_walk_for_a_closer() {
    for (source, expected) in [
        // A statement or member inside a body is not an expression child of the element.
        (
            "fn((a < b), () => { return c > (d, e); });",
            "fn(a < b, () => {\n\treturn c > (d, e);\n});",
        ),
        (
            "fn((a < b), function () { return c > (d, e); });",
            "fn(a < b, function () {\n\treturn c > (d, e);\n});",
        ),
        (
            "fn((a < b), class { p = c > (d, e); });",
            "fn(\n\ta < b,\n\tclass {\n\t\tp = c > (d, e);\n\t}\n);",
        ),
        (
            "fn((a < b), { m() { return c > (d, e); } });",
            "fn(a < b, {\n\tm() {\n\t\treturn c > (d, e);\n\t}\n});",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

/// The type grammar reads an arrow function's block body as a type literal, and no region rule
/// reaches the statements in it, so the comparison ahead of it takes a pair.
#[test]
fn a_comparison_ahead_of_an_arrow_body_takes_a_pair() {
    for (body, printed) in [
        // A pair the printer adds, one it strips, a `;` it drops and one it breaks the line at.
        ("return x, y;", "return (x, y);"),
        ("throw x, y;", "throw (x, y);"),
        ("return x = y;", "return (x = y);"),
        ("return c => d;", "return (c) => d;"),
        ("((c) => d);", "(c) => d;"),
        ("async c => d;", "async (c) => d;"),
        ("g ? ((c): T => d) : h;", "g ? (c): T => d : h;"),
        ("((x));", "x;"),
        ("if (h) return x, y;", "if (h) return (x, y);"),
        // A body the type grammar reads no line of takes the same pair.
        ("const u = x;", "const u = x;"),
    ] {
        for (open, paired) in [
            ("a < b", "(a < b)"),
            ("a << 1", "(a << 1)"),
            ("k || a < b", "k || (a < b)"),
            ("k = a < b", "k = (a < b)"),
            ("a < b, c < d", "(a < b),\n\t(c < d)"),
        ] {
            assert_eq!(
                stable(&format!("fn({open}, () => {{ {body} }}, e > (f, g));")),
                format!("fn(\n\t{paired},\n\t() => {{\n\t\t{printed}\n\t}},\n\te > (f, g)\n);"),
            );
        }
    }
    // An empty statement goes, so the tree is not the source's.
    let output = tsv_ts::format("fn(a < b, () => { ;x; }, e > (f, g));").expect("formats");
    assert_eq!(
        stable(&output),
        "fn(\n\t(a < b),\n\t() => {\n\t\tx;\n\t},\n\te > (f, g)\n);"
    );
    for (source, printed) in [
        // No list commits ahead of a name, and a call's arguments are no type.
        (
            "fn(a < b, () => { return x, y; }, e > h + 1);",
            "fn(\n\ta < b,\n\t() => {\n\t\treturn (x, y);\n\t},\n\te > h + 1\n);",
        ),
        (
            "fn(a < b, h(() => { return x, y; }), e > (f, g));",
            "fn(\n\ta < b,\n\th(() => {\n\t\treturn (x, y);\n\t}),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, function () { return x, y; }, e > (f, g));",
            "fn(\n\ta < b,\n\tfunction () {\n\t\treturn (x, y);\n\t},\n\te > (f, g)\n);",
        ),
    ] {
        assert_eq!(stable(source), printed, "{source}");
    }
}

/// The pair stands only ahead of a body the type grammar may read, with a `>` behind it that
/// may commit the list.
#[test]
fn the_pair_ahead_of_an_arrow_body_follows_what_commits_the_list() {
    let paired = |rest: &str| stable(&format!("fn(a < b, {rest});")).contains("(a < b)");
    for close in [
        "e > (f, g)",
        "e > `t`",
        "e > /r/",
        "e > (h + 1) * 2",
        "e > (f, g).h",
        "e > (5).d()",
        "e > // k\nh",
        "e > /* k */ h",
        // A name tsc reads as an operator there.
        "e > as",
        "e > (as)",
        "e > satisfies",
        "e > as.k",
        "e > as(f)",
        "e > as + 1",
        "k || e > (f, g)",
        "{ k: e > (f, g) }",
        // In a call's arguments, where tsc's recovery reads on past the call's `(`.
        "[h(e > (f, g))]",
        "{ k: h(e > (f, g)) }",
        "(k, h(e > (f, g)))",
        "new (h(e > (f, g)))()",
        "h[e > (f, g)]",
        "e > (h < i)",
        // A pair the region keeps.
        "e > (h << i)",
        "e > (f, g), i",
        // The last that commits, ahead of one that doesn't.
        "e > (f, g), k > h",
        // A pair the operand opens on: around an optional chain it ends, whatever follows, and
        // the author's around a number.
        "e > (h?.i).j",
        "e > (h?.i)()",
        "e > (h?.i)[0]",
        "e > (h?.i)!.j",
        "e > (h?.i)!?.j",
        "e > (h?.i!).j",
        "e > (h?.i)<T>()",
        "e > (h?.i)!`t`",
        "e > (h?.i).j + 1",
        "e > (1)!.d",
        "e > (1).d",
        "e > (1)!()",
        // And around an instantiation ahead of a second type-argument list.
        "e > (h<T>)<U>",
        "e > (h<T>)<U>()",
        "e > (h<T>)<U>`t`",
        // A comment out of a pair that strips, and one that holds the pair open.
        "e > (/* k */ h).j",
        "e > (h // k\n)++",
        "e > (h /* k\n */)++",
        // A decorator prints on a line of its own.
        "e > @d class {}",
        "e > (@d class {}).i",
        // Behind a callee tsc's recovery reads as a parameter list.
        "(k, l)(e > (f, g))",
        "(k, l)!(m, e > (f, g))",
        "new (k, l)(e > (f, g))",
        "(k = l)(e > (f, g))",
        "(k ? l : m)([e > (f, g)])",
    ] {
        assert!(
            paired(&format!("() => {{ const d = 1; }}, {close}")),
            "{close}"
        );
    }
    for close in [
        "e > h",
        "e > h.k()",
        "e > 1",
        "e > 's'",
        "e > this",
        "e > (h)",
        "e > !h",
        "e > [h]",
        "e >= (f, g)",
        "h(e > (f, g))",
        "k | h.i(e > (f, g))",
        "new H(e > (f, g))",
        "h({ k: e > (f, g) })",
        // The pair stands behind a `+`, which closes no list.
        "k + (f, g), e > h",
        // An optional chain and numbers that print in no pair, and one that strips.
        "e > (h?.i)",
        "e > h?.i.j",
        "e > 1!",
        "e > 1!`t`",
        "e > (1)!`t`",
        "e > (1)()",
        "e > 1!.d",
        "e > 1..d",
        "e > 1!()",
        "e > 1!.d + 1",
        "e > (h /* k */).i",
        "e > 1()",
        "e > h<T> * 2",
        // A comment that spans lines past the first token, in no pair the operand opens on.
        "e > h(/* k\n */ i)",
        "e > h(// k\ni)",
        "e > h[/* k\n */ 0]",
        "e > class {}",
        "(k || l)(e > (f, g))",
        "(k, l).m(e > (f, g))",
        "(k, l)(h(e > (f, g)))",
    ] {
        assert!(
            !paired(&format!("() => {{ const d = 1; }}, {close}")),
            "{close}"
        );
    }
    for body in [
        "(p) => { const d = 1; }",
        "(p) => (q) => { const d = 1; }",
        "{ k: () => { const d = 1; } }",
        "[() => { const d = 1; }]",
        "h | (() => { const d = 1; })",
        "h[() => { const d = 1; }]",
        "(() => { const d = 1; }) as T",
        "`${() => { const d = 1; }}`",
        "m, () => { const d = 1; }, n",
        // A call's lone argument and a function expression, in an array.
        "[h(() => { const d = 1; })]",
        "[h.i(() => { const d = 1; })]",
        "[new H(() => { const d = 1; })]",
        "[h<T>(() => { const d = 1; })]",
        "[k, ...h(() => { const d = 1; })]",
        "[h(() => { const d = 1; })[0]]",
        "[h([() => { const d = 1; }])]",
        "[() => h(() => { const d = 1; })]",
        "[k, !h(() => { const d = 1; })]",
        "{ k: [h(() => { const d = 1; })] }",
        "[function () { const d = 1; }]",
        "[() => function () { const d = 1; }]",
        // An import type, and a callee tsc's recovery reads as a parameter list.
        "import(() => { const d = 1; })",
        "import(() => { const d = 1; }).i",
        "(k, l)(() => { const d = 1; })",
        "(k = l)([() => { const d = 1; }])",
        "new (k ? l : m)(() => { const d = 1; })",
    ] {
        assert!(paired(&format!("{body}, e > (f, g)")), "{body}");
    }
    for body in [
        "() => d",
        "h(() => { const d = 1; })",
        "new H(() => { const d = 1; })",
        "function () { const d = 1; }",
        "class { m() { const d = 1; } }",
        "{ m() { const d = 1; } }",
        // A parameter's default is read as an expression.
        "(p = () => { const d = 1; }) => q",
        // In an array, one of two arguments, and a call or a function that something else in the
        // element ends the type ahead of.
        "[h(k, () => { const d = 1; })]",
        "[h(() => { const d = 1; }, k)]",
        "[h(() => { const d = 1; }).i]",
        "[h(k(() => { const d = 1; }))]",
        "[k || h(() => { const d = 1; })]",
        "[new H(k, () => { const d = 1; })]",
        "[k = h(() => { const d = 1; })]",
        "[k ? h(() => { const d = 1; }) : l]",
        "[(k, h(() => { const d = 1; }))]",
        "[`${h(() => { const d = 1; })}`]",
        "[class extends h(() => { const d = 1; }) {}]",
        "[{ k: h(() => { const d = 1; }) }]",
        "[h(function () { const d = 1; })]",
        "[{ k: function () { const d = 1; } }]",
        "import(h(() => { const d = 1; }))",
        "import(function () { const d = 1; })",
        "(k, l)(m, () => { const d = 1; })",
        "(k || l)(() => { const d = 1; })",
        "(k, l).m(() => { const d = 1; })",
    ] {
        assert!(!paired(&format!("{body}, e > (f, g)")), "{body}");
    }
    // The operand an element ends on.
    for (open, printed) in [
        ("k ? h : a < b", "k ? h : (a < b)"),
        ("(p) => a < b", "(p) => (a < b)"),
        // A spread pairs any operand but an arrow function itself.
        ("...k || a < b", "...(k || a < b)"),
        ("...(p) => a < b", "...(p) => (a < b)"),
        ("yield a < b", "yield (a < b)"),
        ("/* k */ a < b /* m */", "(/* k */ a < b) /* m */"),
        // The author's own pair is the one that prints.
        ("(a < b)", "(a < b)"),
        // A left operand's list ends at the operator behind it.
        ("a < b == k", "a < b == k"),
    ] {
        let output = stable(&format!(
            "function* q() {{ fn({open}, () => {{ const d = 1; }}, e > (f, g)); }}"
        ));
        assert!(output.contains(&format!("\n\t\t{printed},\n")), "{output}");
    }
    // A body in the element that holds the closer, and one between two closers, the first of
    // which commits.
    assert!(paired("{ k: () => { const d = 1; }, m: e > (f, g) }"));
    assert!(!paired("c + d > (f, g), () => { const d = 1; }, e > h"));
    // Two bodies, and one in the comparison itself.
    assert_eq!(
        stable("fn(a < b, () => { const d = 1; }, k < h, () => { const d = 1; }, e > (f, g));"),
        "fn(\n\t(a < b),\n\t() => {\n\t\tconst d = 1;\n\t},\n\t(k < h),\n\t() => {\n\t\tconst d = 1;\n\t},\n\te > (f, g)\n);",
    );
    assert_eq!(
        stable("fn(a << { k: () => { return x, y; } }, e > (f, g));"),
        "fn(\n\t(a <<\n\t\t{\n\t\t\tk: () => {\n\t\t\t\treturn (x, y);\n\t\t\t}\n\t\t}),\n\te > (f, g)\n);",
    );
    // A body behind the last `>` is in no list, nor is a comparison behind the last body.
    assert_eq!(
        stable("fn(a < b, c + d > (f, g), () => { const d = 1; });"),
        "fn(a < b, c + d > (f, g), () => {\n\tconst d = 1;\n});",
    );
    assert_eq!(
        stable("fn(a < b, () => { const d = 1; }, k < h, c + d > (f, g));"),
        "fn(\n\t(a < b),\n\t() => {\n\t\tconst d = 1;\n\t},\n\tk < h,\n\tc + d > (f, g)\n);",
    );
}

/// The pairs a region keeps behind a `<<` are decided with the pair ahead of the body counted,
/// as the next pass reads it.
#[test]
fn the_pair_ahead_of_an_arrow_body_counts_behind_a_shift() {
    for (source, printed) in [
        (
            "fn(a << 1, b < c, (d), () => { g(c => d); }, h > `t`);",
            "fn(\n\t(a << 1),\n\t(b < c),\n\td,\n\t() => {\n\t\tg((c) => d);\n\t},\n\th > `t`\n);",
        ),
        (
            "fn(a << 1, (b).z < c, () => { const d = 1; }, h > `t`);",
            "fn(\n\t(a << 1),\n\t(b.z < c),\n\t() => {\n\t\tconst d = 1;\n\t},\n\th > `t`\n);",
        ),
    ] {
        assert_eq!(stable(source), printed, "{source}");
    }
}

#[test]
fn each_comment_placement_prints_once_at_each_list_kind() {
    // A block leading the comparison, a block behind it, a `//` behind it, and a `//`
    // glued to the pair's own `(` — at an argument, an array element and a sequence operand.
    for pair in [
        "(/* k */ a < b)",
        "(a < b /* k */)",
        "(a < b // k\n)",
        "( // k\na < b)",
    ] {
        for source in [
            format!("fn({pair}, c > (d, e));"),
            format!("[{pair}, c > (d, e)];"),
            format!("({pair}, c > (d, e));"),
        ] {
            let output = stable(&source);
            assert_eq!(output.matches('k').count(), 1, "{source}: {output}");
            assert!(
                output.contains("a < b") && output.contains("c > (d, e)"),
                "{output}"
            );
        }
    }
}

#[test]
fn a_frozen_element_prints_its_pair_once() {
    for (source, expected) in [
        (
            "fn(\n// prettier-ignore\n(a  <  b), c > (d, e));",
            "fn(\n\t// prettier-ignore\n\t(a  <  b),\n\tc > (d, e)\n);",
        ),
        (
            "import(\n// prettier-ignore\n(a  <  b), c > (d, e));",
            "import(\n\t// prettier-ignore\n\t(a  <  b),\n\tc > (d, e)\n);",
        ),
        // The frozen slice hands the header a bare `in`, and the kept pair is the one the
        // header's `[~In]` rule asks for.
        (
            "for (a,\n// prettier-ignore\n(x < y || p in q), c > (d, e); ;) {}",
            "for (\n\ta,\n\t\t// prettier-ignore\n\t\t(x < y || p in q),\n\t\tc > (d, e);\n\t;\n) {}",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

/// A comparison left open in frozen text has its pair around all of that text, ahead of a body
/// the printer still lays out.
#[test]
fn a_frozen_comparison_ahead_of_an_arrow_body_takes_its_pair_outside() {
    const F: &str = "// prettier-ignore\n";
    let call = |open: &str| {
        stable(&format!(
            "fn({open}, () => {{ return x, y; }}, e > (f, g));"
        ))
    };
    for (open, printed) in [
        (format!("\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("\n{F}h && a  <<  b"), "(h && a  <<  b)"),
        (format!("\n{F}a  <  b"), "(a  <  b)"),
        (format!("\n{F}k = a  <  b"), "(k = a  <  b)"),
        (format!("\n{F}() => a  <  b"), "(() => a  <  b)"),
        (format!("\n{F}k ? l : a  <  b"), "(k ? l : a  <  b)"),
        // Behind another element, and in a pair of the author's own.
        (format!("k,\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("k // c\n,\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("(\n{F}h && a  <  b)"), "(h && a  <  b)"),
        (format!("\n{F}(h && a  <  b)"), "(h && a  <  b)"),
        // The directive ahead of the `,`.
        (format!("k\n{F}, h && a  <  b"), "(h && a  <  b)"),
        // Frozen below the element: the pair is around the frozen text, not the comparison.
        (format!("k =\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("() =>\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("k ? l :\n{F}h && a  <  b"), "(h && a  <  b)"),
        (format!("...\n{F}() => a  <  b"), "(() => a  <  b)"),
        // Two freezes: the outer one's text is the one that prints as written.
        (
            format!("\n{F}k =\n{F}h && a  <  b"),
            "(k =\n// prettier-ignore\nh && a  <  b)",
        ),
        // A frozen operand under a logical chain, whose right operand no directive freezes.
        (format!("\n{F}h  &&  i &&\na < b"), "(h  &&  i &&\na < b)"),
        (format!("h &&\n{F}a  <  b"), "(a < b)"),
        // An arrow function an arrow function returns: the pair takes it out of the chain
        // layout, so the directive freezes it.
        (format!("() =>\n{F}()  =>  a  <  b"), "(()  =>  a  <  b)"),
        (
            format!("() /* c */ =>\n{F}()  =>  a  <  b"),
            "(()  =>  a  <  b)",
        ),
        (
            format!("k = ({{ i }}) =>\n{F}()  =>  a  <  b"),
            "(()  =>  a  <  b)",
        ),
        (
            format!("() =>\n{F}()  =>\n{F}a  <  b"),
            "(()  =>\n// prettier-ignore\na  <  b)",
        ),
        // With a pair of the author's own it stays in that layout.
        (format!("() =>\n{F}()  =>  (a  <  b)"), "(a < b)"),
    ] {
        let output = call(&open);
        assert!(output.contains(printed), "{open}\n{output}");
        assert!(output.contains("return (x, y);"), "{output}");
    }
    // A pair the author wrote in the frozen text ends the list by itself.
    for open in ["h  &&  (a < b)", "k  =  (a < b)", "()  =>  (h && a < b)"] {
        let output = call(&format!("\n{F}{open}"));
        assert!(
            output.contains(&format!("// prettier-ignore\n\t{open},\n")),
            "{output}"
        );
    }
    // None can stand around a spread.
    for spread in ["...h  &&  a < b", "...()  =>  a < b"] {
        let output = stable(&format!(
            "fn(\n{F}{spread}, () => {{ const u = x; }}, e > (f, g));"
        ));
        assert!(
            output.contains(&format!("// prettier-ignore\n\t{spread},\n")),
            "{output}"
        );
    }
    // Every other list.
    for (source, printed) in [
        (
            format!("q = [\n{F}h && a  <  b, () => {{ return x, y; }}, e > (f, g)];"),
            "(h && a  <  b),",
        ),
        (
            format!("new Fn(\n{F}h && a  <  b, () => {{ return x, y; }}, e > (f, g));"),
            "(h && a  <  b),",
        ),
        (
            format!("k,\n{F}h && a  <  b, () => {{ return x, y; }}, e > (f, g);"),
            "(h && a  <  b),",
        ),
        (
            format!("for (k,\n{F}h && a  <  b, () => {{ return x, y; }}, e > (f, g); ;) {{}}"),
            "(h && a  <  b),",
        ),
    ] {
        let output = stable(&source);
        assert!(output.contains(printed), "{source}\n{output}");
    }
}

/// A `>` in frozen text is read as the author wrote it too, so a pair or a line break the
/// printer would drop commits the list.
#[test]
fn a_frozen_close_behind_an_arrow_body_commits_as_written() {
    let paired = |close: &str| {
        let output = stable(&format!("fn(a < b, () => {{ return x, y; }}, {close});"));
        output.contains("(a < b)")
    };
    const F: &str = "// prettier-ignore\n";
    for close in [
        "e > (h)",
        "e > ((h))",
        "e >\nh",
        "e > // k\nh",
        "(e) > (h)",
        "((e)) > (h)",
        "e > `t`",
        "e > /r/",
        "e > /* k */ h",
        "e > @d class {}",
        "e > as",
        "e > satisfies.k",
        "k && e > (h)",
        "{ k: e > (h) }",
        "[e > (h)]",
        "() => e > (h)",
        "k = e > (h)",
    ] {
        assert!(paired(&format!("\n{F}{close}")), "{close}");
    }
    for close in ["e > h", "e  >  h.k", "e > 1", "(e > h)", "e >= (h)"] {
        assert!(!paired(&format!("\n{F}{close}")), "{close}");
    }
    // Frozen below the element.
    for close in [
        format!("k =\n{F}e > (h)"),
        format!("() =>\n{F}e > (h)"),
        format!("[\n{F}e > (h)]"),
        format!("[k,\n{F}e > (h)]"),
        format!("{{ k:\n{F}e > (h) }}"),
        format!("{{\n{F}k: e > (h) }}"),
        format!("(e > (h))\n{F}.k"),
        // At the base of a chain, and as a callee, frozen or not.
        format!("(\n{F}e > (h))(k).l"),
        format!("(\n{F}e > (h))(k)(l)"),
        format!("(\n{F}e > (h))(k)!"),
        format!("(\n{F}e > (h))(k)"),
        // An arrow function an arrow function returns, in the chain layout or not.
        format!("() =>\n{F}() => e > (h)"),
        format!("() /* c */ =>\n{F}() => e > (h)"),
        // A value the printer lays out, for the comment behind its key.
        format!("{{ k\n/* c */\n:\n{F}e > /* k */ h }}"),
        // A member frozen behind a `>` that is not: the pair it opens on prints.
        "e > (h)\n/* prettier-ignore */\n.k".to_string(),
        "e > ((h))\n/* prettier-ignore */\n?.k".to_string(),
        "e > (h)\n/* prettier-ignore */\n[k].l".to_string(),
        format!("\n{F}e > (h) && k"),
        format!("k =\n{F}(e > (h))"),
        // The directive ahead of the `,`.
        format!("k\n{F}, e > (h)"),
        format!("[k\n{F}, e > (h)]"),
    ] {
        assert!(paired(&close), "{close}");
    }
    // Where no directive freezes, the pair around the name strips and nothing commits.
    for close in [
        format!("k &&\n{F}e > (h)"),
        "e > h\n/* prettier-ignore */\n.k".to_string(),
        format!("{{ i: e > (h),\n{F}k: l }}"),
        format!("e > (h),\n{F}k"),
        format!("class extends (\n{F}e > (h)) {{}}"),
    ] {
        assert!(!paired(&close), "{close}");
    }
}

#[test]
fn a_nested_script_takes_its_own_languages_pair() {
    // Svelte reads no body of a `<script>` nested in the markup, so its own `lang` says what it
    // is written in, whichever language the component is.
    for component in ["<script lang=\"ts\"></script>\n\n", ""] {
        for (tag, printed) in [
            ("<script>", "fn(a < b, c > (d, e));"),
            ("<script lang=\"js\">", "fn(a < b, c > (d, e));"),
            ("<script lang=\"ts\">", "fn((a < b), c > (d, e));"),
        ] {
            let document = |line: &str| {
                format!("{component}<div>\n\t{tag}\n\t\t{line}\n\t</script>\n</div>\n")
            };
            let output = tsv_svelte::format(&document("fn((a < b), c > (d, e));"))
                .expect("the component formats");
            assert_eq!(output, document(printed));
        }
    }
}

#[test]
fn a_plain_script_takes_no_pair() {
    // With `lang="ts"` the bare spelling is a generic call, so the author's pair stays, and one
    // is added ahead of an arrow function's block body. A component with no `lang="ts"` is
    // JS, where the bare spelling is the same two comparisons.
    for (line, in_typescript, in_js) in [
        (
            "fn((a < b), c > (d, e));",
            "fn((a < b), c > (d, e));",
            "fn(a < b, c > (d, e));",
        ),
        (
            "fn(\n\t\ta < b,\n\t\t() => {\n\t\t\treturn x, y;\n\t\t},\n\t\te > (f, g)\n\t);",
            "fn(\n\t\t(a < b),\n\t\t() => {\n\t\t\treturn (x, y);\n\t\t},\n\t\te > (f, g)\n\t);",
            "fn(\n\t\ta < b,\n\t\t() => {\n\t\t\treturn (x, y);\n\t\t},\n\t\te > (f, g)\n\t);",
        ),
        (
            "fn(a < b, c > 1..d);",
            "fn(a < b, c > 1..d);",
            "fn(a < b, c > (1).d);",
        ),
    ] {
        for (tag, printed) in [("<script lang=\"ts\">", in_typescript), ("<script>", in_js)] {
            let output = tsv_svelte::format(&format!("{tag}\n\t{line}\n</script>\n"))
                .expect("the component formats");
            assert_eq!(output, format!("{tag}\n\t{printed}\n</script>\n"));
        }
    }
}

#[test]
fn a_paired_comparison_keeps_a_bare_arrow_parameter_bare() {
    // The kept pair ahead of the arrow is what keeps the line two arguments; the arrow stands
    // in the region the comparison opens, so its lone parameter prints as written
    // (`tests/relational_region_pairs.rs`), and with the pair either spelling is the same
    // program.
    for source in [
        "check((lo < hi), x => x > (lo + hi) / 2);",
        "check((lo < hi), (x) => x > (lo + hi) / 2);",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn a_pair_around_the_comparison_an_element_ends_on_stays() {
    // One level in: the comparison is the last thing the element prints, so with the pair gone
    // its right operand would run on to the comma. The shift's stripped form is one prettier
    // cannot reparse, so it is pinned here rather than in the tail fixture.
    for (source, expected) in [
        (
            "fn((x) => a && (x << d), (e) => e > (f, g));",
            "fn(\n\t(x) => a && (x << d),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn(a ? b : (c << d), e >> (f, g));",
            "fn(a ? b : (c << d), e >> (f, g));",
        ),
        (
            "fn(a < b, (x) => (x < max), (e) => e > (f, g));",
            "fn(\n\ta < b,\n\t(x) => (x < max),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn(a < b, x = (c < d), e > (f, g));",
            "fn(a < b, x = (c < d), e > (f, g));",
        ),
        (
            "fn(a < b, (x) => x = (c < d), e > (f, g));",
            "fn(a < b, (x) => x = (c < d), e > (f, g));",
        ),
        (
            "fn(a < b, x = y = (c < d), e > (f, g));",
            "fn(a < b, x = y = (c < d), e > (f, g));",
        ),
        (
            "fn(a < b, x = y = z = (c < d), e > (f, g));",
            "fn(a < b, x = y = z = (c < d), e > (f, g));",
        ),
        (
            "for (let i = fn(x = (b < c), e > (f, g)); ; ) {}",
            "for (let i = fn(x = (b < c), e > (f, g)); ;) {}",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn every_authored_pair_around_a_comparison_stays_and_no_other() {
    // Inside the region a pair around a node holding a `<` / `<<` or a possible closer prints
    // as the author wrote it, wherever the node stands in the element: on its tail, left of
    // another operator, a conditional's test, inside an element whose own pair is kept. A pair
    // around a node that holds none follows the ordinary rules.
    for (source, expected) in [
        // A sole argument's own list parens are not an authored pair around its chain.
        (
            "fn(a < b, new G(c => d => e), e > (f, g));",
            "fn(a < b, new G(c => d => e), e > (f, g));",
        ),
        (
            "fn((x) => ((c < d) || e), (e) => e > (f, g));",
            "fn(\n\t(x) => ((c < d) || e),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn(((x) => (x < max)), (e) => e > (f, g));",
            "fn(\n\t((x) => (x < max)),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn((x) => (x < (y)), (e) => e > (f, g));",
            "fn(\n\t(x) => (x < y),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn((x) => (a ? b : c < d), (e) => e > (f, g));",
            "fn(\n\t(x) => (a ? b : c < d),\n\t(e) => e > (f, g)\n);",
        ),
        // The left operand of another comparison or shift, where tsc's type grammar reads a
        // nested list or closes `>>` as two `>`s.
        (
            "fn(y = (c < d) < e, e >> (f, g));",
            "fn(y = (c < d) < e, e >> (f, g));",
        ),
        (
            "fn((c < d) < e, e >> (f, g));",
            "fn((c < d) < e, e >> (f, g));",
        ),
        ("(c < d) < e, e >> (f, g);", "((c < d) < e, e >> (f, g));"),
        (
            "x = [(c < d) < e, e >> (f, g)];",
            "x = [(c < d) < e, e >> (f, g)];",
        ),
        (
            "fn(y = (c << d) > e, e > (f, g));",
            "fn(y = (c << d) > e, e > (f, g));",
        ),
        (
            "fn(a < b, x => (c < d) || (e < f), e >> (f, g));",
            "fn(a < b, x => (c < d) || (e < f), e >> (f, g));",
        ),
        // A shift on the tail below the comparison, and an assignment inside an assignment.
        (
            "fn(x => c < (d << e), f >> (g, h));",
            "fn(x => c < (d << e), f >> (g, h));",
        ),
        (
            "fn(y = (z = (c < d)), f > (g, h));",
            "fn(y = (z = (c < d)), f > (g, h));",
        ),
        // A conditional's test.
        (
            "fn((c < d) ? e : f, (e) => e > (f, g));",
            "fn((c < d) ? e : f, (e) => e > (f, g));",
        ),
        (
            "fn(a < b, (c < d) ? e : f, g > (h, i));",
            "fn(a < b, (c < d) ? e : f, g > (h, i));",
        ),
        // An arrow that is another arrow's body, which a curried chain would print bare.
        (
            "fn(() => (c => c < d), (e).f > (g, h));",
            "fn(() => (c => c < d), (e).f > (g, h));",
        ),
        (
            "fn(() => ((x) => x < y), e > (f, g));",
            "fn(() => ((x) => x < y), e > (f, g));",
        ),
        (
            "fn(async () => ((x) => x < y), e > (f, g));",
            "fn(async () => ((x) => x < y), e > (f, g));",
        ),
        (
            "fn(() => () => (c => c < d), (e).f > (g, h));",
            "fn(() => () => (c => c < d), (e).f > (g, h));",
        ),
        (
            "fn(x = () => (c => c < d), (e).f > (g, h));",
            "fn(x = () => (c => c < d), (e).f > (g, h));",
        ),
        (
            "useEffect(() => (cleanup => cleanup < limit), deps > (min, max));",
            "useEffect(() => (cleanup => cleanup < limit), deps > (min, max));",
        ),
        // The pair around a curried chain, or around its next head, where the head holds the
        // closer: printed bare, a head's `=>` follows another inside the region.
        (
            "fn(a < b, () => (c => c > (f, g)));",
            "fn(a < b, () => (c => c > (f, g)));",
        ),
        (
            "fn(a < b, () => () => (c => c > (f, g)));",
            "fn(a < b, () => () => (c => c > (f, g)));",
        ),
        (
            "fn(a < b, (() => c => c > (f, g)));",
            "fn(a < b, (() => c => c > (f, g)));",
        ),
        (
            "fn(a < b, () => (c => (c > (f, g))));",
            "fn(a < b, () => (c => (c > (f, g))));",
        ),
        (
            "useMemo(lo < hi, () => (v => v > (lo + hi) / 2));",
            "useMemo(lo < hi, () => (v => v > (lo + hi) / 2));",
        ),
        // A typed or generic head inside the kept pair: the pair ends the chain, so the head
        // is no curried chain's to break open.
        (
            "fn(() => ((c): boolean => c < d), e > (f, g));",
            "fn(() => ((c): boolean => c < d), e > (f, g));",
        ),
        (
            "fn(() => (<T>(c: T) => c < d), e > (f, g));",
            "fn(() => (<T>(c: T) => c < d), e > (f, g));",
        ),
        (
            "fn(a < b, () => ((c): boolean => c > (f, g)));",
            "fn(a < b, () => ((c): boolean => c > (f, g)));",
        ),
        (
            "fn(() => ( // k\n c => c < d), e > (f, g));",
            "fn(\n\t() => // k\n\t\t(c => c < d),\n\te > (f, g)\n);",
        ),
        // A closer in an element ahead of the last one, and one in the `<` holder's own.
        (
            "fn(a < b, (c > (d, g)), e > f);",
            "fn(a < b, (c > (d, g)), e > f);",
        ),
        (
            "fn(a < b && (c > d), e > f);",
            "fn(a < b && (c > d), e > f);",
        ),
        // A shift or a `>=` the parser flags as no closer is an ordinary node.
        (
            "fn(a < b, (c >> d), (e > f));",
            "fn(a < b, c >> d, (e > f));",
        ),
        (
            "fn(a < b, (c >= d), (e > f));",
            "fn(a < b, c >= d, (e > f));",
        ),
        // An `await` operand and an `as` operand.
        (
            "async () => fn(a < b, await ((c << d) < e), f >> (g, h));",
            "async () => fn(a < b, await ((c << d) < e), f >> (g, h));",
        ),
        (
            "fn(a < b, ((c << d) < e) as T, f >> (g, h));",
            "fn(a < b, ((c << d) < e) as T, f >> (g, h));",
        ),
        (
            "fn(a < b, (typeof (c)) as T, e > (f, g));",
            "fn(a < b, typeof (c) as T, e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_kept_pair_leaves_the_other_curried_chains_alone() {
    // The curried-chain decline asks of each chain's own bodies, so a document that keeps a
    // pair elsewhere still prints its chains in the chain layout.
    let source = "fn((a < b), c > (d, e));\nexport const middleware = (storeApiParameterName) => (nextDispatchFunctionName) => (actionObjectParameter) => nextDispatchFunctionName(actionObjectParameter);\nconst add = (x) => (y) => x + y;\nconst f = (x: T): H => (y) => x + y;\nconst h = <T>(x: T) => (y) => x;";
    assert_eq!(
        stable(source),
        "fn((a < b), c > (d, e));\nexport const middleware =\n\t(storeApiParameterName) => (nextDispatchFunctionName) => (actionObjectParameter) =>\n\t\tnextDispatchFunctionName(actionObjectParameter);\nconst add = (x) => (y) => x + y;\nconst f =\n\t(x: T): H =>\n\t(y) =>\n\t\tx + y;\nconst h =\n\t<T>(x: T) =>\n\t(y) =>\n\t\tx;"
    );
}

#[test]
fn a_comment_in_a_kept_tail_pair_prints_once() {
    for (source, expected) in [
        (
            "fn(a && (/* k */ c < d), (e) => e > (f, g));",
            "fn(a && (/* k */ c < d), (e) => e > (f, g));",
        ),
        (
            "fn(a ? b : (c < d /* k */), (e) => e > (f, g));",
            "fn(a ? b : (c < d /* k */), (e) => e > (f, g));",
        ),
        (
            "fn(x = (b < c /* k */), e > (f, g));",
            "fn(x = (b < c /* k */), e > (f, g));",
        ),
        (
            "fn(x = /* k */ (b < c), e > (f, g));",
            "fn(x = /* k */ (b < c), e > (f, g));",
        ),
        (
            "fn((x) => /* k */ (x < max), (e) => e > (f, g));",
            "fn(\n\t(x) => /* k */ (x < max),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn((x) => (x < max // k\n), (e) => e > (f, g));",
            "fn(\n\t(x) => (\n\t\tx < max // k\n\t),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn(a && (c < d // k\n), (e) => e > (f, g));",
            "fn(\n\ta &&\n\t\t(\n\t\t\tc < d // k\n\t\t),\n\t(e) => e > (f, g)\n);",
        ),
        (
            "fn(x = (b < c // k\n), e > (f, g));",
            "fn(\n\tx = (\n\t\tb < c // k\n\t),\n\te > (f, g)\n);",
        ),
        (
            "fn(x = // k\n(b < c), e > (f, g));",
            "fn(\n\tx = // k\n\t\t(b < c),\n\te > (f, g)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn realistic_range_checks_keep_their_program() {
    for source in [
        // Assertions over a range and a step.
        "assert((lo < hi), max > (hi - lo) * step);",
        "assert((index < items.length), count > (offset + limit) * 2);",
        "expect((start < end), total > (end - start) / size);",
        "console.assert((min < max), value > (max - min) * ratio);",
        "ok((a < b), c > (a + b) / 2);",
        "invariant((left < right), width > (right - left) * scale, 'bad range');",
        // Predicates handed a bound.
        "check((lo < hi), x => x > (lo + hi) / 2);",
        "check((lo < hi), (x) => x > (lo + hi) / 2);",
        "validate((min < max), value > (min + max) / 2 ? 1 : 0);",
        "clamp((x < lo), x > (hi - 1), lo, hi);",
        // Flags collected in arrays.
        "const flags = [(x < 0), x > (w - 1) / 2];",
        "const bounds = [(top < 0), bottom > (height - pad) * 2, (left < 0), right > (width - pad) * 2];",
        "return [(a < b), b > (a + 1) * 2];",
        "const hit = [(px < x0), px > (x0 + w) - 1].some(Boolean);",
        // Other carriers of the same line.
        "const r = new Range((lo < hi), hi > (lo + span) * 2);",
        "logger.debug((a < b), a > (b - 1) * 2);",
        "cb?.((n < 0), n > (max - 1) * 2);",
        "for (i = 0, (j < n), k > (n - 1) * 2; ; ) {}",
        "const s = `${((a < b), a > (b - 1) * 2)}`;",
        // Followers the rule never reads, and the operands it does not care about.
        "assert((lo < hi), label > `t`);",
        "assert((lo < hi), max > (hi, lo));",
        "assert((lo < hi), max > /r/.test(s));",
        "assert((lo < hi), max > hi - lo);",
        "assert((lo < hi), max > (hi));",
        "assert((lo < hi), max >= (hi - lo) * step);",
        "assert((lo < hi), max > (await next()));",
        "assert(ready, (lo < hi), max > (hi - lo) * step);",
        "assert((lo < hi), 'range', max > (hi - lo) * step);",
        "assert((a.lo < a.hi), a.max > (a.hi - a.lo) * a.step);",
        "assert((lo < 10), max > (hi - lo) * step);",
        "assert((items.length < limit), this.size > (limit - 1) * 2);",
        // The pair around the comparison an element ends on.
        "xs.filter((x) => (x < max), (y) => y > (lo + hi) / 2);",
        "xs.filter(x => (x < max), y => y > (lo + hi) / 2);",
        "assert(ready && (lo < hi), max > (hi - lo) * step);",
        "items.filter((item) => item.active && (item.count < limit), (other) => other > (lo + hi) / 2);",
        "const r = xs.find((x) => (x.start < t), (y) => y.end > (t + span) * 2);",
    ] {
        stable(source);
    }
    // A pair around a shift that is a comparison's left operand prints as written.
    for source in [
        "check(ok = (1 << bits) < limit, value >> (bits - 8));",
        "check((1 << bits) < limit, value >> (bits - 8));",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn a_blank_line_inside_a_kept_pair_is_no_blank_between_arguments() {
    // A blank the author left ahead of a printed pair's `)` is inside the argument, so the
    // list neither opens for it nor prints it: read as one between the arguments, it would
    // open the list on one pass and be gone on the next. A pair that strips leaves the blank
    // between the arguments, where it stays.
    for (source, expected) in [
        (
            "fn((a < b\n\n), (c) => c > (d - e) * 2);",
            "fn((a < b), (c) => c > (d - e) * 2);",
        ),
        (
            "fn((a < b\n\n), [c > (d, e)]);",
            "fn((a < b), [c > (d, e)]);",
        ),
        ("fn(a < b, (c > d()\n\n), f);", "fn(a < b, (c > d()), f);"),
        (
            "new Cls(a < b, (c > d\n\n), f);",
            "new Cls(a < b, (c > d), f);",
        ),
        (
            "x.y().fn(a < b, (c > d\n\n), f);",
            "x.y().fn(a < b, (c > d), f);",
        ),
        (
            "foo()(a < b, (c > d\n\n), () => { g(); });",
            "foo()(a < b, (c > d), () => {\n\tg();\n});",
        ),
        (
            "import((a < b\n\n), c > (d, e));",
            "import((a < b), c > (d, e));",
        ),
        // Outside a region: each pair an argument prints of its own.
        ("fn((a = b\n\n), c);", "fn((a = b), c);"),
        ("fn((a, b\n\n), c);", "fn((a, b), c);"),
        ("fn(((a, b\n\n)), c);", "fn((a, b), c);"),
        ("new Cls((a, b\n\n), c);", "new Cls((a, b), c);"),
        ("x.y().fn((a, b\n\n), c);", "x.y().fn((a, b), c);"),
        ("import((a, b\n\n), c);", "import((a, b), c);"),
        (
            "for (let x = fn(('k' in y\n\n), c); ;) {}",
            "for (let x = fn(('k' in y), c); ;) {}",
        ),
        // Past every closing `)`, whichever a blank stands ahead of.
        (
            "fn(((a, b\n\n)\n\n), // k\n c);",
            "fn(\n\t(a, b), // k\n\tc\n);",
        ),
        (
            "fn(((a, b\n\n)\n\n), // k\n\n c);",
            "fn(\n\t(a, b), // k\n\n\tc\n);",
        ),
        // Beside a comment, on either side of the `)`.
        ("fn((a, b /* k */\n\n), c);", "fn((a, b) /* k */, c);"),
        (
            "fn((a, b\n\n/* k */\n), c);",
            "fn(\n\t(a, b),\n\t/* k */\n\tc\n);",
        ),
        ("fn((a, b\n\n), // k\nc);", "fn(\n\t(a, b), // k\n\tc\n);"),
        // A second blank, past the pair and a comment, is one between the arguments. A `)`
        // alone hides it, as it does where no blank stands inside the pair.
        (
            "fn((a, b\n\n), // k\n\n c);",
            "fn(\n\t(a, b), // k\n\n\tc\n);",
        ),
        (
            "o.a((x = y\n\n), // k\n\n c);",
            "o.a(\n\t(x = y), // k\n\n\tc\n);",
        ),
        (
            "import((a, b\n\n), // k\n\n c);",
            "import(\n\t(a, b), // k\n\n\tc\n);",
        ),
        (
            "new Cls((a, b\n\n), // k\n\n c);",
            "new Cls(\n\t(a, b), // k\n\n\tc\n);",
        ),
        (
            "new Cls((a, b\n\n), /* k */\n\n c);",
            "new Cls(\n\t(a, b), /* k */\n\n\tc\n);",
        ),
        (
            "new Cls(a < b, (c > d\n\n), // k\n\n e);",
            "new Cls(\n\ta < b,\n\t(c > d), // k\n\n\te\n);",
        ),
        (
            "o.p(e).q((a, b\n\n), /* k */\n\n c).r();",
            "o.p(e)\n\t.q(\n\t\t(a, b), /* k */\n\n\t\tc\n\t)\n\t.r();",
        ),
        (
            "foo()((a, b\n\n), /* k */\n\n c);",
            "foo()(\n\t(a, b), /* k */\n\n\tc\n);",
        ),
        ("fn(a < b, (c > d\n\n),\n\n e);", "fn(a < b, (c > d), e);"),
        ("fn(a < b, (c > d),\n\n e);", "fn(a < b, (c > d), e);"),
        ("fn((a, b\n\n)\n\n, c);", "fn((a, b), c);"),
        // A pair that strips, and `import()`'s assignment, which prints bare.
        ("fn((a\n\n), c);", "fn(\n\ta,\n\n\tc\n);"),
        ("fn(a < b, (c\n\n), d);", "fn(\n\ta < b,\n\tc,\n\n\td\n);"),
        ("import((x = 1\n\n), c);", "import(\n\tx = 1,\n\n\tc\n);"),
        // A blank past the `)` is dropped with or without one inside it.
        ("fn((a, b),\n\nc);", "fn((a, b), c);"),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_kept_pair_ends_a_same_operator_logical_chain() {
    // Prettier rebalances `a && (b && c)` into one flat chain, which strips the pair; a pair a
    // region keeps is an operand of its own instead, on either side of the region.
    for source in [
        // An assignment's value, where prettier adds a pair of its own around the assignment.
        "fn(x = a && (b && c < d), e > (f, g));",
        // The comparison ahead of the pair's own operator.
        "fn(a && (b < c && d), e > (f, g));",
        "fn(a && (b < c && { d }), e > (f, g));",
        "fn(a || (b < c || [d]), e > (f, g));",
        "fn(a && (b < c && d) && e, f > (g, h));",
        "fn((a && (b < c && { d })).p, e > (f, g));",
        // The closer inside it.
        "fn(a < b, f && (c > (d, e) && g));",
        "fn(a < b, f && (g && (c > (d, e))));",
        "x = a < b < (c && (d >> `t` && e));",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn a_same_operator_chain_flattens_where_no_region_keeps_its_pair() {
    // The pair holds neither end of the region, or no region is open, so the chain prints
    // rebalanced as prettier's does — another tree of the same value, so only the text and its
    // fixed point are asked.
    for (source, expected) in [
        (
            "fn(a < b, c && (d && e), f > (g, h));",
            "fn(a < b, c && d && e, f > (g, h));",
        ),
        ("fn(a && (b && c < d), e);", "fn(a && b && c < d, e);"),
        (
            "fn(a && (b && c < d), e >= (f, g));",
            "fn(a && b && c < d, e >= (f, g));",
        ),
        ("fn(a && (b && c > d), e);", "fn(a && b && c > d, e);"),
        (
            "fn(c > (d, e), a && (b && f < g));",
            "fn(c > (d, e), a && b && f < g);",
        ),
        ("x = a && (b && c < d);", "x = a && b && c < d;"),
        (
            "if (a && (b && c > (d, e))) {}",
            "if (a && b && c > (d, e)) {\n}",
        ),
    ] {
        let output = tsv_ts::format(source).expect("the case formats");
        assert_eq!(output.trim_end(), expected, "{source}");
        assert_eq!(tsv_ts::format(&output).expect("the output formats"), output);
    }
}

#[test]
fn a_chain_ending_on_a_kept_pair_hugs_no_object() {
    // A logical chain whose last operand is an object or array literal keeps it on the
    // operator's line, and an assignment of one keeps the value on the `=` line. Where the
    // last operand is a kept pair the chain breaks ahead of that pair instead, and only the
    // chain inside the pair hugs — one row for each layout that asks.
    for (source, expected) in [
        // A call argument, for an object and for an array.
        (
            "fn(readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }), e > (f, g));",
            "fn(\n\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t}),\n\te > (f, g)\n);",
        ),
        (
            "fn(readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && [requestedWindowStart, availableWindowEnd, validationOptions]), e > (f, g));",
            "fn(\n\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && [\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t]),\n\te > (f, g)\n);",
        ),
        // An array element, a sequence operand and an arrow body.
        (
            "x = [readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }), e > (f, g)];",
            "x = [\n\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t}),\n\te > (f, g)\n];",
        ),
        (
            "(readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }), e > (f, g));",
            "(readyToValidateTheRequest &&\n\t(requestedWindowStart < availableWindowEnd && {\n\t\trequestedWindowStart,\n\t\tavailableWindowEnd,\n\t\tvalidationOptions\n\t}),\n\te > (f, g));",
        ),
        (
            "fn(() => readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }), e > (f, g));",
            "fn(\n\t() =>\n\t\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t}),\n\te > (f, g)\n);",
        ),
        // An assignment's value, and a conditional one's test.
        (
            "fn(x = readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }), e > (f, g));",
            "fn(\n\tx =\n\t\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t}),\n\te > (f, g)\n);",
        ),
        (
            "fn(x = readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions }) ? e : f, g > (h, i));",
            "fn(\n\tx =\n\t\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t})\n\t\t\t? e\n\t\t\t: f,\n\tg > (h, i)\n);",
        ),
        // A member object, whose chain breaks inside its own pair.
        (
            "fn((readyToValidateTheRequest && (requestedWindowStart < availableWindowEnd && { requestedWindowStart, availableWindowEnd, validationOptions })).p, e > (f, g));",
            "fn(\n\t(\n\t\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart < availableWindowEnd && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t})\n\t).p,\n\te > (f, g)\n);",
        ),
        // The closer's side.
        (
            "fn(a < b, readyToValidateTheRequest && (requestedWindowStart > (availableWindowEnd, e) && { requestedWindowStart, availableWindowEnd, validationOptions }));",
            "fn(\n\ta < b,\n\treadyToValidateTheRequest &&\n\t\t(requestedWindowStart > (availableWindowEnd, e) && {\n\t\t\trequestedWindowStart,\n\t\t\tavailableWindowEnd,\n\t\t\tvalidationOptions\n\t\t})\n);",
        ),
        // The control: the same chain with no region open hugs at every operator.
        (
            "fn(readyToValidateTheRequest && { requestedWindowStart, availableWindowEnd, validationOptions, e: f < g }, h);",
            "fn(\n\treadyToValidateTheRequest && {\n\t\trequestedWindowStart,\n\t\tavailableWindowEnd,\n\t\tvalidationOptions,\n\t\te: f < g\n\t},\n\th\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_for_header_keeps_the_pair_around_its_last_operand() {
    // The last operand prints through the clause's own shell builder: one pair for the
    // author's and the `[~In]` rule's, a block on its own side of it, and a `//` or an
    // own-line block inside the pair the comment retains.
    for (source, expected) in [
        (
            "for (a < b, (/* k\n */ c > d); ;) {}",
            "for (\n\ta < b,\n\t\t(/* k\n\t\t */ c > d);\n\t;\n) {}",
        ),
        (
            "for (a < b, (c > d // k\n); ;) {}",
            "for (\n\ta < b,\n\t\t(\n\t\t\tc > d // k\n\t\t);\n\t;\n) {}",
        ),
        (
            "for (a < b, (c > d\n/* k */); ;) {}",
            "for (\n\ta < b,\n\t\t(\n\t\t\tc > d\n\t\t\t/* k */\n\t\t);\n\t;\n) {}",
        ),
        // A chain behind the operand's own operator, in both clauses.
        (
            "for (a < b, e && (c > d // k\n); ;) {}",
            "for (\n\ta < b,\n\t\te &&\n\t\t\t(\n\t\t\t\tc > d // k\n\t\t\t);\n\t;\n) {}",
        ),
        (
            "for (; ; a < b, e && (c > d // k\n)) {}",
            "for (\n\t;\n\t;\n\ta < b,\n\t\te &&\n\t\t\t(\n\t\t\t\tc > d // k\n\t\t\t)\n) {}",
        ),
        // A frozen operand, and one that hands the header a bare `in`.
        (
            "for (a < b,\n// prettier-ignore\n(c  >  d); ;) {}",
            "for (\n\ta < b,\n\t\t// prettier-ignore\n\t\t(c  >  d);\n\t;\n) {}",
        ),
        (
            "for (a < b,\n// prettier-ignore\n(c  >  d /* k */); ;) {}",
            "for (\n\ta < b,\n\t\t// prettier-ignore\n\t\t(c  >  d) /* k */;\n\t;\n) {}",
        ),
        (
            "for (a < b,\n// prettier-ignore\n(c  >  d // k\n); ;) {}",
            "for (\n\ta < b,\n\t\t// prettier-ignore\n\t\t(\n\t\t\tc  >  d // k\n\t\t);\n\t;\n) {}",
        ),
        (
            "for (a < b,\n// prettier-ignore\n(c  in  d > e); ;) {}",
            "for (\n\ta < b,\n\t\t// prettier-ignore\n\t\t(c  in  d > e);\n\t;\n) {}",
        ),
        (
            "for (a < b, (c in d > e); ;) {}",
            "for (a < b, ((c in d) > e); ;) {}",
        ),
        (
            "for (a < b, (d && c in e > f); ;) {}",
            "for (a < b, (d && (c in e) > f); ;) {}",
        ),
        ("for (a < b, (c in d); ;) {}", "for (a < b, (c in d); ;) {}"),
        (
            "for (a < b, (c > d in e); ;) {}",
            "for (a < b, (c > d in e); ;) {}",
        ),
        // An assignment, whose pair and whose value's pair are each printed once.
        (
            "for (a < b, (x = c > d); ;) {}",
            "for (a < b, (x = c > d); ;) {}",
        ),
        (
            "for (a < b, x = (c > d); ;) {}",
            "for (a < b, x = (c > d); ;) {}",
        ),
        (
            "for (a < b, (x = (c > d)); ;) {}",
            "for (a < b, (x = (c > d)); ;) {}",
        ),
        // The pair a comparison owes ahead of an assertion, with none written.
        (
            "for (a < b, c > <U>x; ;) {}",
            "for (a < b, (c > <U>x); ;) {}",
        ),
        (
            "for (; ; a < b, c > <U>x) {}",
            "for (; ; a < b, (c > <U>x)) {}",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn an_import_keeps_the_pair_around_its_options() {
    for (source, expected) in [
        (
            "import(a < b, (/* k\n */ c > d));",
            "import(\n\ta < b,\n\t(/* k\n\t */ c > d)\n);",
        ),
        (
            "import(a < b, (c > d // k\n));",
            "import(\n\ta < b,\n\t(c > d) // k\n);",
        ),
        // Frozen, with a region and without.
        (
            "import(a < b,\n// prettier-ignore\n(c  >  d));",
            "import(\n\ta < b,\n\t// prettier-ignore\n\t(c  >  d)\n);",
        ),
        (
            "import(a,\n// prettier-ignore\n(c  >  d));",
            "import(\n\ta,\n\t// prettier-ignore\n\tc  >  d\n);",
        ),
        // One pair, not two.
        ("import(a < b, (x = c > d));", "import(a < b, (x = c > d));"),
        ("import(a < b, x = (c > d));", "import(a < b, x = (c > d));"),
        (
            "for (y = import(a < b, (c in d > e)); ;) {}",
            "for (y = import(a < b, ((c in d) > e)); ;) {}",
        ),
        (
            "for (y = import(a < b, (c > d in e)); ;) {}",
            "for (y = import(a < b, (c > d in e)); ;) {}",
        ),
        (
            "for (y = import((c < d in e), f > (g, h)); ;) {}",
            "for (y = import((c < d in e), f > (g, h)); ;) {}",
        ),
        // A block of several lines leading the options breaks the list, never the chain
        // behind it.
        (
            "import(a < b, (/* k\n */ c > d in e));",
            "import(\n\ta < b,\n\t(/* k\n\t */ c > d in e)\n);",
        ),
        // An object in a kept pair takes the layout of one without.
        (
            "import(a < b, ({ p: c > d }));",
            "import(a < b, ({ p: c > d }));",
        ),
        (
            "import(a < b, ({ requestedWindowStart: c > d, availableWindowEnd, validationOptions: { strict, e } }));",
            "import(a < b, ({\n\trequestedWindowStart: c > d,\n\tavailableWindowEnd,\n\tvalidationOptions: { strict, e }\n}));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_comment_inside_a_kept_pair_a_statement_ends_on_prints_once() {
    // The statement asks where its value's printed content ends before the list or the chain
    // is built, so the pairs the region keeps have to be known by then: a comment inside one
    // is not a stripped shell's, which the terminator gap would print again.
    for (source, expected) in [
        (
            "(a < b, e && (c > d // k\n));",
            "(a < b,\n\te &&\n\t\t(\n\t\t\tc > d // k\n\t\t));",
        ),
        (
            "(a < b, e && (c > d /* k\n */));",
            "(a < b,\n\te &&\n\t\t(\n\t\t\tc > d /* k\n\t\t\t */\n\t\t));",
        ),
        (
            "(a, (b < c, e && (f > g // k\n)));",
            "(a,\n\t(b < c,\n\te &&\n\t\t(\n\t\t\tf > g // k\n\t\t)));",
        ),
        (
            "export default (a < b, e && (c > d // k\n));",
            "export default (a < b,\ne &&\n\t(\n\t\tc > d // k\n\t));",
        ),
        (
            "a < b < (c >> `t` // k\n);",
            "a <\n\tb <\n\t(\n\t\tc >> `t` // k\n\t);",
        ),
        (
            "x = e && a < b < (c >> `t` // k\n);",
            "x =\n\te &&\n\ta <\n\t\tb <\n\t\t(\n\t\t\tc >> `t` // k\n\t\t);",
        ),
        (
            "const y = () => a < b < (c >> `t` // k\n);",
            "const y = () =>\n\ta <\n\tb <\n\t(\n\t\tc >> `t` // k\n\t);",
        ),
        // An arrow in a kept pair, whose own comment stands behind its body.
        (
            "a < b, (() => (c > d) /* k */);",
            "(a < b, (() => (c > d))); /* k */",
        ),
        (
            "a < b, (() => (c > d) // k\n);",
            "(a < b, (() => (c > d))); // k",
        ),
        (
            "export default (a < b, (() => (c > d) /* k */));",
            "export default (a < b, (() => (c > d))); /* k */",
        ),
        (
            "a < b, (x = () => (c > d) /* k */);",
            "(a < b, (x = () => (c > d))); /* k */",
        ),
        (
            "a < b, (y ? z : () => (c > d) /* k */);",
            "(a < b, (y ? z : () => (c > d))); /* k */",
        ),
        // A run of same-line blocks still leaves the statement.
        (
            "(a < b, e && (c > d /* k */));",
            "(a < b, e && (c > d)); /* k */",
        ),
        (
            "x = a < b < (c >> `t` /* k */);",
            "x = a < b < (c >> `t`); /* k */",
        ),
    ] {
        let output = stable(source);
        assert_eq!(output, expected, "{source}");
        assert_eq!(output.matches('k').count(), 1, "{source}: {output}");
    }
}

#[test]
fn a_wide_list_breaks_around_a_kept_pair() {
    for (source, expected) in [
        (
            "x = [a < b, (readyToValidateTheRequestrequestedWindowStart > (availableWindowEnd, e)) && validationOptions];",
            "x = [\n\ta < b,\n\t(readyToValidateTheRequestrequestedWindowStart > (availableWindowEnd, e)) && validationOptions\n];",
        ),
        (
            "(a < b, (readyToValidateTheRequestrequestedWindowStart > (availableWindowEnd, validationOptionsForRequest)) && readyToValidateTheRequest);",
            "(a < b,\n\t(readyToValidateTheRequestrequestedWindowStart\n\t\t> (availableWindowEnd, validationOptionsForRequest)) && readyToValidateTheRequest);",
        ),
        (
            "x = [readyToValidateTheRequest && (requestedWindowStartavailableWindowEnd < validationOptions && readyToValidateTheRequest), e > (f, g)];",
            "x = [\n\treadyToValidateTheRequest &&\n\t\t(requestedWindowStartavailableWindowEnd < validationOptions && readyToValidateTheRequest),\n\te > (f, g)\n];",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_computed_index_keeps_the_pair() {
    for source in [
        "fn(a < b, c[(d > e)]);",
        "fn(a < b, c?.[(d > e)].f);",
        "fn(a < b, c[(d < e)], f > (g, h));",
    ] {
        assert_eq!(stable(source), source);
    }
    // The pair a comparison owes ahead of an assertion is owed for what can follow it, and
    // inside the brackets nothing can: the bare spelling stays bare.
    for source in ["fn(a < b, c[d > <U>x]);", "fn(a < b, c[(d > <U>x)]);"] {
        assert_eq!(stable(source), source);
    }
    // Outside a region the index prints as everywhere else.
    assert_eq!(stable("c[(d > e)];"), "c[d > e];");
}

#[test]
fn a_pair_the_printer_adds_is_the_kept_pair() {
    // A node whose own position prints a pair around it takes no second one from the region:
    // the object an arrow body opens on, the pair that holds a comment behind a prefix
    // operator, the `for` header's pair around an `in`, and the pair an angle-bracket cast
    // breaks open. On a second pass each is a pair in the source like any other.
    for source in [
        "fn(i < n, () => ({ ok: c > d }) as T);",
        "fn(i < n, () => ({ ok: c > d }) satisfies T);",
        "fn(i < n, () => ({ ok: c > d })!);",
        "fn(i < n, () => ({ ok: c > d }) && p);",
        "fn(i < n, () => ({ ok: c > d }) + 1);",
        "fn(i < n, () => ({ ok: c > d }) > p);",
        "fn(i < n, () => ({ ok: c > d }) ? p : q);",
        "fn(i < n, () => ({ ok: c > d })(p));",
        "fn(i < n, () => ({ ok: c > d })`x`);",
        "fn(i < n, () => ({ ok: c > d }).x);",
        "x = [i < n, () => ({ ok: c > d }) as T];",
        "import(i < n, () => ({ ok: c > d }) as T);",
        // The comment's pair, around a member and a non-null, the closer or the `<` inside.
        "fn(a < b, !(/* k */ (c > d).m));",
        "fn(a < b, !(/* k */ (c < d).m), e > (f, g));",
        "fn(a < b, typeof (/* k */ ((c > d)!).m));",
        "fn(a < b, delete (/* k */ (c > d).m));",
        "fn(a < b, !(f(c > d) /* k */));",
        "fn(a < b, !(/* k */ f(c > d) /* l */));",
        // A clarity pair stands beside the comment's, as outside a region.
        "fn(a < b, !((x = c > d) /* k */));",
        // The `[~In]` pair, at each position that decides its pair by itself.
        "for (let x = fn(a < b, x = ('k' in (c > d))); ;) {}",
        "for (let x = fn(a < b, x = ('k' in (c < d)), e > (f, g)); ;) {}",
        "for (let x = fn(a < b, ('k' in (c > d)) ? y : z); ;) {}",
        "for (let x = fn(a < b, y ? ('k' in (c > d)) : z); ;) {}",
        "for (let x = fn(a < b, y ? z : ('k' in (c > d))); ;) {}",
        "for (let x = fn(a < b, x = (/* k */ 'k' in (c > d))); ;) {}",
    ] {
        assert_eq!(stable(source), source);
    }
    for (source, expected) in [
        (
            "fn(a < b, !/* k */ (c > d).m);",
            "fn(a < b, !(/* k */ (c > d).m));",
        ),
        (
            "fn(a < b, !// k\nf(c > d));",
            "fn(\n\ta < b,\n\t!( // k\n\t\tf(c > d)\n\t)\n);",
        ),
        (
            "fn(a < b, !(f(c > d) // k\n));",
            "fn(\n\ta < b,\n\t!(\n\t\tf(c > d) // k\n\t)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
    let wide = "q".repeat(85);
    assert_eq!(
        stable(&format!("fn(a < b, <T>f(c > {wide}, y).z);")),
        format!("fn(\n\ta < b,\n\t<T>(\n\t\tf(c > {wide}, y)\n\t\t\t.z\n\t)\n);")
    );
}

/// A comparison owes a pair ahead of an angle-bracket assertion only where the `<` prints
/// first behind its `>`: a pair the author wrote around the closer opens on a `(` there.
#[test]
fn a_comparison_owes_no_pair_ahead_of_an_operand_that_keeps_one() {
    for (source, expected) in [
        (
            "fn(a < b, f() > (<U>g(x > (d)) + 1));",
            "fn(a < b, f() > (<U>g(x > d) + 1));",
        ),
        (
            "fn(a < b, f() > (<U>g(x > d)));",
            "fn(a < b, f() > (<U>g(x > d)));",
        ),
        (
            "fn(a < b, f() > (<U>g(x > d)).m);",
            "fn(a < b, f() > (<U>g(x > d)).m);",
        ),
        (
            "fn(a < b, f() > <U>g(x > (d)) + 1);",
            "fn(a < b, (f() > <U>g(x > d) + 1));",
        ),
        (
            "fn(a < b, f() > (<U>g(x) + 1));",
            "fn(a < b, (f() > <U>g(x) + 1));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

/// A `yield` operand that breaks hangs in a pair the printer adds, which the reparse reads as
/// the author's: bare and paired, the operand prints one form.
#[test]
fn a_yield_operand_that_breaks_hangs_in_one_pair() {
    let (wide, wider) = ("c".repeat(45), "d".repeat(45));
    for operand in [
        format!("{wide} > {wider}"),
        format!("{wide} && {wider} > e"),
        "(q && (c > d.e)) + function* () { yield h; }".to_owned(),
        "c > // k\nd".to_owned(),
    ] {
        for star in ["", "*"] {
            let bare = stable(&format!(
                "function* g() {{ fn(a < b, yield{star} {operand}); }}"
            ));
            let paired = stable(&format!(
                "function* g() {{ fn(a < b, yield{star} ({operand})); }}"
            ));
            assert_eq!(bare, paired);
            assert!(bare.contains(&format!("yield{star} (\n")), "{bare}");
        }
    }
    // A comment ahead of the operand stays ahead of a flat pair and hangs inside a broken one.
    let led = stable(&format!(
        "function* g() {{ fn(a < b, yield /* k */ ({wide} > ({wider})) && e); }}"
    ));
    assert!(led.contains("yield (\n\t\t\t/* k */ ("), "{led}");
    let flat = "function* g() {\n\tfn(a < b, yield /* k */ (c > (d, e)));\n}";
    assert_eq!(stable(flat), flat);
    let flat = "function* g() {\n\tfn(a < b, yield (c > (d, e)));\n}";
    assert_eq!(stable(flat), flat);
    // The pair a comparison owes ahead of an assertion's `<` hangs the same way.
    let long = "c".repeat(82);
    for star in ["", "*"] {
        let output = stable(&format!(
            "function* g() {{ fn(a < b, yield{star} {long} > <U>d); }}"
        ));
        assert!(output.contains(&format!("yield{star} (\n")), "{output}");
    }
    // A comment written inside the pair stands ahead of it, as at every position.
    assert_eq!(
        stable("function* g() { fn(a < b, yield (/* @__PURE__ */ (c as T) > d)); }"),
        "function* g() {\n\tfn(a < b, yield /* @__PURE__ */ ((c as T) > d));\n}"
    );
}

#[test]
fn a_decorated_class_an_arrow_returns_prints_its_one_pair() {
    let printed = "fn(\n\ta < b,\n\t() =>\n\t\t(\n\t\t\t@dec(c > d)\n\t\t\tclass {}\n\t\t)\n);";
    for source in [
        "fn(a < b, () => @dec(c > d) class {});",
        "fn(a < b, () => (@dec(c > d) class {}));",
    ] {
        assert_eq!(stable(source), printed);
    }
}

#[test]
fn an_arrow_body_keeps_the_authored_pair() {
    // Around the whole body, whatever the body is and whichever layout prints the arrow: a
    // lone argument, the last of several, a `new` and a member chain's call.
    for body in [
        "(x ? y : c > d)",
        "(g(c > d))",
        "(g(c > d)!)",
        "([c > d])",
        "({ p: c > d } ? y : z)",
        "({ p: c > d }.m)",
        "({ p: c > d }) ? y : z",
        "({ p: c > d })",
    ] {
        for source in [
            format!("fn(a < b, () => {body});"),
            format!("fn(a < b, () => {body}, e > (f, g));"),
            format!("fn(a < b, (u) => (v) => {body}, e > (f, g));"),
            format!("fn(a < b, new G(() => {body}));"),
            format!("fn(a < b, new G(h, () => {body}));"),
        ] {
            assert_eq!(stable(&source), source);
        }
        for call in ["g", "g.h().i"] {
            for head in ["", "h, "] {
                let source = format!("fn(a < b, {call}({head}() => {body}), e > (f, g));");
                let flat: String = stable(&source).split_whitespace().collect();
                let expected: String = source.split_whitespace().collect();
                assert_eq!(flat, expected);
            }
        }
    }
    // A body that breaks keeps it too: without it, what follows the arrow closes the list.
    let wide = "q".repeat(80);
    assert_eq!(
        stable(&format!("fn((x) => (d ? e : {wide} < g), h > (i, j));")),
        format!("fn(\n\t(x) =>\n\t\t(d ? e : {wide} < g),\n\th > (i, j)\n);")
    );
    let wide = "q".repeat(79);
    assert_eq!(
        stable(&format!("fn(a < b, () => (y ? {wide} : c > (d, e)));")),
        format!("fn(a < b, () =>\n\t(y ? {wide} : c > (d, e))\n);")
    );
    // One that holds neither end is the ordinary ternary pair, gone where the body breaks.
    let wide = "q".repeat(85);
    assert_eq!(
        stable(&format!("fn(a < b, () => (x ? {wide} : z), c > (d, e));")),
        format!("fn(\n\ta < b,\n\t() =>\n\t\tx ? {wide} : z,\n\tc > (d, e)\n);")
    );
}

#[test]
fn a_comment_under_nested_kept_pairs_settles_in_one_pass() {
    // A comment written last inside a nested kept pair prints behind the outermost of the
    // pairs it ended, and one that leads a pair's first operand prints ahead of the pair,
    // where the reparse reads each: neither moves one pair per pass.
    for (source, expected) in [
        (
            "fn(a < b, (y && (c > d /* k */)));",
            "fn(a < b, (y && (c > d)) /* k */);",
        ),
        (
            "fn(a < b, (y === (c > d /* k */)));",
            "fn(a < b, (y === (c > d)) /* k */);",
        ),
        (
            "fn(a < b, (y && (z && (c > d /* k */))));",
            "fn(a < b, (y && (z && (c > d))) /* k */);",
        ),
        (
            "fn(a < b, (!l ? i : e > (f || c/* k */)));",
            "fn(a < b, (!l ? i : e > (f || c)) /* k */);",
        ),
        (
            "fn((y && (a < b /* k */)), c > (d, e));",
            "fn((y && (a < b)) /* k */, c > (d, e));",
        ),
        (
            "x = [a < b, (y && (c > d /* k */))];",
            "x = [a < b, (y && (c > d)) /* k */];",
        ),
    ] {
        let output = stable(source);
        assert_eq!(output, expected, "{source}");
        assert_eq!(output.matches("/* k */").count(), 1, "{source}");
    }
    for source in [
        "fn(a < b, y && (z && ((c > (d, e))\n/* k */\n)));",
        "fn(p <= (h < t), ((\n// k\nx && l) ? d > q : h && q));",
        "((y < u) > (i < v), ((// k\nu ? k : j) > w));",
        "fn(a < b, ((\n// k\nx && l) ? d > q : y), z);",
        "fn(a < b, (y && (c > d // k\n)));",
    ] {
        let output = stable(source);
        let printed = output.matches("// k").count() + output.matches("/* k").count();
        assert_eq!(printed, 1, "{source}: {output}");
    }
}

#[test]
fn a_run_leading_a_kept_pair_settles_in_one_pass_at_every_position() {
    // The run sits in a shell the printer strips on the kept pair's left spine, and prints
    // ahead of the pair, on the line the position gives a comment of its own.
    for (source, expected) in [
        (
            "(y < u, ((// k\nu ? k : j) > w));",
            "(y < u,\n\t// k\n\t((u ? k : j) > w));",
        ),
        (
            "import(y < u, ((/* k */\nu ? k : j) > w));",
            "import(y < u, /* k */ ((u ? k : j) > w));",
        ),
        (
            "for (y < u, ((// k\nu ? k : j) > w), z; ;) {}",
            "for (\n\ty < u,\n\t\t// k\n\t\t((u ? k : j) > w),\n\t\tz;\n\t;\n) {}",
        ),
        (
            "for (y < u, ((/* k */\nu ? k : j) > w); ;) {}",
            "for (y < u, /* k */ ((u ? k : j) > w); ;) {}",
        ),
        (
            "fn(y < u, x = ((/* k */\nu ? k : j) > w));",
            "fn(y < u, x = /* k */ ((u ? k : j) > w));",
        ),
        (
            "fn(y < u, () => ((// k\nu ? k : j) > w));",
            "fn(\n\ty < u,\n\t() =>\n\t\t// k\n\t\t((u ? k : j) > w)\n);",
        ),
        (
            "fn(y < u, p ? ((// k\nu ? k : j) > w) : q);",
            "fn(\n\ty < u,\n\tp\n\t\t? // k\n\t\t\t((u ? k : j) > w)\n\t\t: q\n);",
        ),
        (
            "fn(y < u, p ? q : ((/* k */\nu ? k : j) > w));",
            "fn(y < u, p ? q : /* k */ ((u ? k : j) > w));",
        ),
        (
            "fn(y < u, p // j\n? ((/* k */\nu ? k : j) > w) : q);",
            "fn(\n\ty < u,\n\tp // j\n\t\t? /* k */\n\t\t\t((u ? k : j) > w)\n\t\t: q\n);",
        ),
        (
            "fn(y < u, (y && (z && ((/* k */\nu ? k : j) > w))));",
            "fn(y < u, (y && (z && /* k */ ((u ? k : j) > w))));",
        ),
        (
            "fn(y < u, { p: ((// k\nu ? k : j) > w) });",
            "fn(y < u, {\n\tp:\n\t\t// k\n\t\t((u ? k : j) > w)\n});",
        ),
        (
            "fn(y < u, { p: ((/* k */\nu ? k : j) > w) });",
            "fn(y < u, { p: /* k */ ((u ? k : j) > w) });",
        ),
        (
            "fn(y < u, `${((/* k */\nu ? k : j) > w)}`);",
            "fn(y < u, `${/* k */ ((u ? k : j) > w)}`);",
        ),
        (
            "fn(y < u, p[((/* k */\nu ? k : j) > w)]);",
            "fn(y < u, p[/* k */ ((u ? k : j) > w)]);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_run_ending_a_kept_pair_settles_in_one_pass_at_every_position() {
    // The comment sits in a shell the printer strips at the kept pair's right edge. It prints
    // behind the pair, or inside it where the position's own shell holds such a comment.
    for (source, expected) in [
        (
            "fn(a < b, (c > (d/* k */)));",
            "fn(a < b, (c > d) /* k */);",
        ),
        (
            "fn(a < b, (m = (c > (d/* k */))) => 1);",
            "fn(a < b, (m = (c > d) /* k */) => 1);",
        ),
        (
            "fn(a < b, { p: (c > (d/* k */)) });",
            "fn(a < b, { p: (c > d) /* k */ });",
        ),
        (
            "fn(a < b, { [(c > (d/* k */))]: 1 });",
            "fn(a < b, { [(c > d) /* k */]: 1 });",
        ),
        (
            "fn(a < b, z[(c > (d/* k */))]);",
            "fn(a < b, z[(c > d) /* k */]);",
        ),
        (
            "fn(a < b, `${(c > (d/* k */))}`);",
            "fn(a < b, `${(c > d) /* k */}`);",
        ),
        (
            "fn(a < b, (m, (c > (d/* k */))));",
            "fn(a < b, (m, (c > d)) /* k */);",
        ),
        (
            "fn(a < b, (c > (d/* k */)) ? y : z);",
            "fn(a < b, (c > d) /* k */ ? y : z);",
        ),
        (
            "fn(a < b, y ? (c > (d/* k */)) : z);",
            "fn(a < b, y ? (c > d) /* k */ : z);",
        ),
        (
            "fn(a < b, y ? z : (c > (d/* k */)));",
            "fn(a < b, y ? z : (c > d /* k */));",
        ),
        (
            "fn(a < b, y // j\n? z : (c > (d/* k */)));",
            "fn(\n\ta < b,\n\ty // j\n\t\t? z\n\t\t: (c > d /* k */)\n);",
        ),
        (
            "fn(a < b, x = (c > (d/* k */)));",
            "fn(a < b, x = (c > d /* k */));",
        ),
        (
            "for ((a < b), (c > (d/* k */)); ;) {}",
            "for ((a < b), (c > d) /* k */; ;) {}",
        ),
        (
            "import(a < b, (c > (d/* k */)));",
            "import(a < b, (c > d) /* k */);",
        ),
        // A block of several lines, behind an operand whose own pair the region leaves out.
        (
            "fn(a < b, (c > (d<T>/* k\n */)));",
            "fn(\n\ta < b,\n\t(c > d<T>) /* k\n\t */\n);",
        ),
        // Through an arrow's body in a pair of its own, whichever state builds the body.
        (
            "fn(a < b, () => (c > (d/* k */)));",
            "fn(a < b, () => (c > d) /* k */);",
        ),
        (
            "fn(a < b, (p => (c > (d/* k */))));",
            "fn(a < b, (p => (c > d)) /* k */);",
        ),
        (
            "fn(a < b, (p => (q => (c > (d/* k */)))));",
            "fn(a < b, (p => (q => (c > d))) /* k */);",
        ),
        (
            "fn(a < b, (p => (c > d /* k */)));",
            "fn(a < b, (p => (c > d /* k */)));",
        ),
        (
            "fn(a < b, (() => (y ? z : c > (d/* k */))));",
            "fn(a < b, (() => (y ? z : c > d)) /* k */);",
        ),
        (
            "fn(a < b, new G(m, (() => (y ? z : c > (d/* k */)))));",
            "fn(a < b, new G(m, (() => (y ? z : c > d)) /* k */));",
        ),
    ] {
        let output = stable(source);
        assert_eq!(output, expected, "{source}");
        assert_eq!(output.matches("/* k").count(), 1, "{source}");
    }
}

#[test]
fn an_annotation_leading_a_kept_pair_stands_where_any_comment_does() {
    // A cast's comment types the pair behind it, so it never moves ahead of a wider one, and an
    // annotation glued to a token of its own prints with that token.
    for source in [
        "fn(a < b, (/** @type {T} */ (c) > d));",
        "fn(a < b, (y && (/** @type {T} */ (c) > d)));",
        "fn(a < b, /** @type {T} */ (c > d));",
        "fn(a < b, (y && (/** @type {T} */ (c && e) > d)));",
        "fn(a < b, y || ((/** @type {T} */ c.m > d) && z));",
        "fn(a < b, (/* @__PURE__ */ c() > d));",
        "fn(a < b, ((/* @__PURE__ */ c() || e) > d));",
        // A pair that is no region's, or that a cast's operand prints, holds the run.
        "fn(a < b, (/* @__PURE__ */ (() => 1)() > c) as T);",
        "fn(a < b, (/* @__PURE__ */ (f, g)() > c)!);",
        "fn(a < b, /* @__PURE__ */ ((f, g)() > c).m);",
        "fn(\n\ta < b,\n\ty\n\t\t? z\n\t\t: // j\n\t\t\t(/** @type {T} */ g ? c > d : e)\n);",
        // Outside a region the printer adds no such pair, and the annotation stays at its site.
        "/* @__PURE__ */ (b() || c) + d ? 1 : 2;",
    ] {
        assert_eq!(stable(source), source);
    }
    // One ahead of a `(` belongs to no token, so the position's gap prints it, ahead of the pair.
    for (source, expected) in [
        (
            "fn(a < b, (/* @__PURE__ */ (() => 1)() > c));",
            "fn(a < b, /* @__PURE__ */ ((() => 1)() > c));",
        ),
        // A cast bound to its token stays with it, and the comment ahead of it leaves alone.
        (
            "fn(a < b, y || ((/* k */ /** @type {T} */ (c) > d) && z));",
            "fn(a < b, y || /* k */ ((/** @type {T} */ (c) > d) && z));",
        ),
        // One around a member's object stays in its pair.
        (
            "fn(a < b, y || ((((/** @type {T} */\nc)).m > d) && z));",
            "fn(a < b, y || (((/** @type {T} */ c).m > d) && z));",
        ),
        (
            "(a < b, (/* @__PURE__ */ (() => 1)() > c));",
            "(a < b, /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "x = [a < b, (/* @__PURE__ */ (() => 1)() > c)];",
            "x = [a < b, /* @__PURE__ */ ((() => 1)() > c)];",
        ),
        (
            "fn(a < b, () => (/* @__PURE__ */ (() => 1)() > c));",
            "fn(a < b, () => /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "fn(a < b, y ? z : (/* @__PURE__ */ (() => 1)() > c));",
            "fn(a < b, y ? z : /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "fn(a < b, y ? (/* @__PURE__ */ (() => 1)() > c) : z);",
            "fn(a < b, y ? /* @__PURE__ */ ((() => 1)() > c) : z);",
        ),
        (
            "fn(a < b, (x = (/* @__PURE__ */ (() => 1)() > c)));",
            "fn(a < b, (x = /* @__PURE__ */ ((() => 1)() > c)));",
        ),
        (
            "fn(a < b, y || (/* @__PURE__ */ (() => 1)() > c));",
            "fn(a < b, y || /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "fn(a < b, { p: (/* @__PURE__ */ (() => 1)() > c) });",
            "fn(a < b, { p: /* @__PURE__ */ ((() => 1)() > c) });",
        ),
        (
            "fn(a < b, `${(/* @__PURE__ */ (() => 1)() > c)}`);",
            "fn(a < b, `${/* @__PURE__ */ ((() => 1)() > c)}`);",
        ),
        (
            "fn(a < b, g((/* @__PURE__ */ (() => 1)() > c)));",
            "fn(a < b, g(/* @__PURE__ */ ((() => 1)() > c)));",
        ),
        (
            "fn((/* @__PURE__ */ (() => 1)() < c), d > (e, f));",
            "fn(/* @__PURE__ */ ((() => 1)() < c), d > (e, f));",
        ),
        // A target further down the pair's left spine, under a chain, a cast or a shell.
        (
            "fn(a < b, (/* @__PURE__ */ (() => 1)()[0].n()! > c));",
            "fn(a < b, /* @__PURE__ */ ((() => 1)()[0].n()! > c));",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ ((() => 1)() as T) > c));",
            "fn(a < b, /* @__PURE__ */ (((() => 1)() as T) > c));",
        ),
        (
            "fn(a < b, ((/* @__PURE__ */ (() => 1)()) > c));",
            "fn(a < b, /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ (c()) > d));",
            "fn(a < b, /* @__PURE__ */ (c() > d));",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ (c() || e) > d));",
            "fn(a < b, /* @__PURE__ */ ((c() || e) > d));",
        ),
        // A branch behind a line comment.
        (
            "fn(\n\ta < b,\n\ty // j\n\t\t? z\n\t\t: (/* @__PURE__ */ (f, g)() > c)\n);",
            "fn(\n\ta < b,\n\ty // j\n\t\t? z\n\t\t: /* @__PURE__ */ ((f, g)() > c)\n);",
        ),
        // A branch's conditional, whose test shell the branch gap prints.
        (
            "fn(a < b, y ? (/* @__PURE__ */ (f, g)() ? c > d : e) : z);",
            "fn(a < b, y ? /* @__PURE__ */ ((f, g)() ? c > d : e) : z);",
        ),
        (
            "fn(a < b, y ? z : (/* @__PURE__ */ (f, g)() ? c > d : e));",
            "fn(a < b, y ? z : /* @__PURE__ */ ((f, g)() ? c > d : e));",
        ),
        // The rest of the run, before the annotation or after it.
        (
            "fn(a < b, (/* k */ /* @__PURE__ */ (() => 1)() > c));",
            "fn(a < b, /* k */ /* @__PURE__ */ ((() => 1)() > c));",
        ),
        (
            "fn(a < b, (// j\n/* @__PURE__ */ (() => 1)() > c));",
            "fn(\n\ta < b, // j\n\t/* @__PURE__ */ ((() => 1)() > c)\n);",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ // j\n(() => 1)() > c));",
            "fn(\n\ta < b, /* @__PURE__ */ // j\n\t((() => 1)() > c)\n);",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ /** @type {T} */ (d) > c));",
            "fn(a < b, /* @__PURE__ */ (/** @type {T} */ (d) > c));",
        ),
        (
            "fn(a < b, x = (/* k\n */ /* @__PURE__ */ (c > d) ? p : q));",
            "fn(\n\ta < b,\n\tx =\n\t\t/* k\n\t\t */ /* @__PURE__ */ ((c > d) ? p : q)\n);",
        ),
        (
            "fn(a < b, (/* @__PURE__ */\n\n(f, g)() > c));",
            "fn(\n\ta < b, /* @__PURE__ */\n\n\t((f, g)() > c)\n);",
        ),
        (
            "fn(a < b, y ? z : (/* @__PURE__ */\n\n(f, g)() > c));",
            "fn(\n\ta < b,\n\ty\n\t\t? z\n\t\t: /* @__PURE__ */\n\n\t\t\t((f, g)() > c)\n);",
        ),
        // A pair of the annotation's own token's, a sequence's first operand and an enclosing pair.
        (
            "fn(a < b, (/* k */ /* @__PURE__ */ g() > d));",
            "fn(a < b, /* k */ (/* @__PURE__ */ g() > d));",
        ),
        (
            "fn(a < b, ((/* k */ /* @__PURE__ */ g()) > d));",
            "fn(a < b, /* k */ (/* @__PURE__ */ g() > d));",
        ),
        (
            "fn(a < b, y ? z : ((/* k */ /* @__PURE__ */ g()) ? c > d : e));",
            "fn(a < b, y ? z : /* k */ (/* @__PURE__ */ g() ? c > d : e));",
        ),
        (
            "function f() {\n\treturn ((/* @__PURE__ */\n(f, g)() < b), c > d);\n}",
            "function f() {\n\treturn (\n\t\t/* @__PURE__ */\n\t\t((f, g)() < b), c > d\n\t);\n}",
        ),
        (
            "x = !((/* @__PURE__ */\n(f, g)() < b), c > d);",
            "x = !(\n\t/* @__PURE__ */\n\t(((f, g)() < b), c > d)\n);",
        ),
        (
            "fn(a < b, (/* @__PURE__ */\n(f, g)() > c) as T);",
            "fn(\n\ta < b,\n\t(\n\t\t/* @__PURE__ */\n\t\t(f, g)() > c\n\t) as T\n);",
        ),
        // An assignment's value whose own printer places the run, printed once.
        (
            "fn(a < b, (x = (/* @__PURE__ */ /* k */ (x) => (y) => c > d)));",
            "fn(a < b, (x = (/* @__PURE__ */ /* k */ (x) => (y) => c > d)));",
        ),
        (
            "const s = [a < b, (h = (/* @__PURE__ */ /* istanbul ignore next */ (s) => (t) => s > t))];",
            "const s = [a < b, (h = (/* @__PURE__ */ /* istanbul ignore next */ (s) => (t) => s > t))];",
        ),
        (
            "check(i < n, (x = /* m\n */ (/* @__PURE__ */ (() => make())() > c)));",
            "check(\n\ti < n,\n\t(x =\n\t\t/* m\n\t\t */ /* @__PURE__ */ ((() => make())() > c))\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_pair_holding_a_directive_is_not_kept() {
    // What the directive freezes is the position's to decide, as outside a region.
    for (source, expected) in [
        // In the pair, not directly behind the `,`.
        (
            "fn(a < b, (/* format-ignore */ (g(e > (f)))) as T);",
            "fn(a < b, /* format-ignore */ g(e > f) as T);",
        ),
        (
            "fn(a < b, (\n// prettier-ignore\nc  +  1 > (d)));",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\tc  +  1 > (d)\n);",
        ),
        (
            "fn(a < b, (\n(\n// prettier-ignore\nc  +  1) > (d)));",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\tc  +  1 > d\n);",
        ),
        (
            "fn(a < b, (\n(\n// format-ignore\nc  +  1).m > (d)));",
            "fn(\n\ta < b,\n\t// format-ignore\n\t(c  +  1).m > d\n);",
        ),
        (
            "x = [a < b, (\n(\n// prettier-ignore\nc  +  1) > d)];",
            "x = [\n\ta < b,\n\t// prettier-ignore\n\tc  +  1 > d\n];",
        ),
        (
            "fn(a < b, ((\n// prettier-ignore\n( // k\nc  +  1) > d).m()));",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\t(( // k\nc  +  1) > d).m()\n);",
        ),
        (
            "fn(a < b, !(\n// prettier-ignore\n(\n// k\nc  >  d) + 1));",
            "fn(\n\ta < b,\n\t!(\n\t\t// prettier-ignore\n\t\t(\n// k\nc  >  d) + 1\n\t)\n);",
        ),
        (
            "fn(a < b, new (\n// prettier-ignore\n( // k\nc) > d)(x));",
            "fn(\n\ta < b,\n\tnew\n\t\t// prettier-ignore\n\t\t(( // k\nc) > d)(x)\n);",
        ),
        (
            "fn(a < b, (\n// prettier-ignore\nc > d && (e /* k */)) ? x : y);",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\tc > d && (e /* k */) ? x : y\n);",
        ),
        (
            "fn(a < b, (\n// prettier-ignore\nh.g(c  >  d))(x));",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\th.g(c  >  d)(x)\n);",
        ),
        (
            "fn(a < b, ((\n// prettier-ignore\n(c  +  1) > d).m()) as T);",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\t((c  +  1) > d).m() as T\n);",
        ),
        (
            "fn(a < b, (/* format-ignore */ c > d));",
            "fn(a < b, /* format-ignore */ c > d);",
        ),
        // Nor is any pair inside it: with the outer pair gone, a `(` behind the `>` would
        // open the arguments of a generic call.
        (
            "fn(a < b, (/* format-ignore */ c > (g(e > f))));",
            "fn(a < b, /* format-ignore */ c > g(e > f));",
        ),
        (
            "fn(a < b, (/* format-ignore */ (x) => c > (g(e > f))));",
            "fn(a < b, /* format-ignore */ (x) => c > g(e > f));",
        ),
        // In a pair the left operand needs, but one the printer moves the comment out of.
        (
            "fn(a < b, ((\n// prettier-ignore\nfunction () {}) / 2 > (d)));",
            "fn(\n\ta < b,\n\t// prettier-ignore\n\t(function () {}) / 2\n\t\t> d\n);",
        ),
        (
            "fn(a < b, ((/* prettier-ignore */\n[1,0]) > (g(e > (f)))).m);",
            "fn(a < b, /* prettier-ignore */ ([1, 0] > g(e > f)).m);",
        ),
        // Ahead of a pair a prefix operator's shell for the comment stands in for.
        (
            "fn(a < b, ! /* prettier-ignore */ (e * ((c > (d)) && f)));",
            "fn(a < b, !(/* prettier-ignore */ e * (c > d && f)));",
        ),
        (
            "fn(a < b, void /* prettier-ignore */ ((c > (d)) && f));",
            "fn(a < b, void (/* prettier-ignore */ c > d && f));",
        ),
        // The last operand of a `for` header's clause takes no pair, a `<` inside or not.
        (
            "for (; ; a < b, ((\n// format-ignore\ng((c   >   d)) << e)?.[0])) z;",
            "for (\n\t;\n\t;\n\ta < b,\n\t\t// format-ignore\n\t\t(g((c   >   d)) << e)?.[0]\n)\n\tz;",
        ),
        (
            "for (a < b, ((\n// format-ignore\n[1,0]) < d || e > (f, g)); ;) {}",
            "for (\n\ta < b,\n\t\t// format-ignore\n\t\t[1,0] < d || e > (f, g);\n\t;\n) {}",
        ),
        (
            "for ((/* format-ignore */ a < b), c > (d, e); ;) {}",
            "for ((/* format-ignore */ a < b), c > (d, e); ;) {}",
        ),
        // Just ahead of an assignment, the pair around both being the printer's.
        (
            "fn(a < b, g[/* prettier-ignore */ x = (c > (d))]);",
            "fn(a < b, g[(/* prettier-ignore */ x = c > d)]);",
        ),
        // A shell further out holds it.
        (
            "fn(a < b, (\n// format-ignore\n({ k: c > d }))!);",
            "fn(\n\ta < b,\n\t// format-ignore\n\t{ k: c > d }!\n);",
        ),
        // A pair around the `<` is kept, the comments its slice prints not repeated.
        (
            "fn((\n// prettier-ignore\na  <  b), c > (d, e));",
            "fn(\n\t// prettier-ignore\n\t(a  <  b),\n\tc > (d, e)\n);",
        ),
        (
            "fn((\n// prettier-ignore\na  <  b && (e /* k */)) ? x : y, c > (d, e));",
            "fn(\n\t// prettier-ignore\n\t(a  <  b && (e /* k */)) ? x : y,\n\tc > (d, e)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
    // One in a shell of the `<`'s operand prints inside the kept pair, where the next pass
    // reads it as leading the whole argument.
    let first = tsv_ts::format("fn(((\n// prettier-ignore\na)  <  b), c > (d, e));")
        .expect("the case formats");
    assert_eq!(
        first,
        "fn(\n\t(// prettier-ignore\n\ta < b),\n\tc > (d, e)\n);\n"
    );
    assert_eq!(
        stable(&first),
        "fn(\n\t// prettier-ignore\n\t(a < b),\n\tc > (d, e)\n);"
    );
}

#[test]
fn a_directive_that_does_not_lead_a_node_leaves_its_pair() {
    // Behind the node's first token, however deep, or ahead of the pair itself, it leads some
    // other node. Counting it would make the answer one a pair the printer adds can change.
    for (source, expected) in [
        (
            "fn(a < b, x || (c > (d)) && g(() => {\n// prettier-ignore\ny  +  1;\n}));",
            "fn(\n\ta < b,\n\tx ||\n\t\t((c > d) &&\n\t\t\tg(() => {\n\t\t\t\t// prettier-ignore\n\t\t\t\ty  +  1;\n\t\t\t}))\n);",
        ),
        // Written ahead of the `,` it prints behind it, where one on the `,`'s line freezes
        // nothing.
        (
            "fn(a < b// prettier-ignore\n, { k: (c > d) });",
            "fn(\n\ta < b, // prettier-ignore\n\t{ k: (c > d) }\n);",
        ),
        (
            "fn(a < b, /* prettier-ignore */ { k:  (c > d) });",
            "fn(a < b, /* prettier-ignore */ { k: (c > d) });",
        ),
        (
            "fn(a < b, x && pick({\n// prettier-ignore\nm: [1,  0]\n}, (c > d)) || y);",
            "fn(\n\ta < b,\n\t(x &&\n\t\tpick(\n\t\t\t{\n\t\t\t\t// prettier-ignore\n\t\t\t\tm: [1,  0]\n\t\t\t},\n\t\t\t(c > d)\n\t\t)) ||\n\t\ty\n);",
        ),
        (
            "fn(z < 0, x && g(() => {\n// prettier-ignore\nm(1,  0);\n}, a < b, (c > (d + e) * f)) || y);",
            "fn(\n\tz < 0,\n\t(x &&\n\t\tg(\n\t\t\t() => {\n\t\t\t\t// prettier-ignore\n\t\t\t\tm(1,  0);\n\t\t\t},\n\t\t\ta < b,\n\t\t\t(c > (d + e) * f)\n\t\t)) ||\n\t\ty\n);",
        ),
        (
            "fn(z < 0, (x && g(() => {\n// prettier-ignore\nm(1,  0);\n}, a < b, (c > (d + e) * f))) || y);",
            "fn(\n\tz < 0,\n\t(x &&\n\t\tg(\n\t\t\t() => {\n\t\t\t\t// prettier-ignore\n\t\t\t\tm(1,  0);\n\t\t\t},\n\t\t\ta < b,\n\t\t\t(c > (d + e) * f)\n\t\t)) ||\n\t\ty\n);",
        ),
        (
            "assert(lo < hi, ((max > (hi - lo) / 2) && rows.every((r) => {\n// prettier-ignore\nr  +  1; })));",
            "assert(\n\tlo < hi,\n\t((max > (hi - lo) / 2) &&\n\t\trows.every((r) => {\n\t\t\t// prettier-ignore\n\t\t\tr  +  1;\n\t\t}))\n);",
        ),
        (
            "for (a < b, x || (c > (d, e)) && /* format-ignore */ g; ;) {}",
            "for (a < b, x || ((c > (d, e)) && /* format-ignore */ g); ;) {}",
        ),
        (
            "fn(a < b, ...(c > (d)) ? /* format-ignore */ y : z);",
            "fn(a < b, ...((c > d) ? /* format-ignore */ y : z));",
        ),
        (
            "fn(a < b, (c > (d)) && /* format-ignore */ y as T);",
            "fn(a < b, (c > d) && (/* format-ignore */ y as T));",
        ),
        (
            "fn(a < b, p ? q ? (c > (d)) : /* format-ignore */ y : z);",
            "fn(a < b, p ? (q ? (c > d) : /* format-ignore */ y) : z);",
        ),
        (
            "function* q() { fn(a < b, yield (c > (d)) ? /* format-ignore */ y : z); }",
            "function* q() {\n\tfn(a < b, yield (c > d) ? /* format-ignore */ y : z);\n}",
        ),
        // A signature, a member gap.
        (
            "fn(a < b, (async (/* format-ignore */ x) => c > (d)));",
            "fn(a < b, (async (/* format-ignore */ x) => c > d));",
        ),
        (
            "fn(a < b, (/* @__PURE__ */ (g)(c > d)\n// prettier-ignore\n.m()));",
            "fn(a < b, /* @__PURE__ */ ((g)(c > d)\n// prettier-ignore\n.m()));",
        ),
        (
            "fn(i < n, (/* format-ignore */ x) => (max > (hi - lo) / 2));",
            "fn(i < n, (/* format-ignore */ x) => (max > (hi - lo) / 2));",
        ),
        (
            "fn(a < b, (\n// prettier-ignore\n{ a,   b },\nc\n) => (n > (a + b) * 2));",
            "fn(\n\ta < b,\n\t(\n\t\t// prettier-ignore\n\t\t{ a,   b },\n\t\tc\n\t) => (n > (a + b) * 2)\n);",
        ),
        (
            "fn(a < b, ((/* format-ignore */ x) => c > (g(e > f))));",
            "fn(a < b, ((/* format-ignore */ x) => c > (g(e > f))));",
        ),
        // The pair the printer adds around the left operand holds it on the next pass.
        (
            "fn(a < b, /* prettier-ignore */ x % 2 * g(e < f, (c > (d + 1) * 2)));",
            "fn(a < b, (/* prettier-ignore */ x % 2) * g(e < f, (c > (d + 1) * 2)));",
        ),
        (
            "assert(i < n, /* prettier-ignore */ a && (b > c) || d);",
            "assert(i < n, (/* prettier-ignore */ a && (b > c)) || d);",
        ),
        (
            "fn(a < b, /* prettier-ignore */ (x) => (c > (d, e)));",
            "fn(a < b, /* prettier-ignore */ (x) => (c > (d, e)));",
        ),
        // Ahead of the pair, whatever the token ahead of it.
        (
            "fn(a < b, /* prettier-ignore */ (c > (d, e)));",
            "fn(a < b, /* prettier-ignore */ (c > (d, e)));",
        ),
        (
            "fn(a < b, g(/* prettier-ignore */ (c > (d, e))));",
            "fn(a < b, g(/* prettier-ignore */ (c > (d, e))));",
        ),
        (
            "fn(a < b, g[x = /* prettier-ignore */ (c > (d))]);",
            "fn(a < b, g[(x = /* prettier-ignore */ (c > d))]);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_pair_around_the_head_of_a_chain_is_the_chains() {
    // The chain flattens it, so a prefix operator's shell holds the comment that leads the head.
    for (source, expected) in [
        (
            "fn(a < b, !(/* k */ g(c > d)).m);",
            "fn(a < b, !(/* k */ g(c > d).m));",
        ),
        (
            "fn(a < b, !(/* k */ g(c > d))[0]);",
            "fn(a < b, !(/* k */ g(c > d)[0]));",
        ),
        (
            "fn(a < b, !(/* k */ g(c > d))(x));",
            "fn(a < b, !(/* k */ g(c > d)(x)));",
        ),
        (
            "fn(a < b, void (/* k */ [c > d])!.m);",
            "fn(a < b, void (/* k */ [c > d]!.m));",
        ),
        (
            "fn(a < b, !(/* k */ g[c > d])!(x));",
            "fn(a < b, !(/* k */ g[c > d]!(x)));",
        ),
        (
            "fn(a < b, `${(/* k\n */ g(c > d)).m}`);",
            "fn(\n\ta < b,\n\t`${\n\t\t/* k\n\t\t */ g(c > d).m\n\t}`\n);",
        ),
        (
            "fn(a < b, delete (/* why */ cache.get((v) => v > 1)).m);",
            "fn(a < b, delete (/* why */ cache.get((v) => v > 1).m));",
        ),
        (
            "fn(a < b, +(/* k */ g(c > d)).m());",
            "fn(a < b, +(/* k */ g(c > d).m()));",
        ),
        (
            "fn(a < b, ~(/* k */ g(c > d)).m);",
            "fn(a < b, ~(/* k */ g(c > d).m));",
        ),
        // One the chain does not flatten holds its comment.
        (
            "fn(a < b, !(/* k */ g(c > d))!);",
            "fn(a < b, !(/* k */ g(c > d))!);",
        ),
        (
            "fn(a < b, !(/* k */ g.h(c > d))(x));",
            "fn(a < b, !(/* k */ g.h(c > d))(x));",
        ),
        (
            "fn(a < b, !(/* k */ g(c > d))`t`.m);",
            "fn(a < b, !(/* k */ g(c > d))`t`.m);",
        ),
        (
            "fn(a < b, (g(c > d))(`\n`));",
            "fn(\n\ta < b,\n\t(g(c > d))(`\n`)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn an_assignment_an_arrow_returns_never_opens_on_a_brace() {
    // Bare, as a region leaves an assignment's pair, the body's `{` would begin a block.
    for (source, expected) in [
        (
            "fn(a < b, () => ({ k: c > d }).m = y);",
            "fn(a < b, () => ({ k: c > d }.m = y));",
        ),
        (
            "fn(a < b, () => ({ k: c > d })[0].f(x)!.m += y);",
            "fn(a < b, () => ({ k: c > d }[0].f(x)!.m += y));",
        ),
        (
            "fn(a < b, () => async () => ({}).m = c > d);",
            "fn(a < b, () => async () => ({}.m = c > d));",
        ),
        (
            "fn(a < b, () => ({ k: c > d })`t`.m = y);",
            "fn(a < b, () => (({ k: c > d })`t`.m = y));",
        ),
        (
            "fn(a < b, () => ({ k } = c > d));",
            "fn(a < b, () => ({ k } = c > d));",
        ),
        (
            "fn(a < b, () => ({ k: c > d }).m ? x : e);",
            "fn(a < b, () => ({ k: c > d }).m ? x : e);",
        ),
        // Any other head is the author's to pair or not.
        (
            "fn(a < b, () => (function () {})(c > d).m = y);",
            "fn(a < b, () => (function () {})(c > d).m = y);",
        ),
        (
            "fn(a < b, () => x = ({ k: c > d }).m = y);",
            "fn(a < b, () => x = { k: c > d }.m = y);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_new_callee_holding_a_call_prints_one_pair_around_it_all() {
    // Nothing down a `new` callee's spine is the region's: the pair around the whole callee is
    // the one a bare call in it takes, or `new` would end at that call's own arguments.
    for (source, expected) in [
        (
            "fn(a < b, new (((c > d)!)<T>)(x));",
            "fn(a < b, new ((c > d)!<T>)(x));",
        ),
        (
            "fn(a < b, new (g(c > d)).m(x));",
            "fn(a < b, new (g(c > d).m)(x));",
        ),
        (
            "assert(i < n, new (require(m > 1 ? 'a' : 'b')).Foo(x));",
            "assert(i < n, new (require(m > 1 ? 'a' : 'b').Foo)(x));",
        ),
        (
            "fn(a < b, new (import(c > d)).m(x));",
            "fn(a < b, new (import(c > d).m)(x));",
        ),
        (
            "fn(a < b, new (g(c > d))[0](x));",
            "fn(a < b, new (g(c > d)[0])(x));",
        ),
        (
            "fn(a < b, new (g(c > d))!.m(x));",
            "fn(a < b, new (g(c > d)!.m)(x));",
        ),
        (
            "fn(a < b, new (o[c > d]()).m(x));",
            "fn(a < b, new (o[c > d]().m)(x));",
        ),
        (
            "fn(a < b, new ((c > d).m()).m(x));",
            "fn(a < b, new ((c > d).m().m)(x));",
        ),
        (
            "fn(a << b, new (g(c >> d)).m(x));",
            "fn(a << b, new (g(c >> d).m)(x));",
        ),
        (
            "fn(a < b, new (g(c > d)).m`t`(x));",
            "fn(a < b, new (g(c > d).m`t`)(x));",
        ),
        (
            "fn(a < b, class extends (new (g(c > d)).m(x)) {});",
            "fn(a < b, class extends (new (g(c > d).m)(x)) {});",
        ),
        (
            "fn(a < b, new ((g(c > d))`t`.m)(x));",
            "fn(a < b, new (g(c > d)`t`.m)(x));",
        ),
        (
            "fn(a < b, new (g(c > d))!(x));",
            "fn(a < b, new (g(c > d)!)(x));",
        ),
        (
            "fn(a < b, new (g(c > d))!!(x));",
            "fn(a < b, new (g(c > d)!!)(x));",
        ),
        (
            "fn(a < b, new (g(c > d)!)!!<T>(x));",
            "fn(a < b, new (g(c > d)!!!)<T>(x));",
        ),
        (
            "pick(lo < hi, new (registry.find((v) => v > lo))!!(opts));",
            "pick(lo < hi, new (registry.find((v) => v > lo)!!)(opts));",
        ),
        (
            "fn(a < b, new (import(c > d))!!(x));",
            "fn(a < b, new (import(c > d)!!)(x));",
        ),
        (
            "fn(a < b, new (g(c > d))`t`(x));",
            "fn(a < b, new (g(c > d)`t`)(x));",
        ),
        // An opener inside the head as well.
        (
            "fn(new (g(c < d)).m(x), e > (f, g));",
            "fn(new (g(c < d).m)(x), e > (f, g));",
        ),
        (
            "fn(new (g(c < d))!!(x), e > (f, g));",
            "fn(new (g(c < d)!!)(x), e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
    // The callee's arguments and its index are positions of their own.
    for source in [
        "fn(a < b, new (g(c > d))(x));",
        "fn(a < b, new (g((c > d)).m)(x));",
        "fn(a < b, new c[(d > 1)].m(x));",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn a_comment_in_an_assignment_targets_shell_stays_with_the_target() {
    for (source, expected) in [
        (
            "(( // k\nc) = a < b), c > d;",
            "((( // k\n\tc\n) = a < b),\n\tc > d);",
        ),
        (
            "if (!(( /* k */\nm) = re.exec(s))) x;",
            "if (!(/* k */ m = re.exec(s))) x;",
        ),
        (
            "await (( /* k */\nm) = re.exec(s));",
            "await (/* k */ m = re.exec(s));",
        ),
        (
            "fn(a < b, (( // k\nc) = d > e));",
            "fn(\n\ta < b,\n\t(( // k\n\t\tc\n\t) = d > e)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_comment_ending_a_pair_a_for_header_ends_on_prints_once() {
    for (source, expected) in [
        (
            "for (a < b, (c > (d /* k */) /* j */); ; ) x;",
            "for (a < b, (c > d) /* k */ /* j */; ;) x;",
        ),
        (
            "for (; ; a < b, (c > (d /* k */) /* j */)) x;",
            "for (; ; a < b, (c > d) /* k */ /* j */) x;",
        ),
        (
            "for (a < b, (c > (d /* k */) // j\n); ; ) x;",
            "for (\n\ta < b,\n\t\t(\n\t\t\tc > d /* k */ // j\n\t\t);\n\t;\n)\n\tx;",
        ),
        (
            "for (; ; a < b, (c > (d /* k */) // j\n)) x;",
            "for (\n\t;\n\t;\n\ta < b,\n\t\t(\n\t\t\tc > d /* k */ // j\n\t\t)\n)\n\tx;",
        ),
        // Beside a directive that freezes the pair, which prints its bytes.
        (
            "for (a < b,\n// prettier-ignore\n(c  >  (d /* k */) /* j */); ; ) x;",
            "for (\n\ta < b,\n\t\t// prettier-ignore\n\t\t(c  >  (d /* k */)) /* j */;\n\t;\n)\n\tx;",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_non_null_under_a_commented_one_keeps_its_leading_run() {
    // The inner `!` keeps a pair that holds the run, and the outer one, with a comment ahead
    // of its `!`, prints that pair whole: the kept pair around both claims nothing.
    for source in [
        "fn(d < e, ((/* k */ c > f)! /* j */!));",
        "fn(d < e, y ? ((/* k */ c > f)! /* j */!) : z);",
        "fn(d < e, ((/* k */ c && g)! /* j */! > f));",
        "fn(d < e, (((/* k */ c > f)! /* j */!)! /* l */!));",
        "fn(\n\td < e,\n\t(( // k\n\t\tc > f\n\t)! /* j */!)\n);",
        // A chain flattens both, and the run leads it.
        "fn(d < e, /* k */ ((c && g)! /* j */!.m > f));",
        // Outside a region, below any pair.
        "x = !(/* k */ c + f)! /* j */!;",
        "x = ((/* k */ c + f)! /* j */! + 1) ** 2;",
    ] {
        assert_eq!(stable(source), source);
    }
    for (source, expected) in [
        (
            "fn(d < e, ((/* k */ (c && g))! /* j */!.m > f));",
            "fn(d < e, /* k */ ((c && g)! /* j */!.m > f));",
        ),
        (
            "fn(d < e, ((/* k */ (c && g))! /* j */! /* l */!.m > f));",
            "fn(d < e, /* k */ ((c && g)! /* j */! /* l */!.m > f));",
        ),
        // No comment parts the two, so the outer `!` flattens the inner one.
        (
            "fn(d < e, ((/* k */ (c && g))!! > f));",
            "fn(d < e, /* k */ ((c && g)!! > f));",
        ),
        // The statement prints the run ahead of the head's pair, which then claims nothing.
        (
            "((// k\n(a < b)!).m), c > (d, e);",
            "// k\n(((a < b)!.m), c > (d, e));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

/// A comment a kept pair prints behind its `)` trails the argument, so no layout that builds
/// the arrow from its signature and body is taken: the arguments stay on one line or each
/// takes its own.
#[test]
fn a_comment_ending_a_kept_arrow_pair_breaks_the_arguments_out() {
    let (long, longer) = ("b".repeat(30), "c".repeat(30));
    for (comment, trailed) in [("/* k */", " /* k */"), ("// k\n", " // k")] {
        for call in ["fn(", "new C(", "fn?.(", "x.y.z("] {
            let source =
                format!("{call}a < b, (() => a > d ? {long} : {longer} > (z {comment})));");
            assert_eq!(
                stable(&source),
                format!("{call}\n\ta < b,\n\t(() => a > d ? {long} : {longer} > z){trailed}\n);"),
                "{source}"
            );
        }
    }
    assert_eq!(
        stable(&format!(
            "fn(a < b, z, ((x: T): U => a ? {long} : cccccccccccccccccccc > (d /* k */)));"
        )),
        format!("fn(a < b, z, ((x: T): U => a ? {long} : cccccccccccccccccccc > d) /* k */);")
    );
}

/// A comment in the shells ahead of a pair a `!` keeps, under a prefix operator whose own
/// shell stays, prints once: the site that takes it out of the shells prints it, and the
/// pair's own builder reads its gap past it.
#[test]
fn a_run_ahead_of_a_non_null_pair_under_a_prefix_operator_prints_once() {
    for (source, expected) in [
        (
            "fn(a < b, typeof (((/* k */ /* @__PURE__ */ c > (d))!).m));",
            "fn(a < b, typeof (/* k */ ((/* @__PURE__ */ c > d)!).m));",
        ),
        (
            "fn(a < b, typeof (((/* k */\nc > (d))!).m));",
            "fn(a < b, typeof (/* k */ ((c > d)!).m));",
        ),
        (
            "fn(a < b, -(((/* @__PURE__ */\nc > d)!).m));",
            "fn(a < b, -(/* @__PURE__ */ ((c > d)!).m));",
        ),
        (
            "fn(a < b, -(((/* k */\nc > d)!)()));",
            "fn(a < b, -(/* k */ ((c > d)!)()));",
        ),
        (
            "fn(-(((/* k */ /* @__PURE__ */ c < d)!)[0]), e > (f, g));",
            "fn(-(/* k */ ((/* @__PURE__ */ c < d)!)[0]), e > (f, g));",
        ),
        // Outside a region the shells go, and the comment leads what is left.
        (
            "x = typeof (/* k */ ((/* @__PURE__ */ c > (d))!).m);",
            "x = typeof (/* k */ (/* @__PURE__ */ c > d)!.m);",
        ),
        (
            "x = -(((/* @__PURE__ */\nc + d)!).m);",
            "x = -(/* @__PURE__ */ (c + d)!.m);",
        ),
        (
            "x = -(((/* k */\nc + d)!).m);",
            "x = -(/* k */ (c + d)!.m);",
        ),
        // The pair around a callee, its shell below another the prefix operator keeps.
        (
            "fn(a < b, !(/* k */ (x as T).get((v) => v > 1))!(y));",
            "fn(a < b, !(/* k */ ((x as T).get((v) => v > 1))!(y)));",
        ),
        (
            "fn(a < b, ((/* k */ (1).m(c > d))!(x)));",
            "fn(a < b, /* k */ (((1).m(c > d))!(x)));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_run_leading_a_paired_test_stands_ahead_of_the_pair() {
    assert_eq!(
        stable("fn(a < b, ((/* k */ (c > d)) && e) ? 1 : 2);"),
        "fn(a < b, /* k */ ((c > d) && e) ? 1 : 2);"
    );
}

#[test]
fn a_for_header_sequence_keeps_the_pair_around_an_in() {
    // The sequence's pair already fences the `in` from the header, so the region's pair is
    // the only one there and prints once.
    for source in [
        "for (x = fn(a < b, (m, (y in (c > d)))); ;) {}",
        "for (let x = (a < b, (y in (c > d))); ;) {}",
        "for (x = (a < b, y in (c > d)); ;) {}",
        "for (x = fn(a < b, (y in (c > d))); ;) {}",
    ] {
        assert_eq!(stable(source), source);
    }
}

#[test]
fn an_import_breaks_around_options_led_by_a_block_of_several_lines() {
    // Outside a region too: the block breaks the list and leaves the chain behind it whole,
    // as at any call's argument.
    assert_eq!(
        stable("import(a, /* k\n */ b + c + d);"),
        "import(\n\ta,\n\t/* k\n\t */ b + c + d\n);"
    );
    assert_eq!(
        stable("fn(a, /* k\n */ b + c + d);"),
        "fn(\n\ta,\n\t/* k\n\t */ b + c + d\n);"
    );
}

#[test]
fn an_assignment_chain_and_a_nested_alternate_keep_the_pair() {
    // The two positions that print a nested node of their own kind without its pair: an
    // assignment chain's link and a conditional's alternate.
    for source in [
        "fn(p = q = (r = a < b), c > (d, e));",
        "fn(p = (q = r = a < b), c > (d, e));",
        "fn(p = q += (r = a < b), c > (d, e));",
        "fn(p = (q = a < b), c > (d, e));",
        "fn(a < b, p = q = (r = c > (d, e)));",
        "fn(x ? y : (z ? w : a < b), c > (d, e));",
        "fn(a < b, x ? y : (z ? w : c > (d, e)));",
        "x = [x ? y : (z ? w : a < b), c > (d, e)];",
        "new Cls(x ? y : (z ? w : a < b), c > (d, e));",
        "assert(ok ? true : (strict ? lo <= hi : lo < hi), max > (hi - lo) / 2);",
    ] {
        assert_eq!(stable(source), source);
    }
    assert!(
        stable("fn(x ? y : // k\n(z ? w : a < b), c > (d, e));").contains("(z ? w : a < b)"),
        "the alternate behind a line comment keeps its pair"
    );
}

#[test]
fn a_curried_call_ending_in_a_callback_keeps_the_pair() {
    for (source, expected) in [
        (
            "foo()((a < b), c > (d, e), () => { g(); });",
            "foo()((a < b), c > (d, e), () => {\n\tg();\n});",
        ),
        (
            "foo()(a < b, (c > d), function () { g(); });",
            "foo()(a < b, (c > d), function () {\n\tg();\n});",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_run_leading_a_paired_nested_alternate_prints_once() {
    // The branch's gap prints a comment up to the nested test's own first token, so the pair
    // around the nested conditional claims only what lies past it.
    for (source, expected) in [
        (
            "fn(a < b, y ? z : ((/* k */ (c > d)) ? p : q));",
            "fn(a < b, y ? z : /* k */ ((c > d) ? p : q));",
        ),
        (
            "fn(y ? z : ((/* k */ (a < b)) ? p : q), c > d());",
            "fn(y ? z : /* k */ ((a < b) ? p : q), c > d());",
        ),
        (
            "fn(a < b, y ? z : ((/* k */ (c > d) && r) ? p : q));",
            "fn(a < b, y ? z : /* k */ (((c > d) && r) ? p : q));",
        ),
        (
            "fn(a < b, y ? z : ((// k\n(c > d)) ? p : q));",
            "fn(\n\ta < b,\n\ty\n\t\t? z\n\t\t: // k\n\t\t\t((c > d) ? p : q)\n);",
        ),
    ] {
        let output = stable(source);
        assert_eq!(output, expected, "{source}");
        assert_eq!(output.matches('k').count(), 1, "{source}: {output}");
    }
}

#[test]
fn a_last_arrow_argument_hugs_inside_its_kept_pair() {
    // The pair holds in every layout the last argument takes, so the line it is measured on
    // is the line it prints on.
    let wide = "limitValueForTheCurrentRow > (lowerBoundary + upperBoundary) / 2";
    for (name, columns) in [("v", 100), ("v1", 101), ("v12", 102)] {
        let flat = format!("useMemo(lo < h, ((v) => pick({name}, {wide})));");
        assert_eq!(flat.len(), columns);
        let broken = format!("useMemo(lo < h, ((v) =>\n\tpick({name}, {wide})\n));");
        assert_eq!(stable(&flat), if columns == 100 { flat } else { broken });
    }
    let long = "limitValueForTheCurrentRow > (lowerBoundary + upperBounds) / 2 ? value : other1";
    for (head, tail) in [("useMemo(", ""), ("new Memo(", ""), ("o.memo(", ".z()")] {
        assert_eq!(
            stable(&format!("{head}lo < hi, ((v) => {long})){tail};")),
            format!("{head}lo < hi, ((v) =>\n\t{long}\n)){tail};")
        );
    }
    for source in [
        "fn(a < b, (() => ({ k: c > d })));",
        "fn(a < b, (() => [c > d]));",
        "new C(a < b, (() => ({ k: c > d })));",
        "o.fn(a < b, (() => ({ k: c > d }))).z();",
        "fn(a < b, (() => (x) => ({ k: c > d })));",
    ] {
        assert_eq!(stable(source), source);
    }
    let key = "k".repeat(70);
    assert_eq!(
        stable(&format!("fn(a < b, (() => ({{ {key}: c > d, e: 1 }})));")),
        format!("fn(a < b, (() => ({{\n\t{key}: c > d,\n\te: 1\n}})));")
    );
}

#[test]
fn a_pair_of_the_printers_own_leaves_a_leading_comment_inside() {
    // No region: a comment in a stripped shell at the operand's edge stays on the operand the
    // author put it on.
    for (source, expected) in [
        (
            "const total = base + ((/* tax */ (price * rate)) || 0);",
            "const total = base + (/* tax */ price * rate || 0);",
        ),
        (
            "x = ready && ((/* cached */ (a + b)) ? p : q);",
            "x = ready && (/* cached */ a + b ? p : q);",
        ),
        (
            "x = width - ((/* px */ (a * b)) - c);",
            "x = width - (/* px */ a * b - c);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_block_of_several_lines_stays_in_the_inner_of_two_kept_pairs() {
    // The operand owns the block, and the inner pair holds it, not the outer one.
    assert_eq!(
        stable("fn(a < b, ((/* k\n */ i, x) ? (u > v) : w));"),
        "fn(\n\ta < b,\n\t((/* k\n\t */ i, x)\n\t\t? (u > v)\n\t\t: w)\n);"
    );
    // Outside the kept pair's own groups, so its operators do not break for it.
    assert_eq!(
        stable("fn(c >> ((/* k\n */ x >= d) < (l < o)), a > b);"),
        "fn(\n\tc >>\n\t\t(/* k\n\t\t */ x >= d < (l < o)),\n\ta > b\n);"
    );
    for (tail, printed) in [
        ("== 1", "==\n\t\t1"),
        ("&& e", "&& e"),
        ("? p : q", "\n\t\t? p\n\t\t: q"),
        (".m", ".m"),
    ] {
        let glue = if tail.starts_with('.') || printed.starts_with('\n') {
            ""
        } else {
            " "
        };
        assert_eq!(
            stable(&format!("fn(a < b, ((/*\n * k\n */ c > d) {tail}));")),
            format!("fn(\n\ta < b,\n\t((/*\n\t * k\n\t */ c > d){glue}{printed})\n);")
        );
    }
}

#[test]
fn a_kept_arrow_pair_closes_below_a_body_a_line_comment_drops() {
    // The `//` leads the body from a stripped shell in it, or from the `=>`'s own gap.
    for (source, expected) in [
        (
            "fn(a < b, ((q) => ((// k\nc > d) ? y : z)));",
            "fn(a < b, ((q) =>\n\t// k\n\t((c > d) ? y : z)\n));",
        ),
        (
            "fn(a < b, ((q) => // k\n((c > d) ? y : z)));",
            "fn(a < b, ((q) => // k\n\t((c > d) ? y : z)\n));",
        ),
        (
            "o.p.fn(a < b, ((q) => ((// k\nc > d)())));",
            "o.p.fn(a < b, ((q) =>\n\t// k\n\t((c > d)())\n));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

/// Heads whose grouping pair decides what a construct around them binds to, `@` standing for
/// the shell and each holding a `>` in a list or an operand of its own.
const HEADS: &[&str] = &[
    "(g(c > d))",
    "((g(c > d)))",
    "(h.g(c > d))",
    "(g(c > d).m)",
    "(o[c > d])",
    "(o[c > d]())",
    "(import(c > d))",
    "(g`${c > d}`)",
    "(g(c > d)!)",
    "(q?.g(c > d))",
    "(q?.[c > d])",
    "(new g(c > d))",
    "(new g(c > d).m)",
    "((c > d).m)",
    "((c > d).m())",
    "((c > d)())",
    "((c > d)!)",
    "((c > d) as T)",
    "(<T>g(c > d))",
    "(g<T>(c > d))",
    "((x) => c > d)",
    "(async () => c > d)",
    "(function (x = c > d) {})",
    "(class extends g(c > d) {})",
    "({ k: c > d })",
    "([c > d])",
    "(await g(c > d))",
    "(-g(c > d))",
    "(typeof g(c > d))",
    "(x = c > d)",
    "(e, g(c > d))",
    "(g(c > d) + e)",
    "(g(c > d) ?? e)",
    "(c > d && e)",
    "(e ? f : c > d)",
    "(x in g(c > d))",
    "(o[c > d]++)",
    "(c > d)",
];

/// Constructs that read the shell of the head they stand on.
const AROUND: &[&str] = &[
    "@",
    "new @(y)",
    "new @",
    "new @.m(y)",
    "new @.m",
    "new @[0](y)",
    "new @!(y)",
    "new @!.m(y)",
    "new @`t`(y)",
    "new @.m`t`(y)",
    "new @<T>(y)",
    "new @.m.n(y).k",
    "new (@.m)(y)",
    "new (@.m(y))(z)",
    "new (new @(y))(z)",
    "@.m",
    "@.m()",
    "@?.m.n",
    "(@?.m).n",
    "(@?.m)()",
    "@[0]",
    "@(y).m",
    "@!",
    "@!.m",
    "@!!",
    "@`t`",
    "@.m`t`",
    "@<T>",
    "@<T>(y)",
    "(@<T>).m",
    "class extends @ {}",
    "class extends @.m {}",
    "class extends @<T> {}",
    "class { [@] = 1 }",
    "await @",
    "await @.m",
    "typeof @",
    "typeof @.m",
    "-@",
    "!@.m",
    "@ ** 2",
    "2 ** @",
    "@ as T",
    "(@ as T).m",
    "<T>@",
    "@ + e",
    "e / @",
    "@ && e",
    "e ?? @.m",
    "@ ? e : f",
    "e ? f : @",
    "() => @",
    "() => @.m",
    "(x) => @`t`",
    "x = @",
    "[...@]",
    "{ k: @ }",
    "`${@}`",
    "e in @",
];

#[test]
fn a_head_binds_as_written_in_a_region() {
    let (mut moved, mut checked) = (Vec::new(), 0);
    for (position, opener) in [
        ("fn(a < b, @);", false),
        ("for (let i = (a < b, @); ; ) {}", false),
        ("fn(@, c > (d, e));", true),
        ("export default (@, c > (d, e));", true),
    ] {
        for around in AROUND {
            for head in HEADS {
                // An optional chain's shell ahead of a `?.`, or of a `!` nothing follows, is
                // redundant: both spellings stop at the same nullish values.
                if head.starts_with("(q?.") && (around.contains("@?.") || *around == "@!") {
                    continue;
                }
                let mut element = around.replace('@', head);
                if opener {
                    element = element.replace("c > d", "c < d");
                }
                let source = position.replace('@', &element);
                // A shell some constructs may not hold (`2 ** (x) => …`) is no source.
                if tsv_ts::parse_to_json(&source).is_err() {
                    continue;
                }
                checked += 1;
                let output = tsv_ts::format(&source).unwrap();
                if tsv_ts::parse_to_json(&output).is_err() || tree(&source) != tree(&output) {
                    moved.push(format!("{source} -> {output}"));
                }
            }
        }
    }
    assert!(checked > 8000, "only {checked} sources parsed");
    assert!(moved.is_empty(), "moved:\n{}", moved.join("\n"));
}

#[test]
fn a_pair_behind_the_regions_shift_stays() {
    // tsc reads what a `<<` leads as a function type's type parameters, a name each, and a `(`
    // among them as that type's parameter list.
    for (source, expected) in [
        // Around a member that opens on a kept pair, however many the author wrote.
        (
            "fn(a << ((c).d), e > (f, g));",
            "fn(a << ((c).d), e > (f, g));",
        ),
        (
            "fn(a << (((c).d)), e > (f, g));",
            "fn(a << ((c).d), e > (f, g));",
        ),
        (
            "fn(a << b, ((c).d!), e > (f, g));",
            "fn(a << b, ((c).d!), e > (f, g));",
        ),
        // Around a name, the one pair; two print none.
        (
            "fn(a << (b), (h), (c).d, e > (f, g));",
            "fn(a << (b), (h), (c).d, e > (f, g));",
        ),
        (
            "fn((a << (b)), (c).d, e > (f, g));",
            "fn((a << (b)), (c).d, e > (f, g));",
        ),
        ("fn(a << ((b)), e > (f, g));", "fn(a << b, e > (f, g));"),
        (
            "fn(a << b, ((h)), e > (f, g));",
            "fn(a << b, h, e > (f, g));",
        ),
        // Outside a region the pair strips.
        ("fn(a << (b), (h));", "fn(a << b, h);"),
        (
            "fn(a < 1 + b, (h), e > (f, g));",
            "fn(a < 1 + b, h, e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_pair_only_the_regions_shift_reads_follows_the_ones_ahead_of_it() {
    for (source, expected) in [
        // The `<<` may end a longer element: what follows stands behind it all the same.
        (
            "fn(y || a << (b), (h), (c).d, e > (f, g));",
            "fn(y || a << (b), (h), (c).d, e > (f, g));",
        ),
        (
            "fn((x) => a << (b), (h), (c).d, e > (f, g));",
            "fn((x) => a << (b), (h), (c).d, e > (f, g));",
        ),
        (
            "fn(x = a << (b), (h), (c).d, e > (f, g));",
            "fn(x = a << (b), (h), (c).d, e > (f, g));",
        ),
        (
            "fn(q ? z : a << (b), (h), (c).d, e > (f, g));",
            "fn(q ? z : a << (b), (h), (c).d, e > (f, g));",
        ),
        // A default's value, and the operand of an angle-bracket assertion, open a type too.
        (
            "fn(a << b, y = ((c).d), e > (f, g));",
            "fn(a << b, y = ((c).d), e > (f, g));",
        ),
        (
            "fn(a << b, <T>((c).d), e > (f, g));",
            "fn(a << b, <T>((c).d), e > (f, g));",
        ),
        // Two pairs around a member's object print none: one would open a parameter list.
        (
            "fn(a << ((null)).d, e > (f, g));",
            "fn(a << null.d, e > (f, g));",
        ),
        (
            "fn(a << b, ((h)).d, e > (f, g));",
            "fn(a << b, h.d, e > (f, g));",
        ),
        // Behind a pair that strips, the ones after it strip.
        (
            "fn(a << ((b)), (h), e > (f, g));",
            "fn(a << b, h, e > (f, g));",
        ),
        (
            "fn(a << ((b)), y = (c).d[0] > (f, g));",
            "fn(a << b, y = c.d[0] > (f, g));",
        ),
        (
            "f < (h).d << ((h)!) < C >> (f, g);",
            "f < (h).d << h! < C >> (f, g);",
        ),
        // One the position prints reads the same however it was written.
        (
            "fn(a << 1 + b, (h), e > (f, g));",
            "fn(a << (1 + b), (h), e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_member_shell_behind_the_closer_strips() {
    // The `(` it would put behind the `>` commits the type arguments, once the body ahead
    // prints as a type literal or the pair ahead strips.
    for (source, expected) in [
        (
            "fn(a < b, () => { (d)(h) }, f > (c).d);",
            "fn(\n\ta < b,\n\t() => {\n\t\td(h);\n\t},\n\tf > c.d\n);",
        ),
        (
            "fn(a < b, () => { (d)(h).e }, f > (c)[0] || y);",
            "fn(\n\ta < b,\n\t() => {\n\t\td(h).e;\n\t},\n\tf > c[0] || y\n);",
        ),
        (
            "fn(a < b, () => { (d)(h) }, f > ((c).d));",
            "fn(\n\ta < b,\n\t() => {\n\t\td(h);\n\t},\n\tf > c.d\n);",
        ),
        (
            "fn(a << c, (b(h)), e > (c).d);",
            "fn(a << c, b(h), e > c.d);",
        ),
        // A pair its object needs prints, and so does the shell inside one that stays.
        (
            "fn(a << c, (b(h)), e > (c | d).e);",
            "fn(a << c, b(h), e > (c | d).e);",
        ),
        (
            "fn(a < b, 1 + 2, e > ((c).d < h));",
            "fn(a < b, 1 + 2, e > ((c).d < h));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_member_shell_with_a_reading_of_its_own_strips() {
    for (source, expected) in [
        // `import.meta` is no type, so the pair is what would open one.
        (
            "fn(a < (import.meta).d, e > (f, g));",
            "fn(a < import.meta.d, e > (f, g));",
        ),
        // The pair sealing an optional chain is the chain's.
        (
            "fn(a < b, ((c?.d)!).e(), e > (f, g));",
            "fn(a < b, (c?.d)!.e(), e > (f, g));",
        ),
        // A pair the head needs holds the comment in it.
        (
            "fn(a < b, typeof (x => x /* k */)().d, e > (f, g));",
            "fn(a < b, typeof (x => x /* k */)().d, e > (f, g));",
        ),
        (
            "fn(a < b, class extends ((() => B /* k */)().I) {}, e > (f, g));",
            "fn(a < b, class extends ((() => B /* k */)().I) {}, e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_comment_leading_a_shell_a_pair_opens_on_prints_ahead_of_the_pair() {
    for (source, expected) in [
        (
            "fn(a < b && c, class extends (/* k */ ((c.d).e).f) {}, e > (f, g));",
            "fn(a < b && c, class extends /* k */ (((c.d).e).f) {}, e > (f, g));",
        ),
        // In a shell of a member's object the comment stays.
        (
            "fn(a < b && c, class extends ((/* k */ (c.d).e).f) {}, e > (f, g));",
            "fn(a < b && c, class extends ((/* k */ (c.d).e).f) {}, e > (f, g));",
        ),
        (
            "fn(a << b, e >> ((/* k */ (h).d) + 1));",
            "fn(a << b, e >> /* k */ ((h).d + 1));",
        ),
        // Outside a region, ahead of a pair the shell's own text needs.
        (
            "class A extends ((/* k */ (c | d).e) + 1) {}",
            "class A extends /* k */ ((c | d).e + 1) {}",
        ),
        (
            "class A extends ((/* k */\n(c | d).e) + 1) {}",
            "class A extends /* k */ ((c | d).e + 1) {}",
        ),
        (
            "class A extends ((// k\nc | d).e + 1) {\n\tx = 1;\n}",
            "class A extends // k\n\t((c | d).e + 1) {\n\tx = 1;\n}",
        ),
        (
            "class A extends (// k\n(c)).d(k) {\n\tx = 1;\n}",
            "class A extends // k\n\tc.d(k) {\n\tx = 1;\n}",
        ),
        (
            "x = e * ((/* k */ (c | d).e) + 1);",
            "x = e * /* k */ ((c | d).e + 1);",
        ),
        // One a name binds stays beside it.
        (
            "x = e * ((/* k */ (c).e) + 1);",
            "x = e * (/* k */ c.e + 1);",
        ),
        (
            "class A extends ((/* k */ (b).c) || d) {}",
            "class A extends (/* k */ b.c || d) {}",
        ),
        (
            "class A extends ((/* @__PURE__ */ (mixin))(B) || C) {}",
            "class A extends (/* @__PURE__ */ mixin(B) || C) {}",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_member_shell_ahead_of_a_bracket_holds_the_comment_behind_its_object() {
    // tsv's own parse refuses a list with the `[` on the next line, which is where a comment
    // that ends its line would put it past the `)`.
    for (source, expected) in [
        (
            "fn(a < b, (c // k\n)[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t(\n\t\tc // k\n\t)[d + 1],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, (c /* k\n */)[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t(\n\t\tc /* k\n\t\t */\n\t)[d + 1],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, (c\n/* k */)[d + 1], e > (f, g));",
            "fn(a < b, (c /* k */)[d + 1], e > (f, g));",
        ),
        (
            "fn(a < b, ((c // j\n) // k\n)[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t(\n\t\tc // j\n\t\t// k\n\t)[d + 1],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, (c // k\n) /* j */[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t(\n\t\tc // k\n\t) /* j */[d + 1],\n\te > (f, g)\n);",
        ),
        // A pair the object's kind needs, the comment in a shell that strips inside it.
        (
            "fn(a < b, (c | (d // k\n))[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t(\n\t\tc | d // k\n\t)[d + 1],\n\te > (f, g)\n);",
        ),
        // One an arrow body's leftmost object or class would print.
        (
            "fn(a < b, () => ({ k: c } // k\n)[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t() =>\n\t\t(\n\t\t\t{ k: c } // k\n\t\t)[d + 1],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, () => (@dec class {} /* k */)[d + 1], e > (f, g));",
            "fn(\n\ta < b,\n\t() =>\n\t\t(\n\t\t\t@dec\n\t\t\tclass {} /* k */\n\t\t)[d + 1],\n\te > (f, g)\n);",
        ),
        // Ahead of a `.` an object that is no name keeps no pair but the one its position
        // needs, and the comment prints past that.
        (
            "fn(a < 1 + b, () => ({ k: c } /* k */).d, e > (f, g));",
            "fn(a < 1 + b, () => ({ k: c }) /* k */.d, e > (f, g));",
        ),
        // Behind the closer the pair strips, and a sequence prints the one it needs.
        (
            "fn(a << c, (b(h)), e > (c /* k */)[d]);",
            "fn(a << c, b(h), e > c /* k */[d]);",
        ),
        // An optional chain's pair is its own, sealed by a `!` or not.
        (
            "fn(a << ((c?.d)! /* k */)[0], e > (f, g));",
            "fn(a << (c?.d)! /* k */[0], e > (f, g));",
        ),
        (
            "fn(a << ((c?.[0] /* k */)['s']), (h)[d], e > (f, g));",
            "fn(a << ((c?.[0] /* k */)['s']), (h)[d], e > (f, g));",
        ),
        (
            "fn(a < b, (c, d /* k */)[d + 1], e > (f, g));",
            "fn(a < b, (c, d) /* k */[d + 1], e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_lookup_on_a_kept_member_shell_stays_on_its_line() {
    // A chain breaks ahead of the lookup on a parenthesized head, a line tsv's own parse
    // refuses as the list.
    let block = "(() => {\n\t\th;\n\t})\n\t\t.e()\n\t\t.e(k)\n\t\t.g()";
    for head in [
        "(c.d)[d]",
        "(c)[d][e]",
        "(c.d)[d][0]",
        "(c.d)[d]!",
        "(c.d) /* k */[d]",
    ] {
        assert_eq!(
            stable(&format!(
                "fn(a < b, {head}(() => {{ h }}).e().e(k).g(), e > (f, g));"
            )),
            format!("fn(\n\ta < b,\n\t{head}{block},\n\te > (f, g)\n);"),
            "{head}"
        );
    }
    // Behind a call the chain breaks as anywhere, and so does one sealed optional chain heads,
    // no type with its pair or without.
    for (source, expected) in [
        (
            "fn(a < b, (c)[d](k)[e](() => { h }).e(k).g(), e > (f, g));",
            "fn(\n\ta < b,\n\t(c)[d](k)\n\t\t[e](() => {\n\t\t\th;\n\t\t})\n\t\t.e(k)\n\t\t.g(),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, (c?.d)[d](() => { h }).e(k).g(), e > (f, g));",
            "fn(\n\ta < b,\n\t(c?.d)\n\t\t[d](() => {\n\t\t\th;\n\t\t})\n\t\t.e(k)\n\t\t.g(),\n\te > (f, g)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_member_shell_stays_around_the_head_of_a_type_alone() {
    for source in [
        "fn(a < (c.d).e, f > (g, h));",
        "fn(a < (null).d, e > (f, g));",
        "fn(a < (true).d, e > (f, g));",
        "fn(a < (import('x')).d, e > (f, g));",
        "class A extends B {\n\tx = fn(a < (super.x).d, e > (f, g));\n}",
    ] {
        assert_eq!(stable(source), source);
    }
    // Any other object ends the type at the `.` behind it, bare or not.
    for (object, bare) in [
        ("(this)", "this"),
        ("(h(c))", "h(c)"),
        ("(c!)", "c!"),
        ("(c[0])", "c[0]"),
        ("([c])", "[c]"),
        ("(new C())", "new C()"),
        ("(/x/g)", "/x/g"),
    ] {
        assert_eq!(
            stable(&format!("fn(a < {object}.d, e > (f, g));")),
            format!("fn(a < {bare}.d, e > (f, g));")
        );
    }
    assert_eq!(
        stable("fn(a < b, (c!).d, e > (f, g));"),
        "fn(a < b, c!.d, e > (f, g));"
    );
}

#[test]
fn a_comment_in_a_kept_member_shell_makes_no_cast() {
    for (source, expected) in [
        // It stays in the pair, glued to the object.
        (
            "fn(a < (/** @type {T} */\nc).d, e > (f, g));",
            "fn(a < (/** @type {T} */ c).d, e > (f, g));",
        ),
        (
            "fn(a < b && c, 1 + (/** @type {T} */\nc)[0], e > (f, g));",
            "fn(a < b && c, 1 + (/** @type {T} */ c)[0], e > (f, g));",
        ),
        (
            "fn(a < (/* j */\n/** @type {T} */\nc /* k */).d, e > (f, g));",
            "fn(a < (/* j */ /** @type {T} */ c /* k */).d, e > (f, g));",
        ),
        (
            "fn(a < (// k\nc).d, e > (f, g));",
            "fn(\n\ta <\n\t\t( // k\n\t\t\tc\n\t\t).d,\n\te > (f, g)\n);",
        ),
        (
            "fn(a < (/* k\n */ (c)).d, e > (f, g));",
            "fn(\n\ta <\n\t\t(/* k\n\t\t */ c).d,\n\te > (f, g)\n);",
        ),
        // One ahead of the pair's comma, on a line of its own, stays ahead of it.
        (
            "[q << null.d!\n/** @type {T} */ , (k)['s'], e > [f]];",
            "[q << null.d! /** @type {T} */, (k)['s'], e > [f]];",
        ),
        (
            "fn(q << 1\n/* j */\n/** @type {T} */\n, (k).s + 1, e > [f]);",
            "fn(q << 1 /* j */ /** @type {T} */, (k).s + 1, e > [f]);",
        ),
        (
            "[q << 1, , r\n/** @type {T} */\n, , (k).s, e > [f]];",
            "[q << 1, , r /** @type {T} */, , (k).s, e > [f]];",
        ),
        // Where it cannot, the pair strips.
        (
            "fn(q << 1 // j\n/** @type {T} */\n, (k).s, e > [f]);",
            "fn(\n\tq << 1, // j\n\t/** @type {T} */\n\tk.s,\n\te > [f]\n);",
        ),
        (
            "fn(1 < (q?.[0]\n/** @type {T} */\n), (k).d!, e > [f]);",
            "fn(\n\t1 < q?.[0],\n\t/** @type {T} */\n\tk.d!,\n\te > [f]\n);",
        ),
        // So does a pair behind a `<<`, whose comment prints ahead of it.
        (
            "fn(a << (q)['s'], (/** @type {T} */\nz), e > (f).g);",
            "fn(a << (q)['s'], /** @type {T} */ z, e > f.g);",
        ),
        (
            "fn(b, /** @type {T} */\n(c), a << (q)['s'], e > (f).g);",
            "fn(b, /** @type {T} */ (c), a << (q)['s'], e > f.g);",
        ),
        (
            "fn(a << b\n/** @type {T} */, (c), e > (f, g));",
            "fn(a << b /** @type {T} */, (c), e > (f, g));",
        ),
        (
            "x = [a << (b)[0]\n/** @type {T} */, ((y = null)[0]), e > (f, g)];",
            "x = [a << (b)[0] /** @type {T} */, ((y = null)[0]), e > (f, g)];",
        ),
        (
            "x = [null << (new C\n/** @type {T} */\n) < q, (null).d(k), e >> f];",
            "x = [\n\tnull << new C() < q,\n\t/** @type {T} */\n\tnull.d(k),\n\te >> f\n];",
        ),
        (
            "fn(a << b, (/** @type {T} */\n(c).d), e > (f, g));",
            "fn(a << b, /** @type {T} */ (c).d, e > (f, g));",
        ),
        // Or one ahead of a call's `(`, which prints inside it.
        (
            "fn /** @type {T} */\n((c).d << a, e > (f, g));",
            "fn(/** @type {T} */ c.d << a, e > (f, g));",
        ),
        // Any other comment still leads the element it is written ahead of.
        (
            "fn(q << 1\n/* k */ , (k).s, e > [f]);",
            "fn(q << 1, /* k */ (k).s, e > [f]);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn an_optional_link_runs_on_into_the_chain_ahead_of_an_arrow_body() {
    // The author's pair strips, so nothing behind the `>` commits the list.
    let output = tsv_ts::format("fn(a < b, () => { const d = 1; }, e > (h?.i)?.j);")
        .expect("the case formats");
    assert!(output.contains("\ta < b,"), "{output}");
    assert!(output.contains("e > h?.i?.j"), "{output}");
}

#[test]
fn a_comment_ahead_of_a_sequences_first_comparison_stays_in_the_added_pair() {
    // The next pass reads one ahead of the pair as the whole sequence's.
    for head in ["a << 1", "a < b"] {
        assert_eq!(
            stable(&format!(
                "/* k\n */ {head}, () => {{ const d = 1; }}, e > (f, g);"
            )),
            format!("((/* k\n */ {head}),\n\t() => {{\n\t\tconst d = 1;\n\t}},\n\te > (f, g));")
        );
    }
}

#[test]
fn a_comment_in_a_sequences_kept_pair_prints_once() {
    // Ahead of the sequence's own pair, claimed there or further out, and nowhere else.
    for (source, expected) in [
        (
            "x = ((/* k */ (c).d).e < h.f(), e > (f, g));",
            "x = /* k */ (((c).d).e < h.f(), e > (f, g));",
        ),
        (
            "((/* k */\nd).f < h.c(), e > (f, g));",
            "/* k */\n((d).f < h.c(), e > (f, g));",
        ),
        (
            "((/* k */ (c)).d < h.f(), e > (f, g));",
            "/* k */ ((c).d < h.f(), e > (f, g));",
        ),
        (
            "x = ((/* k */ (c).d).e < h.f(), e > (f, g)) + 1;",
            "x = /* k */ (((c).d).e < h.f(), e > (f, g)) + 1;",
        ),
        (
            "x = ((/* k */ (c).d).e < h.f(), e > (f, g))[0];",
            "x = /* k */ (((c).d).e < h.f(), e > (f, g))[0];",
        ),
        // One a name binds stays beside it.
        (
            "x = ((/* k */ d).f < h.c(), e > (f, g));",
            "x = ((/* k */ d).f < h.c(), e > (f, g));",
        ),
    ] {
        let output = stable(source);
        assert_eq!(output, expected, "{source}");
        assert_eq!(stable(&output), expected, "a third pass: {source}");
    }
    let expected =
        "<script lang=\"ts\"></script>\n\n{#if /* k */ (((c).d).e < h.f(), e > (f, g))}x{/if}";
    let mut source =
        "<script lang=\"ts\"></script>\n{#if ((/* k */ (c).d).e < h.f(), e > (f, g))}x{/if}"
            .to_owned();
    for _ in 0..3 {
        source = tsv_svelte::format(&source).expect("the component formats");
        assert_eq!(source.trim_end(), expected);
    }
}

#[test]
fn a_number_heading_a_chain_behind_a_shift_prints_bare() {
    for (source, expected) in [
        // The operand of the `<<`, and in a pair of the author's.
        (
            "fn(a << 1 .d, (k << l), e > (f, g));",
            "fn(a << 1..d, (k << l), e > (f, g));",
        ),
        ("fn(a << (1!.d), e > f);", "fn(a << (1!.d), e > f);"),
        (
            "fn(a << 1!.d, (c).d, e > (f, g));",
            "fn(a << 1!.d, (c).d, e > (f, g));",
        ),
        (
            "fn(a << 1!(), (e).i > (f, g));",
            "fn(a << 1!(), (e).i > (f, g));",
        ),
        // The elements behind it, the closer's own included.
        (
            "fn(a << b, 1!.d, (h)[d], e > (f, g));",
            "fn(a << b, 1!.d, (h)[d], e > (f, g));",
        ),
        (
            "fn(a << b, k, 1.5.d, e > (f, g));",
            "fn(a << b, k, 1.5.d, e > (f, g));",
        ),
        ("fn(a << b, 1 .d > (f, g));", "fn(a << b, 1..d > (f, g));"),
        // A `<<` past the one that opens the region.
        (
            "fn(a < b, c << 1 .d, e > (f, g));",
            "fn(a < b, c << 1..d, e > (f, g));",
        ),
        // Behind an assertion's `>`.
        (
            "fn(a < b, <T>1 .d, e > (f, g));",
            "fn(a < b, <T>1..d, e > (f, g));",
        ),
        // The author's pair stays.
        ("fn(a << (1).d, e > f);", "fn(a << (1).d, e > f);"),
        ("fn(a << b, (1)!.d, e > f);", "fn(a << b, (1)!.d, e > f);"),
        // No other head's pair is left out.
        (
            "fn(a << function () {}(), e > f);",
            "fn(a << (function () {})(), e > f);",
        ),
        // Behind a `<` alone, and in no region, the pair prints.
        (
            "fn(a < b, 1 .d, e > (f, g));",
            "fn(a < b, (1).d, e > (f, g));",
        ),
        ("fn(a << 1 .d, e);", "fn(a << (1).d, e);"),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_pair_the_printer_adds_counts_as_written() {
    for (source, expected) in [
        // Around an optional chain it ends.
        (
            "fn(a << (c?.d).e, (e).i > (f, g));",
            "fn(a << (c?.d).e, (e).i > (f, g));",
        ),
        // Around the comparison whose right operand is an assertion.
        ("fn(a << b, (c).d > <T>e);", "fn(a << b, (c.d > <T>e));"),
        // Around the comparison the closer chains onto, which keeps the pairs it opens on.
        (
            "fn(1 < a, (k).z < (c).d > (f, g));",
            "fn(1 < a, ((k).z < (c).d) > (f, g));",
        ),
        (
            "fn(1 < a, (k).z < (b).e < (c).d > (f, g));",
            "fn(1 < a, ((k).z < (b).e < (c).d) > (f, g));",
        ),
        (
            "fn(1 << a, ((k).z < (c).d) > (f, g));",
            "fn(1 << a, ((k).z < (c).d) > (f, g));",
        ),
        // A name behind an assertion's `>` is no parameter list.
        (
            "fn(a << b, <T>(c), e > (f, g));",
            "fn(a << b, <T>c, e > (f, g));",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_comparison_takes_a_pair_where_its_index_folds_onto_a_type() {
    // No type runs on to a `[` on the next line, and the member chain folds the break.
    for (source, expected) in [
        (
            "fn(a < c.d\n[0], e > (f, g));",
            "fn((a < c.d[0]), e > (f, g));",
        ),
        // As an authored pair does, it hides a blank line past it, but for a comment's.
        (
            "fn(a < c.d\n[0],\n\ne > (f, g));",
            "fn((a < c.d[0]), e > (f, g));",
        ),
        (
            "fn(a < c.d\n[0]\n\n, e > (f, g));",
            "fn((a < c.d[0]), e > (f, g));",
        ),
        (
            "fn(a < c.d\n[0], // k\n\ne > (f, g));",
            "fn(\n\t(a < c.d[0]), // k\n\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c.d\n[0],\n\n// k\ne > (f, g));",
            "fn(\n\t(a < c.d[0]),\n\t// k\n\te > (f, g)\n);",
        ),
        (
            "import(a < c.d\n[0],\n\ne > (f, g));",
            "import((a < c.d[0]), e > (f, g));",
        ),
        (
            "fn(a < c.d\n\n[0][1], e > (f, g));",
            "fn((a < c.d[0][1]), e > (f, g));",
        ),
        (
            "fn(a < (c)\n[0], e > (f, g));",
            "fn((a < (c)[0]), e > (f, g));",
        ),
        (
            "fn(a < c /* k */\n[0], e > (f, g));",
            "fn((a < c /* k */[0]), e > (f, g));",
        ),
        (
            "fn(a << c\n[0], e > (f, g));",
            "fn((a << c[0]), e > (f, g));",
        ),
        (
            "x = [y || a < c\n[0], e > (f, g)];",
            "x = [y || (a < c[0]), e > (f, g)];",
        ),
        // The author's pair is the one there is.
        (
            "fn((a < c\n[0]), e > (f, g));",
            "fn((a < c[0]), e > (f, g));",
        ),
        // Every head a type runs on from.
        (
            "fn(a < this\n[0], e > (f, g));",
            "fn((a < this[0]), e > (f, g));",
        ),
        (
            "fn(a < 's'\n[0], e > (f, g));",
            "fn((a < 's'[0]), e > (f, g));",
        ),
        (
            "fn(a < `t`\n[0], e > (f, g));",
            "fn((a < `t`[0]), e > (f, g));",
        ),
        (
            "fn(a < [c]\n[0], e > (f, g));",
            "fn((a < [c][0]), e > (f, g));",
        ),
        (
            "fn(a < import('a')\n[0], e > (f, g));",
            "fn((a < import('a')[0]), e > (f, g));",
        ),
        (
            "fn(a < c.d\n[d.e], e > (f, g));",
            "fn((a < c.d[d.e]), e > (f, g));",
        ),
        // None where something else ends the type, where the break stays or outside a region.
        (
            "fn(a < this.d\n[0], e > (f, g));",
            "fn(a < this.d[0], e > (f, g));",
        ),
        (
            "fn(a < new C()\n[0], e > (f, g));",
            "fn(a < new C()[0], e > (f, g));",
        ),
        (
            "fn(a < c?.d\n[0], e > (f, g));",
            "fn(a < c?.d[0], e > (f, g));",
        ),
        (
            "fn(a < (c + 1)\n[0], e > (f, g));",
            "fn(a < (c + 1)[0], e > (f, g));",
        ),
        (
            "fn(a < c`t`.d\n[0], e > (f, g));",
            "fn(a < c`t`.d[0], e > (f, g));",
        ),
        (
            "fn(a < /r/\n[0], e > (f, g));",
            "fn(a < /r/[0], e > (f, g));",
        ),
        (
            "fn(a < 's'.d\n[0], e > (f, g));",
            "fn(a < 's'.d[0], e > (f, g));",
        ),
        (
            "fn(a < c[0].d\n[0], e > (f, g));",
            "fn(a < c[0].d[0], e > (f, g));",
        ),
        (
            "fn(a < c.d\n[h(d)], e > (f, g));",
            "fn(a < c.d[h(d)], e > (f, g));",
        ),
        (
            "fn(a < c.d\n[d + 1], e > (f, g));",
            "fn(a < c.d[d + 1], e > (f, g));",
        ),
        (
            "fn(a < b, z < (c).d\n[d + 1], e > (f, g));",
            "fn(a < b, z < (c).d[d + 1], e > (f, g));",
        ),
        (
            "fn(a < c\n[0].f, e > (f, g));",
            "fn(a < c[0].f, e > (f, g));",
        ),
        (
            "fn(a < h(c)\n[0], e > (f, g));",
            "fn(a < h(c)[0], e > (f, g));",
        ),
        ("fn(a < c!\n[0], e > (f, g));", "fn(a < c![0], e > (f, g));"),
        (
            "fn(a < c\n[0] + 1, e > (f, g));",
            "fn(a < c[0] + 1, e > (f, g));",
        ),
        (
            "fn(a < c // k\n[0], e > (f, g));",
            "fn(\n\ta <\n\t\tc // k\n\t\t\t[0],\n\te > (f, g)\n);",
        ),
        ("fn(a < c\n[0], e);", "fn(a < c[0], e);"),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}

#[test]
fn a_comment_ahead_of_an_index_tells_whether_its_line_break_stays() {
    for (source, expected) in [
        // The comment is inside a kept pair, whose `)` the `[` folds onto.
        (
            "fn(a < (c\n/* k */)\n[0], e > (f, g));",
            "fn((a < (c /* k */)[0]), e > (f, g));",
        ),
        (
            "fn(a < (c // k\n)\n[0], e > (f, g));",
            "fn(\n\t(a <\n\t\t(\n\t\t\tc // k\n\t\t)[0]),\n\te > (f, g)\n);",
        ),
        (
            "x = (a < (b // k\n)\n[0], e > (f, g)) as T;",
            "x =\n\t((a <\n\t\t(\n\t\t\tb // k\n\t\t)[0]),\n\te > (f, g)) as T;",
        ),
        (
            "fn(a < (c // k\n.d)\n[0], e > (f, g));",
            "fn(\n\t(a <\n\t\t(\n\t\t\tc // k\n\t\t\t\t.d\n\t\t)[0]),\n\te > (f, g)\n);",
        ),
        // What the pair holds need not be a type: tsv's own parse refuses some of these bare.
        (
            "fn(a < ((c // k\n).d)\n[0], e > (f, g));",
            "fn(\n\t(a <\n\t\t(\n\t\t\t(\n\t\t\t\tc // k\n\t\t\t).d\n\t\t)[0]),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < (c // k\n[0] /* j */)\n[1], e > (f, g));",
            "fn(\n\t(a <\n\t\t(\n\t\t\tc // k\n\t\t\t\t[0] /* j */\n\t\t)[1]),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < (c[d + 1] /* k */)\n[0], e > (f, g));",
            "fn((a < (c[d + 1] /* k */)[0]), e > (f, g));",
        ),
        (
            "fn(a < (c | d // k\n)\n[0], e > (f, g));",
            "fn(\n\t(a <\n\t\t(\n\t\t\tc | d // k\n\t\t)[0]),\n\te > (f, g)\n);",
        ),
        // A comment inside the `[…]` breaks the brackets alone.
        (
            "fn(a < 's' /* j */\n[\n/* k */\n'x'], (h /* l */).m() > (f, g));",
            "fn((a < 's' /* j */[/* k */ 'x']), (h /* l */).m() > (f, g));",
        ),
        (
            "fn(a < c\n[\n/* k */\n0], e > (f, g));",
            "fn((a < c[/* k */ 0]), e > (f, g));",
        ),
        (
            "fn(a < c\n[0 // k\n], e > (f, g));",
            "fn(\n\t(a <\n\t\tc[\n\t\t\t0 // k\n\t\t]),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c\n[ // k\n0], e > (f, g));",
            "fn(\n\t(a <\n\t\tc[ // k\n\t\t\t0\n\t\t]),\n\te > (f, g)\n);",
        ),
        // A block ahead of a `.` prints on the object's line, and a frozen lookup as written.
        (
            "fn(a < c\n/* k */\n.d\n[0], e > (f, g));",
            "fn((a < c /* k */.d[0]), e > (f, g));",
        ),
        (
            "fn(a < c /* k\nj */.d\n[0], e > (f, g));",
            "fn(\n\t(a <\n\t\tc\n\t\t\t /* k\nj */.d[0]),\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c\n// prettier-ignore\n.d\n[0], e > (f, g));",
            "fn((a < c\n// prettier-ignore\n.d[0]), e > (f, g));",
        ),
        // No pair where the `[` keeps its line.
        (
            "fn(a < c\n/* k */\n[0], e > (f, g));",
            "fn(\n\ta <\n\t\tc\n\t\t\t/* k */\n\t\t\t[0],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c\n// k\n.d\n[0], e > (f, g));",
            "fn(\n\ta <\n\t\tc\n\t\t\t// k\n\t\t\t.d\n\t\t\t[0],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < (c // k\n)\n/* j */\n[0], e > (f, g));",
            "fn(\n\ta <\n\t\t(\n\t\t\tc // k\n\t\t)\n\t\t\t/* j */\n\t\t\t[0],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c /* k\nj */\n[0], e > (f, g));",
            "fn(\n\ta <\n\t\tc /* k\nj */[0],\n\te > (f, g)\n);",
        ),
        (
            "fn(a < c\n// prettier-ignore\n[0]\n[1], e > (f, g));",
            "fn(a < c\n// prettier-ignore\n[0][1], e > (f, g));",
        ),
        // Nor where the index is no type.
        (
            "fn(a < (c // k\n)\n[d + 1], e > (f, g));",
            "fn(\n\ta <\n\t\t(\n\t\t\tc // k\n\t\t)[d + 1],\n\te > (f, g)\n);",
        ),
    ] {
        assert_eq!(stable(source), expected, "{source}");
    }
}
