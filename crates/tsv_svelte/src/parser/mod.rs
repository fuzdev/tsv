// Svelte parser - main entry point for parsing .svelte files

use crate::ast::*;
use crate::language::DocumentLanguage;
use crate::lexer::TokenKind;
use crate::parser::element::{ElementParent, RootOnlyMetaTag};
use crate::whitespace::{is_svelte_ws, skip_svelte_ws, svelte_ws_width_at};
use tsv_lang::source_scan::{OperandGrammar, TriviaProfile, skip_template_literal, skip_trivia};
use tsv_lang::store::{Run, flush_run};
use tsv_lang::{Error, Span};

// Module declarations
mod attribute;
mod block;
mod element;
mod expression_tag;
mod fragment;
mod options;
mod parser_impl;
mod script;
mod style;
mod tag;

// Re-export parser implementation
use parser_impl::SvelteParser;

// The crate's one `{…}` brace matcher, for the lexer's quoted-attribute arm.
pub(crate) use expression_tag::scan_to_matching_brace;

/// Parse a Svelte file and return a Root AST node.
///
/// The template's lists and strings are written to the own half of `stores`, the embedded TS
/// `<script>`/`{expr}` ASTs to its TypeScript half and the top-level `<style>`'s stylesheet to
/// its CSS half.
///
/// Every scratch stack of the own half is empty between parses, so the driver marks none of
/// them: it finds them empty and leaves them so, whether the parse succeeded — which flushed
/// every frame it opened — or failed, leaving open frames the exit clears, for whatever the
/// caller goes on to parse into the same stores. The TypeScript and CSS halves are left so
/// by their own drivers.
pub(crate) fn parse_svelte(
    source: &str,
    language: DocumentLanguage,
    stores: &mut SvelteStores,
) -> Result<Root, Error> {
    #[cfg(debug_assertions)]
    debug_assert!(
        stores.own.scratch_is_empty(),
        "a parse began over an open list frame"
    );
    let outcome =
        SvelteParser::new(source, language, stores).and_then(|mut parser| parser.parse_root());
    if outcome.is_err() {
        stores.own.clear_scratch();
    } else {
        #[cfg(debug_assertions)]
        debug_assert!(
            stores.own.scratch_is_empty(),
            "a parse left an open list frame"
        );
    }
    outcome
}

