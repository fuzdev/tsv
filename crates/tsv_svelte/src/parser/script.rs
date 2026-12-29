// Script tag parsing

use crate::ast::*;
use crate::lexer::TokenKind;
use tsv_lang::store::Run;
use tsv_lang::{Error, Span};
use tsv_ts::__private::IslandHost;

use super::find_raw_text_close;
use super::parser_impl::SvelteParser;

impl<'a> SvelteParser<'a> {
    /// Parse a script tag: `<script lang="ts">...</script>`
    pub(super) fn parse_script_tag(&mut self) -> Result<Script, Error> {
        let start = self.current_start();

        // Expect <
        self.expect(TokenKind::LeftAngle)?;

        // Expect identifier "script"
        if !self.check(TokenKind::Identifier) || self.current_value() != "script" {
            return Err(self.error_expected_found("'script'"));
        }
        self.advance()?;

        // Parse attributes (e.g., lang="ts")
        // Use literal parsing - script attributes don't have expression syntax
        let attributes = self.parse_attributes_literal()?;

        // Verify we're at > and save position for content start
        if !self.check(TokenKind::RightAngle) {
            return Err(self.error_expected_found("'>'"));
        }

        // Content starts right after the >
        // Don't advance() here because the Svelte lexer can't tokenize script content
        let content_start = self.current_end();

        // Ends at the first `</script\s*>`, as Svelte's
        // `read_until_regex(regex_closing_script_tag)` does, blind to JS context: a `</script>`
        // inside a JS string, template or comment ends the element.
        let content_end = find_raw_text_close(self.source, content_start, b"script")
            .ok_or_else(|| self.error_msg_at("Unterminated script tag", start))?;

        // Extract script content
        let content = &self.source[content_start..content_end];

        // Parse content with TypeScript parser (base offset); the embedded
        // program shares this document's TypeScript stores.
        let runs = &self.own.runs;
        let document = self.island_host();
        let host = IslandHost {
            dialect: section_script_dialect(
                document.dialect,
                runs.attributes.slice(attributes),
                |values| runs.attribute_values.slice(values),
                self.source,
            ),
            ..document
        };
        let program = self.with_island_stores(|_, stores| {
            tsv_ts::__private::parse_embedded(content, content_start, host, stores)
        })?;

        // Reposition the lexer to the closing `</script>` tag (resumes at `<`) and
        // consume it; `find_raw_text_close` already guaranteed it exists.
        self.advance_to_position(content_end)?;
        let end = self.parse_closing_tag("script")?;

        // Detect script context from attributes
        // Module scripts can be specified as:
        //   - <script module> (boolean attribute)
        //   - <script context="module"> (string attribute)
        let context = self.detect_script_context(attributes);

        Ok(Script {
            content: program,
            attributes,
            context,
            span: Span {
                start: start as u32,
                end,
            },
        })
    }

    /// Detect whether a script is a module script based on its attributes
    fn detect_script_context(&self, attributes: Run<AttributeNode>) -> ScriptContext {
        let (runs, source) = (&self.own.runs, self.source);
        for attr_node in runs.attributes.slice(attributes) {
            // Only process Attribute nodes (not AttachTag or directives)
            let attr = match attr_node {
                AttributeNode::Attribute(attr) => attr,
                AttributeNode::SpreadAttribute(_)
                | AttributeNode::AttachTag(_)
                | AttributeNode::OnDirective(_)
                | AttributeNode::BindDirective(_)
                | AttributeNode::ClassDirective(_)
                | AttributeNode::StyleDirective(_)
                | AttributeNode::UseDirective(_)
                | AttributeNode::TransitionDirective(_)
                | AttributeNode::AnimateDirective(_)
                | AttributeNode::LetDirective(_) => continue,
            };

            // Span-identity attribute name (no owned copy)
            let name = attr.name(source);

            // Check for boolean module attribute: <script module>
            if name == "module" && attr.value.is_none() {
                return ScriptContext::Module;
            }

            // Check for context="module": <script context="module">
            if name == "context"
                && let Some(value) = attr.value
                && let Some(AttributeValue::Text(text)) = runs.attribute_values.slice(value).first()
                && text.data(source) == "module"
            {
                return ScriptContext::Module;
            }
        }

        ScriptContext::Default
    }
}
