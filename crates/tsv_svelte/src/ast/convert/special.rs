// Svelte `<svelte:options>` + script-`lang` support for the wire writer (both copies).
//
// The writer (`ast/convert/write.rs`) composes these to find a `<svelte:options>`
// attribute and resolve `customElement.props` without materializing a typed options struct
// (the value rules are `ast::options`), and to make the component-global TypeScript
// decision that selects the `<script>` wire schema.
//
// The island comment attaches live in `comment_attachment.rs`.

use crate::ast;

/// A script tag's `lang` attribute value, if it carries one (`<script lang="ts">` → `Some("ts")`,
/// plain `<script>` → `None`).
///
/// The value decides the wire schema: acorn-typescript context (`Some("ts")`) emits
/// `importKind`/`exportKind = "value"` and omits `attributes`; the Svelte context (anything else)
/// omits `importKind`/`exportKind` and always includes `attributes`. But the *choice* is
/// component-global, not per-script — this only feeds [`component_is_typescript`].
///
/// ⚠️ Reads the attribute's **raw** bytes, and is the one `lang` reader that does. The oracle
/// here is Svelte's own `this.ts`, which never builds an AST for the question: it runs a regex
/// over the template text (`1-parse/index.js`, `lang=(["'])?([^"' >]+)`) and compares the
/// captured bytes against `ts`. So `<script lang="&#116;s">` is NOT TypeScript to the wire,
/// where the *formatting* question — `ast::lang_attribute`, the reader behind
/// [`ast::EmbeddedLang::is_frozen`], which asks what language the body is in — decodes
/// and calls the same spelling `ts`. Two questions, two readers, on
/// purpose; `tests/fixtures/svelte/attributes/lang_entity` holds both answers.
fn script_lang<'s>(
    view: ast::SvelteView<'_>,
    script: &ast::Script,
    source: &'s str,
) -> Option<&'s str> {
    for attr_node in view.attributes(script.attributes) {
        let ast::AttributeNode::Attribute(attr) = attr_node else {
            continue;
        };
        let name = attr.name(source);
        if name == "lang"
            && let Some(values) = view.opt_attribute_values(attr.value)
            && let Some(ast::AttributeValue::Text(text)) = values.first()
        {
            return Some(text.raw(source));
        }
    }
    None
}

/// Whether the component parses as TypeScript, matching Svelte's parser
/// (`1-parse/index.js`): TS is determined **once for the whole component** from the first
/// `<script>` tag (in source order) that carries a `lang` attribute — `lang="ts"` ⇒ every script
/// (module *and* instance) emits the acorn-typescript wire shape. So a plain `<script>` alongside
/// a `lang="ts"` sibling still emits `importKind`/`exportKind = "value"` and omits `attributes`.
/// A `<script>` with no `lang` attribute doesn't decide; nor does `<style lang=…>`.
pub(super) fn component_is_typescript(
    view: ast::SvelteView<'_>,
    root: &ast::Root,
    source: &str,
) -> bool {
    // The two top-level scripts in source order — the first one carrying a `lang` decides.
    let mut scripts = [root.module.as_ref(), root.instance.as_ref()];
    scripts.sort_by_key(|s| s.map_or(u32::MAX, |script| script.span.start));
    scripts
        .into_iter()
        .flatten()
        .find_map(|script| script_lang(view, script, source))
        .is_some_and(|lang| lang == "ts")
}

/// The first plain attribute named `name` among a `<svelte:options>`' attributes. Svelte
/// rejects a duplicate attribute (`attribute_duplicate`), which tsv defers; such an input has
/// no oracle shape, and the first one is read.
pub(super) fn find_option<'a>(
    attrs: &'a [ast::AttributeNode],
    name: &str,
    source: &str,
) -> Option<&'a ast::Attribute> {
    attrs.iter().find_map(|node| match node {
        ast::AttributeNode::Attribute(attr) if attr.name(source) == name => Some(attr),
        _ => None,
    })
}

/// One declared value in a `customElement` prop's record: `type` and `attribute` are strings,
/// `reflect` a boolean.
pub(super) enum PropValue<'a> {
    Str(&'a str),
    Bool(bool),
}

/// `customElement.props` as Svelte builds it: each entry assigns `ce.props[name] = {}` and then
/// its keys, so a repeated name keeps its first position and takes its LAST entry's keys
/// wholesale, a repeated key inside an entry keeps its first position and takes its last value,
/// and `__proto__` sets the object's prototype rather than an own key, which the wire never
/// shows. Read over props the parser admitted (every entry an identifier-keyed object of
/// literals); anything else is skipped.
pub(super) fn custom_element_props<'a>(
    view: tsv_ts::ast::AstView<'a>,
    props: &tsv_ts::ast::ObjectExpression,
    source: &'a str,
) -> Vec<(&'a str, Vec<(&'a str, PropValue<'a>)>)> {
    use tsv_ts::ast::{ExpressionKind, LiteralValue, ObjectProperty};
    let identifier_member = |prop: &ObjectProperty| {
        let ObjectProperty::Property(p) = prop else {
            return None;
        };
        let ExpressionKind::Identifier(key) = &view.expr(p.key).kind else {
            return None;
        };
        Some((key.name(source, view), view.expr(p.value)))
    };
    let mut out: Vec<(&'a str, Vec<(&'a str, PropValue<'a>)>)> = Vec::new();
    for prop in view.obj_props(props.properties) {
        let Some((name, value)) = identifier_member(prop) else {
            continue;
        };
        let ExpressionKind::ObjectExpression(declaration) = &value.kind else {
            continue;
        };
        if name == "__proto__" {
            continue;
        }
        let mut entries: Vec<(&'a str, PropValue<'a>)> = Vec::new();
        for entry in view.obj_props(declaration.properties) {
            let Some((key, value)) = identifier_member(entry) else {
                continue;
            };
            let ExpressionKind::Literal(lit) = &value.kind else {
                continue;
            };
            let value = match &lit.value {
                LiteralValue::String(cooked) => {
                    PropValue::Str(cooked.resolve(lit.span, source, view))
                }
                LiteralValue::Boolean(b) => PropValue::Bool(*b),
                _ => continue,
            };
            match entries.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => entries.push((key, value)),
            }
        }
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = entries,
            None => out.push((name, entries)),
        }
    }
    out
}