impl<'a> SvelteParser<'a> {
    /// Parse the root node of a Svelte file
    ///
    /// Script and style tags can appear in any order, before/after/between markup.
    /// This parser handles all orderings by parsing linearly and categorizing nodes.
    fn parse_root(&mut self) -> Result<Root, Error> {
        let mut instance = None;
        let mut module = None;
        let mut css = None;
        let mut options = None;
        let mark = self.own.runs.node_scratch.mark();
        // Start gap tracking where the lexer's cursor starts: past a leading byte-order mark
        let mut last_end = tsv_lang::leading_bom_len(self.source);

        // Parse the entire file linearly
        while !self.check(TokenKind::Eof) {
            // Check for svelte:options tag (must come first, before other special handling)
            if self.check(TokenKind::LeftAngle) && self.is_next_tag("svelte:options")? {
                // Capture any text before the options tag
                self.capture_text_if_gap(last_end)?;

                // The root-only rule, where Svelte raises it — on the tag name, ahead of
                // the attributes. It is what makes this the component's only one.
                self.admit_root_only_meta_tag(
                    RootOnlyMetaTag::Options,
                    "svelte:options",
                    self.current_start(),
                    ElementParent::Root,
                )?;

                // Parse svelte:options tag
                let svelte_options = self.parse_svelte_options()?;
                last_end = svelte_options.span.end_usize();
                debug_assert!(options.is_none(), "the root-only rule admits one");
                options = Some(svelte_options);
            // Check for script or style tags
            } else if self.check(TokenKind::LeftAngle) && self.is_next_tag("script")? {
                // Capture any text before the script tag
                self.capture_text_if_gap(last_end)?;

                // Parse script tag
                let script = self.parse_script_tag()?;
                last_end = script.span.end_usize();

                // Assign to instance or module based on script context
                // Valid script configurations:
                //   - 0 scripts
                //   - 1 instance script
                //   - 1 module script
                //   - 2 scripts: exactly 1 instance + 1 module (in any order)
                // Invalid: 2 instance scripts, 2 module scripts, 3+ scripts
                match script.context {
                    ScriptContext::Module => {
                        if module.is_some() {
                            return Err(
                                self.error_duplicate_at("module script", script.span.start_usize())
                            );
                        }
                        module = Some(script);
                    }
                    ScriptContext::Default => {
                        if instance.is_some() {
                            return Err(self
                                .error_duplicate_at("instance script", script.span.start_usize()));
                        }
                        instance = Some(script);
                    }
                }
            } else if self.check(TokenKind::LeftAngle) && self.is_next_tag("style")? {
                // Capture any text before the style tag
                self.capture_text_if_gap(last_end)?;

                // Parse style tag
                let style = self.parse_style_tag()?;
                last_end = style.span.end_usize();

                if css.is_some() {
                    return Err(self.error_duplicate_at("style tag", style.span.start_usize()));
                }
                css = Some(style);
            } else {
                // Regular markup: capture text and parse elements/expressions/comments

                // Capture any leading text
                self.capture_text_if_gap(last_end)?;

                if self.check(TokenKind::Comment) {
                    let comment = self.parse_comment()?;
                    last_end = comment.span.end_usize();
                    self.push_node(FragmentNode::Comment(comment));
                } else if self.check(TokenKind::LeftAngle) {
                    let element = self.parse_element_or_special(ElementParent::Root)?;
                    last_end = self.push_parsed_element(element);
                } else if self.check(TokenKind::LeftBrace) {
                    let tag = self.parse_brace_tag()?;
                    last_end = tag.span().end_usize();
                    self.push_node(tag);
                } else if self.check(TokenKind::BlockOpen) {
                    let block = self.parse_block()?;
                    last_end = block.span().end_usize();
                    self.push_node(block);
                } else if self.check(TokenKind::TagOpen) {
                    let tag = self.parse_template_tag()?;
                    last_end = tag.span().end_usize();
                    self.push_node(tag);
                } else {
                    return Err(self.error_msg(&format!(
                        "Unexpected token in markup: {}",
                        self.current_kind()
                    )));
                }
            }
        }

        // Capture any trailing text after the last element
        // Svelte's behavior: skip trailing whitespace entirely
        //
        // ⚠️ [`is_svelte_ws`] — the JS `\s` Svelte's own reader asks — NOT `str::trim_end`,
        // whose Unicode `White_Space` set disagrees in BOTH directions and so got both
        // witnesses wrong at once: it TRIMS U+0085 NEL, which is not `\s`, dropping the
        // trailing `Text` node canonical emits; and it KEEPS U+FEFF, which is, emitting a
        // node canonical does not (and printing the character where prettier deletes it).
        if self.current_start() > last_end {
            let trailing_text = &self.source[last_end..self.current_start()];
            let trimmed = trailing_text.trim_end_matches(is_svelte_ws);
            if !trimmed.is_empty() {
                // Only capture up to the end of non-whitespace content
                let end_pos = last_end + trimmed.len();
                let text = self.parse_text(last_end, end_pos)?;
                self.push_node(FragmentNode::Text(text));
            }
        }

        let fragment = Fragment {
            nodes: self.flush_nodes(mark),
        };

        // The document's comments, in source order: the scripts' runs and the template's frame,
        // each already ordered, merged into one run of the TypeScript half — or, when one
        // script alone holds any, that script's own run. CSS comments deliberately stay on the
        // `css` island — the wire emits them under the style node via `write_css_comments`,
        // matching where parseCss puts them — so they are never merged into `Root.comments`.
        let scripts = [
            instance
                .as_ref()
                .map_or(Run::EMPTY, |script| script.content.comments),
            module
                .as_ref()
                .map_or(Run::EMPTY, |script| script.content.comments),
        ];
        let comments = self.flush_root_comments(scripts);

        let snippet_wire_parameters = flush_run(
            &mut self.own.runs.wire_param_scratch,
            &mut self.own.runs.wire_params,
            self.snippet_wire_parameters,
        );

        Ok(Root {
            fragment,
            instance,
            module,
            css,
            options,
            comments,
            snippet_wire_parameters,
            holds_nested_raw_text: self.holds_nested_raw_text,
            nested_raw_text_nesting: self.nested_raw_text_nesting,
            dialect: self.language.dialect,
            spelling_decides_language: self.language.spelling_decides,
        })
    }

