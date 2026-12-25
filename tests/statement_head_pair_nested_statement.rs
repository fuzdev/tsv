//! The pair a statement keeps around the node it starts with (`(function () {}).call(this);`),
//! where another statement is printed while the first is still being built.
//!
//! A statement cannot open on `function`, `class`, `{` or `let [`, so the printer pairs the
//! leftmost node, whichever tail follows it. That node's own body can hold statements, and so
//! can a later argument or index. Each states its own answer to the same question, and the
//! outer statement's has to hold after them. Losing it is a rejection for an anonymous node
//! (`function () {…}.call(this);`) and a different program for a named one: `function f() {…}
//! + 1;` is a declaration and an expression statement.
//!
//! The positions are generated here; the common forms are fixture-pinned
//! (`typescript/statements/expression_statement_leftmost_body_statement`).

use serde_json::Value;

/// Module-goal formatting, or Script-goal for the sloppy-only `let` rows.
fn format(source: &str, goal: tsv_ts::Goal) -> Result<String, String> {
    tsv_ts::format_with(source, tsv_ts::FormatOptions::new().goal(goal)).map_err(|e| e.to_string())
}

/// The wire tree with its positions removed: what the text means, whatever its layout.
fn meaning(source: &str, goal: tsv_ts::Goal) -> Result<Value, String> {
    let json = tsv_ts::parse_to_json_with(source, tsv_ts::JsonOptions::new().goal(goal))
        .map_err(|e| e.to_string())?;
    let mut value: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    strip_positions(&mut value);
    Ok(value)
}

fn strip_positions(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("start");
            map.remove("end");
            map.values_mut().for_each(strip_positions);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_positions),
        _ => {}
    }
}

/// What is wrong with `source`'s output, or `None`: it must parse, mean what `source` means,
/// and format to itself.
fn fault(source: &str, goal: tsv_ts::Goal) -> Option<String> {
    let check = || -> Result<(), String> {
        let before = meaning(source, goal).map_err(|e| format!("input rejected: {e}"))?;
        let output = format(source, goal).map_err(|e| format!("format failed: {e}"))?;
        let after = meaning(&output, goal).map_err(|e| format!("rejected: {e}\n{output}"))?;
        if before != after {
            return Err(format!("another program:\n{output}"));
        }
        let again = format(&output, goal)?;
        if again != output {
            return Err(format!("unstable:\n{output}\nthen\n{again}"));
        }
        Ok(())
    };
    check().err()
}

fn assert_all(sources: &[String], goal: tsv_ts::Goal) {
    let faults: Vec<String> = sources
        .iter()
        .filter_map(|source| fault(source, goal).map(|fault| format!("{source}\n  {fault}")))
        .collect();
    assert!(
        faults.is_empty(),
        "{} of {} lose the statement's pair:\n{}",
        faults.len(),
        sources.len(),
        faults[..faults.len().min(5)].join("\n")
    );
}

/// The nodes a statement cannot open on, each with `BODY` where a statement can sit inside it.
const HEADS: &[&str] = &[
    "(function () { BODY })",
    "(async function () { BODY })",
    "(function* () { BODY })",
    "(function f() { BODY })",
    "(function (p = () => { BODY }) {})",
    "(class { m() { BODY } })",
    "(class C { m() { BODY } })",
    "(class extends (function () { BODY }) {})",
    "(class { f = () => { BODY }; })",
    "(class { static { BODY } })",
    "(class { [(() => { BODY })()] = 1; })",
    "(@dec class { m() { BODY } })",
    "({ m() { BODY } })",
    "({ m: function () { BODY } })",
    "({ [(() => { BODY })()]: 1 })",
    "({ m: `${() => { BODY }}` })",
];

const BODIES: &[&str] = &[
    "a;",
    "const b = 1;",
    "(function () { a; }).call(this);",
    "(function () { (class { m() { ({ m() { a; } }).m(); } }).name; }).call(this);",
    "({ a } = b);",
    "if (a) b;",
];

