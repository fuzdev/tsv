//! Statement shapes the grammar has no production for, rejected at parse at both goals.
//!
//! The rejections themselves are `input_invalid_*` fixtures beside each feature's
//! fixtures; what a fixture cannot hold is WHERE and with WHAT message they report, that
//! the script goal rejects them too (every fixture input is a module), and that every
//! TypeScript surface refuses, not only the parse the fixture validator runs.

use tsv_ts::{Goal, StripError};

/// One rejection: the source, the message its error opens with, and the text the caret
/// sits on — its LAST occurrence in the source.
struct Rejection {
    source: &'static str,
    message: &'static str,
    at: &'static str,
}

const REJECTIONS: &[Rejection] = &[
    // `CaseBlock` holds at most one `DefaultClause`
    Rejection {
        source: "switch (a) { default: b(); default: c(); }",
        message: "A 'default' clause cannot appear more than once in a 'switch' statement",
        at: "default",
    },
    Rejection {
        source: "switch (a) { default: case 1: default: }",
        message: "A 'default' clause cannot appear more than once in a 'switch' statement",
        at: "default",
    },
    // `for await` is an `[+Await]` production; the nearest function-like scope decides
    Rejection {
        source: "function f() { for await (const x of y) {} }",
        message: FOR_AWAIT,
        at: "await",
    },
    Rejection {
        source: "const f = () => { for await (const x of y) {} };",
        message: FOR_AWAIT,
        at: "await",
    },
    Rejection {
        source: "class C { m() { for await (const x of y) {} } }",
        message: FOR_AWAIT,
        at: "await",
    },
    Rejection {
        source: "async function f() { function g() { for await (const x of y) {} } }",
        message: FOR_AWAIT,
        at: "await",
    },
    // a destructuring declaration binds its pattern only with an initializer
    Rejection {
        source: "let {a, b};",
        message: DESTRUCTURING,
        at: "{",
    },
    Rejection {
        source: "const [a];",
        message: DESTRUCTURING,
        at: "[",
    },
    Rejection {
        source: "var {a};",
        message: DESTRUCTURING,
        at: "{",
    },
    Rejection {
        source: "let x = 1, {a};",
        message: DESTRUCTURING,
        at: "{",
    },
    Rejection {
        source: "let {a}: X;",
        message: DESTRUCTURING,
        at: "{",
    },
    Rejection {
        source: "for (let {a}; ;) {}",
        message: DESTRUCTURING,
        at: "{a",
    },
    Rejection {
        source: "namespace N { const [a]: X; }",
        message: DESTRUCTURING,
        at: "[",
    },
    Rejection {
        source: "declare namespace N { function f() {} } let [a];",
        message: DESTRUCTURING,
        at: "[",
    },
    // a single-statement body takes a `Statement`, which no declaration is
    Rejection {
        source: "if (a) const x = 1;",
        message: "A lexical declaration cannot appear in a single-statement context",
        at: "const",
    },
    Rejection {
        source: "if (a) b(); else using x = y;",
        message: "A lexical declaration cannot appear in a single-statement context",
        at: "using",
    },
    Rejection {
        source: "async function f() { while (a) await using x = y; }",
        message: "A lexical declaration cannot appear in a single-statement context",
        at: "await using",
    },
    Rejection {
        source: "do const x = 1; while (a);",
        message: "A lexical declaration cannot appear in a single-statement context",
        at: "const",
    },
    Rejection {
        source: "if (a) function f() {}",
        message: "A function declaration cannot appear in a single-statement context",
        at: "function",
    },
    Rejection {
        source: "for (;;) async function f() {}",
        message: "A function declaration cannot appear in a single-statement context",
        at: "async",
    },
    Rejection {
        source: "for (x of y) function* g() {}",
        message: "A function declaration cannot appear in a single-statement context",
        at: "function",
    },
    // a bodiless overload signature is a function declaration too, and the strip, which
    // would otherwise blank it to `;` there, refuses it with the rest
    Rejection {
        source: "if (a) function f(): void\ng()",
        message: "A function declaration cannot appear in a single-statement context",
        at: "function",
    },
    Rejection {
        source: "while (a) class C {}",
        message: "A class declaration cannot appear in a single-statement context",
        at: "class",
    },
    Rejection {
        source: "if (a) @dec class C {}",
        message: "A class declaration cannot appear in a single-statement context",
        at: "@",
    },
    // a labelled item takes the same rule under its own message, inside an arm too
    Rejection {
        source: "l: class C {}",
        message: "A label can only precede a statement, not a declaration",
        at: "class",
    },
    Rejection {
        source: "l: @dec class C {}",
        message: "A label can only precede a statement, not a declaration",
        at: "@",
    },
    Rejection {
        source: "l: const x = 1;",
        message: "A label can only precede a statement, not a declaration",
        at: "const",
    },
    Rejection {
        source: "if (a) l: function f() {}",
        message: "A label can only precede a statement, not a declaration",
        at: "function",
    },
    // a bodiless function, async or generator, is a function declaration to it too
    Rejection {
        source: "l: function f(): void\ng()",
        message: "A label can only precede a statement, not a declaration",
        at: "function",
    },
    Rejection {
        source: "l: async function f(): Promise<void>",
        message: "A label can only precede a statement, not a declaration",
        at: "async",
    },
    Rejection {
        source: "l: function* g(): any",
        message: "A label can only precede a statement, not a declaration",
        at: "function",
    },
    // a class static block is `[~Return]`; a function-like scope inside it is not
    Rejection {
        source: "class C { static { return; } }",
        message: STATIC_BLOCK_RETURN,
        at: "return",
    },
    Rejection {
        source: "class C { static { if (a) { for (;;) return 1; } } }",
        message: STATIC_BLOCK_RETURN,
        at: "return",
    },
    Rejection {
        source: "class C { static { () => 1; return; } }",
        message: STATIC_BLOCK_RETURN,
        at: "return",
    },
    Rejection {
        source: "function f() { class C { static { return; } } }",
        message: STATIC_BLOCK_RETURN,
        at: "return",
    },
];

