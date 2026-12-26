//! A TypeScript `{#each}` head whose expression goes on past an assertion run: Svelte reads
//! the head as one expression, every `as` TypeScript's, and its binding is the `as` of the
//! outermost assertion ENDING that expression — so `xs as A[] ?? [] as item` iterates
//! `(xs as A[]) ?? []` and binds `item`, and with no `as` ending it the head has no binding.
//!
//! The fixture `svelte/blocks/each/type_assertion_operator_tail` pins the printed forms and
//! Svelte's trees. What it cannot hold is a head whose printed form prettier corrupts —
//! `(xs as A[]) ?? (ys as A[]) as item`, whose iterable canonical ends before the last `)`
//! and prettier's second pass prints from that offset, losing the `)` — and the heads whose
//! answer the separator walk's own read settles without asking how far the expression goes
//! (a binding followed by nothing, a `,` or a key's `(`). Each is asserted here: where the
//! binding is, where the iterable ends, and that the printed form reads back the same.

use serde_json::Value;

/// A block's context: its node type and, for an identifier, its name.
type Context = Option<(String, Option<String>)>;

/// The one `EachBlock` of `head`'s component: its iterable's source text and its
/// context's kind and name (`None` for a binding-less head), and its index.
fn each_head(head: &str) -> (String, Context, Option<String>) {
    let src = format!("<script lang=\"ts\"></script>\n{{#each {head}}}x{{/each}}\n");
    let ast = tsv_svelte::__private::parse(&src)
        .unwrap_or_else(|e| panic!("{head:?} should parse: {}", e.message()));
    let json =
        tsv_debug::json::wire_value(&tsv_svelte::__private::convert_ast_json_bytes(&ast, &src));
    let each = json
        .pointer("/fragment/nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n.get("type").and_then(Value::as_str) == Some("EachBlock"))
        })
        .expect("an each block");
    let span = |node: &Value| {
        let at = |k: &str| node.get(k).and_then(Value::as_u64).expect("an offset") as usize;
        src[at("start")..at("end")].to_owned()
    };
    let iterable = span(each.get("expression").expect("an iterable"));
    let context = each.get("context").filter(|c| !c.is_null()).map(|c| {
        (
            c.get("type")
                .and_then(Value::as_str)
                .expect("a type")
                .to_owned(),
            c.get("name").and_then(Value::as_str).map(str::to_owned),
        )
    });
    let index = each.get("index").and_then(Value::as_str).map(str::to_owned);
    (iterable, context, index)
}

fn format(src: &str) -> String {
    let ast = tsv_svelte::__private::parse(src).expect("component should parse");
    tsv_svelte::__private::format_ast(&ast, src)
}

fn named(name: &str) -> Context {
    Some(("Identifier".to_owned(), Some(name.to_owned())))
}

#[test]
fn the_binding_is_the_as_that_ends_the_expression() {
    for (head, iterable, context, index) in [
        (
            "xs as A[] ?? [] as item",
            "xs as A[] ?? []",
            named("item"),
            None,
        ),
        (
            "xs as A[] ?? ys as B ?? zs as item",
            "xs as A[] ?? ys as B ?? zs",
            named("item"),
            None,
        ),
        (
            "n as number / 2 as number as item",
            "n as number / 2 as number",
            named("item"),
            None,
        ),
        (
            "c ? xs as A[] : ys as item",
            "c ? xs as A[] : ys",
            named("item"),
            None,
        ),
        (
            "xs as A satisfies B ?? ys as item",
            "xs as A satisfies B ?? ys",
            named("item"),
            None,
        ),
        (
            "xs as A[] ?? [] as item, i (item)",
            "xs as A[] ?? []",
            named("item"),
            Some("i"),
        ),
        // The walk stops on a pattern, which no type is: the `as` before it separates.
        (
            "xs as A[] ?? [] as { a = 1 }",
            "xs as A[] ?? []",
            Some(("ObjectPattern".to_owned(), None)),
            None,
        ),
        // No `as` ends the expression: no binding, and the index reads from its end.
        ("xs as A[] ?? []", "xs as A[] ?? []", None, None),
        ("xs as A[] ?? [], i", "xs as A[] ?? []", None, Some("i")),
        ("c ? xs as A[] : ys", "c ? xs as A[] : ys", None, None),
        // The run is the whole answer where nothing but the head's end, a `,` or a key's
        // `(` follows it.
        ("xs as item", "xs", named("item"), None),
        (
            "xs as A[] as item, i",
            "xs as A[]",
            named("item"),
            Some("i"),
        ),
        ("xs as A[] as item (item)", "xs as A[]", named("item"), None),
        (
            "xs as A[] /* c */ as item",
            "xs as A[]",
            named("item"),
            None,
        ),
    ] {
        assert_eq!(
            each_head(head),
            (iterable.to_owned(), context, index.map(str::to_owned)),
            "{head:?}"
        );
    }
}

