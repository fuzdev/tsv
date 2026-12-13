// Element parsing

use crate::ast::*;
use crate::lexer::TokenKind;
use crate::whitespace::{char_at, is_svelte_ws, name_run_end};
use tsv_lang::store::Run;
use tsv_lang::{Error, Span};

use super::attribute::AttributeReader;
use super::expression_tag::SequenceLocation;
use super::parser_impl::SvelteParser;
use super::{find_exact_tag_close, rcdata_close_at};

/// Svelte's `regex_whitespace_or_slash_or_closing_tag = /(\s|\/|>)/` — the characters that
/// end a *tag* name run (`read_tag` in `1-parse/state/element.js`). Everything else is part
/// of the name, including the `=`, `"` and `'` that end an *attribute* name
/// ([`is_attr_name_terminator`](super::attribute)) — a tag name is read against the narrower
/// class, so the two are deliberately separate predicates.
///
/// A `char` question, not a byte one: the `\s` arm is Unicode ([`is_svelte_ws`]).
const fn is_tag_name_terminator(c: char) -> bool {
    is_svelte_ws(c) || matches!(c, '/' | '>')
}

/// Byte offset of the first tag-name terminator at/after `start`. The name is
/// `source[start..end]`.
///
/// The lexer's identifier scan is narrower than this run, so a glued symbol (`<div%x>`), a
/// `{` (`<div{x}>`) or a Unicode space outside JS `\s` (U+0085 NEL) sits *past* the token
/// end and still belongs to the name. In the common case the token already ends at a
/// terminator, so the scan stops on its first check.
pub(super) fn tag_name_end(source: &str, start: usize) -> usize {
    name_run_end(source, start, is_tag_name_terminator)
}

/// Whether `name` is an acceptable Svelte element or component tag name, mirroring Svelte's
/// accept gate (`1-parse/state/element.js`): `is_valid_element_name(name) ||
/// regex_valid_component_name.test(name)`. The component half is the shared
/// [`is_component_name`] predicate, Svelte's regex (its uppercase test `char::is_uppercase`, a
/// superset of `\p{Lu}`), so a non-ASCII-initial name is admissible only when it is a
/// component (`<Δfoo>`, `<ns.Comp>`), never a plain non-ASCII element (`<élan>`, `<你好>`), and
/// a dotted name only with no empty segment and no hyphen (`<a.>`, `<a..b>`, `<a.b-c>` reject).
/// tsv's tag lexer reads a raw name run, so without this whole-name check it over-accepts
/// names the HTML tokenizer (start tag only on `<` + ASCII alpha) and Svelte both reject.
fn is_valid_tag_name(name: &str) -> bool {
    is_valid_element_name(name) || is_component_name(name)
}

/// Whether `name` claims the reserved `svelte:` namespace without naming a meta tag —
/// Svelte's `tag.name.startsWith('svelte:') && !meta_tags.has(tag.name)`
/// (`1-parse/state/element.js`), which errors as `svelte_meta_invalid_tag`.
///
/// Rejecting is the only representable answer, which is what makes this a *parser* concern
/// rather than one a later validate pass could own: `meta_tags.has(name)` **is** the node-type
/// decision, so accepting `<svelte:foo>` forces a fabricated `RegularElement { name:
/// "svelte:foo" }` — a shape Svelte's AST never contains, and no post-parse pass can repair a
/// wire that is already wrong. Svelte's editor-tolerant `loose` mode grants this check no
/// escape either (unlike `tag_invalid_name`, which forgives a mid-typed `<div.`).
///
/// Only that exact prefix is reserved: `<sveltex:foo>` and `<foo:bar>` stay ordinary
/// namespaced elements.
fn is_reserved_namespace_miss(name: &str) -> bool {
    name.starts_with("svelte:") && !SpecialElementTag::is_meta_tag_name(name)
}

/// Where the element being read sits: directly in the component root's fragment, or under
/// anything else — an element, a component, a block, another meta tag. Svelte's
/// `parent.type !== 'Root'`, the placement half of the root-only meta tag rule
/// ([`RootOnlyMetaTag`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ElementParent {
    Root,
    Nested,
}

/// Svelte's `root_only_meta_tags` (`1-parse/state/element.js`): the meta tags a component
/// may hold only as a direct child of its root, and at most once each. Both rules are
/// parse errors there, raised where the tag name is read — `svelte_meta_duplicate` first,
/// then `svelte_meta_invalid_placement` — so they are parse errors here, at the same
/// point ([`SvelteParser::admit_root_only_meta_tag`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RootOnlyMetaTag {
    Head,
    Options,
    Window,
    Document,
    Body,
}

impl RootOnlyMetaTag {
    pub(crate) fn from_tag_name(name: &str) -> Option<Self> {
        Some(match name.strip_prefix("svelte:")? {
            "head" => Self::Head,
            "options" => Self::Options,
            "window" => Self::Window,
            "document" => Self::Document,
            "body" => Self::Body,
            _ => return None,
        })
    }

    /// This tag's bit in the parser's seen set (`SvelteParser::root_only_meta_tags_seen`).
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Whether `name` is the meta tag that has **no fragment-node form**, so it exists only
/// where the root dispatch (`parse_root`) builds it. Exactly `svelte:options` today: it
/// fills `Root`'s single `Option` slot rather than becoming a `FragmentNode`. Reaching
/// the element parser therefore means it is nested inside an element or a block.
///
/// The root-only rule ([`RootOnlyMetaTag`]) already rejects that placement, as it does for
/// the four siblings — `svelte:head` / `svelte:window` / `svelte:body` / `svelte:document`,
/// which each have a `SpecialElementTag`. This predicate states the stronger fact about
/// `svelte:options` alone: accepting one here would fabricate a
/// `RegularElement { name: "svelte:options" }`, a shape Svelte's AST never contains, so the
/// element parser refuses it whatever parent it was handed.
///
/// Derived from [`SpecialElementTag`] rather than a second literal, so the two cannot
/// drift: within the reserved namespace, a meta tag with no variant *is* a meta tag with
/// no fragment-node form. The `svelte:` gate comes first for the reason
/// [`SpecialElementTag::is_meta_tag_name`] documents — without it `slot` inside a
/// `<template shadowrootmode>` would match, since it is admitted as a meta tag yet
/// deliberately yields `None` there.
fn is_root_slot_meta_tag(name: &str) -> bool {
    name.starts_with("svelte:")
        && SpecialElementTag::is_meta_tag_name(name)
        && SpecialElementTag::from_tag_name(name, false, false).is_none()
}

/// Port of Svelte's `is_valid_element_name` (`1-parse/state/element.js`): a doctype
/// (`<!DOCTYPE>`), a namespaced meta/element name (`<svelte:head>`, `<foo:bar>`), or a valid
/// HTML/SVG/MathML/custom element name (`REGEX_VALID_TAG_NAME`).
///
/// The three arms are pure and the answer is their union, so the order is free; the local
/// name goes first because it is what nearly every tag is (`div`, `Button`, `my-elem`), and
/// it answers those in one walk with no search for a `:` the other two arms would begin with.
fn is_valid_element_name(name: &str) -> bool {
    is_regex_valid_tag_name(name) || is_doctype_name(name) || is_namespaced_name(name)
}

/// `regex_doctype_name` = `/^![a-zA-Z]+$/` — `!` then one or more ASCII letters.
fn is_doctype_name(name: &str) -> bool {
    name.strip_prefix('!')
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphabetic()))
}

