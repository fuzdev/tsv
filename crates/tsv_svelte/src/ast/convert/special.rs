// Svelte `<svelte:options>` + script-`lang` support for the wire-JSON writer.
//
// The writer (`ast/convert/write.rs`) composes these to find `<svelte:options>`'
// `customElement` attribute without materializing a typed options struct (the scalar
// options' value rules are `ast::options`), and to make
// the component-global TypeScript decision that selects the `<script>` wire schema.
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

/// Find a named attribute's value in `<svelte:options>` attributes.
///
/// `pub(super)` so both writer mounts read `customElement`'s value parts.
pub(super) fn find_option_values<'a>(
    view: ast::SvelteView<'a>,
    attrs: &[ast::AttributeNode],
    name: &str,
    source: &str,
) -> Option<&'a [ast::AttributeValue]> {
    attrs.iter().find_map(|attr| {
        if let ast::AttributeNode::Attribute(attr) = attr
            && attr.name(source) == name
        {
            view.opt_attribute_values(attr.value)
        } else {
            None
        }
    })
}