/// tsv ends the iterable at its `)`, where canonical patches the end of the unwound
/// assertion's operand onto it, inside the pair (the cataloged each-`as` unwound `end`);
/// the printed form keeps the pair and reads back as the same head.
#[test]
fn a_parenthesized_operand_of_the_binding_assertion_reads_back_the_same() {
    let src =
        "<script lang=\"ts\"></script>\n\n{#each (xs as A[]) ?? (ys as A[]) as item}x{/each}\n";
    assert_eq!(
        each_head("(xs as A[]) ?? (ys as A[]) as item"),
        ("(xs as A[]) ?? (ys as A[])".to_owned(), named("item"), None)
    );
    assert_eq!(format(src), src);
    assert_eq!(
        format("<script lang=\"ts\"></script>\n{#each xs as A[] ?? ys as A[] as item}x{/each}\n"),
        src
    );
}

/// A head too deep for the probe that asks how far its expression goes is refused as too
/// deep, as the same expression is in a tag — not with the error the walk's own split
/// leaves behind for the binding parse.
#[test]
fn a_head_past_the_depth_limit_is_refused_as_too_deep() {
    let links: Vec<String> = (0..300).map(|i| format!("x{i} as A")).collect();
    let expression = links.join(" ?? ");
    for src in [
        format!("<script lang=\"ts\"></script>\n{{#each {expression} as item}}x{{/each}}\n"),
        format!("<script lang=\"ts\"></script>\n{{{expression}}}\n"),
    ] {
        let kind = tsv_svelte::run_with_stack(move || {
            tsv_svelte::__private::parse(&src)
                .err()
                .map(|error| error.kind())
        })
        .expect("spawning the sized-stack thread");
        assert_eq!(kind, Some(tsv_svelte::ErrorKind::TooDeep));
    }
}

/// A head with no `as` binding whose arrow body is an `as` assertion, a `//` leading the
/// body: the pair the assertion keeps (`svelte/blocks/each/no_as_trailing_assertion`) follows
/// the comment, so the head stays binding-less. Bare, the assertion would end the head and
/// Svelte would bind its type. Held here, not in that fixture, because Svelte attaches a
/// comment ahead of a bare grouping pair inside a template expression nowhere, where tsv's
/// wire attaches it to the node inside (`docs/conformance_svelte.md` §Comment Attachment
/// Differences) — a known wire difference the fixture's `expected.json` would carry.
#[test]
fn a_comment_leading_a_trailing_assertion_keeps_the_head_binding_less() {
    let src =
        "<script lang=\"ts\"></script>\n\n{#each () =>\n\t// c\n\t(xs as A)\n}\n\tx\n{/each}\n";
    let (iterable, context, _) = each_head("() =>\n\t// c\n\t(xs as A)");
    assert_eq!(
        (iterable.as_str(), context),
        ("() =>\n\t// c\n\t(xs as A)", None)
    );
    assert_eq!(format(src), src);
    assert_eq!(
        format("<script lang=\"ts\"></script>\n{#each () => (\n// c\nxs as A)}x{/each}\n"),
        src
    );
}

