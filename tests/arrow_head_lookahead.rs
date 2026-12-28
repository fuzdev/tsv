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
            "switch (a) { case (b): E < /x, T extends B<C>= d> => f/; }",
            "switch (a) { case (b): E | F < /x, T extends B<C>= d> => f/; }",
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

/// A return type ends at the first word its grammar does not take, and an operator's
/// parenthesized operand does not end it. acorn-typescript refuses `readonly` over a `unique`
/// operand.
#[test]
fn a_return_type_ends_where_its_grammar_does() {
    check(
        &[
            "x = (): readonly unique (symbol) => y;",
            "x = (a): asserts a is B => c;",
            "x = (a): asserts this is B => c;",
            "x = (a): asserts asserts is B => c;",
            "x = (a): is is B => c;",
            "x = (a): B extends infer U extends C ? 1 : 2 => c;",
            "switch (a) { case (b): c[0]\nd => e }",
            "switch (a) { case (b): c.d\ne => f }",
            "switch (a) { case (b): 'c'\nd => e }",
            "switch (a) { case (b): class C {} d => e }",
            "switch (a) { case (b): unique(c)\nis => d }",
            "switch (a) { case (b): unique(c)\nis\nd => e }",
            "switch (a) { case (b): c\nis\nd => e }",
            "switch (a) { case (b): c.asserts\nd => e }",
            "switch (a) { case (b): abstract /*\n*/ d => e }",
        ],
        true,
    );
    check(
        &[
            "x = (a): asserts (a) => b;",
            "x = (a): asserts a b => c;",
            "x = (a): B C => c;",
            "switch (a) { case (b): c is d => 1 }",
            "x = (a): b\nis c => d;",
            "x = (a): is <T>(b: T) => T => c;",
            "x = (a): A.unique (b) => c;",
        ],
        false,
    );
}

/// An `extends` behind a complete type is a conditional type's, whatever the type ends on, and
/// one anywhere else is a type's name. A conditional type takes its `extends` on the line the
/// tested type ends on, where an `infer`'s constraint may start a line.
#[test]
fn an_extends_is_a_keyword_behind_a_complete_type() {
    check(
        &[
            "x = (a): extends<C[]> => b;",
            "x = (a): extends<C[]>[] => b;",
            "x = async <T>(a): extends<C[]> => b;",
            "x = (a): B & extends<C[]> => b;",
            "x = (a): B | extends<C[]> => b;",
            "x = (a): keyof extends<C[]> => b;",
            "x = (a): a is extends<C[]> => b;",
            "x = (a): (b: B) => extends<C[]> => d;",
            "x = (a): B extends extends<C[]> ? D : E => b;",
        ],
        true,
    );
    check(
        &[
            "x = (a): B extends C ? D : E => b;",
            "x = (a): extends extends C ? D : E => b;",
            "x = (a): A.extends extends C ? D : E => b;",
            "x = (a): typeof b extends C ? D : E => b;",
            "x = (a): B[] extends C ? D : E => b;",
            "x = (a): [B] extends C ? D : E => b;",
            "x = (a): (B) extends C ? D : E => b;",
            "x = (a): { b: B } extends C ? D : E => b;",
            "x = (a): B<C> extends D ? E : F => b;",
            "x = (a): 'b' extends C ? D : E => b;",
            "x = (a): `b` extends C ? D : E => b;",
            "x = (a): -1 extends C ? D : E => b;",
            "x = (a): B /* c */ extends C ? D : E => b;",
            "x = (a): B extends\nC ? D : E => b;",
            "x = (a): B extends infer U\nextends C ? D : E => b;",
        ],
        true,
    );
    check(
        &[
            "x = (a): B\nextends C ? D : E => b;",
            "x = (a): B[]\nextends C ? D : E => b;",
            "x = (a): B /*\n*/ extends C ? D : E => b;",
            "switch (a) { case (b): c\nextends => d }",
        ],
        false,
    );
}

/// A parameter named as a type operator is, in the predicate about it: a return type's first
/// word with an `is` on its line. Anywhere else the word is the operator and the `is` its
/// operand, as it is behind a `typeof`, which names no parameter.
#[test]
fn a_predicate_about_a_parameter_named_as_a_type_operator() {
    for name in ["unique", "keyof", "readonly", "infer"] {
        let cases = [
            format!("x = ({name}: B): {name} is C => d;"),
            format!("x = async <T>({name}: B): {name} is C => d;"),
            format!("x = a ? ({name}: B): {name} is C => d : e;"),
            format!("x = (a): ({name}: B) => {name} is C => d;"),
            format!("x = (a): new ({name}: B) => {name} is C => d;"),
            format!("x = (a): <T>({name}: B) => {name} is C => d;"),
            format!("x = ({name}): {name} is (b: B) => C => d;"),
            format!("x = ({name}): {name} /* c */ is /* c */ B => c;"),
            format!("x = ({name}): asserts {name} is B => c;"),
            format!("switch (a) {{ case ({name}): {name} is B => c: d }}"),
        ];
        check(&cases.each_ref().map(String::as_str), true);
    }
    check(
        &[
            "x = (a): unique is[] => c;",
            "x = (a): keyof\nis<B[]> => c;",
            "x = (a): B | keyof is<C[]> => d;",
            "x = (a): B extends keyof is<C[]> ? D : E => c;",
            "x = (a): typeof is<B[]> => c;",
            "x = (a): (b: B) => typeof is<C[]> => d;",
        ],
        true,
    );
    check(
        &[
            "x = (a): keyof is => c;",
            "x = (a): B | unique is C => d;",
            "x = (a): unique\nis B => c;",
            "switch (a) { case (b): unique\nis => d }",
        ],
        false,
    );
}