/// `regex_namespaced_name` = `/^[a-zA-Z][a-zA-Z0-9]*:[a-zA-Z][a-zA-Z0-9-]*[a-zA-Z0-9]$/` — a
/// single ASCII colon; the prefix is `[a-zA-Z][a-zA-Z0-9]*`, the local part is ≥2 ASCII chars
/// starting with a letter and ending alphanumeric (interior `-` allowed). Covers `svelte:*`
/// meta tags and namespaced regular elements (`foo:bar`).
fn is_namespaced_name(name: &str) -> bool {
    // A byte search, not `split_once(':')`: a tag name is a few bytes, and the `char` pattern
    // costs an out-of-line searcher call that outweighs the walk it does. The `:` is ASCII, so
    // either side of it is a char boundary.
    let bytes = name.as_bytes();
    let Some(colon) = bytes.iter().position(|&b| b == b':') else {
        return false;
    };
    let (prefix, local) = (&bytes[..colon], &bytes[colon + 1..]);
    if !prefix.first().is_some_and(u8::is_ascii_alphabetic)
        || !prefix[1..].iter().all(u8::is_ascii_alphanumeric)
    {
        return false;
    }
    local.len() >= 2
        && local[0].is_ascii_alphabetic()
        && local[local.len() - 1].is_ascii_alphanumeric()
        && local[1..local.len() - 1]
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `REGEX_VALID_TAG_NAME` (`utils.js`): `/^[a-zA-Z][a-zA-Z0-9]*(-[…PCENChar…]*)?$/u` — an
/// ASCII-alpha start, ASCII alphanumerics, then optionally a hyphen introducing a run of
/// [tag-name tail characters](crate::html::is_svelte_tag_name_tail_char) (custom-element names such as
/// `<my-café>`). The Unicode ranges are literal, so no general-category lookup is needed.
///
/// The head is read on bytes: its whole class is ASCII, so a byte that is not an ASCII
/// alphanumeric or the hyphen — every byte of a non-ASCII character included — fails the
/// name there. Only the tail past the hyphen can hold a non-ASCII character, and it is
/// asked a character at a time, out of line: a custom-element name is the rare tag.
fn is_regex_valid_tag_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    // the leading `[a-zA-Z0-9]*` run
    let mut i = 1;
    while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
        i += 1;
    }
    match bytes.get(i) {
        None => true,
        // the hyphen that opens the PCENChar tail; ASCII, so the cut is a char boundary
        Some(b'-') => is_tag_name_tail_run(&name[i + 1..]),
        Some(_) => false,
    }
}

/// Whether every character of `tail` is a
/// [tag-name tail character](crate::html::is_svelte_tag_name_tail_char) — the run a custom-element name
/// carries after its first hyphen (an empty one is valid).
#[cold]
#[inline(never)]
fn is_tag_name_tail_run(tail: &str) -> bool {
    tail.chars().all(crate::html::is_svelte_tag_name_tail_char)
}

/// Result type for parsing elements - either a regular element or a special element.
pub(crate) enum ParsedElement {
    Element(Element),
    SpecialElement(SpecialElement),
}

/// Where an opening tag ended, as [`SvelteParser::read_opening_tag_end`] read it.
///
/// The two offsets are adjacent and easy to transpose, so they are named rather than
/// positional: `gt` is the `>` byte itself — the element's `open_tag_end`, which is where the
/// printer looks for a comment run trailing the last attribute — while `after_gt` is the byte
/// past it, where content starts and where a childless element ends.
pub(super) struct OpeningTagEnd {
    pub(super) self_closing: bool,
    pub(super) gt: u32,
    pub(super) after_gt: usize,
}

/// How an element's children may end without the element's own `</tag>` — HTML5 implicit tag
/// closing, which only HTML `RegularElement`s take part in (Svelte gates it on
/// `parent.type === 'RegularElement'`).
///
/// One byte, held by [`SvelteParser::parse_children`] across every child — a frame paid once
/// per level of element nesting. It settles whether the element has a row in the auto-close
/// table once, so an element without one never looks the table up per child; an element with one
/// looks its row up again at each child's opening tag (see
/// [`SvelteParser::next_open_tag_closes`] for why the row itself is not carried).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ImplicitClose {
    /// Components and special elements (`svelte:*`, `slot`, …): only their own `</tag>` closes
    /// them, and a mismatched close is an error.
    Never,
    /// An HTML element: an ancestor's `</other>` also closes it, where it stands.
    AtAncestorClose,
    /// An HTML element with a row in the auto-close table (`<li>`, `<p>`, table parts,
    /// …): an opening tag among the row's triggers also closes it.
    AlsoAtNextTag,
}

impl ImplicitClose {
    /// The regime for an HTML element named `tag_name`.
    fn for_html_element(tag_name: &str) -> Self {
        if crate::html::svelte_autoclosing_row(tag_name).is_some() {
            Self::AlsoAtNextTag
        } else {
            Self::AtAncestorClose
        }
    }
}

/// Svelte's `svelte_element_missing_this`, raised for an absent `this` (at the element) and a
/// valueless one (at the attribute).
const SVELTE_ELEMENT_MISSING_THIS: &str =
    "`<svelte:element>` must have a 'this' attribute with a value";

/// What the `this` attribute of a special element bound to, if it was there at all.
///
/// The two tags accept different forms — `<svelte:element>` takes either (`this="div"` and
/// `this={tag}` are both legal), `<svelte:component>` only the braced one, a
/// non-`{expression}` being rejected as it is parsed — so what survives for the component is
/// always an `ExpressionTag`. One enum rather than a pair of `Option`s because the forms are
/// mutually exclusive: a value can't be built that claims to be both.
enum SpecialThisBinding {
    /// No `this` was written. A written but unusable one never gets here: it is rejected
    /// where it was found, at the attribute (Svelte's `svelte_element_missing_this` for a
    /// valueless `<svelte:element this>`, `svelte_component_invalid_this` for a
    /// non-`{expression}` component `this`), and because the binding is taken **by index** it
    /// cannot hand its position to a later one.
    Absent,
    /// `<svelte:element this={tag}>` / `<svelte:element this="div">`.
    Element(SpecialThis),
    /// `<svelte:component this={Comp}>`.
    Component(ExpressionTag),
}

/// Result of parsing special element attributes: the attribute list with the binding `this`
/// lifted out of it, plus that binding.
///
/// Only the *first* `this` is lifted — a repeated one stays in the attribute list, as an
/// ordinary attribute of that name.
type SpecialElementAttrs = (Run<AttributeNode>, SpecialThisBinding);

impl<'a> SvelteParser<'a> {
    /// Whether an attribute list carries a `shadowrootmode` attribute (by name). On a
    /// RegularElement this marks a declarative-shadow-root template, so descendant `<slot>`s are
    /// ordinary elements rather than `SlotElement`s — mirrors Svelte's
    /// `parent_is_shadowroot_template` (`1-parse/state/element.js`).
    fn attrs_have_shadowrootmode(&self, attributes: Run<AttributeNode>) -> bool {
        let attributes = self.own.runs.attributes.slice(attributes);
        attributes.iter().any(|attr| {
            matches!(attr, AttributeNode::Attribute(a) if a.name(self.source) == "shadowrootmode")
        })
    }

    /// Apply the root-only meta tag rule to the tag opening at `start` (its `<`), in
    /// Svelte's order: a second `tag` in the component is `svelte_meta_duplicate`, then one
    /// outside the root is `svelte_meta_invalid_placement`; a tag that passes both is
    /// recorded as seen. The seen set is per component, so a tag anywhere earlier at the
    /// root counts, whatever sits between the two.
    pub(crate) fn admit_root_only_meta_tag(
        &mut self,
        tag: RootOnlyMetaTag,
        tag_name: &str,
        start: usize,
        parent: ElementParent,
    ) -> Result<(), Error> {
        if self.root_only_meta_tags_seen & tag.bit() != 0 {
            return Err(self.error_msg_at(
                &format!("A component can only have one `<{tag_name}>` element"),
                start,
            ));
        }
        if parent != ElementParent::Root {
            return Err(self.error_msg_at(
                &format!("`<{tag_name}>` tags cannot be inside elements or blocks"),
                start,
            ));
        }
        self.root_only_meta_tags_seen |= tag.bit();
        Ok(())
    }

    /// Parse an element or special element: `<tag></tag>` or `<tag/>` or `<void>`
    ///
    /// Detects special elements (svelte:*, slot) and parses them appropriately.
    /// Returns a ParsedElement enum to distinguish between regular and special elements.
    ///
    /// `parent` says whether the element is a direct child of the component root, which the
    /// root-only meta tags require ([`RootOnlyMetaTag`]).
    pub(crate) fn parse_element_or_special(
        &mut self,
        parent: ElementParent,
    ) -> Result<ParsedElement, Error> {
        // two wire levels: the element and the `Fragment` its children sit in (the depth
        // limit's count)
        self.nested(2, |p| p.parse_element_or_special_body(parent))
    }

