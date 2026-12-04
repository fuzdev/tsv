//! `<svelte:options>`' value checks: the errors Svelte's `read_options`
//! (`1-parse/read/options.js`) raises while it parses. Each rejects exactly what Svelte's
//! parser rejects; what a valid value means is `ast::options`', which the wire writer reads
//! too, so every value admitted here is one the writer can emit.
//!
//! A duplicate attribute is not checked here: Svelte raises `attribute_duplicate` for every
//! element, and tsv defers that rule everywhere alike.

use tsv_lang::Error;
use tsv_lang::store::Run;
use tsv_ts::ast::{AstView, Expression, ExpressionKind, LiteralValue, ObjectProperty};

use super::parser_impl::SvelteParser;
use crate::ast::options::{
    StaticValue, TagNameError, boolean_option, check_custom_element_tag, css_option,
    namespace_option, static_value,
};
use crate::ast::{AttributeNode, AttributeValue};

/// `svelte_options_invalid_attribute`.
const INVALID_ATTRIBUTE: &str = "`<svelte:options>` can only receive static attributes";
/// `svelte_options_deprecated_tag`.
const DEPRECATED_TAG: &str = "\"tag\" option is deprecated — use \"customElement\" instead";
/// `svelte_options_invalid_customelement`.
const INVALID_CUSTOM_ELEMENT: &str = "\"customElement\" must be a string literal defining a valid custom element name or an object of the form { tag?: string; shadow?: \"open\" | \"none\" | `ShadowRootInit`; props?: { [key: string]: { attribute?: string; reflect?: boolean; type: .. } } }";
/// `svelte_options_invalid_customelement_props`.
const INVALID_PROPS: &str = "\"props\" must be a statically analyzable object literal of the form \"{ [key: string]: { attribute?: string; reflect?: boolean; type?: \"String\" | \"Boolean\" | \"Number\" | \"Array\" | \"Object\" }\"";
/// `svelte_options_invalid_customelement_shadow`.
const INVALID_SHADOW: &str =
    "\"shadow\" must be either \"open\", \"none\" or `ShadowRootInit` object.";
/// `svelte_options_invalid_tagname`.
const INVALID_TAG_NAME: &str = "Tag name must be lowercase and hyphenated";
/// `svelte_options_reserved_tagname`.
const RESERVED_TAG_NAME: &str = "Tag name is reserved";

/// The `type`s a `customElement` prop may declare.
const PROP_TYPES: [&str; 5] = ["String", "Number", "Boolean", "Array", "Object"];

