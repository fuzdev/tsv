//! Accept and reject pins for the byte scans that find an arrow function's head, for what no
//! fixture can hold: a text one of the fixture oracles refuses (acorn-typescript, a `>=` in a
//! computed key of a type), and the runs of one-line cells around each boundary.
//!
//! Each expectation was graded against tsc's live parser
//! (`createSourceFile(...).parseDiagnostics`) and acorn-typescript; where the two part, the
//! test says which is followed.

fn accepts(source: &str) -> bool {
    tsv_ts::__private::parse(source).is_ok()
}

fn check(cases: &[&str], want: bool) {
    let wrong: Vec<&str> = cases
        .iter()
        .copied()
        .filter(|s| accepts(s) != want)
        .collect();
    assert!(
        wrong.is_empty(),
        "expected accepts == {want}:\n{}",
        wrong.join("\n")
    );
}

/// Whether `source` is one statement holding a call with type arguments, as against the
/// comparisons its brackets spell too.
fn is_call_with_type_arguments(source: &str) -> bool {
    let Ok(program) = tsv_ts::__private::parse(source) else {
        return false;
    };
    let json =
        tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(&program, source));
    let expression = &json["body"][0]["expression"];
    expression["type"] == "CallExpression" && expression["typeArguments"].is_object()
}

/// A computed key's operators are no brackets of the list, a `>=` included: only a `>` at the
/// list's own level closes.
#[test]
fn a_computed_key_holds_operators() {
    check(
        &[
            "x = <T extends { [a >= b]: c }>(d: T) => d;",
            "x = async <T extends { [a >= b]: c }>(d: T) => d;",
            "x = <T extends { [a <= b]: c }>(d: T) => d;",
            "x = <T extends A<{ [a >= b]: c }>= D>(d: T) => d;",
        ],
        true,
    );
}

/// A type-parameter list among type arguments closes the same way, and a `>=` between operands
/// stays one: a `class` ahead of an `extends` heads no such list. acorn-typescript refuses a
/// `const` type parameter on a function type.
#[test]
fn a_nested_list_closes_ahead_of_its_default() {
    check(
        &[
            "x = (a): E<<const T extends A<B>= C>() => T> => b;",
            "x = (a): E<<T extends A<B<C>>= D<F>>() => T> => b;",
            "x = (a): E<<T extends A<B>= C, U extends A<B>= C>() => T> => b;",
            "x = (a): E<<T extends <U extends A<B>= C>() => U>() => T> => b;",
            "x = (a): E<<T, V = A, U extends B<C> = D>() => U> => b;",
            "x = (a): E<<T, V = A, U extends B<C>= D>() => U> => b;",
            "x = (a): E<<T, V = A, W = F, U extends B<C>= D>() => U> => b;",
            "x = (a): E<<T, V /* c */ = /* c */ A /* c */, U extends B<C>= D>() => U> => b;",
            "x = async <T>(a): E<<T, V = A, U extends B<C>= D>() => U> => b;",
            "f<<T, V = A, U extends B<C>= D>() => U>(b);",
            "f<A, <T, V = A, U extends B<C>= D>() => 1>(b);",
            "f(a < b, c = d, class extends C {} >= e);",
            "f(a << b, c = d, class extends C {} >= e);",
            "f(a < b, c = d, e >= g, h > (i));",
            "f(a < b, c == d, e >= g, h > (i));",
            "f(a << b, c = d => d, e >= (g));",
            "x = a < b < class extends C {} >= d;",
            "f(a < b < class extends C {} >= d, e > (g));",
            "f(a < b < c >= d, e > (g));",
            "f(a < b < c, d = e >= g, h > (i));",
            "x = a < b\ntype F<T extends A<B>= C> = D<T>\n(c)",
        ],
        true,
    );
}

