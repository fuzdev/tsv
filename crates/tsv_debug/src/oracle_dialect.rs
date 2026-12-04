//! The compare-time normalizer: the canonical parsers' two module dialects read as the one
//! full ESTree shape tsv's wire emits.
//!
//! tsv writes every import/export node one way in every document — `ImportExpression.options`
//! (`Expression | null`), `attributes` (`[]` with no `with` clause), `importKind` /
//! `exportKind` (`"value"` included) and `phase` (`null` when the import has none), the
//! typescript-estree and ESTree shape. The oracles do not: acorn-typescript (a `lang="ts"`
//! component, a TypeScript file) spells the second argument of `import()` as a skip-if-empty
//! `arguments` array, omits `attributes` with no `with` clause and `phase` without one, and
//! vanilla acorn (a Svelte component without `lang="ts"`) omits a `"value"` kind and `phase`.
//! An `expected*.json` stays the oracle's raw output (the fixture rules), so every place that
//! compares tsv's wire with an oracle's reads the oracle through [`normalize_oracle_dialect`]
//! first — a normalization class, never a `_svelte_divergence`
//! (`docs/conformance_svelte.md` §Module dialect).
//!
//! The rule list, which `benches/js/lib/oracle_dialect.ts` mirrors for the TypeScript-side
//! gates:
//!
//! - `ImportExpression`: `arguments: [x]` becomes `options: x` in its place; with neither
//!   key, `options: null`.
//! - `ImportDeclaration`, `ImportExpression`: no `phase` → `phase: null`.
//! - `ImportDeclaration`, `ExportNamedDeclaration`, `ExportAllDeclaration`: no `attributes`
//!   → `attributes: []`.
//! - `ImportDeclaration`, `ImportSpecifier`: no `importKind` → `importKind: "value"`.
//! - `ExportNamedDeclaration`, `ExportDefaultDeclaration`, `ExportAllDeclaration`,
//!   `ExportSpecifier`: no `exportKind` → `exportKind: "value"`.
//!
//! An added key goes ahead of the attached-comment lists (`leadingComments` /
//! `trailingComments`, which Svelte appends after every other key), else last, and `options`
//! takes `arguments`' place — so the child-bearing order `schema:audit` reads off the oracle
//! stays the oracle's. Only values are compared otherwise; the order is tsv's own.

use serde_json::{Map, Value};

/// Normalize every node of `value` to the full ESTree module shape (the module doc's rule list),
/// in place. Iterative: an oracle tree is as deep as the fixture that produced it.
pub fn normalize_oracle_dialect(value: &mut Value) {
    let mut stack: Vec<&mut Value> = vec![value];
    while let Some(node) = stack.pop() {
        match node {
            Value::Object(map) => {
                normalize_node(map);
                stack.extend(map.values_mut());
            }
            Value::Array(items) => stack.extend(items.iter_mut()),
            _ => {}
        }
    }
}

/// [`normalize_oracle_dialect`] over a JSON text, re-serialized compactly — for a reader that
/// takes bytes (`schema:audit`'s own tree type). Key order is kept.
///
/// # Errors
///
/// Returns the reader's message when `text` is not JSON.
pub fn normalize_oracle_dialect_text(text: &[u8]) -> Result<Vec<u8>, String> {
    let mut value: Value = crate::json::from_slice(text).map_err(|e| e.to_string())?;
    normalize_oracle_dialect(&mut value);
    serde_json::to_vec(&value).map_err(|e| e.to_string())
}

/// One object's rules, by its `type`.
fn normalize_node(map: &mut Map<String, Value>) {
    let Some(Value::String(ty)) = map.get("type") else {
        return;
    };
    let (import_expression, phase, attributes, import_kind, export_kind) = match ty.as_str() {
        "ImportExpression" => (true, true, false, false, false),
        "ImportDeclaration" => (false, true, true, true, false),
        "ImportSpecifier" => (false, false, false, true, false),
        "ExportNamedDeclaration" | "ExportAllDeclaration" => (false, false, true, false, true),
        "ExportDefaultDeclaration" | "ExportSpecifier" => (false, false, false, false, true),
        _ => return,
    };
    if import_expression && !map.contains_key("options") {
        match map.keys().position(|key| key == "arguments") {
            Some(at) => {
                let option = match map.shift_remove("arguments") {
                    Some(Value::Array(mut args)) if !args.is_empty() => args.swap_remove(0),
                    _ => Value::Null,
                };
                map.shift_insert(at, "options".to_owned(), option);
            }
            None => add(map, "options", Value::Null),
        }
    }
    if phase && !map.contains_key("phase") {
        add(map, "phase", Value::Null);
    }
    if attributes && !map.contains_key("attributes") {
        add(map, "attributes", Value::Array(Vec::new()));
    }
    if import_kind && !map.contains_key("importKind") {
        add(map, "importKind", Value::String("value".to_owned()));
    }
    if export_kind && !map.contains_key("exportKind") {
        add(map, "exportKind", Value::String("value".to_owned()));
    }
}