const STATIC_BLOCK_RETURN: &str = "A 'return' statement cannot be used inside a class static block";

const DESTRUCTURING: &str = "A destructuring declaration must have an initializer";

const FOR_AWAIT: &str =
    "'for await' is only allowed inside an async function or at the top level of a module";

/// The controls: each shape a rejection above sits next to that still parses, at both goals.
const CONTROLS: &[&str] = &[
    "switch (a) { default: switch (b) { default: } }",
    "async function f() { for await (const x of y) {} }",
    "const f = async () => { for await (const x of y) {} };",
    "class C { async m() { for await (const x of y) {} } }",
    // a static block is `[+Await]`; its bar on `await` is a deferred early error
    "class C { static { for await (const x of y) {} } }",
    "let {a} = b, [c] = d;",
    "for (const {a} of b) {}",
    "for (let [a] in b) {}",
    "async function f() { for await (const {a} of b) {} }",
    "for (const {a} = b; ;) {}",
    "declare const {a}: X;",
    "declare let [a]: X;",
    "declare namespace N { const {a}: X; namespace M { let [b]: Y; } }",
    "declare global { var {a}: X; }",
    "declare module 'm' { export const [a]: X; }",
    "namespace N { export declare const {a}: X; }",
    "if (a) var x = 1;",
    "if (a) type T = 1; else interface I {}",
    "while (a) enum E {}",
    "for (;;) const enum E {}",
    "do namespace N {} while (a);",
    "if (a) module M {}",
    "if (a) declare global {}",
    "if (a) abstract class C {}",
    "if (a) declare class C {}",
    "if (a) declare const x: number;",
    "if (a) declare let x: number;",
    "if (a) declare function f(): void;",
    "if (a) let = 1;",
    "l: var x = 1;",
    "l: declare function f(): void;",
    "l: abstract class C {}",
    "l: declare class C {}",
    "l: declare abstract class C {}",
    "l: declare const x: number;",
    "l: declare let x: number;",
    "l: @dec abstract class C {}",
    "l: @dec declare class C {}",
    "if (a) l: abstract class C {}",
    "class C { static { () => { return 1; }; } }",
    "class C { static { function f() { return; } } }",
    "class C { static { ({ m() { return; }, get g() { return 1; } }); } }",
    "class C { static { class D { m() { return; } } } }",
    "class C { static { (async function* () { return; }); } }",
    "class C { static {} m() { return; } }",
    // a top-level `return` stays accepted, the CommonJS exception
    "return;",
];

#[test]
fn each_control_parses_at_both_goals() {
    for source in CONTROLS {
        for goal in [Goal::Module, Goal::Script] {
            if let Err(error) = tsv_ts::__private::parse_with_goal(source, goal) {
                panic!("{source} ({goal:?}) must parse: {error}");
            }
        }
    }
}

/// The rendered error's `(line, column, message)`, read back off the caret form.
fn error_at(source: &str, goal: Goal) -> (usize, usize, String) {
    let err =
        tsv_ts::__private::parse_with_goal(source, goal).expect_err("the input must not parse");
    let rendered = format!("{err:#}");
    let mut lines = rendered.lines();
    let message = lines
        .next()
        .expect("a rendered error opens with its message")
        .to_string();
    let located = lines
        .next()
        .expect("a rendered error carries a `line:col source` line");
    let (position, _) = located.split_once(' ').unwrap_or((located, ""));
    let (line, column) = position
        .split_once(':')
        .expect("the located line is `line:col`");
    (
        line.parse().expect("line number"),
        column.parse().expect("column number"),
        message,
    )
}

#[test]
fn each_rejection_reports_its_message_at_its_token_at_both_goals() {
    for rejection in REJECTIONS {
        let source = rejection.source;
        for goal in [Goal::Module, Goal::Script] {
            let (line, column, message) = error_at(source, goal);
            assert_eq!(line, 1, "single-line source: {source}");
            assert!(
                message.starts_with(rejection.message),
                "{source} ({goal:?}): expected {:?}, got {message:?}",
                rejection.message
            );
            assert_eq!(
                column,
                source.rfind(rejection.at).expect("the caret's text") + 1,
                "the caret must sit on `{}`: {source} ({goal:?})",
                rejection.at
            );
        }
    }
}

/// The parse is shared, but each surface reaches it by its own entry, and `format` and the
/// type strip retry a failed module parse at the script goal: none of them may answer.
#[test]
fn every_typescript_surface_refuses_each_rejection() {
    for rejection in REJECTIONS {
        let source = rejection.source;
        assert!(tsv_ts::parse_to_json(source).is_err(), "parse: {source}");
        assert!(tsv_ts::format(source).is_err(), "format: {source}");
        assert!(
            matches!(tsv_ts::strip(source), Err(StripError::Parse(_))),
            "strip: {source}"
        );
        assert!(tsv_ts::parse_imports(source).is_err(), "imports: {source}");
    }
}
