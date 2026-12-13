//! A parenthesized object or array literal or assignment is no destructuring ASSIGNMENT
//! target: ecma262 re-reads a literal as a pattern only when it is not parenthesized, acorn
//! rejects it (`Assigning to rvalue`), and the paren-free reprint would be a different, valid
//! program (`[(a = b)] = xs` as the default `[a = b] = xs`). tsv rejects it wherever an `=`
//! target, a for-in/of head or a Svelte pattern converts.
//!
//! The fixture `typescript/expressions/destructuring/paren_target` pins the rejection over
//! the positions and the accepted simple targets; the validator grades only that each
//! `input_invalid_*` file fails. What stays here is what a fixture cannot assert: the error's
//! position, and the accepted neighbours whose verdict hangs on which recorded pair the
//! lookup reads — a pair recorded outside a binding pattern, a pair one node off the target,
//! and a pair recorded before a function body's statements.

/// Each rejection names an invalid assignment target at the `(` of the pair around the
/// literal or assignment — the outermost pair, when two wrap it.
#[test]
fn parenthesized_literal_target_rejects_at_its_paren() {
    for (source, at) in [
        ("({}) = 1;", "({})"),
        ("(([a])) = x;", "(([a]))"),
        ("[((a = b))] = xs;", "((a = b))"),
        ("[a, ({ b })] = xs;", "({ b })"),
        ("({ a: ([b]) } = x);", "([b])"),
        ("[...({ a })] = x;", "({ a })"),
        ("x = ({ a }) = 1;", "({ a }) = 1"),
        ("f(({ a }) = x);", "({ a }) = x"),
        ("for (({ a }) of xs);", "({ a }) of"),
        ("for ([(a = b)] in o);", "(a = b)"),
        // the pair is read before a later element's function body cuts the record back
        ("[({ b }), a = function () { s1; s2; }] = x;", "({ b })"),
    ] {
        let error = tsv_ts::__private::parse(source).expect_err(source);
        let (message, position) = (error.to_string(), error.position());
        assert!(
            message.contains("Invalid assignment target"),
            "{source:?}: {message}"
        );
        assert_eq!(
            position,
            source.find(at),
            "{source:?} points at {at:?}: {message}"
        );
    }
}

/// The neighbours that keep parsing: a pair around a simple target or one node inside a
/// member target, a pair that is no target's (an arrow's parameter, a default's value, a
/// right side, a conditional's branch), a compound operator's left, which ecma262 never
/// re-reads as a pattern, and an object rest's target, which admits no pattern at all — an
/// early error deferred with or without the pair, and tsc's parser accepts both.
#[test]
fn neighbouring_pairs_parse() {
    for source in [
        "[(a)] = xs;",
        "(a) = 1;",
        "((a)) = 1;",
        "(a.b) = 1;",
        "[({ a }).b] = x;",
        "[(a = b).c] = x;",
        "({ a: (b = c).d } = x);",
        "[a] = ({ b });",
        "[a] = [(b = c)];",
        "({ a } = ({ b } = c));",
        "[a = ([b] = c)] = x;",
        "for (({ a }).b of xs);",
        "(a = ({ b })) => 1;",
        "async ({ a }) => 1;",
        "x ? ({ a }) : (b) => c;",
        "while ((m = re.exec(s)));",
        "({ a } += x);",
        "([a] += x);",
        "[(a = b)] ??= xs;",
        "[(a as any)] = x;",
        "(f()) = 1;",
        // an object rest's target admits no pattern, parenthesized or not: deferred alike
        "({ ...({ a }) } = x);",
        "({ ...([a]) } = x);",
    ] {
        assert!(tsv_ts::__private::parse(source).is_ok(), "{source:?}");
    }
}
