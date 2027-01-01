//! A type-argument list is TRIED past its first separator, and where the tokens there
//! spell no list the `<` is the comparison operator
//! (`Parser::parse_type_arguments_or_rewind`, `docs/conformance_svelte_ts.md` §TypeScript
//! Corrections).
//!
//! The lookahead that admits a list grades its first argument and matches delimiters
//! behind its first `,`, so `<b, c + d>(e)` passes it — the tail of two comparisons in
//! comma siblings, which tsc and acorn-typescript both read as comparisons. The
//! oracle-backed body of the rule is fixtures
//! (`expressions/binary/relational_sibling_value_tail`, its Svelte twin under
//! `svelte/expressions`, and the refused side in
//! `relational_sibling_value_tail_refused_svelte_divergence`). What is pinned here is
//! what a fixture cannot hold:
//!
//! - **spellings that are not fixed points** — a redundant pair the printer strips, a
//!   `new` without its argument list;
//! - **rejections line by line** — a `tsv_rejects.txt` fixture verifies its first error
//!   and no more;
//! - **which error is reported** when the list and the operator reading both fail — an
//!   `input_invalid_*` file asserts only that both parsers reject;
//! - **the edges of the rule**: what stays a list, what stays the list's own error, and
//!   how the work is bounded where one tried list stands inside another.

use serde_json::Value;
use std::time::{Duration, Instant};

/// `source` formatted, asserted a fixed point.
fn stable(source: &str) -> String {
    let output = tsv_ts::format(source).expect("the case parses");
    assert_eq!(
        tsv_ts::format(&output).expect("the output reparses"),
        output,
        "not a fixed point: {source}"
    );
    output.trim_end().to_string()
}

/// Every node kind in `source`'s wire, pre-order.
fn node_kinds(source: &str) -> Vec<String> {
    fn walk(node: &Value, out: &mut Vec<String>) {
        match node {
            Value::Object(map) => {
                if let Some(kind) = map.get("type").and_then(Value::as_str) {
                    out.push(kind.to_owned());
                }
                map.values().for_each(|child| walk(child, out));
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, out)),
            _ => {}
        }
    }
    let program = tsv_ts::__private::parse(source).expect("the case parses");
    let json =
        tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(&program, source));
    let mut out = Vec::new();
    walk(&json, &mut out);
    out
}

/// How many type-argument lists `source` holds.
fn type_argument_lists(source: &str) -> usize {
    node_kinds(source)
        .iter()
        .filter(|kind| *kind == "TSTypeParameterInstantiation")
        .count()
}

/// Whether `source` holds a type-argument list anywhere.
fn has_type_arguments(source: &str) -> bool {
    type_argument_lists(source) > 0
}

/// How many binary expressions `source` holds.
fn binary_count(source: &str) -> usize {
    node_kinds(source)
        .iter()
        .filter(|kind| *kind == "BinaryExpression")
        .count()
}

/// `source` prints as `printed`, a fixed point, and reads as comparisons — at least the
/// `<` and the `>` — with no type-argument list, in the source and in the output alike.
#[track_caller]
fn assert_two_comparisons(source: &str, printed: &str) {
    assert_eq!(stable(source), printed, "printed from {source:?}");
    for text in [source, printed] {
        assert!(!has_type_arguments(text), "a list in {text:?}");
        assert!(binary_count(text) >= 2, "two comparisons in {text:?}");
    }
}

fn rejects(source: &str) -> bool {
    tsv_ts::__private::parse(source).is_err()
}

/// The rendered error for `source`: its message line and its `line:col` header.
fn error(source: &str) -> (String, String) {
    let rendered = format!(
        "{:#}",
        tsv_ts::__private::parse(source).expect_err("the case must not parse")
    );
    let mut lines = rendered.lines();
    let message = lines.next().expect("a message line").to_owned();
    let header = lines
        .next()
        .and_then(|located| located.split(' ').next())
        .expect("a located `line:col` line")
        .to_owned();
    (message, header)
}