impl SvelteParser<'_> {
    /// Reject the `<svelte:options>` attributes Svelte's `read_options` rejects, in its
    /// order: the attribute list's, each attribute's own checks before the next one's.
    pub(super) fn check_svelte_options(&self, attributes: Run<AttributeNode>) -> Result<(), Error> {
        let runs = &self.own.runs;
        let ts = self.ts_view();
        for node in runs.attributes.slice(attributes) {
            let AttributeNode::Attribute(attr) = node else {
                return Err(self.error_msg_at(INVALID_ATTRIBUTE, node.span().start_usize()));
            };
            let at = attr.span.start_usize();
            let values = attr.value.map(|run| runs.attribute_values.slice(run));
            let value = || static_value(values, ts, self.source);
            let invalid_value =
                |list: &str| self.error_msg_at(&format!("Value must be {list}, if specified"), at);
            match attr.name(self.source) {
                "runes" | "immutable" | "accessors" | "preserveWhitespace" => {
                    if boolean_option(&value()).is_none() {
                        return Err(invalid_value("true or false"));
                    }
                }
                "namespace" => {
                    if namespace_option(&value()).is_none() {
                        return Err(invalid_value("\"html\", \"mathml\" or \"svg\""));
                    }
                }
                "css" => {
                    if css_option(&value()).is_none() {
                        return Err(invalid_value("\"injected\""));
                    }
                }
                "customElement" => self.check_custom_element(values, ts, at)?,
                "tag" => return Err(self.error_msg_at(DEPRECATED_TAG, at)),
                name => {
                    return Err(self.error_msg_at(
                        &format!("`<svelte:options>` unknown attribute '{name}'"),
                        at,
                    ));
                }
            }
        }
        Ok(())
    }

    /// The `customElement` option's checks. Svelte reads only the value's FIRST part: a text
    /// part is the tag name (`get_static_value`, so a second part makes it non-static), an
    /// `{expr}` part must be an object literal — or `null`, the pre-Svelte-4 opt-out it still
    /// skips — and whatever parts follow are never read.
    fn check_custom_element(
        &self,
        values: Option<&[AttributeValue]>,
        ts: AstView<'_>,
        at: usize,
    ) -> Result<(), Error> {
        let invalid = || self.error_msg_at(INVALID_CUSTOM_ELEMENT, at);
        let Some(first) = values.and_then(<[AttributeValue]>::first) else {
            return Err(invalid());
        };
        let AttributeValue::ExpressionTag(part) = first else {
            return match static_value(values, ts, self.source) {
                StaticValue::Str(name) => self.check_tag_name(&name, at),
                _ => Err(self.error_msg_at(INVALID_TAG_NAME, at)),
            };
        };
        let object = match &ts.expr(part.expression).kind {
            ExpressionKind::ObjectExpression(object) => object,
            ExpressionKind::Literal(lit) if matches!(lit.value, LiteralValue::Null) => {
                return Ok(());
            }
            _ => return Err(invalid()),
        };

        // Every member must be a plain `name: value` (a method is one too, its value the
        // function); the first of each recognized name is the one read.
        let (mut tag, mut props, mut shadow) = (None, None, None);
        for property in ts.obj_props(object.properties) {
            let Some((name, value)) = plain_member(ts, property, self.source) else {
                return Err(invalid());
            };
            let slot = match name {
                "tag" => &mut tag,
                "props" => &mut props,
                "shadow" => &mut shadow,
                _ => continue,
            };
            slot.get_or_insert(value);
        }

        if let Some(value) = tag {
            match string_literal(ts, value, self.source) {
                Some(name) => self.check_tag_name(name, at)?,
                None => return Err(self.error_msg_at(INVALID_TAG_NAME, at)),
            }
        }
        if let Some(value) = props {
            self.check_custom_element_props(ts, value, at)?;
        }
        if let Some(value) = shadow {
            let valid = match &value.kind {
                ExpressionKind::ObjectExpression(_) => true,
                _ => matches!(
                    string_literal(ts, value, self.source),
                    Some("open" | "none")
                ),
            };
            if !valid {
                return Err(self.error_msg_at(INVALID_SHADOW, at));
            }
        }
        Ok(())
    }

    /// `customElement.props`: an object literal of `name: { type?, reflect?, attribute? }`
    /// entries, each key one of the three and each value a literal of the key's type.
    fn check_custom_element_props(
        &self,
        ts: AstView<'_>,
        props: &Expression,
        at: usize,
    ) -> Result<(), Error> {
        let invalid = || self.error_msg_at(INVALID_PROPS, at);
        let ExpressionKind::ObjectExpression(props) = &props.kind else {
            return Err(invalid());
        };
        for property in ts.obj_props(props.properties) {
            let Some((_, value)) = plain_member(ts, property, self.source) else {
                return Err(invalid());
            };
            let ExpressionKind::ObjectExpression(declaration) = &value.kind else {
                return Err(invalid());
            };
            for entry in ts.obj_props(declaration.properties) {
                let Some((key, value)) = plain_member(ts, entry, self.source) else {
                    return Err(invalid());
                };
                let ExpressionKind::Literal(lit) = &value.kind else {
                    return Err(invalid());
                };
                let valid = match key {
                    "type" => string_literal(ts, value, self.source)
                        .is_some_and(|kind| PROP_TYPES.contains(&kind)),
                    "reflect" => matches!(lit.value, LiteralValue::Boolean(_)),
                    "attribute" => matches!(lit.value, LiteralValue::String(_)),
                    _ => false,
                };
                if !valid {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }

    /// Svelte's `validate_tag` over a string tag name, with its two errors.
    fn check_tag_name(&self, name: &str, at: usize) -> Result<(), Error> {
        match check_custom_element_tag(name) {
            Ok(()) => Ok(()),
            Err(TagNameError::Invalid) => Err(self.error_msg_at(INVALID_TAG_NAME, at)),
            Err(TagNameError::Reserved) => Err(self.error_msg_at(RESERVED_TAG_NAME, at)),
        }
    }
}

/// An object member's name and value when it is one `read_options` reads: a `Property`
/// (not a spread) whose key is a plain, uncomputed identifier.
fn plain_member<'a>(
    ts: AstView<'a>,
    property: &ObjectProperty,
    source: &'a str,
) -> Option<(&'a str, &'a Expression)> {
    let ObjectProperty::Property(property) = property else {
        return None;
    };
    if property.computed {
        return None;
    }
    let ExpressionKind::Identifier(key) = &ts.expr(property.key).kind else {
        return None;
    };
    Some((key.name(source, ts), ts.expr(property.value)))
}

/// A string literal's value, or `None` for any other expression.
fn string_literal<'a>(ts: AstView<'a>, value: &'a Expression, source: &'a str) -> Option<&'a str> {
    let ExpressionKind::Literal(lit) = &value.kind else {
        return None;
    };
    let LiteralValue::String(cooked) = &lit.value else {
        return None;
    };
    Some(cooked.resolve(lit.span, source, ts))
}
