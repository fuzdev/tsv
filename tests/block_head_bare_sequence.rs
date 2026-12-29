//! A bare comma sequence as an `{#await}` or `{#each}` head: Svelte reads either head as one
//! whole `Expression`, so `{#await a, b then v}` awaits the sequence `a, b`, and
//! `{#each a, b as item}` iterates it — the `as` that follows keeps the sequence whole,
//! where with no `as` the comma separates the index (`{#each items, i}`).
//!
//! The fixtures `svelte/blocks/await/sequence_head`, `…/await/sequence_head_typescript` and
//! `svelte/blocks/each/sequence_head` pin the printed forms and Svelte's trees for the heads
//! both parsers accept. What they cannot hold is asserted here: the `{#each … as}` head in a
//! `lang="ts"` document, which Svelte rejects — acorn-typescript reads `b as item` as an
//! assertion and leaves no `as` for the binding — and tsv reads as a JS document's
//! (`docs/conformance_svelte_ts.md` §TypeScript-mode gating), whose bare form no fixture input
//! can carry since both formatters print the pair; and the heads whose reading must not
//! move, the index form and the type-argument lists only acorn-typescript's reading keeps
//! whole.

use serde_json::Value;

const TS: &str = "<script lang=\"ts\"></script>\n";

/// The one `block` node of `src`'s fragment.
fn block(src: &str, block: &str) -> Value {
    let ast = tsv_svelte::__private::parse(src)
        .unwrap_or_else(|e| panic!("{src:?} should parse: {}", e.message()));
    let json =
        tsv_debug::json::wire_value(&tsv_svelte::__private::convert_ast_json_bytes(&ast, src));
    json.pointer("/fragment/nodes")
        .and_then(Value::as_array)
        .and_then(|nodes| {
            nodes
                .iter()
                .find(|n| n.get("type").and_then(Value::as_str) == Some(block))
        })
        .cloned()
        .unwrap_or_else(|| panic!("{src:?}: no {block}"))
}

/// The block's head expression: its node type and its source text.
fn head(src: &str, block_type: &str) -> (String, String) {
    let node = block(src, block_type);
    let expression = node.get("expression").expect("a head expression");
    let at = |k: &str| {
        expression
            .get(k)
            .and_then(Value::as_u64)
            .expect("an offset") as usize
    };
    let kind = expression
        .get("type")
        .and_then(Value::as_str)
        .expect("a type")
        .to_owned();
    (kind, src[at("start")..at("end")].to_owned())
}

/// Bare sequence heads: the block, its node type, the sequence's text, and the printed
/// block.
const BARE_HEADS: [(&str, &str, &str, &str); 4] = [
    (
        "{#await a, b then v}x{/await}",
        "AwaitBlock",
        "a, b",
        "{#await (a, b) then v}x{/await}",
    ),
    (
        "{#await a, b, c}x{:catch e}y{/await}",
        "AwaitBlock",
        "a, b, c",
        "{#await (a, b, c)}x{:catch e}y{/await}",
    ),
    (
        "{#each a, b as item}x{/each}",
        "EachBlock",
        "a, b",
        "{#each (a, b) as item}x{/each}",
    ),
    (
        "{#each a, b, c as item, i (item)}x{/each}",
        "EachBlock",
        "a, b, c",
        "{#each (a, b, c) as item, i (item)}x{/each}",
    ),
];

fn format(src: &str) -> String {
    let ast = tsv_svelte::__private::parse(src).expect("component should parse");
    tsv_svelte::__private::format_ast(&ast, src)
}