    /// [`Self::parse_element_or_special`] inside its depth levels.
    fn parse_element_or_special_body(
        &mut self,
        parent: ElementParent,
    ) -> Result<ParsedElement, Error> {
        let start = self.current_start();

        // Parse opening tag: <tag>
        self.expect(TokenKind::LeftAngle)?;

        if !self.check(TokenKind::Identifier) {
            return Err(self.error_expected_found("tag name"));
        }

        // Read the whole tag name as Svelte's `read_tag` does — a raw run up to `\s`, `/` or
        // `>`. The lexer only scanned the leading identifier, and grading that prefix alone
        // admits names Svelte rejects: a glued symbol (`<div%x>`), a `{` (`<div{x}>`) or a
        // U+0085 NEL all end the token but stay *inside* the name. The printer then re-emits
        // the tail as an attribute, spacing it away from the name — turning source Svelte
        // rejects into source it accepts. `&'a str` borrows the source, so the name survives
        // the `&mut self` calls below.
        let name_start = self.current_start();
        let name_end = tag_name_end(self.source, self.current_end());
        let tag_name = &self.source[name_start..name_end];
        let name_span = Span {
            start: name_start as u32,
            end: name_end as u32,
        };

        // The tag name must immediately follow `<`: `svelte.parse` rejects `< div>`
        // (whitespace after `<`, which tsv's tag lexer skips) — its `read_tag` reads an empty
        // name there, which no gate below accepts.
        if name_start != start + 1 {
            return Err(self.error_msg_at("Expected a valid element or component name", start + 1));
        }

        // The `svelte:` namespace is reserved, so a name in it that isn't a known meta tag is
        // a parse error — and, as in Svelte, this gate comes *before* the general name check.
        if is_reserved_namespace_miss(tag_name) {
            return Err(self.error_msg_at("Invalid `<svelte:...>` tag name", start + 1));
        }

        // A valid element or component name: `svelte.parse` rejects `<1>` / `<_x>` / `<$x>`
        // (invalid start char) and `<élan>` / `<divä>` (non-ASCII outside a valid
        // custom-element/component name) at parse.
        if !is_valid_tag_name(tag_name) {
            return Err(self.error_msg_at("Expected a valid element or component name", start + 1));
        }

        // The root-only meta tags: at most one of each, and only directly in the root. As in
        // Svelte, the check comes *after* the name gates and *before* the node-type decision
        // below. Only the root dispatch can build `<svelte:options>`, so one that reaches
        // this parser is nested whatever the caller said — tsv's AST cannot hold it here.
        if let Some(tag) = RootOnlyMetaTag::from_tag_name(tag_name) {
            let parent = if is_root_slot_meta_tag(tag_name) {
                ElementParent::Nested
            } else {
                parent
            };
            self.admit_root_only_meta_tag(tag, tag_name, start, parent)?;
        }

        self.advance_past_name(name_end)?;

        // Check if this is a special element. `title`/`slot` classification depends on the
        // ancestor context tracked on the parser (see `SpecialElementTag::from_tag_name`).
        if let Some(special_tag) = SpecialElementTag::from_tag_name(
            tag_name,
            self.in_svelte_head,
            self.in_shadowroot_template,
        ) {
            return self.parse_special_element_body(start, name_span, special_tag);
        }

        // Regular element or component. The tag name is span-identity
        // (`source[name_span]`), so nothing to intern here. The name's classification is
        // computed once, here, for the element to store; the body also reads the element kind
        // and the void test from it.
        let facts = TagFacts::of_name(self.source, tag_name);

        self.parse_regular_element_body(start, tag_name, facts, name_span)
    }

    /// Consume what closes an opening tag: the optional self-closing `/`, then the required
    /// `>`. Shared by both element bodies and by the root dispatch's
    /// [`parse_svelte_options`](super::SvelteParser::parse_svelte_options), which differ in
    /// everything *around* the tag but terminate it identically.
    ///
    /// Consuming the `>` lexes the token behind it as template, so this is for a tag whose
    /// content IS template. One whose content is scanned raw stops at the `>` instead — see
    /// [`read_opening_tag_end`](Self::read_opening_tag_end).
    pub(super) fn finish_opening_tag(&mut self) -> Result<OpeningTagEnd, Error> {
        let opening = self.read_opening_tag_end()?;
        self.advance()?; // consume >
        Ok(opening)
    }

    /// Read what closes an opening tag — the optional self-closing `/`, consumed, then the
    /// required `>`, which is left as the current token.
    ///
    /// Stopping there is what a raw content scan needs: the bytes behind the `>` of a nested
    /// `<script>` / `<style>` or a `<textarea>` are not template, so no template token may be
    /// lexed from them. An unterminated `<!--` opening such content is text to Svelte, where
    /// a template lex of it fails for want of a `-->` — or, with one further down the
    /// document, passes only by reading through to it, so the element parses or not on bytes
    /// far outside it, which the formatter may move (a hoisted `<script !-->` takes the
    /// closer above the opener). The scan takes the content from `after_gt` and repositions
    /// the lexer itself; a caller whose content is template consumes the `>`
    /// ([`finish_opening_tag`](Self::finish_opening_tag)).
    fn read_opening_tag_end(&mut self) -> Result<OpeningTagEnd, Error> {
        let self_closing = self.check(TokenKind::Slash);
        if self_closing {
            let slash_end = self.current_end();
            self.advance()?; // consume /
            // Svelte eats the `/` and then requires the `>` at the very next byte, so
            // `<div/ >` is no self-closing tag; repaired to one, it would print as a tag
            // Svelte reads (`<div></div>`), so it rejects as Svelte does.
            if self.current_start() != slash_end {
                return Err(slash_gap_error(slash_end));
            }
        }

        if !self.check(TokenKind::RightAngle) {
            return Err(self.error_expected_kind(TokenKind::RightAngle));
        }

        // See `OpeningTagEnd` for which offset is which.
        Ok(OpeningTagEnd {
            self_closing,
            gt: self.current_start() as u32,
            after_gt: self.current_end(),
        })
    }

    /// Parse a regular element (HTML or component)
    fn parse_regular_element_body(
        &mut self,
        start: usize,
        tag_name: &'a str,
        facts: TagFacts,
        name_span: Span,
    ) -> Result<ParsedElement, Error> {
        // Parse attributes
        let attributes = self.parse_attributes()?;

        // The `>` is still the current token: the two template regimes below consume it, the
        // two raw ones scan from behind it without lexing there (`read_opening_tag_end`).
        let opening = self.read_opening_tag_end()?;

        // Resolve this element's children and end offset. The four content regimes differ
        // only in how they produce `(nodes, end)`; the element is assembled once below.
        let (nodes, end): (Run<FragmentNode>, u32) = if facts.is_void() || opening.self_closing {
            // Void and self-closing elements have no children or closing tag
            // (classification lives in `crate::html`, shared with the printer).
            self.advance()?; // consume >
            (Run::EMPTY, opening.after_gt as u32)
        } else if facts.is_raw_text() {
            // Nested <style>/<script> are raw text (not parsed as Svelte template) —
            // per Svelte docs, "the <style> tag will be inserted as-is into the DOM".
            self.holds_nested_raw_text = true;
            self.nested_raw_text_nesting = self.nested_raw_text_nesting.max(self.island_nesting());
            let child_nodes = self.parse_raw_text_content(tag_name, opening.after_gt, start)?;
            let end = self.parse_closing_tag(tag_name)?;
            (child_nodes, end)
        } else if tag_name == "textarea" {
            // <textarea> is RCDATA: raw text with live {expr} interpolation up to a
            // whitespace/attribute-tolerant </textarea…>, where `<` is literal text
            // (never a nested element). Svelte's sole RCDATA element — a sibling of the
            // <script>/<style> raw-text branch above, but interleaving Text +
            // ExpressionTag chunks.
            self.parse_rcdata_content(opening.after_gt, start)?
        } else {
            // Parse children. Only HTML elements participate in HTML5 implicit tag
            // closing (Svelte gates auto-close on `parent.type === 'RegularElement'`);
            // components and `svelte:*` keep the strict explicit-close requirement.
            // `parse_children` resolves `end` — past this element's `</tag>` (explicit
            // close) or at the `<` that implicitly closed it.
            self.advance()?; // consume >
            let is_html = facts.element_kind() == ElementKind::Html;
            // Enter this element's ancestor context: a RegularElement/Component resets head
            // context (mirrors Svelte's `parent_is_head`), and a RegularElement carrying
            // `shadowrootmode` turns on shadow-root-template context for its subtree
            // (`parent_is_shadowroot_template`).
            let in_shadow = self.in_shadowroot_template
                || (is_html && self.attrs_have_shadowrootmode(attributes));
            let implicit_close = if is_html {
                ImplicitClose::for_html_element(tag_name)
            } else {
                ImplicitClose::Never
            };
            self.parse_children_in_context(
                false,
                in_shadow,
                tag_name,
                opening.after_gt,
                start,
                implicit_close,
            )?
        };

        Ok(ParsedElement::Element(Element {
            kind: facts.element_kind(),
            facts,
            attributes,
            fragment: Fragment { nodes },
            span: Span {
                start: start as u32,
                end,
            },
            name_span,
            open_tag_end: opening.gt,
        }))
    }

