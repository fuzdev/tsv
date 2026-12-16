//! A keyword spelled with a unicode escape (`\u0069f`) is a name wherever the parse reads it
//! as one and an error wherever it reads the keyword (tsc TS1260, "Keywords cannot contain
//! escape characters"), since a printer's decoded reprint would be read as the keyword.
//!
//! The fixtures `typescript/syntax/identifiers/escaped_keyword` and
//! `typescript/types/escaped_keyword_type_svelte_divergence` pin the channels; what stays here
//! is what a fixture cannot hold: the error's message and position, and the spellings whose
//! canonical parser rejects what tsc accepts (an escaped `new` as a member key), which no
//! plain fixture can carry.

use tsv_ts::Goal;

/// The escape character, kept out of the literals so no source here spells an escape a
/// tool might decode before the compiler sees it.
const BS: &str = "\\";

fn escaped(word: &str) -> String {
    let mut chars = word.chars();
    let first = chars.next().expect("a word");
    format!("{BS}u{:04x}{}", first as u32, chars.as_str())
}

/// An escaped `new` names a member: tsc's `parsePropertyName` reads an `IdentifierName`
/// there, so `{ new: number }` is a property, not the construct signature its bare-`new`
/// neighbour `{ new(): void }` is. acorn-typescript refuses the escape in any keyword
/// position, which is why this is pinned here and not in a fixture.
#[test]
fn escaped_new_member_key_is_a_name() {
    let new = escaped("new");
    for (source, formatted) in [
        (
            format!("interface I {{ {new}: number }}"),
            "interface I {\n\tnew: number;\n}\n",
        ),
        (
            format!("type T = {{ {new}: number }};"),
            "type T = { new: number };\n",
        ),
        (
            format!("class C {{ {new}: number }}"),
            "class C {\n\tnew: number;\n}\n",
        ),
    ] {
        assert_eq!(
            tsv_ts::format(&source).expect(&source),
            formatted,
            "{source:?}"
        );
    }
}

/// Each refusal points at the escaped word, whatever the construct around it: the token
/// pump's refusal at `advance` for a keyword the parse consumed as the keyword
/// (a reference, a type, a construct signature), and the type predicate's own for a
/// `this` subject, which builds a name for what tsc reads as the `this` type.
#[test]
fn escaped_keyword_read_as_the_keyword_rejects_at_the_word() {
    for (source, word) in [
        (format!("x = {};", escaped("this")), escaped("this")),
        (format!("x = {};", escaped("typeof")), escaped("typeof")),
        (format!("type X = {};", escaped("any")), escaped("any")),
        (format!("type X = {}<T>;", escaped("any")), escaped("any")),
        (format!("type X = [{}?];", escaped("any")), escaped("any")),
        (format!("type X = [...{}];", escaped("any")), escaped("any")),
        (
            format!("function f(): {} {{}}", escaped("any")),
            escaped("any"),
        ),
        (
            format!("interface I {{ {}(): void }}", escaped("new")),
            escaped("new"),
        ),
        (
            format!("function f(x): {} is T {{}}", escaped("this")),
            escaped("this"),
        ),
        (format!("let x: {} is T;", escaped("this")), escaped("this")),
        // the arrow lookahead peeks `as` and declines it for want of an `=>`, so it is read
        // as the assertion operator
        (format!("x = async {} T;", escaped("as")), escaped("as")),
        // the statement head peeks `in` while the noted `as` is current: read as a name,
        // `as` hands its note on to the peek
        (
            format!("{} {} y;", escaped("as"), escaped("in")),
            escaped("in"),
        ),
        // the annotated-arrow speculation reads `this` as a parameter name and notes
        // `number`, then rewinds: the restored note is what refuses `this` as the keyword
        (
            format!("x = a ? ({}): {} => c;", escaped("this"), escaped("number")),
            escaped("this"),
        ),
    ] {
        let error = tsv_ts::format(&source).expect_err(&source);
        let message = error.to_string();
        assert!(
            message.contains("Keywords cannot contain escape characters"),
            "{source:?}: {message}"
        );
        assert_eq!(
            error.position(),
            source.find(&word),
            "{source:?} points at {word:?}: {message}"
        );
    }
}

/// The contextual words read as names keep their escaped spelling as that name, in every
/// channel tsc reads them as one — a binding, a reference, a qualified type head, a `this`
/// parameter — and print decoded.
#[test]
fn escaped_contextual_word_read_as_a_name_parses() {
    for (source, formatted) in [
        (format!("let {} = 1;", escaped("from")), "let from = 1;\n"),
        (format!("let {} = 1;", escaped("any")), "let any = 1;\n"),
        (format!("x = {}(y);", escaped("async")), "x = async(y);\n"),
        (format!("let z: {}.C;", escaped("any")), "let z: any.C;\n"),
        (
            format!("x = async {} => 1;", escaped("from")),
            "x = async (from) => 1;\n",
        ),
        (
            format!("x = async {} => 1;", escaped("as")),
            "x = async (as) => 1;\n",
        ),
        (
            format!("function f({}: A) {{}}", escaped("this")),
            "function f(this: A) {}\n",
        ),
        (
            format!("type T = [{}: string];", escaped("any")),
            "type T = [any: string];\n",
        ),
    ] {
        assert_eq!(
            tsv_ts::format(&source).expect(&source),
            formatted,
            "{source:?}"
        );
    }
}

/// An escaped `await` follows the goal as its plain spelling does: a name at Script, where
/// `await` is an identifier, and refused at Module, where it is reserved.
#[test]
fn escaped_await_follows_the_goal() {
    let source = format!("var {} = 1;", escaped("await"));
    assert_eq!(
        tsv_ts::format_with(&source, tsv_ts::FormatOptions::new().goal(Goal::Script))
            .expect("script parse"),
        "var await = 1;\n"
    );
    assert!(tsv_ts::format_with(&source, tsv_ts::FormatOptions::new().goal(Goal::Module)).is_err());
}

/// `let` and `async` are never their contextual keyword escaped: ecma262 recognizes each only
/// as written, so the escaped spelling is the plain identifier — no declaration, no async
/// head (test262 `escaped-let.js`, `head-lhs-async-escaped.js`).
#[test]
fn escaped_let_and_async_are_identifiers() {
    for (source, formatted) in [
        (format!("{}\na;", escaped("let")), "let;\na;\n"),
        (
            format!("for ({} of xs);", escaped("async")),
            "for ((async) of xs);\n",
        ),
        (format!("x = {}(y);", escaped("async")), "x = async(y);\n"),
    ] {
        assert_eq!(
            tsv_ts::format_with(&source, tsv_ts::FormatOptions::new().goal(Goal::Script))
                .expect(&source),
            formatted,
            "{source:?}"
        );
    }
}