/// A head with no `as` binding whose last printed node an honored `// prettier-ignore`
/// freezes — an assignment's value (a chain's last included, and one whose operator a `//`
/// moves to a line of its own), an arrow's body (an `async` one included), the body of an
/// arrow that is an assignment's value, a conditional's alternate — where the frozen bytes
/// end on an `as` assertion: the assertion itself, or one the printer would close with a pair
/// of its own unfrozen (a binary's right operand, a conditional's alternate, an arrow's body,
/// an assignment's value). The pair holds around the verbatim slice, so the head stays
/// binding-less and prints as itself. Held here for the reason the test above states: a
/// comment ahead of a bare grouping pair is a known wire difference.
#[test]
fn a_frozen_trailing_assertion_keeps_its_pair() {
    for head in [
        "a =\n\t// prettier-ignore\n\t(b  as  A)",
        "() =>\n\t// prettier-ignore\n\t(xs  as  A)",
        "async () =>\n\t// prettier-ignore\n\t(xs  as  A)",
        "a = () =>\n\t// prettier-ignore\n\t(xs  as  A)",
        "a // c\n\t=\n\t// prettier-ignore\n\t(xs  as  A)",
        "a =\n\tb =\n\tc =\n\t\t// prettier-ignore\n\t\t(xs  as  A)",
        // The frozen bytes end on an `as` the printer would close unfrozen — a binary's
        // right operand, a conditional's alternate, an arrow's body, an assignment's value
        // — so the pair goes around the frozen node.
        "a =\n\t// prettier-ignore\n\t(c ?? xs as A)",
        "a =\n\t// prettier-ignore\n\t(c || xs as A)",
        "a =\n\t// prettier-ignore\n\t(c ? d : xs as A)",
        "a =\n\t// prettier-ignore\n\t(() => xs as A)",
        "a =\n\t// prettier-ignore\n\t(b = xs as A)",
        "a = b =\n\t// prettier-ignore\n\t(c ?? xs as A)",
        "a // c\n\t=\n\t// prettier-ignore\n\t(c ?? xs as A)",
        "() =>\n\t// prettier-ignore\n\t(c ?? xs as A)",
        "() =>\n\t// prettier-ignore\n\t(c ? d : xs as A)",
        "c\n\t? d\n\t:\n\t\t// prettier-ignore\n\t\t(() => xs as A)",
        "c\n\t? d\n\t:\n\t\t// prettier-ignore\n\t\t(e ? f : xs as A)",
        // A directive between two heads of a curried chain freezes neither: the chain prints
        // by the printer's own rules, so the pair goes around the assertion.
        "() =>\n\t// prettier-ignore\n\t(b) =>\n\t\t(xs as A)",
        "a =\n\t() =>\n\t// prettier-ignore\n\t(b) =>\n\t\t(xs as A)",
        // Controls: frozen bytes that end on a pair of the author's take none, and a
        // directive ahead of the operator is the target's, which freezes no value.
        "a =\n\t// prettier-ignore\n\tc ?? (xs as A)",
        "a\n\t// prettier-ignore\n\t= c ?? (xs as A)",
    ] {
        let (iterable, context, _) = each_head(head);
        assert_eq!((iterable.as_str(), context), (head, None), "{head:?}");
        let src = format!("<script lang=\"ts\"></script>\n\n{{#each {head}\n}}\n\tx\n{{/each}}\n");
        assert_eq!(format(&src), src, "{head:?}");
    }
    // Ahead of the index, and a directive the author put inside the pair, which the frozen
    // node's own gap reads the same.
    let head = "a =\n\t// prettier-ignore\n\t(c ?? xs as A)";
    assert_eq!(
        each_head(&format!("{head}, i")),
        (head.to_owned(), None, Some("i".to_owned()))
    );
    let src = format!("<script lang=\"ts\"></script>\n\n{{#each {head}, i\n}}\n\tx\n{{/each}}\n");
    assert_eq!(format(&src), src);
    // A directive ahead of the operator freezes nothing, so the value prints by the
    // printer's own rules, its pair around the assertion.
    assert_eq!(
        format(
            "<script lang=\"ts\"></script>\n\n{#each a\n// prettier-ignore\n= (c ?? xs as A)}x{/each}\n"
        ),
        "<script lang=\"ts\"></script>\n\n{#each a\n\t// prettier-ignore\n\t= c ?? (xs as A)\n}\n\tx\n{/each}\n"
    );
    assert_eq!(
        format(
            "<script lang=\"ts\"></script>\n\n{#each a = (\n// prettier-ignore\nc ?? xs  as  A)}x{/each}\n"
        ),
        "<script lang=\"ts\"></script>\n\n{#each a =\n\t// prettier-ignore\n\t(c ?? xs  as  A)\n}\n\tx\n{/each}\n"
    );
}

/// `() => (f<T> as A)` is a head Svelte rejects (acorn-typescript reads `f < T > as`, a
/// comparison, inside the pair), which tsv accepts (`docs/conformance_svelte.md`, the `as` /
/// `satisfies` after a would-be type-argument close). Its printed form keeps both pairs — the
/// one ahead of `as` and the one around the assertion — so it reads back binding-less and
/// prints as itself.
#[test]
fn an_accepted_instantiation_assertion_keeps_both_pairs() {
    let printed = "<script lang=\"ts\"></script>\n\n{#each () => ((f<T>) as A)}x{/each}\n";
    assert_eq!(
        format("<script lang=\"ts\"></script>\n\n{#each () => (f<T> as A)}x{/each}\n"),
        printed
    );
    assert_eq!(format(printed), printed);
    let (iterable, context, _) = each_head("() => ((f<T>) as A)");
    assert_eq!((iterable.as_str(), context), ("() => ((f<T>) as A)", None));
}

/// A sequence a directive freezes takes its pair ahead of an `{#each}`'s `as`: bare, tsv does not
/// read one holding a type assertion, and inside a `<pre>`, where the `as` stays on the
/// sequence's last line, Svelte reads it into the last operand. An `{#await}` head's `then` is no
/// part of the last operand's type assertion, so the slice stands bare there.
#[test]
fn a_frozen_sequence_keeps_its_pair_ahead_of_the_as() {
    for (authored, printed) in [
        (
            "{#each (\n// prettier-ignore\na  +  b, c as T) as d}x{/each}\n",
            "{#each\n\t// prettier-ignore\n\t(a  +  b, c as T)\nas d}\n\tx\n{/each}\n",
        ),
        (
            "<pre>{#each (\n// prettier-ignore\na  +  b, c) as d}x{/each}</pre>\n",
            "<pre>{#each\n\t\t// prettier-ignore\n\t\t(a  +  b, c) as d}x{/each}</pre>\n",
        ),
        (
            "{#await (\n// prettier-ignore\na  +  b, c as T) then d}x{/await}\n",
            "{#await\n\t// prettier-ignore\n\ta  +  b, c as T\nthen d}\n\tx\n{/await}\n",
        ),
    ] {
        let head = "<script lang=\"ts\"></script>\n\n";
        let printed = format!("{head}{printed}");
        assert_eq!(format(&format!("{head}{authored}")), printed);
        assert_eq!(format(&printed), printed);
    }
}
