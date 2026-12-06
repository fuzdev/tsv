// Template tag parsing
//
// Handles: {@html}, {@const}, {@debug}, {@render} tags and {const}/{let} declaration tags

use crate::ast::*;
use crate::lexer::TokenKind;
use crate::whitespace::is_svelte_ws;
use tsv_lang::source_scan::TriviaProfile;
use tsv_lang::store::Run;
use tsv_lang::{Error, Span};
use tsv_ts::__private::{BareIsland, is_id_continue};
use tsv_ts::ast::ExprId;
use tsv_ts::ast::{AstView, Expression, ExpressionKind};

use super::parser_impl::SvelteParser;
use super::subslice_offset;

impl<'a> SvelteParser<'a> {
    /// Parse a template tag starting with {@
    ///
    /// Dispatches to specific tag parsers based on the keyword.
    pub(crate) fn parse_template_tag(&mut self) -> Result<FragmentNode, Error> {
        let start = self.current_start();

        // We're at {@, consume it
        if !self.check(TokenKind::TagOpen) {
            return Err(self.error_expected_found("'{@'"));
        }

        // After {@ we expect a tag keyword: html, const, debug, render
        let keyword = self.keyword_at(self.current_end());

        match keyword {
            "html" => self.parse_html_tag(start),
            "const" => self.parse_const_tag(start),
            "debug" => self.parse_debug_tag(start),
            "render" => self.parse_render_tag(start),
            _ => Err(self.error_unknown_at("template tag", &format!("{{@{keyword}}}"), start)),
        }
    }

