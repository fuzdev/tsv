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