/// `node` with every `start` / `end` offset in it moved `by` bytes on.
fn shifted(node: &Value, by: u64) -> Value {
    match node {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| {
                    let value = match (key.as_str(), value.as_u64()) {
                        ("start" | "end", Some(offset)) => Value::from(offset + by),
                        _ => shifted(value, by),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(|item| shifted(item, by)).collect()),
        other => other.clone(),
    }
}

#[test]
fn a_bare_sequence_head_is_one_sequence_in_either_document() {
    for (body, block_type, _, _) in BARE_HEADS {
        // the `ts` document's block is the JS document's, every offset moved past the
        // `<script>`: tsv reads both documents' heads alike
        let js = block(&format!("{body}\n"), block_type);
        let ts = block(&format!("{TS}{body}\n"), block_type);
        assert_eq!(shifted(&js, TS.len() as u64), ts, "{body:?}");
    }
    for prefix in ["", TS] {
        for (body, block_type, sequence, printed) in BARE_HEADS {
            let src = format!("{prefix}{body}\n");
            assert_eq!(
                head(&src, block_type),
                ("SequenceExpression".to_owned(), sequence.to_owned()),
                "{src:?}"
            );
            let out = format(&src);
            assert!(
                out.ends_with(&format!("{printed}\n")),
                "{src:?} printed {out:?}"
            );
            assert_eq!(
                head(&out, block_type),
                ("SequenceExpression".to_owned(), sequence.to_owned()),
                "{out:?} must read back the same head"
            );
        }
    }
}

#[test]
fn a_head_the_assignment_read_takes_keeps_its_reading() {
    for (src, block_type, kind, text) in [
        // with no `as`, the comma separates the index
        (
            "{#each items, i (key)}x{/each}\n".to_owned(),
            "EachBlock",
            "Identifier",
            "items",
        ),
        (
            "{#each a, b}x{/each}\n".to_owned(),
            "EachBlock",
            "Identifier",
            "a",
        ),
        // the `as` is the binding's, `T` the context and `b` the index
        (
            format!("{TS}{{#each a as T, b}}x{{/each}}\n"),
            "EachBlock",
            "Identifier",
            "a",
        ),
        (
            "{#each (a, b) as item}x{/each}\n".to_owned(),
            "EachBlock",
            "SequenceExpression",
            "a, b",
        ),
        // only acorn-typescript's reading of the list parses as one assignment expression,
        // and it stays the reading where tsc's comparison would read a sequence
        (
            format!("{TS}{{#await f<T, U><V>(x) then v}}x{{/await}}\n"),
            "AwaitBlock",
            "CallExpression",
            "f<T, U><V>(x)",
        ),
        (
            format!("{TS}{{#each f<T, U><V>(x) as item}}x{{/each}}\n"),
            "EachBlock",
            "CallExpression",
            "f<T, U><V>(x)",
        ),
        // a document with no `lang="ts"` has no lists, so the same comma is an operator
        (
            "{#each f<T, U>(x) as item}x{/each}\n".to_owned(),
            "EachBlock",
            "SequenceExpression",
            "f<T, U>(x)",
        ),
    ] {
        assert_eq!(
            head(&src, block_type),
            (kind.to_owned(), text.to_owned()),
            "{src:?}"
        );
    }
}

/// A sequence head holding a type-argument list only acorn-typescript's reading keeps
/// whole reads tsc's comparisons, as `{#if a, f<T, U><V>(x)}` does: the `,` is the comma
/// operator to the head, as in an argument list, so tsc's text parses.
#[test]
fn a_sequence_head_holding_a_list_reads_tscs_comparisons() {
    for (body, block_type, operands) in [
        (
            "{#if a, f<T, U><V>(x)}x{/if}",
            "IfBlock",
            "/test/expressions",
        ),
        (
            "{#await a, f<T, U><V>(x) then v}x{/await}",
            "AwaitBlock",
            "/expression/expressions",
        ),
        (
            "{#each a, f<T, U><V>(x) as item}x{/each}",
            "EachBlock",
            "/expression/expressions",
        ),
    ] {
        let src = format!("{TS}{body}\n");
        let node = block(&src, block_type);
        let operators: Vec<_> = node
            .pointer(operands)
            .and_then(Value::as_array)
            .expect("a sequence head")
            .iter()
            .map(|operand| {
                (
                    operand
                        .get("type")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    operand
                        .get("operator")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                )
            })
            .collect();
        assert_eq!(
            operators,
            [
                (Some("Identifier".to_owned()), None),
                (Some("BinaryExpression".to_owned()), Some("<".to_owned())),
                (Some("BinaryExpression".to_owned()), Some(">".to_owned())),
            ],
            "{src:?}"
        );
    }
}

/// A sequence head the block cannot go on from — an assertion run between it and the
/// binding — is refused with the error it takes with no sequence reading: `Expected '}'`
/// at the first `as`, where the one-assignment-expression read of the head stops. Svelte
/// reports the same in a `ts` document.
#[test]
fn a_sequence_head_before_an_assertion_run_keeps_the_assignment_reads_error() {
    for prefix in ["", TS] {
        for body in [
            "{#each a, b as A[] as item}x{/each}",
            "{#each a, b as T as item}x{/each}",
            "{#each a, b as A satisfies B}x{/each}",
        ] {
            let src = format!("{prefix}{body}\n");
            let error = tsv_svelte::__private::parse(&src).expect_err("the head must not parse");
            assert!(
                error.message().starts_with("Expected '}'"),
                "{src:?}: {}",
                error.message()
            );
            assert_eq!(
                error.position(),
                src.find(" as ").map(|at| at + 1),
                "{src:?}"
            );
        }
    }
}

#[test]
fn a_bare_sequence_head_the_block_cannot_end_is_refused() {
    for src in [
        "{#each a, b, c}x{/each}",
        "{#each a, b as item garbage}x{/each}",
        "{#each a, b as A[] as item}x{/each}",
        "{#await a, b garbage}x{/await}",
    ] {
        assert!(
            tsv_svelte::__private::parse(src).is_err(),
            "{src:?} must not parse"
        );
    }
}