    /// Parse `<svelte:options ... />` tag
    ///
    /// svelte:options has no children, but it may be written with an explicit closing tag
    /// (`<svelte:options></svelte:options>`), whose `>` the span must reach.
    /// It configures component behavior via attributes like `runes`, `customElement`, etc.
    fn parse_svelte_options(&mut self) -> Result<SvelteOptions, Error> {
        let start = self.current_start();

        // Parse opening: <svelte:options
        self.expect(TokenKind::LeftAngle)?;
        // Read the name's end before consuming it — the attribute list's leading comment gap
        // starts here.
        let name_end = self.current_end() as u32;
        self.expect(TokenKind::Identifier)?; // "svelte:options"

        // Parse attributes
        let attributes = self.parse_attributes()?;

        // Terminate the opening tag through the shared seam, so this tag can't drift from
        // element parsing on what `/` and `>` mean. `after_gt` is both the span end for the
        // self-closing form and where the closing tag must begin for the other.
        let opening = self.finish_opening_tag()?;

        let end = if opening.self_closing {
            opening.after_gt as u32
        } else {
            // `<svelte:options>` holds no children — Svelte's `disallow_children`, run
            // over the RAW fragment before any whitespace cleaning, so a lone space and a
            // comment are content too (`svelte_meta_invalid_content`). tsv rejects rather
            // than defers because `SvelteOptions` carries no fragment at all: a child is
            // unrepresentable, so the alternatives are dropping it (content loss) or
            // letting it fall out to the ROOT fragment, which fabricates a node Svelte's
            // AST never contains. One position test covers every kind of content, since
            // the lexer skips whitespace but never moves a token backward.
            if self.current_start() != opening.after_gt {
                return Err(
                    self.error_msg_at("<svelte:options> cannot have children", opening.after_gt)
                );
            }
            self.parse_closing_tag("svelte:options")?
        };

        // The values Svelte's `read_options` rejects at parse — the wire writer reads only
        // values this admits.
        self.check_svelte_options(attributes)?;

        Ok(SvelteOptions {
            attributes,
            span: Span {
                start: start as u32,
                end,
            },
            name_end,
            open_tag_end: opening.gt,
        })
    }
}

/// Byte offset of `inner` within `outer`, derived from pointer identity.
///
/// `inner` MUST be a subslice of `outer` (the product of `trim`, `strip_prefix`, or
/// range slicing — all zero-copy). Searching by content (`str::find`) misattributes
/// the position whenever the text also occurs earlier in `outer` — `{@html html}`
/// resolved the expression to the `html` inside the keyword.
fn subslice_offset(outer: &str, inner: &str) -> usize {
    debug_assert!(
        (inner.as_ptr() as usize) >= (outer.as_ptr() as usize)
            && (inner.as_ptr() as usize) + inner.len() <= (outer.as_ptr() as usize) + outer.len(),
        "inner is not a subslice of outer"
    );
    (inner.as_ptr() as usize) - (outer.as_ptr() as usize)
}

/// Find the closing tag of a raw-text `<script>` / `<style>` at or after `from` — the
/// byte offset of the `<` in `</tag…>`, or `None` if none exists. `tag` is the bare
/// lowercase name (e.g. `b"script"`), matched as a full token: the byte after it must
/// be whitespace or `>`, so `</scripts>` never matches.
///
/// A raw byte scan — like Svelte's `read_until_regex(regex_closing_script_tag)` it matches the
/// first *textual* `</tag…>` regardless of string/comment context, so a literal
/// `"</script>"` in the body closes the block for both parsers (the shared, documented
/// raw-text limitation).
///
/// Two variants mirror Svelte's own two code paths — **do not collapse them:**
///
/// - `find_raw_text_close` tolerates whitespace before `>` (`/<\/tag\s*>/`), for the
///   **top-level** component `<script>` / `<style>` Svelte reads via `read_script` /
///   `read_style` — so `</script  >` and `</style\n>` parse.
/// - `find_exact_tag_close` requires an exact `</tag>`, for a **nested** `<script>` /
///   `<style>` in markup, which Svelte reads through its generic element parser: it
///   rejects `</script  >` there, and tsv matches that (verified parity). Migrating it
///   to the whitespace-tolerant scan would introduce a divergence.
fn find_raw_text_close(source: &str, from: usize, tag: &[u8]) -> Option<usize> {
    find_tag_close(source, from, tag, true)
}

/// Exact-`</tag>` sibling of `find_raw_text_close` (no whitespace before `>`); see there
/// for the whitespace-tolerant-vs-exact split and why both exist.
fn find_exact_tag_close(source: &str, from: usize, tag: &[u8]) -> Option<usize> {
    find_tag_close(source, from, tag, false)
}

