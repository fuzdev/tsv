//! An instantiation expression followed by `as` / `satisfies` on the same line.
//!
//! tsc keeps a type-argument list ahead of any binary operator
//! (`canFollowTypeArgumentsInExpression` asks `isBinaryOperator()` before
//! `!isStartOfExpression()`), and `as` / `satisfies` are binary operators to it, so
//! `f<T> as T` is an assertion over the instantiation; Babel's TypeScript plugin and
//! typescript-estree read it the same way. acorn-typescript lexes either word as a
//! plain name that starts an expression and reads the close as a comparison, so it
//! rejects `f<T> as T` and reads `f<T> as [T]` as `f < T > as[T]`. tsv follows tsc
//! throughout: the spellings both parse take tsc's assertion, and the ones only acorn
//! parses (`f<T> as;`) are rejected as tsc rejects them.
//!
//! The bare spellings print with the pair every parser reads as the assertion, so
//! none is a format fixed point: the fixture
//! `typescript/typescript_specific/generics/instantiation_paren_assertion_follow_prettier_divergence`
//! pins the normalization (`unformatted_ours_bare`), and this file the parse each bare
//! spelling takes, which no fixture form can hold. Cataloged in
//! `docs/conformance_svelte_ts.md` §TypeScript Corrections.

use serde_json::Value;

fn statement(source: &str) -> Value {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    let wire =
        tsv_debug::json::wire_value(&tsv_ts::__private::convert_ast_json_bytes(&program, source));
    wire["body"][0]["expression"].clone()
}

fn format(source: &str) -> String {
    let program = tsv_ts::__private::parse(source).expect("parse failed");
    tsv_ts::__private::format_ast(&program, source)
}

/// Each spelling is the assertion over the instantiation, and prints with the pair.
#[test]
fn assertion_over_an_instantiation() {
    for (source, kind, printed) in [
        ("f<T> as T;\n", "TSAsExpression", "(f<T>) as T;\n"),
        (
            "f<T> satisfies T;\n",
            "TSSatisfiesExpression",
            "(f<T>) satisfies T;\n",
        ),
        (
            "Type<number> as any;\n",
            "TSAsExpression",
            "(Type<number>) as any;\n",
        ),
        // both oracles parse these, as different programs: tsc's assertion is taken
        ("f<T> as [T];\n", "TSAsExpression", "(f<T>) as [T];\n"),
        ("f<T> as -1;\n", "TSAsExpression", "(f<T>) as -1;\n"),
    ] {
        let expression = statement(source);
        assert_eq!(expression["type"], kind, "{source}");
        assert_eq!(
            expression["expression"]["type"], "TSInstantiationExpression",
            "{source}"
        );
        assert_eq!(format(source), printed, "{source}");
        assert_eq!(format(printed), printed, "{printed}");
    }
}

/// A list ahead of `as` with no type behind it is rejected, as tsc rejects it
/// (TS1110); acorn-typescript reads a comparison on a name `as`. Past a line break
/// the list still stands, and `as` starts a statement of its own that does not
/// parse.
#[test]
fn no_type_behind_the_keyword_is_rejected() {
    for source in ["f<T> as;\n", "a < b > as;\n", "f<T>\nas T;\n"] {
        assert!(tsv_ts::__private::parse(source).is_err(), "{source}");
    }
}

/// The comparison reading stands where the word is no follower of the close: a
/// name that merely starts with the keyword.
#[test]
fn a_longer_name_keeps_the_comparison() {
    let expression = statement("a < b > assert;\n");
    assert_eq!(expression["type"], "BinaryExpression");
    assert_eq!(expression["left"]["type"], "BinaryExpression");
}

/// A Svelte block head's own `as` follows a list the same way: the list stands, the
/// head's `as` binds the item, and the head prints with the pair Svelte reads too.
/// Svelte rejects the bare head, reading the close as acorn-typescript's comparison
/// (`f < T > as`) and stopping at the item.
#[test]
fn an_each_head_keeps_the_list_ahead_of_its_as() {
    const TS: &str = "<script lang=\"ts\"></script>\n\n";
    for (head, printed) in [
        (
            "{#each f<T> as item}{/each}",
            "{#each (f<T>) as item}{/each}",
        ),
        (
            "{#each a.b<T> as item, i}{/each}",
            "{#each (a.b<T>) as item, i}{/each}",
        ),
        (
            "{#each f<T><U> as item}{/each}",
            "{#each ((f<T>)<U>) as item}{/each}",
        ),
        (
            "{#each f<T, U><V> as item}{/each}",
            "{#each ((f<T, U>)<V>) as item}{/each}",
        ),
    ] {
        let source = format!("{TS}{head}\n");
        let expected = format!("{TS}{printed}\n");
        let output = tsv_svelte::format(&source).expect(head);
        assert_eq!(output, expected, "{head}");
        assert_eq!(
            tsv_svelte::format(&output).expect(printed),
            expected,
            "{printed}"
        );
    }
}