/// The default a later type parameter takes says nothing of the list, whatever type it is, and
/// the constraint past it does. Read as comparisons, each call here would print as two of
/// them, so the call is what is asked for. acorn-typescript agrees on each.
#[test]
fn a_nested_list_closes_ahead_of_its_default_past_any_other() {
    let defaults = [
        "A.B",
        "A[]",
        "A['b']",
        "A<B>",
        "A<<W>() => W>",
        "A.B<C, D>[]",
        "A | B",
        "| A & B",
        "string | null",
        "'a'",
        "', W extends '",
        "-1",
        "`a${B}`",
        "{}",
        "{ a: B; c: D }",
        "{ [a / b]: C }",
        "{ [/x/.b]: C }",
        "{ [/,/.b]: C }",
        "{ [a / b]: C } | { [/x/.b]: C }",
        "[a: B, c?: D, ...E[]]",
        "(A)",
        "() => A",
        "(a: B, c: D) => a is B",
        "<W extends A<B>= C>(a: W) => W",
        "new (a: B) => C",
        "abstract new <W>() => W",
        "A extends B ? C : D",
        "A extends infer W extends B ? W : D",
        "import('a').B<C>",
        "typeof a.b<C>",
        "keyof typeof a",
        "readonly A[]",
        "A /* , W extends */",
        "A // , W extends\n",
        "\nA\n.B\n",
    ];
    for default in defaults {
        for close in ["= D", " = D"] {
            let list = format!("<T, V = {default}, U extends B<C>{close}>() => U");
            let constraint = format!("<T, V extends {default}, U extends B<C>{close}>() => U");
            for call in [
                format!("f<{list}>(b);"),
                format!("f<A, {list}>(b);"),
                format!("f<A, {constraint}>(b);"),
            ] {
                assert!(is_call_with_type_arguments(&call), "no call: {call}");
            }
            check(
                &[
                    &format!("new F<A, {list}>(b);"),
                    &format!("x = (a): E<{list}> => b;"),
                    &format!("x = async <T>(a): E<{list}> => b;"),
                    &format!("x = (a): E<A, {list}> => b;"),
                ],
                true,
            );
        }
    }
}

/// A `<` ahead of a generic function's list reads past its glued default to the `>` that
/// answers it: a call where a `(` stands behind that one, with the function a type among its
/// arguments, and else three arguments, the comparisons on either side of an arrow function.
#[test]
fn a_comparison_reads_past_a_generic_function() {
    for list in ["T extends B<C>= D", "T, V = A.B, U extends B<C>= D"] {
        let call = format!("a < b, <{list}>(d: T) => e, h > (j);");
        assert!(is_call_with_type_arguments(&call), "no call: {call}");

        let source = format!("f(a < b, <{list}>(d: T) => e, h > j);");
        let program = tsv_ts::__private::parse(&source).expect("parse failed");
        let json = tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(
            &program, &source,
        ));
        let arguments = &json["body"][0]["expression"]["arguments"];
        assert_eq!(arguments[0]["type"], "BinaryExpression", "{source}");
        assert_eq!(arguments[1]["type"], "ArrowFunctionExpression", "{source}");
        assert_eq!(arguments[2]["type"], "BinaryExpression", "{source}");
    }
}

/// The closes a parse keeps are the ones it would find again, which a debug build asserts at
/// each ask: from behind a group or a string that heads a list, and in and around a constraint
/// that closes ahead of a default.
#[test]
fn a_kept_close_is_the_one_found_again() {
    let elements = [
        "a < (b) < c",
        "a < (b) < c >= d",
        "a < 'b' < c",
        "a < b['c'] < d",
        "a < { b } < c",
        "a < (b) < g, <T, V = A.B, U extends B<C>= D>(d: T) => e",
        "a < (b), <T extends [A] | B<C>= C, U extends 'a' | A<(B)>= D>(d: T) => e",
        "f<A, <T, V = [A], U extends (A) | B<(C), D<E>>= (D)>() => (U)>(b)",
        "a < b, class A<T, U extends B<C>= D> extends C {} >= (e)",
    ];
    for one in elements {
        for two in elements {
            check(&[&format!("f({one}, {two}, {one});")], true);
        }
    }
    // A call's arguments are no type parameters, but the list is asked for ahead of that.
    check(
        &[
            "f(a << b, a<T extends [A] | B<C>= D>(d));",
            "f(a < (b) < c, a < T extends A<'b'>= D > (d));",
        ],
        false,
    );
}

