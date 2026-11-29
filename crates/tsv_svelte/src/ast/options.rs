//! What a `<svelte:options>` attribute's value means — Svelte's `read_options`
//! (`1-parse/read/options.js`): which values are valid, and what each valid one emits.
//!
//! Every value reader here takes an attribute's value parts and the TypeScript view rather
//! than a `SvelteView`, so a reader holding only a store's runs (a parse in progress) can ask
//! the same question a finished document's writer does.

use std::borrow::Cow;

use tsv_ts::ast::{AstView, ExpressionKind, LiteralValue};

use super::{Attribute, AttributeNode, AttributeValue};

/// The `namespace` value Svelte maps to `svg`.
const NAMESPACE_SVG: &str = "http://www.w3.org/2000/svg";
/// The `namespace` value Svelte maps to `mathml`.
const NAMESPACE_MATHML: &str = "http://www.w3.org/1998/Math/MathML";

/// An option's value as Svelte's `get_static_value` reads it: a bare attribute or an empty
/// value list is `true`; one text part is its decoded data; one `{expr}` part is the literal's
/// value; anything else is not static.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum StaticValue<'s> {
    /// A bare attribute (`runes`) or an empty value list.
    True,
    /// One text part, or one string literal (`"svg"`, `{'svg'}`, `"{'svg'}"`).
    Str(Cow<'s, str>),
    /// One boolean literal (`{false}`, `"{true}"`).
    Bool(bool),
    /// One `null` literal.
    Null,
    /// One number or bigint literal.
    OtherLiteral,
    /// Several parts, or one expression that is not a literal — Svelte's `null`.
    Dynamic,
}

/// The first plain attribute named `name` among `attrs`.
pub(crate) fn find_option<'a>(
    attrs: &'a [AttributeNode],
    name: &str,
    source: &str,
) -> Option<&'a Attribute> {
    attrs.iter().find_map(|node| match node {
        AttributeNode::Attribute(attr) if attr.name(source) == name => Some(attr),
        _ => None,
    })
}

/// Svelte's `get_static_value` over an attribute's value parts (`None` for a bare attribute).
pub(crate) fn static_value<'s>(
    values: Option<&[AttributeValue]>,
    ts: AstView<'s>,
    source: &'s str,
) -> StaticValue<'s> {
    match values {
        None | Some([]) => StaticValue::True,
        Some([AttributeValue::Text(text)]) => StaticValue::Str(text.data(source)),
        Some([AttributeValue::ExpressionTag(tag)]) => match &ts.expr(tag.expression).kind {
            ExpressionKind::Literal(lit) => match &lit.value {
                LiteralValue::String(cooked) => {
                    StaticValue::Str(Cow::Borrowed(cooked.resolve(lit.span, source, ts)))
                }
                LiteralValue::Boolean(b) => StaticValue::Bool(*b),
                LiteralValue::Null => StaticValue::Null,
                LiteralValue::Number(_) | LiteralValue::BigInt => StaticValue::OtherLiteral,
            },
            _ => StaticValue::Dynamic,
        },
        Some(_) => StaticValue::Dynamic,
    }
}

/// A boolean option's value (`runes`, `immutable`, `accessors`, `preserveWhitespace`), or
/// `None` when Svelte rejects it (`get_boolean_value`: the static value must be a boolean).
pub(crate) fn boolean_option(value: &StaticValue<'_>) -> Option<bool> {
    match value {
        StaticValue::True => Some(true),
        StaticValue::Bool(b) => Some(*b),
        _ => None,
    }
}

/// The `namespace` option's wire value, or `None` when Svelte rejects it. The SVG and MathML
/// namespace URIs map to their short names; `html`, `mathml` and `svg` stand as written.
pub(crate) fn namespace_option(value: &StaticValue<'_>) -> Option<&'static str> {
    let StaticValue::Str(s) = value else {
        return None;
    };
    match s.as_ref() {
        NAMESPACE_SVG | "svg" => Some("svg"),
        NAMESPACE_MATHML | "mathml" => Some("mathml"),
        "html" => Some("html"),
        _ => None,
    }
}

/// The `css` option's wire value, or `None` when Svelte rejects it: only `injected` is valid.
pub(crate) fn css_option(value: &StaticValue<'_>) -> Option<&'static str> {
    match value {
        StaticValue::Str(s) if s == "injected" => Some("injected"),
        _ => None,
    }
}
