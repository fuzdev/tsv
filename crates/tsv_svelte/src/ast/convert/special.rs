// Svelte `<svelte:options>` support for the wire writer (both copies).
//
// The writer (`ast/convert/write.rs`) composes these to find a `<svelte:options>`
// attribute and resolve `customElement.props` without materializing a typed options struct
// (the value rules are `ast::options`).
//
// The island comment attaches live in `comment_attachment.rs`.

use crate::ast;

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

/// The `customElement` option's value as the wire writes it — the field is written exactly when
/// this is `Some`, so a record's header can name its presence at its open. Svelte's
/// `read_options` reads the value's first part alone: a text part is the tag name
/// (`customElement="tag-name"` → `{tag}`), and an `{expr}` part is the object literal or the
/// `null` opt-out, the only two the parser admits there (the `null`, and any shape it does not
/// admit, writes no field).
#[derive(Clone, Copy)]
pub(super) enum CustomElement<'a> {
    /// `customElement="tag-name"`: the tag name's text.
    Tag(&'a ast::Text),
    /// `customElement={{ … }}`: the object literal.
    Object(&'a tsv_ts::ast::ObjectExpression),
}

/// The `customElement` option among a `<svelte:options>`' attributes, as [`CustomElement`]
/// reads it.
pub(super) fn custom_element<'a>(
    attrs: &'a [ast::AttributeNode],
    svelte: ast::SvelteView<'a>,
    view: tsv_ts::ast::AstView<'a>,
    source: &str,
) -> Option<CustomElement<'a>> {
    let values = svelte.opt_attribute_values(find_option(attrs, "customElement", source)?.value)?;
    match values.first()? {
        ast::AttributeValue::Text(text) => Some(CustomElement::Tag(text)),
        ast::AttributeValue::ExpressionTag(expr) => match &view.expr(expr.expression).kind {
            tsv_ts::ast::ExpressionKind::ObjectExpression(obj) => Some(CustomElement::Object(obj)),
            _ => None,
        },
    }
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