/// A word that is a type operator, a predicate's or a construct type's names a type where the
/// grammar takes a name: behind a `.`, and an `is` or `abstract` that starts a type.
#[test]
fn a_return_type_named_as_a_keyword_is() {
    check(
        &[
            "x = (a): is<B[]> => c;",
            "x = (a): is<B[]>[] => c;",
            "x = (a): is extends B ? C : D => c;",
            "x = (a): abstract<B | C> => d;",
            "x = (a): abstract\nnew () => T => c;",
            "x = (a): abstract new <T>() => T => c;",
            "x = (a): A.new<B[]> => c;",
            "x = (a): A.\nnew<B[]> => c;",
            "x = (a): A.extends<B[]> => c;",
            "x = (a): A.keyof => c;",
            "x = (a): a is is<B[]> => c;",
            "x = (a): a is A.is<B[]> => c;",
            "x = (a): a is <T>(b: T) => T => c;",
            "x = (is): is is is => c;",
            "x = (asserts): asserts is T => c;",
            "x = <T>(a): is<B[]> => c;",
            "x = async <T>(a): is<B[]> => c;",
            "x = a ? (b): is<C[]> => d : e;",
            "x = a ? async <T>(b): is<C[]> => d : e;",
        ],
        true,
    );
}

/// tsc takes the name behind an `asserts` on its line alone, so an `asserts` that ends its line
/// is a statement. acorn-typescript reads on past the break and refuses the first, and reads the
/// second as an arrow function, which tsc refuses.
#[test]
fn an_asserts_that_ends_its_line() {
    check(&["switch (a) { case (b): asserts\nd => e }"], true);
    check(&["x = (a): asserts\na => b;"], false);
}

/// Behind `async`, a `<` with no arrow function's tail is what it is behind any other name.
/// tsc parses the `<…>` as type parameters first, with error recovery, and rejects each of
/// these where that parse runs on to an arrow (as prettier does, through it); the grammar has
/// no such reading, and acorn-typescript takes the comparison.
#[test]
fn a_comparison_of_async_ahead_of_an_arrow_function() {
    check(
        &[
            "x = async < a ? b : (d) => e;",
            "x = async < a ? b > (c) : d => e;",
            "x = async < b ? (c) => 1 : 2;",
            "x = [async < a, b ? c > (d) : e => f];",
            "x = async < b; q = c ? a > (b) : d => e;",
            "x = async < b;\n(c) => 1;",
        ],
        true,
    );
}

/// In a conditional's consequent, `async<A>()` ahead of the `:` and a bare arrow parameter is a
/// call. acorn-typescript refuses it. Without the type arguments the `:` is a return type's, to
/// tsc and acorn-typescript as well.
#[test]
fn an_empty_async_call_ahead_of_a_bare_arrow_parameter() {
    check(
        &[
            "x = a ? async<A>() : b => c;",
            "x = a ? async<A, B>() : b => c;",
        ],
        true,
    );
    check(&["x = a ? async() : b => c;"], false);
}

/// A type parameter named as a modifier is, and what stands behind one. A modifier takes its
/// name on its own line. acorn-typescript refuses `<out out>`.
#[test]
fn a_type_parameter_named_as_a_modifier() {
    check(
        &[
            "x = <out\nextends A>(a) => b;",
            "x = <out /*\n*/ extends A>(a) => b;",
            "x = async <out\nextends A>(a) => b;",
            "x = (a): E<<out\nextends A>() => T> => b;",
            "x = async <out, T>(a) => b;",
            "x = async <out = A>(a) => b;",
            "x = async <out out>(a) => b;",
        ],
        true,
    );
    check(
        &[
            "x = <out extends A>(a) => b;",
            "x = async <out extends A>(a) => b;",
            "x = <in extends A>(a) => b;",
            "x = async <in\nextends A>(a) => b;",
        ],
        false,
    );
}