    /// Parse a special element (svelte:*, slot, etc.)
    fn parse_special_element_body(
        &mut self,
        start: usize,
        name_span: Span,
        tag: SpecialElementTag,
    ) -> Result<ParsedElement, Error> {
        // Parse attributes, extracting `this` for SvelteElement and SvelteComponent
        let (attributes, this) = self.parse_special_element_attributes(tag)?;

        // Construct the final SpecialElementKind, rejecting a `this`-less element/component
        // the way Svelte's parser does.
        let kind = self.build_special_element_kind(tag, this, start)?;

        let opening = self.finish_opening_tag()?;

        // Resolve children and end offset, then assemble once — the two content regimes here
        // are the same shape as the regular element's four above.
        let (nodes, end): (Run<FragmentNode>, u32) = if opening.self_closing {
            // Self-closing special elements have no children or closing tag
            (Run::EMPTY, opening.after_gt as u32)
        } else {
            // Parse children. Special elements (`svelte:*`, `slot`, …) are not HTML
            // RegularElements, so they never auto-close (`ImplicitClose::Never`) — a
            // mismatched close falls to `parse_closing_tag`'s strict error.
            //
            // Ancestor context: `<svelte:head>` turns head context on; every other special
            // element is transparent (Svelte's
            // `parent_is_head`/`parent_is_shadowroot_template` only stop at a
            // RegularElement/Component), so both flags carry through unchanged otherwise.
            let in_head = tag == SpecialElementTag::SvelteHead || self.in_svelte_head;
            self.parse_children_in_context(
                in_head,
                self.in_shadowroot_template,
                tag.tag_name(),
                opening.after_gt,
                start,
                ImplicitClose::Never,
            )?
        };

        Ok(ParsedElement::SpecialElement(SpecialElement {
            kind,
            attributes,
            fragment: Fragment { nodes },
            span: Span {
                start: start as u32,
                end,
            },
            name_span,
            open_tag_end: opening.gt,
        }))
    }

    /// Build the final SpecialElementKind from the tag and the extracted `this` binding.
    ///
    /// The two tags that take a `this` require one: Svelte's parser rejects the element
    /// without it (`svelte_element_missing_this`) and the component likewise
    /// (`svelte_component_missing_this`), and tsv is a drop-in for that parser. Rejecting
    /// here rather than fabricating a placeholder is load-bearing, not pedantry — the
    /// invented binding would reach the printer and be emitted as source the author never
    /// wrote (a spurious `this=""` / `this={null}`), and the element's zero-span placeholder
    /// literal panics when formatted (`format_string_literal_from_ast` slicing `""[1..len-1]`).
    ///
    /// A missing `this` is reported at the element's `<` (`start`), as Svelte does. A `this`
    /// that is written but unusable — valueless on the element, not an `{expression}` on the
    /// component — belongs to [`Self::parse_special_element_attributes`] instead, which is
    /// where the difference between "no `this` at all" and "a `this` we cannot use" is still
    /// visible, and where the attribute's position is at hand.
    fn build_special_element_kind(
        &self,
        tag: SpecialElementTag,
        this: SpecialThisBinding,
        start: usize,
    ) -> Result<SpecialElementKind, Error> {
        Ok(match tag {
            SpecialElementTag::SvelteElement => {
                // Only `Absent` can reach the `else`: a valueless `this` was already rejected
                // as it was parsed.
                let SpecialThisBinding::Element(tag) = this else {
                    return Err(self.error_msg_at(SVELTE_ELEMENT_MISSING_THIS, start));
                };
                SpecialElementKind::SvelteElement { tag }
            }
            SpecialElementTag::SvelteComponent => {
                // Only `Absent` can reach the `else`: a component's valueless or
                // non-`{expression}` `this` was already rejected as it was parsed.
                let SpecialThisBinding::Component(expression) = this else {
                    return Err(self
                        .error_msg_at("`<svelte:component>` must have a 'this' attribute", start));
                };
                SpecialElementKind::SvelteComponent { expression }
            }
            SpecialElementTag::SvelteHead => SpecialElementKind::SvelteHead,
            SpecialElementTag::SvelteWindow => SpecialElementKind::SvelteWindow,
            SpecialElementTag::SvelteBody => SpecialElementKind::SvelteBody,
            SpecialElementTag::SvelteDocument => SpecialElementKind::SvelteDocument,
            SpecialElementTag::SvelteSelf => SpecialElementKind::SvelteSelf,
            SpecialElementTag::SlotElement => SpecialElementKind::SlotElement,
            SpecialElementTag::SvelteFragment => SpecialElementKind::SvelteFragment,
            SpecialElementTag::SvelteBoundary => SpecialElementKind::SvelteBoundary,
            SpecialElementTag::TitleElement => SpecialElementKind::TitleElement,
        })
    }

    /// Parse attributes for a special element, extracting `this` for svelte:element and svelte:component
    ///
    /// Only the **first** `this` binds, and only on the two tags that take one. This mirrors
    /// Svelte's `findIndex` + `splice` directly — take the binding out **by index** — rather
    /// than folding over the list, which is what makes "a repeated `this` is neither an error
    /// nor a replacement" structural: there is no second chance to give away. It stays an
    /// ordinary attribute, and the uniqueness check that would otherwise reject it is waived
    /// for exactly this name (`<svelte:element bind:this this=…>` is legal).
    ///
    /// Out of line: it runs once per special element, ahead of the children, and inlined into
    /// the element body its frame would sit on the element recursion.
    #[inline(never)]
    fn parse_special_element_attributes(
        &mut self,
        tag: SpecialElementTag,
    ) -> Result<SpecialElementAttrs, Error> {
        // Nine of the eleven special tags never bind a `this`; for them the list is already
        // the answer.
        if !tag.takes_this() {
            return Ok((self.parse_attributes()?, SpecialThisBinding::Absent));
        }
        let mark = self.parse_attribute_frame(AttributeReader::Element)?;

        // Svelte's `findIndex`, over the frame still open. Compare the span-identity name
        // directly — no per-attribute `String` — and bind what the binding needs of the
        // attribute: its start and its value, a run flushed before the attribute was pushed.
        let source = self.source;
        let runs = &self.own.runs;
        let found = runs
            .attribute_scratch
            .frame(mark)
            .iter()
            .enumerate()
            .find_map(|(i, node)| match node {
                AttributeNode::Attribute(a) if a.name(source) == "this" => {
                    Some((i, a.span.start, a.value))
                }
                _ => None,
            });
        let Some((index, attribute_start, value)) = found else {
            return Ok((self.flush_attributes(mark), SpecialThisBinding::Absent));
        };
        let value = value.map(|value| runs.attribute_values.slice(value));

        let this = if tag == SpecialElementTag::SvelteElement {
            // Svelte keeps chunk[0] and warns (`svelte_element_invalid_this`) when the value
            // is not a lone `{expression}` — a Svelte 4 behaviour it preserves on purpose. A
            // valueless `this` is the one it rejects, at the attribute
            // (`svelte_element_missing_this` with the attribute as its node).
            match value.and_then(<[_]>::first) {
                // Keep the whole tag, not just its expression: the `{…}` span is where the
                // printer looks for comments.
                Some(&AttributeValue::ExpressionTag(et)) => {
                    SpecialThisBinding::Element(SpecialThis::Braced(et))
                }
                // String value: no expression is parsed, so keep the text itself. Its decoded
                // value is read where it is used (`Text::data`, in the attribute context the
                // text was parsed in), never copied out of the source.
                Some(&AttributeValue::Text(t)) => {
                    SpecialThisBinding::Element(SpecialThis::Plain(t))
                }
                None => {
                    return Err(
                        self.error_msg_at(SVELTE_ELEMENT_MISSING_THIS, attribute_start as usize)
                    );
                }
            }
        } else {
            // `<svelte:component>`, the only other tag `takes_this` admits. Svelte's
            // `is_expression_attribute`: exactly one chunk, and an `{expression}`. A bare
            // `this`, a string, or a multi-chunk value (`this="a{b}"`, `this={a}{b}`) is
            // rejected outright — where `<svelte:element>` above merely warns.
            let Some(&[AttributeValue::ExpressionTag(et)]) = value else {
                return Err(self.error_msg_at(
                    "Invalid component definition — must be an `{expression}`",
                    attribute_start as usize,
                ));
            };
            // Keep the whole tag — see the `svelte:element` arm above.
            SpecialThisBinding::Component(et)
        };

        // Svelte's `splice`: the binding leaves the list, everything else keeps its place. The
        // spliced attribute's value stays behind in its store, a run no node names.
        let scratch = &mut self.own.runs.attribute_scratch;
        scratch.frame_mut(mark)[index..].rotate_left(1);
        let _spliced = scratch.pop(mark);

        Ok((self.flush_attributes(mark), this))
    }