/// If a whitespace/attribute-tolerant closing tag `</tag…>` starts **exactly** at byte
/// `i`, return `(lt, gt)` — the `<` offset (`== i`) and the closing `>` offset;
/// otherwise `None`.
///
/// Ports Svelte's RCDATA close `regex_closing_textarea_tag = /<\/textarea(\s[^>]*)?>/iy`
/// (`1-parse/state/element.js`): sticky at `i`, case-insensitive on the tag name, then
/// either `>` immediately or **one** whitespace followed by any run of non-`>` up to the
/// first `>`. The RCDATA reader calls it at every content byte (the sticky-at-each-index
/// model of Svelte's `read_sequence` `done()` predicate).
///
/// Distinct from the raw-text finders above on three counts, so it can't reuse them: it
/// tolerates attributes on the close (`</textarea data-x >`, not just `\s*>`), it matches
/// the tag name case-insensitively (`</TEXTAREA>`), and it reports the `>` offset (the
/// reader needs it for the element end).
fn rcdata_close_at(source: &str, i: usize, tag: &[u8]) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    if bytes.get(i) != Some(&b'<') || bytes.get(i + 1) != Some(&b'/') {
        return None;
    }
    let name_start = i + 2;
    let rest = bytes.get(name_start..)?;
    if rest.len() < tag.len() || !rest[..tag.len()].eq_ignore_ascii_case(tag) {
        return None;
    }
    // `</` + an ASCII tag name, so this is a char boundary — safe to decode from.
    let after_name = name_start + tag.len();
    match bytes.get(after_name) {
        // `</textarea>` — closes directly.
        Some(b'>') => Some((i, after_name)),
        // `</textarea\s[^>]*>` — the required whitespace (the full `\s`, so
        // `</textarea\u{3000}>` closes), then non-`>`* to the first `>`. Any other
        // trailing character (`</textareax`, `</textarea/`) is not a close, and falls
        // out as the `?` on the width lookup.
        Some(_) => {
            let mut j = after_name + svelte_ws_width_at(source, after_name)?;
            while let Some(&c) = bytes.get(j) {
                if c == b'>' {
                    return Some((i, j));
                }
                j += 1;
            }
            None
        }
        // Trailing EOF (`</textarea`) is not a close.
        None => None,
    }
}

/// Shared core of `find_raw_text_close` / `find_exact_tag_close`; `allow_ws_before_gt`
/// selects the whitespace-tolerant (`\s*>`) vs exact (`>`) close. Callers pick a named
/// wrapper so the boolean never reaches a call site.
fn find_tag_close(
    source: &str,
    from: usize,
    tag: &[u8],
    allow_ws_before_gt: bool,
) -> Option<usize> {
    let bytes = source.as_bytes();
    // Every caller anchors `from` just past a `>`, so it is a char boundary; the hop below
    // then only ever lands on `<`, which is ASCII, and the whitespace skip decodes only past
    // an ASCII `</tag`. The byte scan itself would not notice a mid-character `from`, so
    // the precondition is asserted rather than left to it.
    debug_assert!(source.is_char_boundary(from));
    let mut i = from;
    // Hop to each `<` rather than testing every byte ([`next_lt`]): the run between two
    // `<`s in a raw-text body is long (a real component's `<script>`/`<style>` body holds
    // few), and every byte between them cannot begin a close tag. `i` only ever sits on
    // `from` (a tag boundary) or on a `<`, both ASCII; an `i` at or past the end answers
    // `None`, this scan's own "no close tag" result.
    loop {
        i = next_lt(bytes, i);
        if i >= bytes.len() {
            return None;
        }
        if bytes.get(i + 1) == Some(&b'/')
            && bytes.get(i + 2..).is_some_and(|rest| rest.starts_with(tag))
        {
            // `</` + an ASCII tag name, so this is a char boundary — safe to decode from.
            let mut j = i + 2 + tag.len();
            if allow_ws_before_gt {
                // The full `\s` of `/<\/tag\s*>/`, so `</style\u{a0}>` closes.
                j = skip_svelte_ws(source, j);
            }
            if bytes.get(j) == Some(&b'>') {
                return Some(i);
            }
        }
        i += 1;
    }
}

/// The bytes [`next_lt`] tests a step: four 16-byte vectors. The width is part of the
/// lowering, not a tuning knob — at 32, wasm32 compares as vectors but reduces the "any `<`?"
/// lane by lane, where 16 and 64 reduce with one `v128.any_true`; 64 also halves the
/// native step count against 16.
const LT_CHUNK: usize = 64;