/// Add `key` ahead of the attached-comment lists, else last.
fn add(map: &mut Map<String, Value>, key: &str, value: Value) {
    let at = map
        .keys()
        .position(|k| k == "leadingComments" || k == "trailingComments")
        .unwrap_or(map.len());
    map.shift_insert(at, key.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn normalized(mut value: Value) -> Value {
        normalize_oracle_dialect(&mut value);
        value
    }

    fn keys(value: &Value) -> Vec<&str> {
        value
            .as_object()
            .map_or_else(Vec::new, |m| m.keys().map(String::as_str).collect())
    }

    #[test]
    fn acorn_typescript_import_expression_takes_options_in_arguments_place() {
        let out = normalized(json!({
            "type": "ImportExpression", "start": 0, "end": 9,
            "source": {"type": "Literal"}, "arguments": [{"type": "ObjectExpression"}],
            "leadingComments": []
        }));
        assert_eq!(
            keys(&out),
            [
                "type",
                "start",
                "end",
                "source",
                "options",
                "phase",
                "leadingComments"
            ]
        );
        assert_eq!(out["options"], json!({"type": "ObjectExpression"}));
        assert_eq!(out["phase"], Value::Null);
    }

    #[test]
    fn an_import_expression_without_a_second_argument_reads_options_null() {
        // acorn-typescript: no `arguments`; vanilla acorn: `options: null` already
        for oracle in [
            json!({"type": "ImportExpression", "source": {}}),
            json!({"type": "ImportExpression", "source": {}, "options": null}),
        ] {
            let out = normalized(oracle);
            assert_eq!(out["options"], Value::Null);
            assert!(out.get("arguments").is_none());
        }
        // an emptied `arguments` (never written, but no second argument either)
        let out = normalized(json!({"type": "ImportExpression", "arguments": []}));
        assert_eq!(out["options"], Value::Null);
    }

    #[test]
    fn module_declarations_gain_the_full_shape_and_keep_what_they_have() {
        let out = normalized(json!({"type": "Program", "body": [
            {"type": "ImportDeclaration", "specifiers": [{"type": "ImportSpecifier"}]},
            {"type": "ExportNamedDeclaration", "exportKind": "type", "attributes": [{"type": "ImportAttribute"}],
                "specifiers": [{"type": "ExportSpecifier"}]},
            {"type": "ExportAllDeclaration"},
            {"type": "ExportDefaultDeclaration"},
            {"type": "ImportDeclaration", "phase": "defer", "importKind": "value", "attributes": []}
        ]}));
        let body = &out["body"];
        assert_eq!(body[0]["importKind"], "value");
        assert_eq!(body[0]["phase"], Value::Null);
        assert_eq!(body[0]["attributes"], json!([]));
        assert_eq!(body[0]["specifiers"][0]["importKind"], "value");
        assert_eq!(body[1]["exportKind"], "type");
        assert_eq!(body[1]["attributes"], json!([{"type": "ImportAttribute"}]));
        assert_eq!(body[1]["specifiers"][0]["exportKind"], "value");
        assert_eq!(body[2]["exportKind"], "value");
        assert_eq!(body[2]["attributes"], json!([]));
        assert_eq!(body[3]["exportKind"], "value");
        assert!(body[3].get("attributes").is_none());
        assert_eq!(body[4]["phase"], "defer");
    }

    #[test]
    fn other_nodes_are_untouched() {
        let tree = json!({"type": "CallExpression", "arguments": [], "callee": {"type": "Import"}});
        assert_eq!(normalized(tree.clone()), tree);
        let typed = json!({"type": "TSImportType", "argument": {}});
        assert_eq!(normalized(typed.clone()), typed);
    }

    #[test]
    fn normalizing_is_idempotent() {
        let once = normalized(json!({"type": "ImportExpression", "arguments": [{"type": "X"}]}));
        assert_eq!(normalized(once.clone()), once);
    }
}