    /// Parse an element's children under a given ancestor context (`in_svelte_head` /
    /// `in_shadowroot_template`), restoring the caller's context afterward — so the context is
    /// scoped to this subtree and siblings are unaffected (Svelte's stack push/pop). Delegates to
    /// [`Self::parse_children`] for the actual parse; the save/restore is the only added work. The
    /// restore also runs on the error path, though the parse aborts then anyway.
    fn parse_children_in_context(
        &mut self,
        in_svelte_head: bool,
        in_shadowroot_template: bool,
        tag_name: &str,
        opening_tag_end: usize,
        start: usize,
        implicit_close: ImplicitClose,
    ) -> Result<(Run<FragmentNode>, u32), Error> {
        let saved_head = self.in_svelte_head;
        let saved_shadow = self.in_shadowroot_template;
        self.in_svelte_head = in_svelte_head;
        self.in_shadowroot_template = in_shadowroot_template;
        let result = self.parse_children(tag_name, opening_tag_end, start, implicit_close);
        self.in_svelte_head = saved_head;
        self.in_shadowroot_template = saved_shadow;
        result
    }

    /// Parse children until this element's end is resolved, returning the run of the child
    /// nodes and the element's end byte offset. The child frame is flushed on every way
    /// out that returns `Ok`: an unflushed one would be absorbed by the parent's flush, its
    /// nodes becoming the parent's. The end is either past this
    /// element's own `</tag>` (consumed here via `parse_closing_tag`) or, under
    /// HTML5 implicit tag closing, the offset of the `<` that triggered the implicit
    /// close (an ancestor's `</other>` or an auto-closing sibling `<next>`, left
    /// unconsumed for the caller's caller to re-read — matching Svelte's
    /// `parent.end = start`). `implicit_close` says which of those implicit closes
    /// apply: only HTML `RegularElement`s participate (see [`ImplicitClose`]). Callers
    /// that establish an ancestor context (head / shadowroot-template) should go through
    /// [`Self::parse_children_in_context`].
    fn parse_children(
        &mut self,
        tag_name: &str,
        opening_tag_end: usize,
        start: usize,
        implicit_close: ImplicitClose,
    ) -> Result<(Run<FragmentNode>, u32), Error> {
        let mark = self.own.runs.node_scratch.mark();
        let mut last_end = opening_tag_end;

        loop {
            // Capture text/whitespace gaps between tokens
            self.capture_text_if_gap(last_end)?;

            if self.check(TokenKind::Comment) {
                let comment = self.parse_comment()?;
                last_end = comment.span.end_usize();
                self.push_node(FragmentNode::Comment(comment));
            } else if self.check(TokenKind::LeftBrace) {
                let tag = self.parse_brace_tag()?;
                last_end = tag.span().end_usize();
                self.push_node(tag);
            } else if self.check(TokenKind::LeftAngle) {
                // A `<…>` may end this element rather than nest inside it. Both
                // auto-close paths leave the triggering `<` unconsumed for the
                // caller's caller and end this element at its offset.
                // TODO: a diagnostics layer would record the implicit close at these
                // two points (Svelte's `element_implicitly_closed` warning).
                if self.is_next_token(TokenKind::Slash)? {
                    // A closing tag `</name>`. Our own close → consume it. An HTML
                    // element's mismatched close is an ancestor's → leave it, so it
                    // unwinds to the matching ancestor (or errors at the root if none
                    // matches). A non-HTML parent takes the strict mismatch error.
                    let end = if implicit_close != ImplicitClose::Never
                        && !self.is_closing_tag_for(tag_name)
                    {
                        self.current_start() as u32
                    } else {
                        self.parse_closing_tag(tag_name)?
                    };
                    return Ok((self.flush_nodes(mark), end));
                }
                // An opening tag `<next>` that the auto-close table says closes
                // this element — leave it for the parent to adopt as a sibling. Only an element
                // with a row in the table asks (most have none, so most children skip the peeked
                // name and the lookup), and skipping changes nothing: `is_next_token` above has
                // already filled the peek slot, so the read is side-effect-free and cannot fail.
                if implicit_close == ImplicitClose::AlsoAtNextTag
                    && self.next_open_tag_closes(tag_name)?
                {
                    let end = self.current_start() as u32;
                    return Ok((self.flush_nodes(mark), end));
                }
                // Parse child element (may be special or regular)
                let child = self.parse_element_or_special(ElementParent::Nested)?;
                last_end = self.push_parsed_element(child);
            } else if self.check(TokenKind::BlockOpen) {
                let block = self.parse_block()?;
                last_end = block.span().end_usize();
                self.push_node(block);
            } else if self.check(TokenKind::TagOpen) {
                let tag = self.parse_template_tag()?;
                last_end = tag.span().end_usize();
                self.push_node(tag);
            } else if self.check(TokenKind::Eof) {
                return Err(self.error_unclosed_element(tag_name, start));
            } else {
                return Err(self.error_expected_found(
                    "element, expression tag, comment, block, or closing tag",
                ));
            }
        }
    }

    /// Whether the opening tag at the current `<` implicitly closes the element `tag_name` —
    /// its name is one of the triggers in `tag_name`'s row of the auto-close table. Only
    /// asked for an element that has a row ([`ImplicitClose::AlsoAtNextTag`]), so the lookup
    /// here always finds one.
    ///
    /// The row is looked up again rather than carried in [`ImplicitClose`]: passing it in would
    /// hand this call a loop-invariant byte argument, whose widened copy the compiler keeps in a
    /// stack slot of its own in that recursive frame, where `tag_name` is already held. Outlined
    /// so the trigger `match` and the peeked name hold no stack slot there either.
    #[inline(never)]
    fn next_open_tag_closes(&mut self, tag_name: &str) -> Result<bool, Error> {
        let Some(next_name) = self.peek_open_tag_name()? else {
            return Ok(false);
        };
        Ok(crate::html::svelte_autoclosing_row(tag_name)
            .is_some_and(|row| row.is_closed_by(next_name)))
    }

    /// The "Unclosed element" error for `parse_children`, outlined so the `format!` of the
    /// tag name holds no stack slot in that recursive frame.
    #[cold]
    #[inline(never)]
    fn error_unclosed_element(&self, tag_name: &str, start: usize) -> Error {
        self.error_unclosed_at(&format!("element: <{tag_name}>"), start)
    }

    /// Whether the `</…>` closing tag at the current `<` names `tag_name`.
    ///
    /// The parser is positioned at the `<` of a closing tag (current token
    /// `LeftAngle`, next `Slash`); this reads the name straight from source
    /// without consuming tokens, so a non-matching (ancestor's) close can be left
    /// in place for the caller to re-read. The name must be exactly `tag_name`
    /// followed by a tag-name terminator (whitespace, `/`, `>`, or EOF), so `</li>`
    /// matches `li` but `</link>` does not.
    ///
    /// The terminators are [`is_tag_name_terminator`] — Svelte's
    /// `regex_whitespace_or_slash_or_closing_tag = /(\s|\/|>)/`, the same class the opening
    /// tag's name run ends at — so the whitespace arm is the full
    /// [`crate::whitespace::is_svelte_ws`] set, not just ASCII: `</div\u{a0}>` closes a `div`.
    fn is_closing_tag_for(&self, tag_name: &str) -> bool {
        let name_start = self.current_start() + 2; // past `</`
        if !self
            .source
            .get(name_start..)
            .is_some_and(|rest| rest.starts_with(tag_name))
        {
            return false;
        }
        // a terminator, or EOF
        match char_at(self.source, name_start + tag_name.len()) {
            None => true,
            Some((c, _)) => is_tag_name_terminator(c),
        }
    }