/// The first `<` at or after `from` in `bytes`, or `from.max(bytes.len())` when there is
/// none.
///
/// Each step folds [`LT_CHUNK`] byte compares into one "any `<`?" answer — plain code that
/// LLVM lowers to vector compares and a single reduction on x86-64 (SSE2) and on wasm32
/// (simd128, which the workspace enables); aarch64 is expected to lower it to NEON alike,
/// unverified — and only the chunk that holds a `<` is walked byte by byte. A body dense in `<`s pays that walk on most chunks, so the scan
/// is shaped for the raw-text bodies it reads, where they are sparse.
#[inline]
fn next_lt(bytes: &[u8], from: usize) -> usize {
    let mut i = from;
    while let Some(chunk) = bytes.get(i..).and_then(<[u8]>::first_chunk::<LT_CHUNK>) {
        let mut any = false;
        for &b in chunk {
            any |= b == b'<';
        }
        if any {
            break;
        }
        i += LT_CHUNK;
    }
    while i < bytes.len() && bytes[i] != b'<' {
        i += 1;
    }
    i
}

/// Find the first `target` byte in `bytes[start..end]` that sits at bracket depth 0
/// (outside `()`/`[]`/`{}`) and outside trivia (comments + strings per `profile`),
/// returning its byte offset or `None`.
///
/// The trivia-aware replacement for the hand-rolled top-level scans over Svelte
/// binding/declaration strings — a bare sequence's first `,` (the `{@const}` init's, the
/// `{#each}` iterable's), the `{@debug}` printer's identifier gap: a `target` glyph inside
/// a comment or string can't mis-anchor the scan. `target` must not itself be a bracket
/// or a trivia-introducing byte (`/`, `'`, `"`, `` ` ``).
///
/// ⚠️ **Depth is `()`/`[]`/`{}` only — `<`/`>` is deliberately UNTRACKED**, because the
/// glyphs are ambiguous: a relational `>` (`{ a = b > c }`) would decrement a depth it
/// never opened. So over a region that can hold **TS type syntax** a hit is not evidence
/// of a top-level anything — a type argument list's `,` (`Map<A, B>`) and a function
/// type's `=>` both land here at depth 0. Every such caller has to narrow the question
/// until the scan is sound on it, and each states its own narrowing:
/// `bare_sequence_comma` (`parser/tag.rs`) gates the scan on the parsed node. A boundary the
/// grammar defines — the `{@const}` declarator's `=`, a binding's annotation end — is the
/// parser's to find, never this scan's (`SvelteParser::parse_block_pattern`).
pub(crate) fn find_top_level_delim(
    bytes: &[u8],
    start: usize,
    end: usize,
    target: u8,
    profile: TriviaProfile,
) -> Option<usize> {
    let mut depth: i32 = 0;
    let mut i = start;
    while i < end {
        if let Some(past) = skip_trivia(bytes, i, end, profile) {
            i = past;
            continue;
        }
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b if b == target && depth == 0 => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Find the byte offset of the bracket matching the `open` byte at `bytes[open_pos]`,
/// scanning forward past nested `open`/`close` pairs and skipping trivia (comments +
/// strings per `profile`). Returns the matching `close` offset, or `None` if the
/// brackets never balance before `end`.
///
/// The trivia-aware core shared by the Svelte binding bracket matchers
/// (`{ }`/`[ ]` destructuring patterns, `< >` snippet generics, `( )` snippet
/// params) — a `close` inside a comment or string can't end the match early, and
/// the cursor's escape-correct string handling fixes the former `ends_with('\\')`
/// escape bug. Template literals (in a pattern default like `{ a = `…` }`) are
/// intercepted and skipped interpolation-aware via `skip_template_literal`, since
/// `skip_trivia`'s opaque `` ` ``-to-`` ` `` scan mis-pairs across a nested template. Those
/// interpolations are read by `grammar`, the document's (`SvelteParser::island_grammar`).
fn match_bracket(
    bytes: &[u8],
    open_pos: usize,
    end: usize,
    open: u8,
    close: u8,
    profile: TriviaProfile,
    grammar: &'static OperandGrammar,
) -> Option<usize> {
    debug_assert_eq!(
        bytes.get(open_pos),
        Some(&open),
        "match_bracket must start at the opening bracket"
    );
    let mut depth: u32 = 1;
    let mut i = open_pos + 1;
    while i < end {
        // Template literal — skip it whole, interpolation-aware. `skip_trivia`'s
        // opaque quote-to-quote handling mis-pairs backticks across a nested
        // template (`` `${`x`}` ``), so a pattern default like `{ a = `${`"`}` }`
        // would swallow past the closing bracket. Gated on `profile.strings` (the
        // JS binding-pattern callers), matching where `skip_trivia` treats `` ` ``
        // as a string. An interpolation is acorn's to parse, like every island.
        if profile.strings && bytes[i] == b'`' {
            i = skip_template_literal(bytes, i, end, *grammar);
            continue;
        }
        if let Some(past) = skip_trivia(bytes, i, end, profile) {
            i = past;
            continue;
        }
        let b = bytes[i];
        if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}
