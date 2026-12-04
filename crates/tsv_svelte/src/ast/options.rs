//! What a `<svelte:options>` attribute's value means — Svelte's `read_options`
//! (`1-parse/read/options.js`): which values are valid, and what each valid one emits. The
//! parser's checks (`parser/options.rs`) and the wire writer read the same rules, so a value
//! the parser admits is one the writer emits.
//!
//! Every value reader here takes an attribute's value parts and the TypeScript view rather
//! than a `SvelteView`, so a reader holding only a store's runs (a parse in progress) can ask
//! the same question a finished document's writer does.

use std::borrow::Cow;

use tsv_ts::ast::{AstView, ExpressionKind, LiteralValue};

use super::AttributeValue;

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

/// Why Svelte's `validate_tag` refuses a custom element's tag name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TagNameError {
    /// `svelte_options_invalid_tagname`: not a valid custom element name.
    Invalid,
    /// `svelte_options_reserved_tagname`: one of the names the HTML spec reserves.
    Reserved,
}

/// The hyphenated names the HTML spec's valid-custom-element-name rule reserves.
const RESERVED_TAG_NAMES: [&str; 8] = [
    "annotation-xml",
    "color-profile",
    "font-face",
    "font-face-src",
    "font-face-uri",
    "font-face-format",
    "font-face-name",
    "missing-glyph",
];

/// Svelte's `validate_tag` over a string tag name. An empty name passes, as Svelte skips the
/// checks for a falsy one; any other must be a valid custom element name and not a reserved
/// one.
pub(crate) fn check_custom_element_tag(tag: &str) -> Result<(), TagNameError> {
    if tag.is_empty() {
        return Ok(());
    }
    if !is_valid_custom_element_name(tag) {
        return Err(TagNameError::Invalid);
    }
    if RESERVED_TAG_NAMES.contains(&tag) {
        return Err(TagNameError::Reserved);
    }
    Ok(())
}

/// Svelte's `regex_valid_tag_name`, `^[a-z]PCENChar*-PCENChar*$` with the `u` flag: a lowercase
/// ASCII letter, then `PCENChar`s of which at least one is a hyphen
/// (<https://html.spec.whatwg.org/multipage/custom-elements.html#valid-custom-element-name>).
fn is_valid_custom_element_name(tag: &str) -> bool {
    let mut chars = tag.chars();
    matches!(chars.next(), Some('a'..='z'))
        && chars.clone().all(is_pcen_char)
        && chars.any(|c| c == '-')
}

/// Svelte's `tag_name_char` class — the HTML spec's `PCENChar`.
fn is_pcen_char(c: char) -> bool {
    matches!(c,
        'a'..='z'
        | '0'..='9'
        | '_'
        | '.'
        | '-'
        | '\u{B7}'
        | '\u{C0}'..='\u{D6}'
        | '\u{D8}'..='\u{F6}'
        | '\u{F8}'..='\u{37D}'
        | '\u{37F}'..='\u{1FFF}'
        | '\u{200C}'..='\u{200D}'
        | '\u{203F}'..='\u{2040}'
        | '\u{2070}'..='\u{218F}'
        | '\u{2C00}'..='\u{2FEF}'
        | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}'
        | '\u{FDF0}'..='\u{FFFD}'
        | '\u{10000}'..='\u{EFFFF}'
    )
}

#[cfg(test)]
mod tests {
    use super::{TagNameError, check_custom_element_tag};

    #[test]
    fn custom_element_tag_names_follow_svelte() {
        for valid in [
            "",
            "a-",
            "a-b",
            "a--",
            "a-0_.\u{B7}",
            "a-\u{D8}",
            "a-\u{10000}",
            "a-\u{FFFD}",
            "a-\u{EFFFF}",
        ] {
            assert_eq!(check_custom_element_tag(valid), Ok(()), "{valid:?}");
        }
        for invalid in [
            "ab",
            "A-b",
            "1-a",
            "-a",
            "a-b c",
            "a-\u{D7}",
            "a-\u{F7}",
            "a-\u{37E}",
            "a-\u{200B}",
            "a-\u{2041}",
            "a-\u{2190}",
            "a-\u{2FF0}",
            "a-\u{3000}",
            "a-\u{E000}",
            "a-\u{FDD0}",
            "a-\u{FFFE}",
            "a-\u{F0000}",
            "a-b\n",
        ] {
            assert_eq!(
                check_custom_element_tag(invalid),
                Err(TagNameError::Invalid),
                "{invalid:?}"
            );
        }
        for reserved in super::RESERVED_TAG_NAMES {
            assert_eq!(
                check_custom_element_tag(reserved),
                Err(TagNameError::Reserved),
                "{reserved}"
            );
        }
    }
}