const TAILS: &[&str] = &[
    ".call(this)",
    ".m",
    "[0]()",
    "[a]",
    "?.m()",
    "!.m",
    ".m = 1",
    ".m++",
    " + 1",
    " && b",
    " ? b : c",
    " as T",
    " as T, b",
    ".m`t`",
    ".a(() => { a; }).b((c) => { a; }).d()",
    ".a((b // c\n) as T).b(() => { a; }).d()",
];

#[test]
fn every_head_keeps_its_pair_under_every_tail() {
    let mut sources = Vec::new();
    for head in HEADS {
        for body in BODIES {
            for tail in TAILS {
                sources.push(format!("{}{tail};\n", head.replace("BODY", body)));
            }
        }
    }
    assert_all(&sources, tsv_ts::Goal::Module);
}

#[test]
fn every_position_of_the_outer_statement_keeps_the_pair() {
    let hosts = [
        "l: STMT",
        "if (a) STMT else STMT",
        "for (;;) STMT",
        "for (const b of c) STMT",
        "while (a) STMT",
        "do STMT while (a);",
        "{ STMT a; STMT }",
        "switch (a) { case 1: STMT default: STMT }",
        "function g(p = () => { STMT }) { STMT }",
        "class K { static { STMT } f = () => { STMT }; m() { STMT } }",
        "const t = `${() => { STMT }}`;",
        "foo.a(() => { STMT }).b(() => { STMT }).c();",
    ];
    let mut sources = Vec::new();
    for host in hosts {
        for head in HEADS {
            for tail in [".call(this)", ".a().b().c()", " + 1"] {
                let statement = format!("{}{tail};", head.replace("BODY", "a;"));
                sources.push(format!("{}\n", host.replace("STMT", &statement)));
            }
        }
    }
    assert_all(&sources, tsv_ts::Goal::Module);
}

#[test]
fn a_leading_let_keeps_its_pair_past_a_statement_or_a_comment_shell() {
    // `let` is a name in sloppy script code alone. The chain prints its base again after the
    // arguments, so a statement in an argument reaches it as one in the index does. A shell
    // around a commented cast or update operand withholds the pair from a node that starts
    // INSIDE it, and holds no other node of the statement.
    let mut sources = Vec::new();
    for statement in ["a;", "(function () { a; }).call(this);"] {
        for shape in [
            "(let)[(() => { BODY })()];",
            "(let)[(() => { BODY })()] = 1;",
            "(let)[0].a(() => { BODY }).b(() => { BODY }).c();",
            "(let)[(b // c\n)++].a().b().c();",
            "(let)[0].a((b // c\n) as T).b().c();",
            "for ((let)[(() => { BODY })()] = 1; ; ) b;",
            "for ((let)[0].a(() => { BODY }).b(() => { BODY }).c(); ; ) b;",
            "for ((let)[(() => { BODY })()] in b) c;",
            "for ((let).a(() => { BODY }).b(() => { BODY }).c().d of b) c;",
        ] {
            sources.push(format!("{}\n", shape.replace("BODY", statement)));
        }
    }
    assert_all(&sources, tsv_ts::Goal::Script);
}

#[test]
fn a_shell_that_opens_the_statement_is_the_pair() {
    // The shell's `(` is the statement's first token, so the node inside takes none of its own.
    for (source, expected) in [
        (
            "({ m() { a; } } // c\n) as T;\n",
            "(\n\t{\n\t\tm() {\n\t\t\ta;\n\t\t}\n\t} // c\n) as T;\n",
        ),
        (
            "((function () { a; } // c\n) as T).a().b().c();\n",
            "(\n\t(\n\t\tfunction () {\n\t\t\ta;\n\t\t} // c\n\t) as T\n)\n\t.a()\n\t.b()\n\t.c();\n",
        ),
    ] {
        assert_eq!(
            format(source, tsv_ts::Goal::Module).as_deref(),
            Ok(expected),
            "{source:?}"
        );
        assert_eq!(fault(source, tsv_ts::Goal::Module), None);
    }
}