/// A `>=` is one token, so its `>` closes no list, though a `>` further on is one the
/// lookahead takes for the close: past a separator, where the type parser would stop on it,
/// and behind the first argument, where the lookahead must refuse the list itself.
#[test]
fn a_greater_equal_closes_no_list() {
    for source in [
        "fn(a < b, c >= d, e > (f, g));",
        "fn(a < b, c >= d, e > `t`);",
        "fn(a < b, c >= d, e >= f, g > (h, i));",
        "fn(i < n, j >= m, k > (l + 1) * 2);",
        "x = [a < b, c >= d, e > (f, g)];",
        "class C {\n\tp = fn(a < b, c >= d, e > (f, g));\n}",
        // the first argument, whatever operand ends there
        "x = c < d >= e || f > (g, h);",
        "x = c < d >= e > (f, g);",
        "fn(c < d >= e, f > (g, h));",
        "fn(a < b.c >= d, e > (f, g));",
        "fn(a < b[c] >= d, e > (f, g));",
        "fn(a < 1 >= d, e > (f, g));",
        "fn(a < typeof b >= d, e > (f, g));",
        // a second `<` in the tail, whose own list the `>=` would close
        "fn(a < b, c < d >= e, f > (g, h));",
    ] {
        assert_two_comparisons(source, source);
    }
    for (source, printed) in [
        (
            "fn(a < b, c<d>= e, f > (g, h));",
            "fn(a < b, c < d >= e, f > (g, h));",
        ),
        (
            "fn(a < b, (c >= d), e > (f, g));",
            "fn(a < b, c >= d, e > (f, g));",
        ),
        (
            "new A < b >= c, d > (e, f);",
            "(new A() < b >= c, d > (e, f));",
        ),
        // a shift assignment, whose last `>` the `=` takes
        (
            "fn(a < b<c, d >>= e, f > (g, h));",
            "fn(a < b < c, d >>= e, f > (g, h));",
        ),
        (
            "fn(a < b<c<d, i >>>= e, f > (g, h));",
            "fn(a < b < c < d, i >>>= e, f > (g, h));",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
    // a closer whose parenthesized operand holds another `>`: the first pass settles the pair
    for source in [
        "fn(a < b, c >= d, e > (!(f > g)));",
        "fn(a < b, c >= d, e > (void (f > g)));",
        "fn(a < b, c >= d, e > (f(g > h)));",
        "fn(a < b, c >= d, e > (f[g > h]));",
        "fn(a < b, (c >= d), e > (!(f > g)));",
    ] {
        assert!(!has_type_arguments(&stable(source)), "{source}");
    }
}

/// A `>` glued to an arrow or to an equality is no comparison and no list's close to either
/// parser, and neither is a `>=` with no operand behind it. Past a gap the `>=` compares the
/// instantiation the list makes.
#[test]
fn an_equals_token_glued_to_a_close_stays_rejected() {
    for source in [
        "f<A>=> x;",
        "f<A, B>=> x;",
        "f<A>== x;",
        "f<A, B>== x;",
        "f<A, B>=;",
    ] {
        assert!(rejects(source), "{source}");
    }
    for (source, printed) in [
        ("f<A, B>(x);", "f<A, B>(x);"),
        ("x = f<A, B> >= c;", "x = (f<A, B>) >= c;"),
    ] {
        assert_eq!(stable(source), printed);
        assert!(has_type_arguments(source), "{source}");
    }
}

/// A nest that closes on a `>=` behind three more `>` is no expression, and is refused once
/// rather than graded again from every `<` in it.
#[test]
fn a_nest_closed_on_a_greater_equal_is_refused_once() {
    let depth = 1000;
    let source = format!(
        "x = f{}{}= y, g > (1);",
        "<A".repeat(depth),
        ">".repeat(depth)
    );
    let start = Instant::now();
    assert!(rejects(&source));
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(2), "{elapsed:?}");
}

#[test]
fn a_tail_that_is_no_list_reads_as_two_comparisons() {
    for (source, printed) in [
        // A key's `:` between the siblings.
        (
            "x = { p: a < b, q: c > (d - e) * 2 };",
            "x = { p: a < b, q: c > (d - e) * 2 };",
        ),
        (
            "x = { p: a < b, 'q-r': c > (d, e) };",
            "x = { p: a < b, 'q-r': c > (d, e) };",
        ),
        (
            "x = { p: a < b, [q]: c > `t` };",
            "x = { p: a < b, [q]: c > `t` };",
        ),
        (
            "x = { p: a < b, ...c > (d, e) };",
            "x = { p: a < b, ...(c > (d, e)) };",
        ),
        // An `=`: declarators, defaults, enum members.
        (
            "const p = a < b, q = c > (d, e);",
            "const p = a < b,\n\tq = c > (d, e);",
        ),
        (
            "let p: boolean = a < b, q: boolean = c > (d, e);",
            "let p: boolean = a < b,\n\tq: boolean = c > (d, e);",
        ),
        (
            "function fn(p = a < b, q = c > (d, e)) {}",
            "function fn(p = a < b, q = c > (d, e)) {}",
        ),
        (
            "const { p = a < b, q = c > (d, e) } = obj;",
            "const { p = a < b, q = c > (d, e) } = obj;",
        ),
        (
            "const [p = a < b, q = c > (d, e)] = arr;",
            "const [p = a < b, q = c > (d, e)] = arr;",
        ),
        (
            "enum E { A = a < b, B = c > (d, e) }",
            "enum E {\n\tA = a < b,\n\tB = c > (d, e)\n}",
        ),
        (
            "for (let i = 0, p = a < b, q = c > (d, e); ; ) {}",
            "for (let i = 0, p = a < b, q = c > (d, e); ;) {}",
        ),
        // A comma alone, and a token no type takes behind it.
        ("fn(a < b, c + d > (e, f));", "fn(a < b, c + d > (e, f));"),
        ("fn(a < b, c() > (d, e));", "fn(a < b, c() > (d, e));"),
        ("fn(a < b, c.d() > (e, f));", "fn(a < b, c.d() > (e, f));"),
        ("fn(a < b, c?.d > (e, f));", "fn(a < b, c?.d > (e, f));"),
        (
            "fn(a < b, c ? d : e > (f, g));",
            "fn(a < b, c ? d : e > (f, g));",
        ),
        (
            "fn(a < b, c as T > (d, e));",
            "fn(a < b, (c as T) > (d, e));",
        ),
        (
            "fn(a < b, await c > (d, e));",
            "fn(a < b, (await c) > (d, e));",
        ),
        ("fn(a < b, -c > (d, e));", "fn(a < b, -c > (d, e));"),
        ("fn(a < b, c in d > (e, f));", "fn(a < b, c in d > (e, f));"),
        ("fn(a < b, c && d > (e, f));", "fn(a < b, c && d > (e, f));"),
        ("fn(a < b, c = d > (e, f));", "fn(a < b, c = d > (e, f));"),
        ("fn(a < b, c + d > `t`);", "fn(a < b, c + d > `t`);"),
        (
            "x = [a < b, c * d > (e, f)];",
            "x = [a < b, c * d > (e, f)];",
        ),
        (
            "new Cls(a < b, c + d > (e, f));",
            "new Cls(a < b, c + d > (e, f));",
        ),
        ("a < b, c + d > (e, f);", "(a < b, c + d > (e, f));"),
        (
            "x = `${(a < b, c + d > (e, f))}`;",
            "x = `${(a < b, c + d > (e, f))}`;",
        ),
        // A sibling may stand between the two, and the `<` side may hold any type-shaped
        // operand.
        (
            "fn(a < b, c, d + e > (f, g));",
            "fn(a < b, c, d + e > (f, g));",
        ),
        (
            "fn(a.b < c, d + e > (f, g));",
            "fn(a.b < c, d + e > (f, g));",
        ),
        ("fn(a < 1, b + c > (d, e));", "fn(a < 1, b + c > (d, e));"),
        (
            "fn(a < 's', b + c > (d, e));",
            "fn(a < 's', b + c > (d, e));",
        ),
        (
            "fn(a < typeof b, c + d > (e, f));",
            "fn(a < typeof b, c + d > (e, f));",
        ),
        // A follower pair the printer strips: the output holds no `(` behind the `>`.
        (
            "const p = a < b, q = c > (d + 1);",
            "const p = a < b,\n\tq = c > d + 1;",
        ),
        ("fn(a < b, c + d > (e));", "fn(a < b, c + d > e);"),
        // An arrow function behind a token the list stopped at first.
        (
            "x = { p: a < b, q: c => c > (d - e) * 2 };",
            "x = { p: a < b, q: (c) => c > (d - e) * 2 };",
        ),
        (
            "fn(a < b, c + d > (e, f), g => g > (h, i));",
            "fn(a < b, c + d > (e, f), g => g > (h, i));",
        ),
        (
            "fn(a < b, async c => c > (d, e));",
            "fn(a < b, async c => c > (d, e));",
        ),
        // A paren pair ahead of a token no type continues with: one the printer keeps,
        // and a shell it strips, where the name left bare takes that token no better
        // than the parenthesized type did.
        (
            "check(lo < hi, (flags & MASK) !== 0 && n > (lo + hi) / 2);",
            "check(lo < hi, (flags & MASK) !== 0 && n > (lo + hi) / 2);",
        ),
        (
            "fn(a < b, (c | 0) === c, d > (e, f));",
            "fn(a < b, (c | 0) === c, d > (e, f));",
        ),
        ("fn(a < b, (c) + d > (e, f));", "fn(a < b, c + d > (e, f));"),
        ("fn(a < b, (c)(d) > (e, f));", "fn(a < b, c(d) > (e, f));"),
        // The list stops AT a `[` here — no type opens on a `-` ahead of a bracket —
        // with no line break ahead of it, so there is nothing for the printer to fold.
        ("fn(a < b, -[c] > (d, e));", "fn(a < b, -[c] > (d, e));"),
    ] {
        assert_two_comparisons(source, printed);
    }
}

#[test]
fn both_positions_with_an_operator_reading_fall_back() {
    for (source, printed) in [
        // The subscript loop, behind a call and behind a member.
        (
            "fn(g() < a, b + c > (d, e));",
            "fn(g() < a, b + c > (d, e));",
        ),
        // (a tagged template's tag is the same loop)
        ("fn(tag < a, b + c > `t`);", "fn(tag < a, b + c > `t`);"),
        // The `new` callee: an argument-less `new` compared with what follows.
        (
            "fn(new Cls < a, b + c > (d, e));",
            "fn(new Cls() < a, b + c > (d, e));",
        ),
        (
            "fn(new a.b < c, d ? e : f > (g, h));",
            "fn(new a.b() < c, d ? e : f > (g, h));",
        ),
        // A class heritage takes a list only where a call follows it, through the same
        // loop.
        (
            "class K extends fn(a < b, c + d > (e, f)) {}",
            "class K extends fn(a < b, c + d > (e, f)) {}",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
    // Behind `?.` and in a decorator a `<` has no operator reading, so the list is read
    // committed and its tail's error is the line's.
    for source in ["fn(a?.<b, c + d>(e));", "@dec<b, c + d>(e) class K {}"] {
        assert!(rejects(source), "{source:?}");
    }
}

#[test]
fn a_tail_that_is_a_list_stays_one() {
    for (source, printed) in [
        ("fn(a < b, c > (d, e));", "fn(a<b, c>(d, e));"),
        ("fn(a < b, c.d > (e, f));", "fn(a<b, c.d>(e, f));"),
        ("fn(a < b, () => c > (d, e));", "fn(a<b, () => c>(d, e));"),
        ("fn(a < b, (c) => c > (d, e));", "fn(a<b, (c) => c>(d, e));"),
        (
            "fn(a < b, [c], { d } > (e, f));",
            "fn(a<b, [c], { d }>(e, f));",
        ),
        ("x = f<A, B,>(c);", "x = f<A, B>(c);"),
    ] {
        assert_eq!(stable(source), printed, "printed from {source:?}");
        assert!(has_type_arguments(source), "{source:?}");
        assert!(has_type_arguments(printed), "{printed:?}");
    }
}

#[test]
fn a_failure_in_the_first_argument_stays_the_lists_own() {
    // The lookahead graded the first argument and admitted the list — for some of
    // these on purpose, to keep a chain with no sound printed form rejected. A
    // separator further on changes nothing: the list never got that far.
    for source in [
        "x = f<(A)<C>>(c);",
        "x = g(f<(A)<C>, D>(c));",
        "x = g(f<-1<C>(d), D>(c));",
        "x = a < { ...s } > (c, d);",
        "x = g(a < { ...s }, b > (c, d));",
        "x = a < (b = c) > (d, e);",
        "x = g(a < (b = c), d > (e, f));",
    ] {
        assert!(rejects(source), "{source:?}");
    }
}

#[test]
fn a_tail_the_printer_would_complete_stays_rejected() {
    for source in [
        // The list stopped inside an arrow function's block body, at a `=>` right behind a
        // `)`: tsc reads some of these as a list, and rejects them.
        "fn(a < b, () => { return (c) => c ? d : e }, f > (g, h));",
        "fn(a < b, () => { return () => { h.k(); }; }, e > (f, g));",
        "fn(a < b, () => { return (c) => d; }, e > (f, g));",
        "fn(a < b, () => { (c) => d; }, e > (f, g));",
        "fn(a < b, () => { async (c) => d; }, e > (f, g));",
        // Or anywhere there, ahead of a `>` that is not the list's own: in the body, a later
        // body, a bracket, a template.
        "fn(a < b, () => { return (c => d); g(h<i, j>(k)); }, e > (l));",
        "fn(a < b, () => { x: (c).d; g(h<i, j>(k)); }, e > (l));",
        "fn(a < b, () => { return (c => c > d); }, e > (f, g));",
        "fn(a < b, () => { return (c => d); }, () => { g(h<i, j>(k)); }, e > (l));",
        "fn(a < b, () => { return (c => d); }, [h > i], e > (f, g));",
        "fn(a < b, () => { return (c => d); }, `${h > i}`, e > (f, g));",
        "fn(a < b, `${() => { x: (c).d; h > i; }}`, e > (f, g));",
        // Or ahead of one another `<` may own, or a regex may hold: type parameters, an
        // instantiation.
        "fn(a < b, () => { return (c => d); }, <T,>() => { g(h<i, j>(k)); }, e >\nl);",
        "fn(a < b, () => { x: (c).d; }, h<T>, () => { g(h<i, j>(k)); }, e >\nl);",
        "fn(a < b, () => { return (c => d); }, />/, e >\nl);",
        // Or behind a format-ignore directive, whose text takes no pair.
        "fn(\n\t// prettier-ignore\n\tk && a < b, () => { return (c => d); }, e > (f, g));",
        "fn(\n\t// format-ignore\n\tk = a < b, () => { x: (c).d; }, e > (f, g));",
        // (one ahead of the list's `>`, which keeps the pair the printer would strip)
        "fn(a < b, () => { return (c => d); },\n\t// prettier-ignore\n\te > (h));",
        "fn(a < b, () => { x: (c).d; },\n\t/* format-ignore */\n\te >\nh);",
        // Or inside a list of another `<`, which tsc may read on through this one.
        "fn(k < l, () => { h(m < n, () => { return (c => d); }, e > /r/); }, e > (f, g));",
        "fn(k < l, () => { m < n, () => { return (c => d); }, e > /r/; }, e > (f, g));",
        "fn(k < l, [m < n, () => { x: (c).d; }, e > (f, g)], e > (f, g));",
        "fn(k < l, { m: h(a < b, () => { return (c => d); }, e > /f/) }, e > (f, g));",
        // The list stopped at a `<` right behind a `)`: the shell is stripped, and the name
        // it leaves takes the list behind it.
        "fn(a < b, (c) < d >> (e, f));",
        "fn(a < b, (c) << d, e >>> (f, g));",
        // (stripped, its `&` in a bracket)
        "fn(a < b, (c[d & e]) << f, g >>> (h, i));",
        "fn(a < b, c\n\t<< d, e >>> (f, g));",
        // The list stopped at a `.` right behind a shell a type-cast comment stands ahead of,
        // which the printer strips where the comment would print in front of it.
        "fn(a < b, (h /** @type {T} */), (c).d, e > (f, g));",
        "fn(a < b, h // k\n/** @type {T} */\n, (c).d, e > (f, g));",
        "class A { /** @type {T} */ p = 1; q = fn(a < b, (c).d, e > (f, g)); }",
        "namespace N { x = [y /** @satisfies {T} */, fn(a < b, (c).d, e > (f, g))]; }",
        // (another comment between the cast's and the shell, so the pair is no cast)
        "fn(a < b, /** @type {T} */ /* k */ (c).d, e > (f, g));",
        // The list stopped at a `.` right behind a shell, behind a `<<` that leads a name alone,
        // which tsc reads as a type parameter: some of these print as a line it rejects.
        "fn(a << b, b < (c), (e).f > (f, g));",
        "fn(a << b, (b()) < c, (d), (e).f > (f, g));",
        "fn(y || a << b, (b) < c, (e).f, h > `t`);",
        "x = [a << 1, (b) << c, (b) < c, ((e)).f > (f, g)];",
        // (wider than the hazard: this one would print as tsc reads it)
        "fn(1 << s, (i + 1) < n, (item).size > (limit - 1) * 2);",
        "fn((a << b), (b) < c, (e).f > (f, g));",
        "fn((a << b), g(h < k), (b) < c, (e).f > (f, g));",
        // (the list the name itself opens)
        "fn(a << b < c, (d), ((e)).f, h > `t`);",
        "fn(a << b, () => { h; }, (b) < c, (e).f > (f, g));",
        "fn(a << b, g((b) < c, (e).f > (f, g)));",
        // The list stopped at a `[` or a `<` past a line break, which the printer folds.
        "fn(a < b, c\n\t[d] > (e, f));",
        "fn(a < b, c\n\t<d>, e > (f, g));",
        "fn(a < b, c\n\t< d >> (e, f));",
        "fn(a < b, typeof c\n\t<d>, e > (f, g));",
    ] {
        assert!(rejects(source), "{source:?}");
    }
    // The fixture's first line, with the message its `tsv_rejects.txt` pins.
    assert_eq!(
        error("fn(a < b, (c) < d >> (e, f));"),
        ("Expected '>', found '<'".to_owned(), "1:15".to_owned())
    );
}

/// The printer keeps the pair around a member's object between the two comparisons, so a list
/// that stopped at the `.` behind one is comparisons in the source and in the output.
#[test]
fn a_member_of_a_kept_pair_is_not_refused() {
    for (source, printed) in [
        ("fn(a < b, (c).d > (e, f));", "fn(a < b, (c).d > (e, f));"),
        ("fn(a < b, ((c)).d > (e, f));", "fn(a < b, (c).d > (e, f));"),
        (
            "fn(a < b, (c)\n\t.d > (e, f));",
            "fn(a < b, (c).d > (e, f));",
        ),
        (
            "fn(a < b, (c | d).e > (f, g));",
            "fn(a < b, (c | d).e > (f, g));",
        ),
        (
            "fn(a < b, () => (c).d, e > (f, g));",
            "fn(a < b, () => (c).d, e > (f, g));",
        ),
        // An object that is no name ends the type bare too.
        (
            "fn(a < b, (this).d, e > (f, g));",
            "fn(a < b, this.d, e > (f, g));",
        ),
        // A block body that closed ahead of the shell, whatever it and its trivia hold.
        (
            "fn(a < b, () => { d; }, (c).d, e > (f, g));",
            "fn(\n\t(a < b),\n\t() => {\n\t\td;\n\t},\n\t(c).d,\n\te > (f, g)\n);",
        ),
        (
            "fn(a < '=> {', (c).d, e > (f, g));",
            "fn(a < '=> {', (c).d, e > (f, g));",
        ),
        (
            "fn(a < b /* => { */, (c).d, e > (f, g));",
            "fn(a < b /* => { */, (c).d, e > (f, g));",
        ),
        // The pair the printer adds around a comparison keeps the pairs it opens on.
        (
            "fn(a < b, (k).z < (c).d > (f, g));",
            "fn(a < b, ((k).z < (c).d) > (f, g));",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
}

/// A type-cast comment refuses only where it could cost the shell its pair: one directly
/// ahead makes the pair a cast, which prints as written, and one a token owns, in an earlier
/// statement or behind the shell is not read.
#[test]
fn a_cast_comment_that_leaves_the_pair_is_not_refused() {
    for source in [
        "check(lo < hi, /** @type {any} */ (x).y, max > (hi, lo));",
        "fn(/** @type {T} */ a < b, (c).d, e > (f, g));",
        "fn(/** @type {T} */ (h), a < b, (c).d, e > (f, g));",
        "/** @type {T} */\nlet x;\nfn(a < b, (c).d, e > (f, g));",
        "fn(a < b, (c).d, e > (f, g)); /** @type {T} */",
        "fn(z(), a < b, (c).d, e > (f, g));\n/** @type {T} */\nlet x;\nfn(a < b, (c).d, e > (f, g));",
        "fn(a < b, /** k */ (c).d, e > (f, g));",
    ] {
        assert_two_comparisons(source, source);
    }
}

/// Behind a `<<` the printer leaves out a pair around a member's object once an earlier pair
/// strips, but not where a plain `<` between the two opened a list of its own: the pair ends
/// that list, and a bare `e.f` would run it on to the `>`.
#[test]
fn a_member_shell_behind_a_shift_ends_a_later_list() {
    for (source, printed) in [
        (
            "fn(a << 1, (b) < c, (e).f > (f, g));",
            "fn(a << 1, b < c, (e).f > (f, g));",
        ),
        (
            "fn(1 << 4, (i + 1) < n, (item).size > (limit - 1) * 2);",
            "fn(1 << 4, i + 1 < n, (item).size > (limit - 1) * 2);",
        ),
        (
            "fn(a << 1, b < c, ((e)).f > (f, g));",
            "fn(a << 1, b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, (b * 2), b < c, ((e)).f > (f, g));",
            "fn(a << 1, b * 2, b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, (b) < c, (e).f, h > (f, g));",
            "fn(a << 1, b < c, (e).f, h > (f, g));",
        ),
        (
            "fn(a << 1, (this).z < k, (e).f > (f, g));",
            "fn(a << 1, this.z < k, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, x = (b) < c, (e).f > (f, g));",
            "fn(a << 1, x = b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, (x) => (b) < c, ((e)).f > (f, g));",
            "fn(a << 1, (x) => b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, x ? y : (b) < c, ((e)).f > (f, g));",
            "fn(a << 1, x ? y : b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << 1, ...(b) < c, ((e)).f > (f, g));",
            "fn(a << 1, ...(b < c), (e).f > (f, g));",
        ),
        (
            "function* k() { fn(a << 1, yield (b) < c, ((e)).f > (f, g)); }",
            "function* k() {\n\tfn(a << 1, yield b < c, (e).f > (f, g));\n}",
        ),
        // Behind a `<<` that leads a name alone, where no list ends on such a pair, each strips.
        (
            "fn(a << b, (b()) < c, x = (e).f > (f, g));",
            "fn(a << b, b() < c, x = e.f > (f, g));",
        ),
        (
            "fn(a << b, (k).z < h, (k).z < (x).d > (f, g), c.d > f);",
            "fn(a << b, (k).z < h, (k.z < x.d) > (f, g), c.d > f);",
        ),
        // A second `<<` closes the list the first one's `<` opened.
        (
            "fn(a << 1, (b) < c, d << 2, (k).z < h, (e).f > (f, g));",
            "fn(a << 1, b < c, d << 2, k.z < h, (e).f > (f, g));",
        ),
        // A `<<` whose name is paired, or one closed by its own bracket.
        (
            "fn(a << (s), (b) < c, (e).f > (f, g));",
            "fn(a << (s), b < c, (e).f > (f, g));",
        ),
        (
            "fn([a << s], (b) < c, (e).f > (f, g));",
            "fn([a << s], b < c, (e).f > (f, g));",
        ),
        // A `<<` that leads more than a name.
        (
            "fn(a << b.c, (b) < c, (e).f > (f, g));",
            "fn(a << b.c, b < c, (e).f > (f, g));",
        ),
        (
            "fn(a << b(), (b) < c, ((e)).f > (f, g));",
            "fn(a << b(), b < c, (e).f > (f, g));",
        ),
        // A `<<` in brackets of its own leads nothing behind them.
        (
            "fn(a < b, [a << b], (e).f > (f, g));",
            "fn(a < b, [a << b], (e).f > (f, g));",
        ),
        // Nor does one in an earlier statement of the same function.
        (
            "() => { q(a << b); a << b; fn(a < b, (e).f > (f, g)); };",
            "() => {\n\tq(a << b);\n\ta << b;\n\tfn(a < b, (e).f > (f, g));\n};",
        ),
    ] {
        assert_eq!(stable(source), printed);
        assert!(!has_type_arguments(printed), "{printed}");
    }
    let source = "if ((a << 1, (b) < c, (e).f > (f, g))) z;";
    assert!(!has_type_arguments(&stable(source)), "{source}");
}

/// Past a type-cast comment the pair the printer adds around a comparison opens on no pair of
/// the author's, which the refusal above would read in the output.
#[test]
fn a_list_that_begins_the_source_stands_behind_no_shift() {
    // The start of the source is no operand of a `<<`: the line reads there as it does
    // behind another statement.
    let source = "b < c, (e).f > (f, g);";
    assert_eq!(
        stable(&format!("x;\n{source}")),
        format!("x;\n{}", stable(source))
    );
    assert!(!has_type_arguments(source));
}

#[test]
fn a_cast_comment_is_found_whatever_was_asked_before_it() {
    // The field `d` keeps its member pair or not by the comments ahead of it alone. The list
    // in `c` asks about a stretch behind the cast comment first, and used to answer for the
    // comments ahead of that stretch as well.
    let class = |body: &str| {
        format!(
            "class A {{ b = h /** @type {{T}} */; c() {{ {body} }} \
             d = fn(p < q, v + 1, (k).m, r > (s, t)); }}"
        )
    };
    let field = |body: &str| {
        let printed = stable(&class(body));
        let at = printed.find("\td = ").expect("the field prints");
        printed[at..].to_owned()
    };
    assert_eq!(
        field("fn(a < b, /* k */ z + 1, (c).d, e > (f, g));"),
        field("fn(a, /* k */ z + 1, (c).d, e);")
    );
}

#[test]
fn a_comparison_the_printer_pairs_past_a_cast_comment_is_read_again() {
    for (source, printed) in [
        (
            "fn(/** @type {T} */ a < b, (k).z < (c).d > (f, g));",
            "fn(/** @type {T} */ a < b, (k.z < c.d) > (f, g));",
        ),
        (
            "fn(a /** @type {T} */ < b, (k).z < (c).d > (f, g));",
            "fn(a /** @type {T} */ < b, (k.z < c.d) > (f, g));",
        ),
        (
            "fn(a < b, (k).z < (c).d > (f, g)); /** @type {T} */",
            "fn(a < b, ((k).z < (c).d) > (f, g)); /** @type {T} */",
        ),
        // One in an earlier module item changes nothing.
        (
            "/** @type {T} */\nlet z;\nfn(a < b, (k).z < (c).d > (f, g));",
            "/** @type {T} */\nlet z;\nfn(a < b, ((k).z < (c).d) > (f, g));",
        ),
        (
            "z = /** @type {T} */ (y);\nfn(a < b, (k).z < (c).d > (f, g));",
            "z = /** @type {T} */ (y);\nfn(a < b, ((k).z < (c).d) > (f, g));",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
}

/// A `)` that closes a call in an arrow function's block body, which the type grammar reads
/// as a method signature's, is no shell, and a `.` behind it is not refused.
#[test]
fn a_member_of_a_call_in_a_block_body_is_not_refused() {
    for (source, printed) in [
        (
            "fn(a < b, () => { g(h).k(); }, e > (f, g));",
            "fn(\n\t(a < b),\n\t() => {\n\t\tg(h).k();\n\t},\n\te > (f, g)\n);",
        ),
        (
            "fn(a < b, () => { return (h).k(); }, e > (f, g));",
            "fn(\n\t(a < b),\n\t() => {\n\t\treturn h.k();\n\t},\n\te > (f, g)\n);",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
}

/// Outside a block body the printer keeps an arrow function's spelling between the two
/// comparisons, so a second `=>` ends the list in the output as it did in the source.
#[test]
fn a_second_arrow_outside_a_body_is_not_refused() {
    for source in [
        "useMemo(lo < hi, () => v => v > (hi, lo));",
        "fn(\n\ta < b,\n\t(c) => c,\n\td => d > (e, f)\n);",
        "fn(\n\ta < b,\n\t() => c,\n\td => e,\n\tf > (g, h)\n);",
        "fn(a < b, { k: () => c, m: d => e }, f > (g, h));",
        "fn(a < '=>', c => c > (d, e));",
        "fn(a < b /* => */, c => c > (d, e));",
    ] {
        assert_two_comparisons(source, source);
    }
}

/// An arrow function passed to a call in a block body takes its pair there, which puts a
/// `(` where the parameter of a signature stands, and ends the list there too.
#[test]
fn an_arrow_passed_to_a_call_in_a_block_body_is_not_refused() {
    for (body, printed) in [
        ("g(c => d);", "g((c) => d);"),
        ("g(h, c => d);", "g(h, (c) => d);"),
        ("g(c => d).k();", "g((c) => d).k();"),
        ("g(c => c ? d : h);", "g((c) => (c ? d : h));"),
        ("u(v); g(c => d);", "u(v);\n\t\tg((c) => d);"),
        // Behind a conditional's `?` the type grammar reads the parameters as an optional
        // method's, and no signature goes on with a `=>`.
        ("g ? () => d : h;", "g ? () => d : h;"),
        ("g ? (c) => d : h;", "g ? (c) => d : h;"),
        ("g ? c => d : h;", "g ? (c) => d : h;"),
        ("g ? (c => d) : h;", "g ? (c) => d : h;"),
        ("g ? ((c) => d) : h;", "g ? (c) => d : h;"),
        ("g ? ({ c }) => d : h;", "g ? ({ c }) => d : h;"),
    ] {
        assert_two_comparisons(
            &format!("fn(a < b, () => {{ {body} }}, e > (f, g));"),
            &format!("fn(\n\t(a < b),\n\t() => {{\n\t\t{printed}\n\t}},\n\te > (f, g)\n);"),
        );
    }
}

/// In an arrow function's block body the printer pairs an arrow's lone parameter, strips the
/// pair around an arrow and the one around a label's member, and each leaves a line a type
/// literal's member could be. The pair it puts around the comparison ends the list ahead of it.
#[test]
fn a_body_the_comparisons_pair_stands_ahead_of_is_not_refused() {
    for (body, printed) in [
        // A stop at a `=>`
        ("c => d;", "(c) => d;"),
        ("(c => d);", "(c) => d;"),
        ("(c => d)(h);", "((c) => d)(h);"),
        ("return (c => d);", "return (c) => d;"),
        ("throw (c => d);", "throw (c) => d;"),
        ("return (async c => d);", "return async (c) => d;"),
        ("return (c => d) as T;", "return ((c) => d) as T;"),
        (
            "return (c => { return (d => h); });",
            "return (c) => {\n\t\t\treturn (d) => h;\n\t\t};",
        ),
        // (behind a `)` only as far as the return type)
        ("return (c): T => d;", "return (c): T => d;"),
        ("g ? (c) : d => e;", "g ? c : (d) => e;"),
        ("x: y => y", "x: (y) => y;"),
        ("x: [c => d];", "x: [(c) => d];"),
        ("x: `${c => d}`;", "x: `${(c) => d}`;"),
        (
            "x: () => { y: c => d; };",
            "x: () => {\n\t\t\ty: (c) => d;\n\t\t};",
        ),
        ("g(h); x: c => d;", "g(h);\n\t\tx: (c) => d;"),
        ("if (h) return (c => d);", "if (h) return (c) => d;"),
        // Text that only spells a `>`
        ("return (c => '>'); // >\n", "return (c) => '>'; // >"),
        // One at the `.` behind a pair
        ("x: (c).d;", "x: c.d;"),
        ("x: (c.d).e;", "x: c.d.e;"),
        ("x: [(c).d];", "x: [c.d];"),
        ("x: `${(c).d}`;", "x: `${c.d}`;"),
        ("x: g[(c).d];", "x: g[c.d];"),
        ("x: h | (c).d;", "x: h | c.d;"),
        ("x: () => (c).d;", "x: () => c.d;"),
        (
            "x: () => { y: (c).d; };",
            "x: () => {\n\t\t\ty: c.d;\n\t\t};",
        ),
        ("x: (c | d).e;", "x: (c | d).e;"),
        ("x: (5[0]).d;", "x: (5)[0].d;"),
        // (with a type-cast comment ahead of it, which refuses outside a body)
        (
            "/** @type {T} */ h; x: (c).d;",
            "/** @type {T} */ h;\n\t\tx: c.d;",
        ),
    ] {
        assert_two_comparisons(
            &format!("fn(a < b, () => {{ {body} }}, e > (f, g));"),
            &format!("fn(\n\t(a < b),\n\t() => {{\n\t\t{printed}\n\t}},\n\te > (f, g)\n);"),
        );
    }
    for (source, printed) in [
        // Bare where no `>` commits the list, in the source's print or the output's
        (
            "fn(a < b, () => { return (c => d); }, e > (h));",
            "fn(\n\ta < b,\n\t() => {\n\t\treturn (c) => d;\n\t},\n\te > h\n);",
        ),
        (
            "fn(a < b, () => { x: (c).d; }, e >\nh);",
            "fn(\n\ta < b,\n\t() => {\n\t\tx: c.d;\n\t},\n\te > h\n);",
        ),
        // A directive ahead of another statement's list, and one behind the comparison
        (
            "// prettier-ignore\nlet  k;\nfn(a < b, () => { return (c => d); }, e > (f, g));",
            "// prettier-ignore\nlet  k;\nfn(\n\t(a < b),\n\t() => {\n\t\treturn (c) => d;\n\t},\n\te > (f, g)\n);",
        ),
        (
            "fn(\n\ta < b,\n\t// prettier-ignore\n\t() => { return (c => d); },\n\te > (f, g)\n);",
            "fn(\n\t(a < b),\n\t// prettier-ignore\n\t() => { return (c => d); },\n\te > (f, g)\n);",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
    // A `>` ahead of the stop is a template's text or some list's of its own.
    assert_eq!(
        stable("fn(a < `>`, () => { return (c => d); }, e > (f, g));"),
        "fn(\n\t(a < `>`),\n\t() => {\n\t\treturn (c) => d;\n\t},\n\te > (f, g)\n);"
    );
    assert_eq!(
        stable("fn(a < b, (k: A<T>) => { return (c => d); }, e > (f, g));"),
        "fn(\n\t(a < b),\n\t(k: A<T>) => {\n\t\treturn (c) => d;\n\t},\n\te > (f, g)\n);"
    );
    // Two names behind the `>` are operators to tsc, so the list may commit there.
    for close in ["as", "satisfies", "as.k"] {
        assert_eq!(
            stable(&format!("fn(a < b, () => {{ x: (c).d; }}, e > {close});")),
            format!("fn(\n\t(a < b),\n\t() => {{\n\t\tx: c.d;\n\t}},\n\te > {close}\n);")
        );
    }
    // A `<=` opens nothing, and what a bracket behind the stop holds is no element of the list.
    assert_eq!(
        stable("fn(a < b, () => { return (c => d); }, k <= l, e > (f, g));"),
        "fn(\n\t(a < b),\n\t() => {\n\t\treturn (c) => d;\n\t},\n\tk <= l,\n\te > (f, g)\n);"
    );
    assert_eq!(
        stable("fn(a < b, () => { return (c => d); s < t; k / 2; }, e > (f, g));"),
        "fn(\n\t(a < b),\n\t() => {\n\t\treturn (c) => d;\n\t\ts < t;\n\t\tk / 2;\n\t},\n\te > (f, g)\n);"
    );
    assert_eq!(
        stable(
            "fn(a < b, () => { return (c => d); }, () => {\n// prettier-ignore\nx  = 1;\n}, e > (f, g));"
        ),
        "fn(\n\t(a < b),\n\t() => {\n\t\treturn (c) => d;\n\t},\n\t() => {\n\t\t// prettier-ignore\n\t\tx  = 1;\n\t},\n\te > (f, g)\n);"
    );
    // Both comparisons ahead of the body take a pair, one of a `<<` included.
    assert_eq!(
        stable("fn(a << b, c < d, () => { x: (c).d; }, e > (f, g));"),
        "fn(\n\t(a << b),\n\t(c < d),\n\t() => {\n\t\tx: c.d;\n\t},\n\te > (f, g)\n);"
    );
}

/// In a Svelte document the directive and the list stand at offsets of the document, not of the
/// expression.
#[test]
fn a_directive_ahead_of_a_list_deep_in_a_document_refuses_it() {
    let text = "some text ahead of the expression\n".repeat(4);
    let document = |directive: &str| {
        format!(
            "<script lang=\"ts\"></script>\n<p>\n{text}</p>\n{{fn(\n{directive}k && a < b, () => {{ x: (c).d; }}, e > (f, g))}}\n"
        )
    };
    assert!(tsv_svelte::format(&document("")).is_ok());
    assert!(tsv_svelte::format(&document("// prettier-ignore\n")).is_err());
}

/// A `<<` behind a pair the printer keeps ahead of it opens no list in the source or in the
/// output, so the fallback is taken there.
#[test]
fn a_shift_behind_a_kept_pair_is_not_refused() {
    for source in [
        "fn(i < n, (b & 255) << 8, h >>> (32 - r));",
        "fn(i < n, (b | c) << 8, h >>> (32 - r));",
        "fn(i < n, k, (b & 255) << 8, h >>> `t`);",
        "x = [i < n, (b & 255) << 8, h >>> (32 - r)];",
    ] {
        assert_two_comparisons(source, source);
    }
    assert_two_comparisons(
        "fn(i < n, (b & 255) << 8 | h >>> (32 - r));",
        "fn(i < n, ((b & 255) << 8) | (h >>> (32 - r)));",
    );
    assert_two_comparisons(
        "fn(i < n, (b & 255)\n\t<< 8, h >>> (32 - r));",
        "fn(i < n, (b & 255) << 8, h >>> (32 - r));",
    );
    // a comment the printer takes past the `)` and a pair further on with another `>` in it:
    // the printed tail reads back the same
    for source in [
        "fn(i < n, (b & 255 // c\n) << 8, h >>> (32 - r));",
        "fn(i < n, (b & 255) // c\n<< 8, h >>> (32 - r));",
        "fn(a < b, c < (d & e) << 1, (f > g), h >>> (i - j));",
        "fn(a < b, c < (d & e) << 1, f > g, h >>> (i - j));",
    ] {
        assert!(!has_type_arguments(&stable(source)), "{source}");
    }
    // an instantiation's pair, whose `<` is a list of its own
    let source = "fn(i < n, (A<B>) << s, h >>> (32 - r));";
    assert_eq!(stable(source), source);
}

#[test]
fn a_bare_arrow_parameter_is_kept_not_refused() {
    // The list stops at the `=>`, and the comparisons parse: the comma-list owner keeps an
    // arrow function's lone parameter bare between the two comparisons
    // (`tests/relational_region_pairs.rs`), so no `(c) => c` function type is printed, and
    // the line is its own fixed point.
    for (source, printed) in [
        (
            "fn(a < b, c => c > (d - e) * 2);",
            "fn(a < b, c => c > (d - e) * 2);",
        ),
        (
            "fn(a < b, c => d, e > (f, g));",
            "fn(a < b, c => d, e > (f, g));",
        ),
        (
            "fn(a < b, [c => d], e > (f, g));",
            "fn(a < b, [c => d], e > (f, g));",
        ),
        (
            "fn(a < b, { m: c => d }, e > (f, g));",
            "fn(a < b, { m: c => d }, e > (f, g));",
        ),
        (
            "fn(a < b, (c => d), e > (f, g));",
            "fn(a < b, c => d, e > (f, g));",
        ),
        (
            "fn(a < b, c => d => d > (e, f));",
            "fn(a < b, c => d => d > (e, f));",
        ),
        (
            "fn(a < b, c /* k */ => c > (d, e));",
            "fn(a < b, c /* k */ => c > (d, e));",
        ),
        (
            "x = [a < b, c => c > (d, e)];",
            "x = [a < b, c => c > (d, e)];",
        ),
        (
            "fn(a < b, c => c + 1 > (d, e));",
            "fn(a < b, c => c + 1 > (d, e));",
        ),
        (
            "fn(a < b, x => c < d as T, e > (f, g));",
            "fn(a < b, x => (c < d) as T, e > (f, g));",
        ),
        (
            "xs.filter(x => x < max, y => y > (lo + hi) / 2);",
            "xs.filter(\n\tx => x < max,\n\ty => y > (lo + hi) / 2\n);",
        ),
    ] {
        assert_two_comparisons(source, printed);
    }
}

#[test]
fn the_same_comparisons_parse_once_no_list_can_be_read() {
    // Spellings from which no list can be read at all: the first comparison written from
    // the other side, either one hoisted, or a `function` in the arrow's place.
    for (source, printed) in [
        (
            "fn(b > a, c => c > (d - e) * 2);",
            "fn(b > a, (c) => c > (d - e) * 2);",
        ),
        (
            "const lt = a < b;\nfn(lt, c => c > (d - e) * 2);",
            "const lt = a < b;\nfn(lt, (c) => c > (d - e) * 2);",
        ),
        (
            "fn(a < b, function (c) {\n\treturn c > (d - e) * 2;\n});",
            "fn(a < b, function (c) {\n\treturn c > (d - e) * 2;\n});",
        ),
        (
            "const gt = c.d > (e, f);\nfn(a < b, gt);",
            "const gt = c.d > (e, f);\nfn(a < b, gt);",
        ),
    ] {
        assert_eq!(stable(source), printed, "printed from {source:?}");
        assert!(!has_type_arguments(source), "{source:?}");
    }
}

#[test]
fn a_shell_behind_a_prefix_operator_is_kept_not_refused() {
    // The list stops AT the shell's `(` here, which reads as a call's from where the parser
    // stands, so the comparisons parse. Stripped, `typeof c` and `-1` would be types and the
    // output a generic call to every parser; the printer keeps the author's pair instead
    // (`tests/relational_region_pairs.rs`), and the line is its own fixed point.
    for source in [
        "fn(a < b, typeof (c) > (d, e));",
        "fn(a < b, -(1) > (d, e));",
    ] {
        assert_two_comparisons(source, source);
    }
}

#[test]
fn a_pair_the_printer_adds_is_not_read_by_the_refusal() {
    // The refusal reads the source's tokens; this pair is the printer's own.
    //
    // A number's member access prints in a pair, which keeps the list from being read.
    assert_two_comparisons(
        "fn(a < b, 5..toFixed() > (c, d));",
        "fn(a < b, (5).toFixed() > (c, d));",
    );
    // It never strips, so neither a block body nor a cast comment refuses it.
    assert_two_comparisons(
        "fn(a < b, () => { x: 5..toFixed(); }, e > (f, g));",
        "fn(\n\t(a < b),\n\t() => {\n\t\tx: (5).toFixed();\n\t},\n\te > (f, g)\n);",
    );
    assert_two_comparisons(
        "fn(a /** @type {T} */ < b, (/* k */ 5).toFixed(), e > (f, g));",
        "fn(a /** @type {T} */ < b, (/* k */ 5).toFixed(), e > (f, g));",
    );
    // The pairs the printer would add around an assignment or an arrow function's
    // conditional body are left out between the two comparisons
    // (`tests/relational_region_pairs.rs`), so both lines print as written.
    for source in [
        "fn(a < b, c = d, e > (f, g));",
        "fn(a < b, (c) => c ? d : e, f > (g, h));",
    ] {
        assert_two_comparisons(source, source);
    }
}

#[test]
fn a_type_only_tsc_reads_past_the_separator_is_no_list() {
    // A non-null `!`, a parameter default and an import that is no import type are types
    // to tsc's parser alone, which its checker then refuses as syntax; acorn-typescript
    // reads comparisons, and so does this. Behind a follower pair that stays, each
    // parser reads the output as it read the input.
    for (source, printed) in [
        ("fn(a < b, c! > (d, e));", "fn(a < b, c! > (d, e));"),
        ("fn(a < b, !c > (d, e));", "fn(a < b, !c > (d, e));"),
        (
            "fn(a < b, (c = 1) => c > (d, e));",
            "fn(a < b, (c = 1) => c > (d, e));",
        ),
        (
            "fn(a < b, import(c) > (d, e));",
            "fn(a < b, import(c) > (d, e));",
        ),
        // A redundant follower pair is stripped like any other.
        ("fn(a < b, c! > (d));", "fn(a < b, c! > d);"),
    ] {
        assert_two_comparisons(source, printed);
    }
}

#[test]
fn a_type_only_acorn_reads_past_the_separator_is_no_list() {
    // The split the other way round: a negative number behind a postfix is a literal
    // type to acorn-typescript alone, which reads a generic call; tsc reads comparisons,
    // and so does this.
    for (source, printed) in [
        ("fn(a < b, -1(c) > (d, e));", "fn(a < b, -1(c) > (d, e));"),
        ("fn(a < b, -5..x > (d, e));", "fn(a < b, -(5).x > (d, e));"),
    ] {
        assert_two_comparisons(source, printed);
    }
}

#[test]
fn when_both_readings_fail_the_error_that_reached_further_is_reported() {
    for (source, message, header) in [
        // The operator reading got further: its error is about the text as written.
        (
            "fn(a < b, c + d > (e);",
            "Expected ',' or ')' after list element, found ';'",
            "1:22",
        ),
        (
            "x = { p: a < b, q: c > (d };",
            "Expected ')', found '}'",
            "1:27",
        ),
        (
            "fn(a < b, c + > (d));",
            "Expected expression, found '>'",
            "1:15",
        ),
        // Both stopped at one token: the list's error, the first reading tried.
        ("fn(a < b, c : d > (e));", "Expected '>', found ':'", "1:13"),
        // A refused fallback reports the list's error where the list stopped.
        (
            "fn(a < b, (c) < d >> (e, f));",
            "Expected '>', found '<'",
            "1:15",
        ),
    ] {
        assert_eq!(
            error(source),
            (message.to_owned(), header.to_owned()),
            "{source:?}"
        );
    }
}

#[test]
fn an_embedded_parse_reports_the_further_error_too() {
    // An expression island's parser is built by another constructor than a document's.
    let source = "fn(a < b, c + d > (e)";
    let error = tsv_ts::__private::parse_expression(
        source,
        100,
        tsv_ts::__private::IslandHost::default(),
        &mut tsv_ts::ast::AstStores::new(),
        "end of input",
        &|_, _| Ok(()),
    )
    .expect_err("the island must not parse");
    // past the `)`, in the host's coordinates — not at the `+` the list stopped on
    assert_eq!(error.position(), Some(100 + source.len()));
}

#[test]
fn a_goal_gate_in_the_tail_is_reported_as_it_stands() {
    // At the script goal `import.meta` is a goal gate, and the format fallback reads the
    // gate's mark off the error the parse ends on. The tail that meets one is not
    // abandoned: here the operator reading fails at the type literal's `;`, short of the
    // `import.meta`, and the rewind of the speculation around the list — an arrow head,
    // another tried list — would drop the gate's error with the list.
    for source in [
        "c ? (x = f<A, { p: X; [import.meta]: 1 }>(y)) : T => z;",
        "fn(a < b, { [k(f<A, { p: X; [import.meta]: 1 }>(y))]: 1 }, c + d > (e));",
    ] {
        let error = tsv_ts::__private::parse_with_goal(source, tsv_ts::Goal::Script)
            .expect_err("`import.meta` is no script's");
        assert!(error.is_goal_gated(), "{source:?}: {error}");
    }
}

#[test]
fn a_remembered_failure_is_not_reused_in_another_context() {
    // Each line holds a list that fails past its separator in the context it is first
    // read in and parses in the one it is read in again, so its `<` has to be tried
    // again rather than remembered as a failure. Every one reads as a generic call.
    for (source, printed) in [
        // `[Await]`: the parenthesized head is tried as an arrow function's, whose
        // parameter default is read under the arrow's own context, where `await k` is
        // no expression. The head is then the grouped expression it is, read under the
        // enclosing async function.
        (
            "async function g() {\n\treturn c ? (x = f<A, { [await k]: 1 }>(y)) : T => z;\n}",
            "async function g() {\n\treturn c ? (x = f<A, { [await k]: 1 }>(y)) : (T) => z;\n}",
        ),
        // `[Yield]`, the other way round: a function type's parameter annotation is
        // read under the enclosing generator, where `1 + yield` is no expression, and
        // read again as an arrow function's under the arrow's own context.
        (
            "function* g() {\n\tfn(a < b, (p: { [k(h<A, { [1 + yield]: 1 }>(y))]: 1 }) => p + 1 > (z));\n}",
            "function* g() {\n\tfn(a < b, (p: { [k(h<A, { [1 + yield]: 1 }>(y))]: 1 }) => p + 1 > z);\n}",
        ),
    ] {
        assert_eq!(stable(source), printed, "printed from {source:?}");
        assert_eq!(type_argument_lists(source), 1, "{source:?}");
        assert_eq!(type_argument_lists(printed), 1, "{printed:?}");
    }
}

#[test]
fn an_abandoned_list_answers_for_its_own_less_than_alone() {
    // A `<` further on is another question: a later sibling of the same call, a later
    // statement.
    for source in [
        "fn(a < b, c + d > (e, f), g<A, B>(h));",
        "fn(a < b, c + d > (e, f));\nx = g<A, B>(h);",
    ] {
        assert_eq!(stable(source), source);
        assert_eq!(type_argument_lists(source), 1, "{source:?}");
        // `a < b`, `c + d` and the `>` over it
        assert_eq!(binary_count(source), 3, "{source:?}");
    }
}

#[test]
fn a_list_tried_inside_a_tried_list_is_tried_once() {
    // Each level's computed key is read by the list tried around it and again by the
    // operator reading that replaces it, so a list tried inside the key would be tried
    // twice per level around it — the work doubling at every level — were its failure
    // not remembered. Deep enough that the doubled work takes minutes; remembered, the
    // parse is a few passes over a short line.
    let mut source = "k".to_owned();
    for _ in 0..22 {
        source = format!("a < b, {{ [({source})]: 1 }}, c + d > (e)");
    }
    let source = format!("fn({source});");
    let started = Instant::now();
    assert!(tsv_ts::__private::parse(&source).is_ok());
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "nested tried lists took {:?}",
        started.elapsed()
    );
}