/// A default stands in a nested list of type parameters and in no list of type arguments, so
/// the `=` behind a comparison's sibling ends the scan and the one in a generic function type
/// does not.
#[test]
fn a_default_among_nested_lists() {
    check(
        &[
            "x = async <T, U = <V, W = A>() => V>(a) => b;",
            "x = async <T, U extends <V, W = A>() => V>(a) => b;",
            "x = async <T, U = new <V = A>() => V>(a) => b;",
            "x = async <T, U = abstract new <V = A>() => V>(a) => b;",
            "x = async <T, U = (b) => b is <V = A>() => V>(a) => b;",
            "x = async <T, U = B | (<V = A>() => V)>(a) => b;",
            "x = async <T, U = B<<V = A>() => V>>(a) => b;",
            "x = async <T, U = B<C, <V = A>() => V>>(a) => b;",
            "x = async <T, U = (b: <V = A>() => V) => <V = A>() => V>(a) => b;",
            "x = async <T, U = B extends C ? <V = A>() => V : <V = A>() => V>(a) => b;",
            "x = async <T, U = import('m')<B>, V = A>(a) => b;",
            "x = async <T, U = B<{ [c = d]: e }>>(a) => b;",
            "x = async <T, U extends A<B>= C>(a) => b;",
            "f(async < a, b = async < a, b = async < a);",
            "enum F { A = async < b, B = async < b, C = async < b }",
            "x = [async < a, b = async < c > (d)];",
        ],
        true,
    );
}

/// A `>` with an arrow function's tail behind it, past the end of a comparison of `async`.
/// Every parser reads these.
#[test]
fn a_comparison_of_async_ends_ahead_of_a_later_close() {
    check(
        &[
            "x = async < 1; q = c ? a > (b) : d => e;",
            "f(async < b); q = c ? a > (b) : d => e;",
            "x = async < 1 ? b > (c) : d => e;",
            "x = async < b;\nconst g = <T>(x) => y;",
            "x = async < class extends B {} ? c > (d) : e => f;",
            "x = async < b, c = d\ne < f, g > (h)",
            "x = async < a == b ? c > (d) : e => f;",
            "f(async < a, b == c ? d > (e) : g => h);",
            "x = [async < a, b = c]; q = d ? e > (f) : g => h;",
        ],
        true,
    );
}

/// An `async` head's `=>` makes the arrow function, and nothing short of a parameter list
/// between the two does.
#[test]
fn a_list_behind_async_that_heads_no_arrow_function() {
    check(
        &[
            "async <T>x => y;",
            "async <T>(1) => y;",
            "async <>(x) => y;",
            "async <void>(x) => y;",
            "async <,>(x) => y;",
            "async <T,,>(x) => y;",
            "async <A[]>(x) => y;",
            "async <T extends A ? 1 : 2>(x) => y;",
            "async\n<T>(a) => b;",
            "async<T>(x)\n(z) => 1;",
            "x = a ? async <T>(b) : c;\nd => e : f;",
            "x = a < B | await\n<C>(e) > (t);",
        ],
        false,
    );
}

/// A break behind an `await` that a comment carries stays in the output, so the `<` past it opens
/// the operand's own type assertion there too.
#[test]
fn a_type_assertion_awaited_past_a_comment() {
    check(
        &[
            "x = a < B | await // c\n<C>(e) > (t);",
            "x = a < B | await /* c\n */ <C>(e) > (t);",
        ],
        true,
    );
}

/// A comment or a line break in any gap of an `async <T>(…) =>` head the grammar leaves open
/// moves nothing, whatever the comment holds. The grammar takes no line break ahead of the
/// `=>`, where tsc and acorn-typescript read one.
#[test]
fn the_gaps_of_an_async_generic_head() {
    check(
        &[
            "x = async /* c > ( */ <T>(a) => b;",
            "x = async <T> /* > */ (a) => b;",
            "x = async <T /* > */>(a) => b;",
            "x = async </* > */ T, /* , */ U>(a) => b;",
            "x = async <T // > (\n>(a) => b;",
            "x = async <T // = >\n, U>(a) => b;",
            "x = async <T,>(a) => b;",
            "x = async <T, /* c */>(a) => b;",
            "x = async <\nT\n>(a) => b;",
            "x = async <T>\n(a) => b;",
            "x = async <T>(a)\n: B => c;",
            "x = async <T>(a: T /* ) => */): /* => */ B /* c */ => c;",
            "x = async <T /* c */ extends /* c */ A>(a) => b;",
            "x = async <T /* c */ = /* c */ A>(a) => b;",
            "x = async <const /* c */ T>(a) => b;",
            "x = async <T extends '>('>(a) => b;",
            "x = async <T extends `>${A}`>(a) => b;",
        ],
        true,
    );
    check(
        &[
            "x = async <T>(a)\n=> b;",
            "x = async // c\n<T>(a) => b;",
            "x = async /* c\n */ <T>(a) => b;",
            "x = async <const\nT>(a) => b;",
        ],
        false,
    );
}