    /// Parse a keyword-prefixed single-expression tag — `{@html expr}` /
    /// `{@render expr}`. Both require whitespace after the keyword
    /// (`strip_block_keyword`), parse the remaining content as one TS expression
    /// (which collects comments and enforces end-of-input), and span the whole
    /// `{@…}`. The caller wraps the `(expression, span)` in its node type, and hands its
    /// refusal of the expression in as `host_check` (`parse_ts_expression_checked`), with
    /// `shape` the bare path's answer to it.
    ///
    /// The expression is parsed to the `}` it stops at first
    /// (`SvelteParser::parse_keyword_head_to_brace`); a head that reading refuses, the
    /// host's refusal included, is scanned to its `}` and parsed as the bounded slice, with
    /// the refusal run inside that parse.
    fn parse_keyword_expression_tag(
        &mut self,
        start: usize,
        keyword: &str,
        shape: BareIsland,
        host_check: impl Fn(&Self, AstView<'_>, ExprId) -> Result<(), Error>,
    ) -> Result<(ExprId, Span), Error> {
        let tag_content_start = self.current_end();
        if let Some((expression, end)) = self.parse_keyword_head_to_brace(
            tag_content_start,
            &[keyword.as_bytes()],
            shape,
            |this, view, expression| host_check(this, view, expression).is_ok(),
        )? {
            let span = Span {
                start: start as u32,
                end: end as u32,
            };
            return Ok((expression, span));
        }
        let (tag_content, after_close) = self.scan_block_tag_content(tag_content_start)?;

        // Svelte requires whitespace after the keyword. Leading whitespace only — the
        // trailing run may be a line comment's own text (`SvelteParser::parse_ts_expression`).
        let expr_str = self
            .strip_block_keyword(tag_content, keyword, tag_content_start)?
            .trim_start_matches(is_svelte_ws);

        let expr_offset = tag_content_start + subslice_offset(tag_content, expr_str);
        let expression =
            self.parse_ts_expression_checked(expr_str, expr_offset, "'}'", host_check)?;

        // Span runs from `{@` (start) to just after the closing `}` (after_close).
        let span = Span {
            start: start as u32,
            end: after_close as u32,
        };
        Ok((expression, span))
    }

    /// Parse an html tag: {@html expression}
    fn parse_html_tag(&mut self, start: usize) -> Result<FragmentNode, Error> {
        let (expression, span) =
            self.parse_keyword_expression_tag(start, "html", BareIsland::Any, |_, _, _| Ok(()))?;
        Ok(FragmentNode::HtmlTag(HtmlTag { expression, span }))
    }

    /// Parse a const tag: {@const name = expression}
    fn parse_const_tag(&mut self, start: usize) -> Result<FragmentNode, Error> {
        let tag_content_start = self.current_end();
        let (tag_content, after_close) = self.scan_block_tag_content(tag_content_start)?;

        // Parse: "const name = expression" — Svelte requires whitespace after the keyword.
        let decl_str = self
            .strip_block_keyword(tag_content, "const", tag_content_start)?
            .trim_start_matches(is_svelte_ws);

        let decl_offset = tag_content_start + subslice_offset(tag_content, decl_str);
        // two wire levels: the `VariableDeclaration` and `VariableDeclarator` the wire puts
        // between the tag and its binding and init, beyond an island's own
        // (the depth limit's count, `SvelteParser::nested`)
        let (id, init) = self.nested(2, |p| p.parse_declarator(decl_str, decl_offset))?;

        Ok(FragmentNode::ConstTag(ConstTag {
            id,
            init,
            span: Span {
                start: start as u32,
                end: after_close as u32,
            },
        }))
    }

    /// When positioned at a `{` (`LeftBrace`), detect whether it opens a
    /// `{const …}` / `{let …}` declaration tag rather than an ordinary `{expr}`
    /// mustache. Leading whitespace after `{` is skipped to match Svelte's
    /// `allow_whitespace`. Only the exact keywords `const`/`let` match: the word must
    /// end where the identifier does, so `{const_length}`, `{let$}`, `{const1}`,
    /// `{constant}` and `{const\u0061}` fall through to an expression.
    ///
    /// Canonical gates on `/(?:let|const)\b/` and then parses a statement, falling back
    /// to an expression when it reads an `ExpressionStatement` — so its answer is
    /// acorn's: whether the identifier there IS the keyword. That is read with the
    /// lexer's identifier class (`is_id_continue`, plus `\`, which opens a `\u` escape
    /// continuing the name), never a narrower one: an alphabetic-run read would stop at
    /// `_`, `$`, a digit or `·` and over-reject each of those names.
    pub(crate) fn opens_declaration_tag(&self) -> bool {
        let after_brace = self.current_end();
        let rest = &self.source[after_brace..];
        let word = rest.trim_start_matches(is_svelte_ws);
        ["const", "let"].iter().any(|keyword| {
            word.strip_prefix(keyword).is_some_and(|after| {
                !after
                    .chars()
                    .next()
                    .is_some_and(|c| is_id_continue(c) || c == '\\')
            })
        })
    }

    /// At a `{` (`LeftBrace`), parse either a `{const}`/`{let}` declaration tag
    /// or an ordinary `{expr}` mustache, whichever the lookahead indicates.
    /// Shared by the root, element-children, and block-children fragment loops.
    pub(crate) fn parse_brace_tag(&mut self) -> Result<FragmentNode, Error> {
        if self.opens_declaration_tag() {
            self.parse_declaration_tag(self.current_start())
        } else {
            Ok(FragmentNode::ExpressionTag(self.parse_expression_tag()?))
        }
    }

    /// Parse a declaration tag: `{const …}` / `{let …}`. The body is a TS variable
    /// declaration — `tsv_ts` parses it natively (declarators, comments, brackets,
    /// strings), so this delegates and rejects only a comment trailing the
    /// declaration before `}`, which Svelte does not allow. `{@const}` keeps its
    /// own `parse_const_tag`.
    pub(crate) fn parse_declaration_tag(&mut self, start: usize) -> Result<FragmentNode, Error> {
        let tag_content_start = self.current_end();
        let (tag_content, after_close) = self.scan_block_tag_content(tag_content_start)?;

        // The tag's refusals run inside the statement's parse (`parse_ts_statement`): under
        // tsc's comparison `{const a = f<T,⏎U⏎><V>(x)}` ends at the second line break, its
        // second declarator `U` uninitialized and `><V>(x)` left over, which only the re-read
        // as acorn-typescript's call repairs.
        let close_brace = after_close - 1;
        let statement =
            self.parse_ts_statement(tag_content, tag_content_start, |this, view, stmt| {
                this.reject_declaration_tag_statement(view, stmt, tag_content_start, close_brace)
            })?;
        let tsv_ts::ast::StatementKind::VariableDeclaration(declaration) = statement.kind else {
            // Refused inside the parse; this arm only names the shape.
            return Err(self.error_not_a_declaration(tag_content_start));
        };

        Ok(FragmentNode::DeclarationTag(DeclarationTag {
            declaration,
            span: Span {
                start: start as u32,
                end: after_close as u32,
            },
        }))
    }

    /// The `{const}` / `{let}` tag's refusals of the statement its content parsed to —
    /// the parse's host check (`parse_ts_statement`), so a refusal of tsc's reading is
    /// re-read as acorn-typescript's. `close_brace` is the tag's `}`.
    fn reject_declaration_tag_statement(
        &self,
        view: AstView<'_>,
        statement: &tsv_ts::ast::Statement,
        tag_content_start: usize,
        close_brace: usize,
    ) -> Result<(), Error> {
        let tsv_ts::ast::StatementKind::VariableDeclaration(declaration) = &statement.kind else {
            return Err(self.error_not_a_declaration(tag_content_start));
        };

        // Svelte (like acorn) rejects a `const` declarator with no initializer;
        // tsv_ts's parser is more permissive, so enforce it here.
        if declaration.kind.as_str() == "const"
            && view
                .declarators(declaration.declarations)
                .iter()
                .any(|decl| decl.init.is_none())
        {
            return Err(self.error_msg_at(
                "`const` declarations require an initializer",
                tag_content_start,
            ));
        }

        // Svelte rejects a comment trailing the declaration before `}`
        // (`{const x = v /* c */}`); only whitespace and an optional `;` may follow.
        let decl_end = declaration.span.end as usize;
        // The declaration was parsed from the content the closing `}` bounds, so it
        // ends at or before the brace; assert it so a malformed span surfaces in
        // tests rather than as an opaque slice-index panic (no release-build cost).
        debug_assert!(
            decl_end <= close_brace,
            "declaration end must not pass the closing brace"
        );
        if !self.source[decl_end..close_brace]
            .trim_matches(|c: char| is_svelte_ws(c) || c == ';')
            .is_empty()
        {
            return Err(self.error_msg_at("unexpected content after declaration", decl_end));
        }
        Ok(())
    }

    /// The tag's refusal of a statement that is no variable declaration.
    fn error_not_a_declaration(&self, tag_content_start: usize) -> Error {
        self.error_msg_at("expected a `const` or `let` declaration", tag_content_start)
    }

    /// Read a `{@const}` declarator — `decl_str`, whose first byte is at source offset
    /// `decl_offset` — into its (id pattern, init expression), the way Svelte's `tag()` does:
    /// `read_pattern`, then `allow_whitespace` + `eat('=', true)`, then `read_expression` over
    /// the rest of the tag.
    ///
    /// The binding is [`Self::parse_block_pattern`]'s, the reader every `read_pattern`
    /// position shares, so its head gate and bounded extent hold here too: `(a)`, `(a): T`
    /// and `([a])` fail at the head (`expected_pattern`), and a binding that would continue
    /// as an expression (`a.b`, `a?.b`, `[a][0]`, `{ a }.b`, `[a] [b]`, `a, b`) stops at its
    /// own end, where the `=` is then missing. The declarator's `=` is therefore the first
    /// non-whitespace byte past the binding — never found by a scan, which cannot see TS
    /// type syntax (a function type's `=>`, a type argument list's `>`). A comment on either
    /// side of the binding is rejected by the same two reads, as canonical's `allow_whitespace`
    /// rejects it; one inside a destructure or inside the annotation is acorn's and stays.
    ///
    /// `{@const}`-only. The `{const}`/`{let}` declaration tags hand their whole content to
    /// `parse_ts_statement` instead: acorn takes a comment at either binding gap and Svelte's
    /// `read_pattern` does not, so the two tags genuinely disagree.
    fn parse_declarator(
        &mut self,
        decl_str: &'a str,
        decl_offset: usize,
    ) -> Result<(ExprId, ExprId), Error> {
        let (id, binding_end) = self.parse_block_pattern(decl_str, decl_offset)?;
        let after_binding = &decl_str[binding_end - decl_offset..];
        let at_eq = after_binding.trim_start_matches(is_svelte_ws);
        let eq_offset = binding_end + (after_binding.len() - at_eq.len());
        let Some(after_eq) = at_eq.strip_prefix('=') else {
            return Err(self.error_msg_at("Expected token =", eq_offset));
        };
        // The init ends at the tag's `}`, and its trailing run may be a line comment's own
        // text, so only the LEADING run is trimmed (`SvelteParser::parse_ts_expression`).
        let init_str = after_eq.trim_start_matches(is_svelte_ws);
        let init_offset = eq_offset + 1 + (after_eq.len() - init_str.len());
        // The refusal runs inside the init's parse: under tsc's comparison
        // `f<T, U><V>(x)` is the sequence `f < T, U > <V>(x)`, which only the re-read as
        // acorn-typescript's call repairs (`parse_ts_expression_checked`).
        let init =
            self.parse_ts_expression_checked(init_str, init_offset, "'}'", |this, view, init| {
                this.reject_multi_declarator(view.expr(init), init_str, init_offset)
            })?;
        Ok((id, init))
    }

    /// Reject a `{@const}` whose init is a **bare** sequence — the second declarator of
    /// `{@const a = 1, b = 2}`, which Svelte refuses (`const_tag_invalid_expression`)
    /// while allowing the parenthesized `{@const a = (1, 2)}`.
    ///
    /// The two halves of the question have two different oracles, and asking either one
    /// alone is a bug:
    ///
    /// - *Is there a bare top-level comma at all?* Only the **node** knows — a scan over
    ///   the head cannot, for the reason [`super::find_top_level_delim`] states: it reads
    ///   a type argument's `,` as a separator and rejects `{@const a: Map<A, B> = expr}` /
    ///   `{@const a = fn<A, B>(expr)}`.
    /// - *Did the author parenthesize it?* Only the **source** knows. Both parsers drop
    ///   the parens — tsv has no `ParenthesizedExpression` and Svelte runs
    ///   `remove_parens` — so `(1, 2)` and `1, 2` reach here as the same node. Svelte
    ///   reads the source for a `(` between the init's start and the node's own start;
    ///   the depth scan below answers it the other way round, since a comma the author
    ///   parenthesized is not at depth 0. The two agree on the boundary shapes —
    ///   `(1), 2` and `(1, 2), (3, 4)` reject, `((1), 2)` and `((1, 2), 3)` do not.
    ///
    /// Gating the scan on the node is what makes it sound: a `SequenceExpression`'s own
    /// separators are top-level commas by construction, so the untracked `<`/`>` interior
    /// can no longer produce a false positive.
    fn reject_multi_declarator(
        &self,
        init: &Expression,
        init_str: &str,
        init_offset: usize,
    ) -> Result<(), Error> {
        match bare_sequence_comma(init, init_str) {
            Some(comma) => Err(self.error_msg_at(
                "{@const ...} must consist of a single variable declaration",
                init_offset + comma,
            )),
            None => Ok(()),
        }
    }

    /// Parse a debug tag: {@debug} or {@debug x, y, z}
    ///
    /// Mirrors Svelte's `1-parse/state/tag.js`: the whole content after `debug`
    /// is parsed as one expression (`read_expression`), a top-level comma
    /// `SequenceExpression` is flattened into the identifier list, and every
    /// element must be a plain `Identifier` (`debug_tag_invalid_arguments`) —
    /// through any JSDoc cast, which Svelte's post-`remove_parens` check never
    /// sees (a cast element stays a cast in the stored list; a cast around the
    /// whole list stays ONE entry, its sequence flattened only on the wire).
    /// `{@debug}` — only whitespace before `}` — is "debug all" (an empty list).
    ///
    /// Unlike Prettier (which strips comments), we preserve TS comments in debug
    /// tags; parsing via `parse_ts_expression` collects them into `Root.comments`
    /// for lookup by span.
    fn parse_debug_tag(&mut self, start: usize) -> Result<FragmentNode, Error> {
        let tag_content_start = self.current_end();
        let (tag_content, after_close) = self.scan_block_tag_content(tag_content_start)?;

        // Content after the `debug` keyword. Svelte does not require whitespace
        // after `debug` — `{@debug}`, `{@debug(a,b)}` are both valid — so this
        // strips only the keyword (the tag dispatch guarantees the prefix).
        debug_assert!(
            tag_content.starts_with("debug"),
            "debug tag dispatch guarantees the `debug` keyword prefix"
        );
        let rest = &tag_content["debug".len()..];
        let rest_offset = tag_content_start + "debug".len();

        // The identifier list: a sequence's own element list, or a one-element list of the
        // whole expression, or none.
        let mut identifiers = Run::EMPTY;

        // `{@debug}` — only whitespace before `}` — means "debug all" (no
        // identifiers). Svelte's `regex_whitespace_with_closing_curly_brace`
        // (`/\s*}/y`); a comment is not whitespace, so `{@debug /* c */}` falls
        // through to the parse below, which rejects (there is no expression).
        //
        // Leading whitespace only — the trailing run may be a line comment's own text
        // (`SvelteParser::parse_ts_expression`) — and that is also the whitespace-only test, since
        // a region of nothing but whitespace trims to empty from the front alone.
        let expr_str = rest.trim_start_matches(is_svelte_ws);
        if !expr_str.is_empty() {
            let expr_offset = rest_offset + subslice_offset(rest, expr_str);

            // Parse the whole argument list as one expression (Svelte's
            // `read_expression`). `parse_ts_expression` enforces end-of-input,
            // so a trailing/leading/empty-slot comma (`{@debug a,}` /
            // `{@debug ,a}` / `{@debug a, , b}`) or a trailing token
            // (`{@debug a b}`) is a parse error, matching Svelte's
            // `eat('}', true)`. Comments are collected into `Root.comments`.
            let expr = self.parse_ts_expression(expr_str, expr_offset, "'}'")?;

            // Flatten a top-level comma sequence — `{@debug a, b}` and
            // `{@debug (a, b)}` both yield `[a, b]` (a comma inside `()` is not a
            // top-level separator, so the parenthesized form is one
            // `SequenceExpression`); a single expression is a one-element list.
            let view = self.ts_view();
            let sequence = match &view.expr(expr).kind {
                ExpressionKind::SequenceExpression(seq) => {
                    for &element in view.expr_list(seq.expressions) {
                        self.require_debug_identifier(view, element)?;
                    }
                    Some(seq.expressions)
                }
                _ => {
                    // A JSDoc cast around the whole comma list validates per
                    // element — Svelte's check runs after `remove_parens`, which
                    // sees only parens + a comment here, so the sequence it
                    // uncovers flattens exactly as the bare one above. The STORED
                    // entry keeps the wrapper as one element for the whole cast:
                    // the printer emits identifiers by source span, so flattening
                    // through the cast would drop its parens from the output
                    // (breaking idempotency and the cast's binding).
                    if let ExpressionKind::SequenceExpression(seq) =
                        &view.expr(expr).unwrap_comment_bound_pairs(view).kind
                    {
                        for &element in view.expr_list(seq.expressions) {
                            self.require_debug_identifier(view, element)?;
                        }
                    } else {
                        self.require_debug_identifier(view, expr)?;
                    }
                    None
                }
            };
            identifiers = match sequence {
                Some(elements) => elements,
                None => tsv_ts::__private::push_list(self.stores_mut(), &[expr]),
            };
        }

        Ok(FragmentNode::DebugTag(DebugTag {
            identifiers,
            span: Span {
                start: start as u32,
                end: after_close as u32,
            },
        }))
    }

    /// Every `{@debug}` argument must be a plain `Identifier`
    /// (`1-parse/state/tag.js`: `debug_tag_invalid_arguments`). tsv parses the
    /// argument list as a full TS expression, so reject the non-identifier forms
    /// (regex/member/call/binary/`this`/literal) here to match Svelte — and, for
    /// a regex literal, to avoid re-emitting a `/…*/` source span glued to `}` as
    /// unreparseable output. The check looks through JSDoc casts
    /// (`unwrap_comment_bound_pairs`): Svelte validates after `remove_parens`, to which a
    /// cast is nothing but parens + a comment, so `{@debug /** @type {A} */ (a)}`
    /// is an identifier to both parsers.
    fn require_debug_identifier(&self, view: AstView<'_>, expr: ExprId) -> Result<(), Error> {
        let expr = view.expr(expr);
        if matches!(
            expr.unwrap_comment_bound_pairs(view).kind,
            ExpressionKind::Identifier(_)
        ) {
            Ok(())
        } else {
            Err(self.error_msg_at(
                "{@debug ...} arguments must be identifiers, not arbitrary expressions",
                expr.span().start as usize,
            ))
        }
    }

    /// Parse a render tag: {@render fn()} or {@render fn?.()}
    ///
    /// Svelte requires the expression to be a `CallExpression`, or a
    /// `ChainExpression` whose inner `.expression` is a `CallExpression`
    /// (`1-parse/state/tag.js`: `render_tag_invalid_expression`). tsv has no
    /// distinct `ChainExpression` node — an optional chain folds into the call
    /// node it wraps (`Expression::has_optional_in_chain` drives the wire wrap),
    /// so `foo()` and `foo?.()` both surface here as a top-level `CallExpression`
    /// and Svelte's two-branch check collapses to one: the expression must be a
    /// `CallExpression`. A non-call form (`{@render foo}`, `{@render a?.b}`) is
    /// rejected, mirroring `require_debug_identifier`.
    ///
    /// The check looks through JSDoc casts (`unwrap_comment_bound_pairs`): Svelte
    /// validates after `remove_parens`, to which a cast is nothing but parens +
    /// a comment, so `{@render /** @type {A} */ (fn())}` is a call to both
    /// parsers. The stored expression keeps the wrapper — the printer reproduces
    /// the authored cast from it.
    fn parse_render_tag(&mut self, start: usize) -> Result<FragmentNode, Error> {
        // The refusal runs inside the expression's parse, so tsc's comparison reading of
        // `{@render f<T, U><V>(x)}` — a sequence — is re-read as acorn-typescript's call
        // (`parse_ts_expression_checked`).
        let (expression, span) = self.parse_keyword_expression_tag(
            start,
            "render",
            // The common head, a name path called with no arguments glued to the `}`
            // (`{@render children()}`, `{@render a.b?.()}`), is a call — the refusal
            // below passes it — and is pushed without a parse.
            BareIsland::Call,
            |this, view, expression| {
                let expression = view.expr(expression);
                if matches!(
                    expression.unwrap_comment_bound_pairs(view).kind,
                    ExpressionKind::CallExpression(_)
                ) {
                    Ok(())
                } else {
                    Err(this.error_msg_at(
                        "{@render ...} tags can only contain call expressions",
                        expression.span().start as usize,
                    ))
                }
            },
        )?;

        Ok(FragmentNode::RenderTag(RenderTag { expression, span }))
    }
}

/// Where `expr`, parsed from `source`, is a **bare** sequence — the offset in `source` of
/// its first unparenthesized top-level comma — or `None` when it is no sequence or the
/// author parenthesized it. The node says whether there is a sequence and the source
/// whether it was bare, for the reasons `SvelteParser::reject_multi_declarator` states;
/// the `{#each}` iterable's re-read asks it too (`SvelteParser::reparse_each_iterable`).
pub(super) fn bare_sequence_comma(expr: &Expression, source: &str) -> Option<usize> {
    if !matches!(expr.kind, ExpressionKind::SequenceExpression(_)) {
        return None;
    }
    super::find_top_level_delim(source.as_bytes(), 0, source.len(), b',', TriviaProfile::JS)
}