    /// The tag name of the opening tag at the current `<` (peeked, not consumed).
    ///
    /// Returns `None` when the token after `<` is not an identifier (e.g. `<!…`,
    /// `<>`), in which case there is no name to test against the auto-close table.
    /// The returned `&'a str` borrows the immutable source, so it survives the
    /// `&mut self` borrow (same pattern as `current_value`).
    ///
    /// Reads the whole name **run** ([`tag_name_end`]) rather than the peeked identifier
    /// token, so the name handed to the auto-close table is the one the element parser will
    /// grade. A token-only read is verdict-neutral here — a run that outran its token can
    /// only be an invalid name, which `parse_element_or_special` rejects on either branch —
    /// but the same shortcut *was* a live bug in `is_next_tag`, so this asks the same
    /// question the same way rather than resting on the downstream reject.
    fn peek_open_tag_name(&mut self) -> Result<Option<&'a str>, Error> {
        self.fill_peek()?;
        Ok(self.peek.as_ref().and_then(|p| {
            (p.kind == TokenKind::Identifier).then(|| {
                let name_start = p.start as usize;
                let name_end = tag_name_end(self.source, p.end as usize);
                &self.source[name_start..name_end]
            })
        }))
    }

    /// Consume a `</name>` closing tag (lexer positioned at `<`) and return the byte
    /// offset past `>`. Shared by the generic element path and the raw-text
    /// `<script>` / `<style>` parsers, so all three agree on tag-close tokenization
    /// (whitespace before `>` skipped by the lexer, mismatch → one error).
    ///
    /// Compares the identifier **token**, not the name run — sound here, unlike in
    /// `is_next_tag`, because the very next check is `expect(RightAngle)`: every character
    /// that would extend the run past its token is by definition not `\s`, `/` or `>`, so a
    /// longer run cannot reach the `>` and `</div%x>` is rejected either way.
    pub(super) fn parse_closing_tag(&mut self, expected_name: &str) -> Result<u32, Error> {
        self.expect(TokenKind::LeftAngle)?;
        self.expect(TokenKind::Slash)?;

        if !self.check(TokenKind::Identifier) {
            return Err(self.error_expected_found("tag name"));
        }

        let closing_tag_name = self.current_value();
        if closing_tag_name != expected_name {
            return Err(self.error_msg(&format!(
                "Mismatched tags: expected closing tag for '{expected_name}' but found '{closing_tag_name}'"
            )));
        }
        self.advance()?;

        let end = self.current_end();
        self.expect(TokenKind::RightAngle)?;

        Ok(end as u32)
    }

    /// Parse raw text content for nested `<style>` and `<script>` elements.
    /// These elements should not have their content parsed as Svelte template syntax.
    /// Returns the run of the single Text node holding the raw content, which may be empty.
    fn parse_raw_text_content(
        &mut self,
        tag_name: &str,
        content_start: usize,
        element_start: usize,
    ) -> Result<Run<FragmentNode>, Error> {
        // Nested raw-text uses an EXACT `</tag>` close (no `\s*` before `>`), matching
        // Svelte's generic element parser — unlike a top-level `<script>`/`<style>`, which
        // reads via the whitespace-tolerant `find_raw_text_close`. See that function.
        let content_end = find_exact_tag_close(self.source, content_start, tag_name.as_bytes())
            .ok_or_else(|| {
                self.error_msg_at(&format!("Unterminated <{tag_name}> element"), element_start)
            })?;

        // Reposition the lexer to the closing tag — the first token lexed since the opener's
        // `>`, the content between them being scanned and never lexed. We resume AT the `<`,
        // a `LeftAngle` in either mode; `parse_closing_tag` consumes the close and its `>`
        // returns the lexer to template mode. Contrast `parse_rcdata_content`, which resumes
        // PAST the close's `>`.
        self.advance_to_position(content_end)?;

        // Create a Text node (Svelte always emits one, even if empty)
        let span = Span {
            start: content_start as u32,
            end: content_end as u32,
        };
        let text = Text::new(span, TextDecoding::Raw, span, self.source);
        let mark = self.own.runs.node_scratch.mark();
        self.push_node(FragmentNode::Text(text));
        Ok(self.flush_nodes(mark))
    }

    /// Parse RCDATA content for `<textarea>` — Svelte's sole RCDATA element (verified
    /// against the oracle: `<title>` is *not* RCDATA in Svelte; its children parse as a
    /// normal fragment). RCDATA (HTML §13.2.5.2) is raw text with live `{expr}`
    /// interpolation but no nested elements: `<` is literal text, read up to a
    /// whitespace/attribute-tolerant `</textarea…>`. Ports Svelte's `read_sequence`
    /// (`1-parse/state/element.js`): scan the content bytes, flushing `Text` chunks and,
    /// at each `{`, parsing an `ExpressionTag`.
    ///
    /// Returns the run of the child nodes and the element end (byte offset past the close
    /// tag's `>`),
    /// and repositions the lexer there. Not routed through `parse_closing_tag` — the close
    /// tag may carry whitespace/attributes (`</textarea data-x >`) that its exact
    /// tokenization rejects.
    fn parse_rcdata_content(
        &mut self,
        content_start: usize,
        element_start: usize,
    ) -> Result<(Run<FragmentNode>, u32), Error> {
        // `&'a [u8]` borrowed from the immutable source, so it survives the `&mut self`
        // expression-tag parse below (its lifetime is the source's, not this borrow's).
        let bytes = self.source.as_bytes();
        let mark = self.own.runs.node_scratch.mark();
        let mut chunk_start = content_start;
        let mut i = content_start;

        let close_gt = loop {
            // A `</textarea…>` at `i` ends the RCDATA (checked first, like `read_sequence`'s
            // `done()`); flush the pending text and stop.
            if let Some((close_lt, close_gt)) = rcdata_close_at(self.source, i, b"textarea") {
                self.push_rcdata_text(chunk_start, close_lt);
                break close_gt;
            }
            match bytes.get(i) {
                // EOF before any close — Svelte's `unexpected_eof` (both parsers reject).
                None => {
                    return Err(self.error_unclosed_at("<textarea> element", element_start));
                }
                // `{expr}` — flush the text before it, parse the tag off the byte position
                // (no lexer), resume after the `}`. A `{` with no matching `}` errors in
                // `parse_expression_tag_at`, matching Svelte's reject. A `{#`/`{@` is not an
                // expression here at all: it is rejected first, like Svelte's `read_sequence`.
                Some(b'{') => {
                    self.push_rcdata_text(chunk_start, i);
                    let tag =
                        self.parse_sequence_expression_tag_at(i, SequenceLocation::InsideTextarea)?;
                    i = tag.span.end as usize;
                    chunk_start = i;
                    self.push_node(FragmentNode::ExpressionTag(tag));
                }
                // Any other byte (including `<`) is literal RCDATA text.
                Some(_) => i += 1,
            }
        };

        let end = close_gt + 1;
        // After `</textarea…>` the document is template again, and `advance_to_position`
        // keeps whatever mode it finds. The lexer's last token is the opener's `>`, which
        // left it in template mode; the mode is stated here rather than inherited, so a
        // bare-text sibling (`</textarea>x`) can never lex as a tag's Identifier.
        self.lexer.inside_tag = false;
        self.advance_to_position(end)?;
        Ok((self.flush_nodes(mark), end as u32))
    }

    /// Push a `Text` chunk covering `[start, end)`, skipping it when empty (Svelte's
    /// `flush`: an empty chunk emits no node). RCDATA text decodes with attribute-value
    /// rules — Svelte hardcodes `decode_character_references(raw, true)` in `read_sequence`.
    fn push_rcdata_text(&mut self, start: usize, end: usize) {
        if end > start {
            let span = Span {
                start: start as u32,
                end: end as u32,
            };
            let text = Text::new(span, TextDecoding::AttributeValue, span, self.source);
            self.push_node(FragmentNode::Text(text));
        }
    }
}

/// The refusal of a space between a self-closing tag's `/` and its `>` (`<div/ >`), at
/// the byte after the `/`. Cold and out of line so the error's construction stays off
/// `SvelteParser::read_opening_tag_end`'s path.
#[cold]
#[inline(never)]
fn slash_gap_error(slash_end: usize) -> Error {
    Error::invalid_syntax("Expected '>' right after '/'".to_string(), slash_end)
}

#[cfg(test)]
mod tests {
    use super::{
        RootOnlyMetaTag, is_doctype_name, is_namespaced_name, is_regex_valid_tag_name,
        is_reserved_namespace_miss, is_root_slot_meta_tag, is_valid_element_name,
        is_valid_tag_name, tag_name_end,
    };
    use crate::ast::is_component_name;