/// Only a list with an element headed as a type parameter is closes ahead of an `=`. Any other
/// `<` compares, and a `>=` past it does too: behind a name, a `class`, named or not, a
/// sibling's assignment or an equality, once a list that is one has closed, and where the head
/// is a literal's or a comment's text.
#[test]
fn a_comparison_closes_at_no_greater_equal() {
    check(
        &[
            "f(a < (b) < c >= d > (e));",
            "f(a < (b) < class extends C {} >= d > (e));",
            "f(a < (b) < c, d = e >= g > (h));",
            "f(a < (b) < c == d >= e > (g));",
            "f(a < (b) < c, <T extends A>(d) => e >= g > (h));",
            "f(a < (b) < c, <T extends A>(d) => e, g < h >= i > (j));",
            "f(a < (b) < g, c = class AB extends C {} >= d > (e));",
            "f(a < (b) < g, c = d, class AB extends C {} >= d > (e));",
            "f(a < (b) < g, c = d.e, class extends C {} >= d > (e));",
            "f(a < (b) < g, c = [d], class /* c */ extends C {} >= d > (e));",
            "f(a < (b) < g, c = /, d extends /, e >= h > (i));",
            "f(a < (b) < g, c = [/],d extends B/], e >= h > (i));",
            "f(a < (b) < g, c = ', d extends ', e >= h > (i));",
            "f(a < (b) < g, c = `, d extends ${1}`, e >= h > (i));",
            "f(a < (b) < g /* , d extends */, e >= h > (i));",
            "f(a < (b) < c, class AB extends C {} < d >= e > g > (h));",
            "f(a < (b) < c, class extends C {} < d >= e > g > (h));",
            "f(a < (b) < c, class /* c */ extends C {} < d >= e > g > (h));",
            "f(a < (b) < c, d = /, e extends / < e >= g > h > (i));",
            "f(a < (b) < c, d = ', e extends ' < e >= g > h > (i));",
            "f(a < (b) < g, /<T extends B<C>= d>>/ > (e));",
            "f(a < (b) < /x, T extends B<C>= d/, h > (e) > (j));",
            "f(a < (b) < c, <T extends A>(d) => e, g < h >= i > j > (k));",
            "f(a << b, c = d, class AB extends C<D> {} >= (e));",
            "x = a << b, c = d\ne < f, g >= (h)",
            "x = a << b, c = 1\ne < f, g >= (h)",
            "x = a << b, c = d<e>\nf < g, h >= (i)",
        ],
        true,
    );
}

/// The `>` of a list closes ahead of a default's `=`, and of no other `=`.
#[test]
fn only_a_default_follows_a_glued_close() {
    check(
        &[
            "x = <T extends A<B>= C>() => 1;",
            "x = <const T extends A<B>= C>() => 1;",
            "x = <T extends A<B>= C,>() => 1;",
            "class D { m = <T extends A<B>= C>() => 1; }",
            "f<<const T extends A<B>= C>() => 1>(x);",
            "f</* c */ <T extends A<B>= C>() => 1>(x);",
            "x = (a): new <T extends A<B>= C>() => T => a;",
        ],
        true,
    );
    check(
        &[
            "x = <T>= 1;",
            "x = <T extends A<B>= C>(y);",
            "x = <T extends A<B>=>= C>() => 1;",
            "x = a << T extends A<B>= C;",
        ],
        false,
    );
}