    /// The run ends at `(\s|\/|>)` or EOF and at **nothing else**, so whatever the lexer's
    /// narrower identifier scan stopped at is still part of the name — that is the whole
    /// point of reading the run rather than grading the token.
    ///
    /// Each case is `(name, tail)`: the expected end is `name.len()`, so a position is
    /// built from a prefix length rather than searched for.
    #[test]
    fn tag_name_run_ends_only_at_whitespace_slash_or_gt() {
        for (name, tail) in [
            // the three terminators, and EOF
            ("div", ">"),
            ("div", "/>"),
            ("div", " x"),
            ("div", ""),
            // the whitespace arm is JS `\s`, so it is Unicode-wide
            ("div", "\u{a0}>"),   // NO-BREAK SPACE
            ("div", "\u{feff}>"), // ZWNBSP — in JS `\s`, not in Rust's `White_Space`
            // U+0085 NEL is `White_Space` but NOT JS `\s`, so it stays in the name
            ("div\u{85}x", ">"),
            // a glued symbol or `{` is likewise ordinary name content
            ("div%x", ">"),
            ("div{x}", ">"),
            // `=`, `"` and `'` end an ATTRIBUTE name but not a tag name — the two
            // terminator classes are deliberately different predicates
            ("div=x", ">"),
            ("div\"x", ">"),
            ("div'x", ">"),
            // valid names the run must carry whole
            ("my-elem", ">"),
            ("my-caf\u{e9}", ">"),
            ("svelte:head", ">"),
            ("Foo.Bar", ">"),
            ("!DOCTYPE", " html>"),
        ] {
            let source = format!("{name}{tail}");
            assert_eq!(tag_name_end(&source, 0), name.len(), "{source:?}");
        }
    }

    /// [`is_component_name`] agrees with a direct spelling of Svelte's
    /// `regex_valid_component_name` at every arrangement of the characters it keys on — the
    /// refusing `:` and `-`, the dot, an ASCII and a non-ASCII uppercase initial, their
    /// lowercase twins, a digit (an identifier character that starts no name), `$` and `_`
    /// (ECMAScript identifier starts that are not `\p{ID_Start}`), and a character no class
    /// holds.
    #[test]
    fn component_name_matches_its_reference() {
        const PIECES: [&str; 11] = [
            ":",
            ".",
            "A",
            "a",
            "\u{394}",
            "\u{e9}",
            "-",
            "\u{1f600}",
            "1",
            "$",
            "_",
        ];
        // `[$\u200c\u200d\p{ID_Continue}]` over the pieces: every letter, the digit, `$`, `_`
        let part = |c: char| c.is_alphanumeric() || matches!(c, '$' | '_');
        let reference = |name: &str| {
            let Some(first) = name.chars().next() else {
                return false;
            };
            let rest = &name[first.len_utf8()..];
            let upper = first.is_uppercase() && rest.chars().all(|c| c == '.' || part(c));
            let segments: Vec<&str> = name.split('.').collect();
            let dotted = first.is_alphabetic()
                && segments.len() > 1
                && segments
                    .iter()
                    .all(|segment| !segment.is_empty() && segment.chars().all(part));
            upper || dotted
        };
        crate::test_support::for_every_arrangement(&PIECES, 5, |name| {
            assert_eq!(is_component_name(name), reference(name), "{name:?}");
        });
    }

    #[test]
    fn component_classification() {
        // Uppercase first char ⇒ component, dots anywhere after it.
        assert!(is_component_name("Comp"));
        assert!(is_component_name("ns.Comp"));
        assert!(is_component_name("deep.nested.Comp"));
        assert!(is_component_name("A."));
        assert!(is_component_name("A..b"));
        assert!(is_component_name("A$"));
        // A dotted tag is member access ⇒ component, regardless of segment casing, when no
        // segment is empty.
        assert!(is_component_name("Object.component"));
        assert!(is_component_name("object.property"));
        assert!(is_component_name("ns.lower"));
        assert!(is_component_name("a.1"));
        assert!(is_component_name("a.$"));
        assert!(!is_component_name("a."));
        assert!(!is_component_name(".a"));
        assert!(!is_component_name("a..b"));
        // A hyphen is in neither alternative: a custom element, whatever its case.
        assert!(!is_component_name("Foo-bar"));
        assert!(!is_component_name("a-b.c"));
        assert!(!is_component_name("A.b-c"));
        // No dot + lowercase first char ⇒ regular HTML element.
        assert!(!is_component_name("div"));
        // Empty name has no first char.
        assert!(!is_component_name(""));
        // Non-ASCII uppercase still counts (the printer must agree — see TagFacts).
        assert!(is_component_name("Über"));
        assert!(!is_component_name("élan"));
        // A `:`-namespaced tag is a RegularElement, never a component — even with an
        // uppercase prefix (Svelte's `regex_valid_component_name` rejects `:`).
        assert!(!is_component_name("foo:bar"));
        assert!(!is_component_name("Foo:bar"));
        assert!(!is_component_name("svelte:head"));
    }

    #[test]
    fn accepts_valid_element_and_component_names() {
        // Standard HTML/SVG elements and ASCII custom elements.
        for name in [
            "div",
            "h1",
            "a",
            "my-elem",
            "foreignObject",
            "annotation-xml",
        ] {
            assert!(is_valid_tag_name(name), "should accept <{name}>");
        }
        // Custom-element names with PCENChar after the hyphen (non-ASCII, `.`, `_`).
        for name in ["my-café", "x-\u{00B7}", "a-b.c", "a-b_c"] {
            assert!(is_valid_tag_name(name), "should accept <{name}>");
        }
        // Components: uppercase-initial (incl. non-ASCII \p{Lu}) and dotted member access.
        for name in ["Foo", "MyComp", "Δfoo", "ns.Comp", "deep.nested.Comp"] {
            assert!(is_valid_tag_name(name), "should accept <{name}>");
        }
        // Doctype and namespaced/meta tags.
        for name in [
            "!DOCTYPE",
            "!doctype",
            "svelte:head",
            "svelte:component",
            "foo:bar",
        ] {
            assert!(is_valid_tag_name(name), "should accept <{name}>");
        }
    }

    #[test]
    fn rejects_invalid_tag_names() {
        // Non-ASCII start that is not a component (lowercase / caseless / titlecase). A
        // titlecase letter (`ǅ`, category Lt) is not `\p{Lu}` nor `Uppercase`, so it is not a
        // component name — matching Svelte.
        for name in ["élan", "δfoo", "你好", "ǅfoo"] {
            assert!(!is_valid_tag_name(name), "should reject <{name}>");
        }
        // ASCII start but a non-ASCII letter mid-name without a hyphen (not PCENChar-eligible).
        assert!(!is_valid_tag_name("divä"));
        // Stray delimiters the lexer folds into the name run.
        assert!(!is_valid_tag_name("a|b"));
        // Namespaced local part too short / hyphen-terminated / non-ASCII.
        for name in ["foo:b", "foo:bar-", "foo:bär"] {
            assert!(!is_namespaced_name(name), "namespaced should reject {name}");
            assert!(
                !is_valid_element_name(name),
                "element name should reject {name}"
            );
        }
        // Doctype must be `!` + ASCII letters only.
        assert!(!is_valid_element_name("!-"));
        assert!(!is_valid_element_name("!doc7"));
    }

    /// `regex_namespaced_name` transcribed through `split_once(':')`, the reference the byte
    /// search in [`is_namespaced_name`] is graded against.
    fn namespaced_name_reference(name: &str) -> bool {
        let Some((prefix, local)) = name.split_once(':') else {
            return false;
        };
        let (prefix, local) = (prefix.as_bytes(), local.as_bytes());
        prefix.first().is_some_and(u8::is_ascii_alphabetic)
            && prefix[1..].iter().all(u8::is_ascii_alphanumeric)
            && local.len() >= 2
            && local[0].is_ascii_alphabetic()
            && local[local.len() - 1].is_ascii_alphanumeric()
            && local[1..local.len() - 1]
                .iter()
                .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
    }

    /// `REGEX_VALID_TAG_NAME` as one character loop — the predicate
    /// [`is_regex_valid_tag_name`]'s byte head and character tail split between them,
    /// spelled whole so the split is graded against something that never made it.
    fn regex_valid_tag_name_reference(name: &str) -> bool {
        let mut chars = name.chars();
        if !chars.next().is_some_and(|c| c.is_ascii_alphabetic()) {
            return false;
        }
        let mut after_hyphen = false;
        for c in chars {
            if after_hyphen {
                if !crate::html::is_svelte_tag_name_tail_char(c) {
                    return false;
                }
            } else if c.is_ascii_alphanumeric() {
                // still in the leading `[a-zA-Z0-9]*` run
            } else if c == '-' {
                after_hyphen = true;
            } else {
                return false;
            }
        }
        true
    }

    /// Every Unicode scalar at each position the local-name predicate can meet it: alone,
    /// behind the ASCII head, as the byte after the head, behind the hyphen, deeper in the
    /// tail, and followed by more name.
    #[test]
    fn element_local_name_matches_the_reference_for_every_scalar() {
        let mut checked = 0usize;
        for cp in 0..=0x10_ffff_u32 {
            let Some(c) = char::from_u32(cp) else {
                continue;
            };
            for name in [
                format!("{c}"),
                format!("{c}b"),
                format!("a{c}"),
                format!("a1{c}b"),
                format!("a{c}-b"),
                format!("a-{c}"),
                format!("a-b{c}c"),
                format!("a-{c}{c}"),
                format!("a--{c}"),
            ] {
                assert_eq!(
                    is_regex_valid_tag_name(&name),
                    regex_valid_tag_name_reference(&name),
                    "U+{cp:04X} in {name:?}"
                );
                checked += 1;
            }
        }
        assert!(checked > 9_000_000, "the scalar walk ran ({checked} cases)");
    }

    /// The element-name predicates agree with their reference spellings at every arrangement
    /// of the characters each arm keys on — the namespace colon (one, two, leading, trailing),
    /// the doctype `!`, the custom-element hyphen and its non-ASCII `PCENChar` tail (a BMP
    /// letter, a middle dot, an astral character), and characters no arm admits — so the
    /// union's order and the colon search are graded at every offset, not on the few names a
    /// corpus spells.
    #[test]
    fn element_name_predicates_match_their_references() {
        const PIECES: [&str; 12] = [
            "a",
            "Z",
            "0",
            "-",
            ":",
            "!",
            ".",
            "_",
            "\u{e9}",
            "\u{b7}",
            "\u{1f600}",
            "|",
        ];
        crate::test_support::for_every_arrangement(&PIECES, 5, |name| {
            let namespaced = namespaced_name_reference(name);
            assert_eq!(is_namespaced_name(name), namespaced, "{name:?}");
            assert_eq!(
                is_regex_valid_tag_name(name),
                regex_valid_tag_name_reference(name),
                "{name:?}"
            );
            assert_eq!(
                is_valid_element_name(name),
                is_doctype_name(name) || namespaced || is_regex_valid_tag_name(name),
                "{name:?}"
            );
        });
        for (name, valid) in [
            ("svelte:head", true),
            ("a:bc", true),
            ("a:b-c", true),
            ("a1:b2", true),
            ("a:b", false),
            ("a:b-", false),
            (":ab", false),
            ("1a:bc", false),
            ("a::bc", false),
            ("a:b:c", false),
            ("a:bc:", false),
            ("!DOCTYPE", true),
            ("!", false),
            ("my-caf\u{e9}", true),
            ("x-\u{1f600}", true),
            ("x\u{e9}", false),
        ] {
            assert_eq!(is_valid_element_name(name), valid, "{name:?}");
        }
    }

    /// The reserved namespace is exactly `svelte:`, matched case-sensitively, and holds
    /// exactly the ten meta tags — so this predicate splits names `is_valid_tag_name`
    /// accepts wholesale into the ones Svelte builds a node type for and the ones it
    /// rejects.
    #[test]
    fn reserved_namespace_admits_only_the_meta_tags() {
        // Every meta tag passes, `svelte:options` included — it has no
        // `SpecialElementTag` (it fills `Root`'s `Option` slot), so it is the arm most
        // likely to be dropped by a future edit.
        for name in [
            "svelte:head",
            "svelte:options",
            "svelte:window",
            "svelte:document",
            "svelte:body",
            "svelte:element",
            "svelte:component",
            "svelte:self",
            "svelte:fragment",
            "svelte:boundary",
        ] {
            assert!(is_valid_tag_name(name), "should accept <{name}>");
            assert!(
                !is_reserved_namespace_miss(name),
                "meta tag <{name}> should not be a miss"
            );
        }
        // A name in the namespace that is not one of them — including a near-miss on a
        // real tag, and a case difference (the namespace and the local part are both
        // matched exactly).
        for name in [
            "svelte:foo",
            "svelte:headx",
            "svelte:optionsx",
            "svelte:Head",
            "svelte:HEAD",
        ] {
            assert!(
                is_reserved_namespace_miss(name),
                "<{name}> should be a miss"
            );
        }
        // Only that exact prefix is reserved: a different namespace, an uppercase
        // spelling of it, and a plain name are all untouched by the rule.
        for name in [
            "sveltex:foo",
            "foo:bar",
            "SVELTE:head",
            "Svelte:head",
            "div",
            "svelte",
        ] {
            assert!(
                !is_reserved_namespace_miss(name),
                "<{name}> is outside the reserved namespace"
            );
        }
    }

    /// The root-slot predicate must select `svelte:options` and nothing else — every other
    /// meta tag has a `SpecialElementTag`, so it has a fragment-node form.
    #[test]
    fn root_slot_meta_tag_is_only_svelte_options() {
        assert!(is_root_slot_meta_tag("svelte:options"));
        // The four `root_only_meta_tags` siblings share the placement RULE but not the
        // representability problem.
        for name in [
            "svelte:head",
            "svelte:window",
            "svelte:body",
            "svelte:document",
        ] {
            assert!(
                !is_root_slot_meta_tag(name),
                "<{name}> has a node type, so it is not a root-slot tag"
            );
        }
        // The freely-nestable meta tags, and names outside the namespace.
        for name in [
            "svelte:element",
            "svelte:component",
            "svelte:self",
            "svelte:fragment",
            "svelte:boundary",
            "svelte:foo",
            "div",
            "title",
            "Comp",
        ] {
            assert!(
                !is_root_slot_meta_tag(name),
                "<{name}> is not a root-slot tag"
            );
        }
        // ⚠️ `slot` is the trap the `svelte:` gate exists for: it is admitted by
        // `is_meta_tag_name`, yet `from_tag_name` deliberately returns `None` inside a
        // `<template shadowrootmode>` — without the gate that context would reject it.
        assert!(!is_root_slot_meta_tag("slot"));
    }

    /// The root-only set is Svelte's five, spelled exactly — each with its own bit — and
    /// every root-slot tag is in it.
    #[test]
    fn root_only_meta_tags_are_svelte_s_five() {
        let names = [
            "svelte:head",
            "svelte:options",
            "svelte:window",
            "svelte:document",
            "svelte:body",
        ];
        let mut bits = 0u8;
        for name in names {
            let tag = RootOnlyMetaTag::from_tag_name(name)
                .unwrap_or_else(|| panic!("<{name}> is root-only"));
            assert_eq!(bits & tag.bit(), 0, "<{name}> shares a bit");
            bits |= tag.bit();
        }
        for name in [
            "svelte:element",
            "svelte:component",
            "svelte:self",
            "svelte:fragment",
            "svelte:boundary",
            "svelte:headx",
            "svelte:Head",
            "head",
            "window",
            "title",
            "slot",
            "div",
        ] {
            assert_eq!(RootOnlyMetaTag::from_tag_name(name), None, "<{name}>");
            assert!(!is_root_slot_meta_tag(name), "<{name}>");
        }
        assert!(RootOnlyMetaTag::from_tag_name("svelte:options").is_some());
    }

    /// A plain `<svelte:element this=…>` holds the attribute's own first `Text` chunk: its
    /// span is the source text inside the quotes, and its value decodes on demand
    /// (`Text::data`) in the attribute context.
    #[test]
    fn svelte_element_plain_this_holds_its_text() {
        use crate::ast::{FragmentNode, SpecialThis};

        for (source, raw, data) in [
            ("<svelte:element this=\"div\" />", Some("div"), Some("div")),
            ("<svelte:element this='div' />", Some("div"), Some("div")),
            ("<svelte:element this=div />", Some("div"), Some("div")),
            (
                "<svelte:element this=\"d&#105;v\" />",
                Some("d&#105;v"),
                Some("div"),
            ),
            (
                "<svelte:element this=\"a&amp;b\" />",
                Some("a&amp;b"),
                Some("a&b"),
            ),
            ("<svelte:element this=\"a{b}\" />", Some("a"), Some("a")),
            ("<svelte:element this=\"\" />", Some(""), Some("")),
            ("<svelte:element this={tag} />", None, None),
        ] {
            let parsed =
                crate::__private::parse(source).unwrap_or_else(|e| panic!("{source:?}: {e:?}"));
            let FragmentNode::SpecialElement(element) =
                &parsed.view().nodes(parsed.fragment.nodes)[0]
            else {
                panic!("{source:?}: not a special element");
            };
            let this = element.kind.tag().expect("`<svelte:element>` binds `this`");
            let (got_raw, got_data) = match this {
                SpecialThis::Plain(text) => {
                    assert_eq!(text.span.text(source), text.raw(source), "{source:?}");
                    (Some(text.raw(source)), Some(text.data(source).into_owned()))
                }
                SpecialThis::Braced(_) => (None, None),
            };
            assert_eq!(got_raw, raw, "{source:?}");
            assert_eq!(got_data.as_deref(), data, "{source:?}");
        }
    }
}
