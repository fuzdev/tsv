// SvelteParser struct and helper methods

use crate::ast::{self, FragmentNode, SvelteOwn, SvelteStores};
use crate::language::DocumentLanguage;
use crate::lexer::{Lexer, Token, TokenKind};
use crate::parser::element::{ParsedElement, tag_name_end};
use tsv_css::ast::CssStores;
use tsv_lang::source_scan::OperandGrammar;
use tsv_lang::store::{ListMark, Run, flush_run};
use tsv_lang::{Comment, DepthBudget, DepthLimit, Error, ErrorKind, Span};
#[cfg(debug_assertions)]
use tsv_ts::__private::Dialect;
use tsv_ts::__private::{IslandHost, PartialLevel, TopLevelAs, acorn_island_grammar};
use tsv_ts::__private::{is_id_continue, is_id_start};
use tsv_ts::ast::TSTypeAnnotation;
use tsv_ts::ast::{AstStores, AstView, ExprId, Expression, ExpressionKind};

/// Build an expression `Comment` from its already-shifted `span` / `content_span`.
/// `content` is the comment body, read only to compute the `multiline` flag (whether
/// it holds a line terminator). Centralizes the `Comment` shape built by the
/// live-lexer (`try_read_js_comment`) path.
fn expression_comment(
    span: Span,
    content_span: Span,
    is_block: bool,
    content: &str,
    from_template_reader: bool,
) -> Comment {
    let comment = Comment {
        content_span,
        is_block,
        multiline: Comment::content_is_multiline(is_block, content),
        span,
        from_template_reader,
        owned_by_node: false,
    };
    comment.debug_assert_span_len();
    comment
}

pub(super) struct SvelteParser<'a> {
    /// The document's TypeScript stores, one instance across the template and
    /// every embedded island. Empty only inside [`Self::with_island_stores`], the one reader:
    /// a host check runs during the embedded parse and borrows the whole parser, so the
    /// `&mut` the parse takes has to be out of the parser first.
    stores: Option<&'a mut AstStores>,
    /// The document's CSS stores, which the top-level `<style>`'s parse takes.
    pub(super) css: &'a mut CssStores,
    /// The document's own stores: the template's lists, built on their scratch stacks, and
    /// its text pool.
    pub(super) own: &'a mut SvelteOwn,
    pub(super) source: &'a str, // Full original source
    pub(super) lexer: Lexer<'a>,
    /// The current token, in document coordinates. The lexer writes it in place
    /// (`Lexer::next_token_into`); consuming a cached lookahead moves the whole token in.
    /// Read through [`current_kind`](Self::current_kind),
    /// [`current_start`](Self::current_start) and [`current_end`](Self::current_end), the
    /// last two widening its `u32` offsets to the `usize` every `source` index takes.
    current: Token,
    /// One-token lookahead, lexed in place like `current` (document coordinates);
    /// cleared whenever the lexer is re-seeked.
    pub(super) peek: Option<Token>,
    /// The frame the template's comments are pushed onto, on the own half's
    /// [`comment_scratch`](crate::ast::SvelteOwn::comment_scratch), open for the whole
    /// parse: every expression island's comments, copied out of the TypeScript half as the
    /// island is parsed, and the ones the template reader reads itself
    /// ([`Self::try_read_js_comment`]). The root merges the frame with the scripts' comment
    /// runs into `Root.comments` and closes it.
    expression_comments: ListMark<Comment>,
    /// The frame the wire-only parameter lists of the `{#snippet}` heads that hold a
    /// grouping pair are pushed onto, open for the whole parse: in read order — which is
    /// source order, since a head is read before its body. See
    /// [`ast::SnippetWireParameters`].
    pub(super) snippet_wire_parameters: ListMark<ast::SnippetWireParameters>,
    /// True while the nearest *element* ancestor is `<svelte:head>` — mirrors Svelte's
    /// `parent_is_head` (`1-parse/state/element.js`): set entering a head's children, reset by a
    /// nested RegularElement/Component, transparent through other special elements and blocks.
    /// Gates `<title>` → `TitleElement`. Saved/restored around each element's children.
    pub(super) in_svelte_head: bool,
    /// True while inside a `<template shadowrootmode>` — mirrors Svelte's
    /// `parent_is_shadowroot_template` (any ancestor RegularElement carrying a `shadowrootmode`
    /// attribute). Monotonic within a subtree (descendants inherit) but scoped to the template
    /// (restored for siblings). Suppresses `<slot>` → `SlotElement` (it stays a `RegularElement`).
    pub(super) in_shadowroot_template: bool,
    /// The root-only meta tags read so far, one bit each (`RootOnlyMetaTag::bit`) — Svelte's
    /// `parser.meta_tags`, which makes a second one in the component a parse error.
    pub(super) root_only_meta_tags_seen: u8,
    /// Set on reading a raw-text element nested in the markup — see
    /// [`ast::Root::holds_nested_raw_text`]. Never cleared: a speculative read that is
    /// later rewound can only leave it set for a document that holds none, which costs the
    /// printer the analysis the flag gates and changes no answer.
    pub(super) holds_nested_raw_text: bool,
    /// The deepest markup nesting a nested raw-text element was read at — the depth the
    /// printer's own parse of its body starts from ([`ast::Root::nested_raw_text_nesting`]).
    pub(super) nested_raw_text_nesting: u32,
    /// The language every island of the document is read in ([`crate::language`]), known before
    /// the first one is.
    pub(super) language: DocumentLanguage,
    /// The document's depth count against `tsv_lang`'s nesting limit ([`DepthBudget`]):
    /// the markup's own nesting, which every embedded TypeScript or CSS parse starts from
    /// ([`Self::island_nesting`]), so the budget is document-wide — markup and islands
    /// share it.
    depth: DepthBudget,
}

/// The wire levels between the innermost markup node the parser has counted and an
/// embedded island's root: a template expression sits under its tag (an `ExpressionTag`,
/// a block head) or under an attribute and the `ExpressionTag` in its value — two at
/// most, which every island is charged. A `<script>` sits under its `Script` and a
/// `<style>` under its `StyleSheet`, within the same two.
const ISLAND_LEVELS: u32 = 2;

/// A point in the parser's embedded-parse ledgers to rewind to — see
/// [`SvelteParser::embedded_parse_mark`].
#[derive(Debug, Clone, Copy)]
pub(super) struct EmbeddedParseMark {
    comments: ListMark<Comment>,
    snippet_wire_parameters: ListMark<ast::SnippetWireParameters>,
    #[cfg(feature = "_internal_ast_census")]
    ast_census_mark: u32,
}

/// Svelte's reserved-word list (`RESERVED_WORDS`, `svelte/src/utils.js`): the JS
/// keywords, the strict-mode future-reserved set, and `eval` / `arguments`.
///
/// `read_identifier` rejects every one (`e.unexpected_reserved_word`), at PARSE time and
/// regardless of mode — so this is a rule of Svelte's own template grammar, not a JS early
/// error, which is why it is enforced here rather than deferred the way tsv's TypeScript
/// parser defers "reserved word as identifier" (root `CLAUDE.md` §Strictness).
///
/// Canonical calls `read_identifier` from **six** positions and every one takes this rule:
/// a `{#snippet}` name and an `{#each}` index (`1-parse/state/tag.js`), the
/// plain-identifier binding of `{#each … as p}` / `{:then p}` / `{:catch p}` — `read_pattern`
/// opens with `parser.read_identifier()` (`1-parse/read/context.js`) — and a shorthand
/// attribute `{name}` (`1-parse/state/element.js`).
///
/// ⚠️ Only `read_pattern`'s **destructuring** branch (`{`/`[`) falls through to acorn, and
/// that is the sole position where the deferral is right. Reading the split the other way
/// round — "a `read_pattern` position goes to acorn" — is wrong for the binding shape
/// people actually write, and left four of the six positions unguarded.
/// [`SvelteParser::read_identifier`] is tsv's single reader for the six.
fn is_reserved_word(name: &str) -> bool {
    matches!(
        name,
        "arguments"
            | "await"
            | "break"
            | "case"
            | "catch"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "delete"
            | "do"
            | "else"
            | "enum"
            | "eval"
            | "export"
            | "extends"
            | "false"
            | "finally"
            | "for"
            | "function"
            | "if"
            | "implements"
            | "import"
            | "in"
            | "instanceof"
            | "interface"
            | "let"
            | "new"
            | "null"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "static"
            | "super"
            | "switch"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typeof"
            | "var"
            | "void"
            | "while"
            | "with"
            | "yield"
    )
}

/// The end of the `ID_Continue` run in `s` from the character boundary `from` — the Unicode
/// reading of [`SvelteParser::read_identifier`], off its ASCII path.
#[cold]
#[inline(never)]
fn id_continue_run_end(s: &str, from: usize) -> usize {
    s[from..]
        .find(|c: char| !is_id_continue(c))
        .map_or(s.len(), |end| from + end)
}

impl<'a> SvelteParser<'a> {
    pub(super) fn new(
        source: &'a str,
        language: DocumentLanguage,
        stores: &'a mut SvelteStores,
    ) -> Result<Self, Error> {
        let mut lexer = Lexer::new(source, language.dialect);
        let mut current = Token {
            kind: TokenKind::Eof,
            start: 0,
            end: 0,
        };
        lexer.next_token_into(&mut current)?;
        let SvelteStores { ts, css, own } = stores;
        let snippet_wire_parameters = own.runs.wire_param_scratch.mark();
        let expression_comments = own.comment_scratch.mark();
        Ok(Self {
            stores: Some(&mut **ts),
            css: &mut **css,
            own: &mut **own,
            source,
            lexer,
            current,
            peek: None,
            expression_comments,
            snippet_wire_parameters,
            in_svelte_head: false,
            in_shadowroot_template: false,
            root_only_meta_tags_seen: 0,
            holds_nested_raw_text: false,
            nested_raw_text_nesting: 0,
            language,
            depth: DepthBudget::at(0),
        })
    }

    /// Run `parse` with the document's stores in hand and the parser read-only: the seam
    /// every embedded parse goes through.
    ///
    /// The stores come back on every path out, so a host check's refusal and a failed parse
    /// leave the parser as they found it. `parse` holds `&Self`, which cannot reach this
    /// seam again, so the stores are taken only once at a time.
    #[expect(clippy::expect_used)]
    pub(super) fn with_island_stores<T>(
        &mut self,
        parse: impl FnOnce(&Self, &mut AstStores) -> T,
    ) -> T {
        let stores = self
            .stores
            .take()
            .expect("the island stores are out only while a `&Self` is held");
        let parsed = parse(self, stores);
        self.stores = Some(stores);
        parsed
    }

    /// Push an expression the parser built itself (a shorthand's synthesized identifier).
    #[inline]
    pub(super) fn push_ts_expr(&mut self, expr: Expression) -> ExprId {
        tsv_ts::__private::push(self.stores_mut(), expr)
    }

    /// The document's stores, for an operation outside an island parse.
    #[expect(clippy::expect_used)]
    #[inline]
    pub(super) fn stores_mut(&mut self) -> &mut AstStores {
        self.stores
            .as_deref_mut()
            .expect("the island stores are out only while a `&Self` is held")
    }

    /// The document's stores, read outside an island parse.
    #[expect(clippy::expect_used)]
    #[inline]
    pub(super) fn ts_stores(&self) -> &AstStores {
        self.stores
            .as_deref()
            .expect("the island stores are out only while a `&Self` is held")
    }

    /// Appends an island's comments to the template's comment frame, read through the
    /// document's stores.
    #[expect(clippy::expect_used)]
    #[inline]
    pub(super) fn merge_island_comments(&mut self, comments: Run<Comment>) {
        if comments.is_empty() {
            return;
        }
        let stores = self
            .stores
            .as_deref()
            .expect("the island stores are out only while a `&Self` is held");
        self.own
            .comment_scratch
            .extend_from_slice(stores.view().comments(comments));
    }

    /// Closes the template's comment frame into `Root.comments`: the frame merged with the
    /// two top-level scripts' comment runs (`[instance, module]`) into one run of the
    /// TypeScript half, ascending by start — or, when one script alone holds comments, that
    /// script's run itself, with no copy.
    ///
    /// Every input is already in source order — a script's comments are its lexer's, and the
    /// template's are pushed as the markup is read, an island's as it is parsed — so this is
    /// a merge, never a sort. A comment of the frame out of order would be a reader that
    /// parsed an island out of source order: a debug build asserts it, and a release build
    /// sorts the frame first rather than hand the printer's binary searches an unordered list.
    pub(super) fn flush_root_comments(&mut self, scripts: [Run<Comment>; 2]) -> Run<Comment> {
        let mark = self.expression_comments;
        let template = self.own.comment_scratch.frame_mut(mark);
        let ordered = template.is_sorted_by_key(|comment| comment.span.start);
        debug_assert!(
            ordered,
            "the template's comments were gathered out of source order"
        );
        if !ordered {
            sort_comments(template);
        }
        let Self { stores, own, .. } = self;
        #[expect(clippy::expect_used)]
        let stores = stores
            .as_deref_mut()
            .expect("the island stores are out only while a `&Self` is held");
        let comments = merge_root_comments(stores, scripts, own.comment_scratch.frame(mark));
        own.comment_scratch.truncate(mark);
        own.comment_scratch.close_empty(mark);
        comments
    }

    /// Pushes a comment the template reader read itself onto the template's comment frame.
    #[inline]
    fn push_template_comment(&mut self, comment: Comment) {
        self.own.comment_scratch.push(comment);
    }

    /// The view reading the document's stores outside an island parse.
    #[inline]
    pub(super) fn ts_view(&self) -> AstView<'_> {
        self.ts_stores().view()
    }

    /// Run `f` `units` wire levels deeper — the depth limit's count ([`DepthBudget`]),
    /// refused at the current token where it would pass `tsv_lang::NESTING_LIMIT`, and
    /// left on every path out.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn nested<T>(
        &mut self,
        units: u32,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if !self.depth.try_enter(units) {
            return Err(self.too_deep());
        }
        let result = f(self);
        self.depth.leave(units);
        result
    }

    /// The nesting an embedded island parse starts from: the markup's, plus the levels
    /// between the markup and the island's root ([`ISLAND_LEVELS`]).
    #[inline]
    pub(super) fn island_nesting(&self) -> u32 {
        self.depth.nesting() + ISLAND_LEVELS
    }

    /// What an embedded TypeScript parse takes from the document: the nesting it starts from
    /// ([`Self::island_nesting`]) and the language it reads its text in.
    #[inline]
    pub(super) fn island_host(&self) -> IslandHost {
        IslandHost {
            nesting: self.island_nesting(),
            dialect: self.language.dialect,
        }
    }

    /// The grammar the raw scans for an island's end read the document by
    /// (`tsv_ts::__private::acorn_island_grammar`), that of the document's language.
    #[inline]
    pub(super) fn island_grammar(&self) -> &'static OperandGrammar {
        acorn_island_grammar(self.language.dialect)
    }

    /// How many types the document's parses hold so far, for [`Self::scan_ends_at`].
    #[cfg(debug_assertions)]
    #[expect(clippy::expect_used)]
    pub(super) fn type_count(&self) -> usize {
        let stores = self.stores.as_deref();
        tsv_ts::__private::type_count(
            stores.expect("the island stores are out only while a `&Self` is held"),
        )
    }

    /// Whether the raw scan for the end of an island the parse read whole finds the same end,
    /// `close`.
    ///
    /// An island of a JavaScript document may agree by TypeScript's grammar instead where its
    /// parse took a type, `types_before` being how many there were ahead of it: it still takes
    /// some TypeScript (`{x as A<B> / 2}`), and a `>` closes a list there that JavaScript's
    /// scan reads as an operator.
    #[cfg(debug_assertions)]
    pub(super) fn scan_ends_at(
        &self,
        close: usize,
        types_before: usize,
        scan: impl Fn(&'static OperandGrammar) -> Option<usize>,
    ) -> bool {
        scan(self.island_grammar()) == Some(close)
            || (self.language.dialect == Dialect::Js
                && self.type_count() > types_before
                && scan(acorn_island_grammar(Dialect::Ts)) == Some(close))
    }

    /// The depth-limit error at the current token.
    #[cold]
    #[inline(never)]
    fn too_deep(&self) -> Error {
        Error::too_deep(DepthLimit::Nesting, self.current_start())
    }

    /// Push `node` onto the fragment frame in progress, opened by the caller with a mark on
    /// the node scratch stack. Built whole before the push, so a frame its build opened is
    /// flushed first.
    #[inline]
    pub(super) fn push_node(&mut self, node: FragmentNode) {
        self.own.runs.node_scratch.push(node);
    }

    /// Push a parsed element or special element onto the fragment frame in progress,
    /// returning the end of its span.
    #[inline]
    pub(super) fn push_parsed_element(&mut self, element: ParsedElement) -> usize {
        match element {
            ParsedElement::Element(elem) => {
                let end = elem.span.end_usize();
                self.push_node(FragmentNode::Element(elem));
                end
            }
            ParsedElement::SpecialElement(elem) => {
                let end = elem.span.end_usize();
                self.push_node(FragmentNode::SpecialElement(elem));
                end
            }
        }
    }

    /// Flush the fragment frame `mark` opened into its run.
    ///
    /// Out of line: it is called from the fragment builders on the element and block
    /// recursions, and an inlining of the flush would widen every one of those recursive
    /// frames.
    #[inline(never)]
    pub(super) fn flush_nodes(&mut self, mark: ListMark<FragmentNode>) -> Run<FragmentNode> {
        let runs = &mut self.own.runs;
        flush_run(&mut runs.node_scratch, &mut runs.nodes, mark)
    }

    pub(super) fn advance(&mut self) -> Result<(), Error> {
        match self.peek.take() {
            Some(token) => {
                self.current = token;
                Ok(())
            }
            // Lexed straight into the current slot (`&mut self.current` is disjoint from
            // `&mut self.lexer`), so no intermediate token is returned and re-scattered — and
            // the lex's result is returned as is, so an out-of-line caller (`expect`) reaches
            // the lexer by a tail jump.
            None => self.lexer.next_token_into(&mut self.current),
        }
    }

    /// Lex the next token into the lookahead slot unless it is cached there already, in
    /// place as [`advance`](Self::advance) lexes into the current one. A failed lex leaves
    /// the slot empty, as it found it.
    pub(super) fn fill_peek(&mut self) -> Result<(), Error> {
        if self.peek.is_none() {
            let slot = self.peek.insert(Token {
                kind: TokenKind::Eof,
                start: 0,
                end: 0,
            });
            if let Err(err) = self.lexer.next_token_into(slot) {
                self.peek = None;
                return Err(err);
            }
        }
        Ok(())
    }

    /// The current token's kind.
    #[inline]
    pub(super) fn current_kind(&self) -> TokenKind {
        self.current.kind
    }

    /// The current token's start, a document byte offset.
    #[inline]
    pub(super) fn current_start(&self) -> usize {
        self.current.start as usize
    }

    /// The current token's end, a document byte offset.
    #[inline]
    pub(super) fn current_end(&self) -> usize {
        self.current.end as usize
    }

    pub(super) fn current_pos(&self) -> (usize, usize) {
        (self.current_start(), self.current_end())
    }

    /// The current token's verbatim source text. Returns `&'a str` (borrowing the
    /// immutable source), not `&self` — so callers can hold it across `advance()`
    /// (and other `&mut self` calls) without a borrow-escape `.to_string()`.
    pub(super) fn current_value(&self) -> &'a str {
        // current_start/end are global, so use them directly
        &self.source[self.current_start()..self.current_end()]
    }

    pub(super) fn check(&self, kind: TokenKind) -> bool {
        self.current_kind() == kind
    }

    /// Out of line: with its miss cold ([`error_expected_kind`](Self::error_expected_kind)) it
    /// is a frame-free check-and-advance, small enough that the inliner would otherwise take it
    /// into its callers — the element parser among them, whose frame every level of element
    /// nesting pays, and which an inlined advance grows.
    #[inline(never)]
    pub(super) fn expect(&mut self, kind: TokenKind) -> Result<(), Error> {
        if !self.check(kind) {
            return Err(self.error_expected_kind(kind));
        }
        self.advance()
    }

    /// [`expect`](Self::expect)'s miss, and that of a check that does not advance: "Expected
    /// X, found Y" for a token kind.
    ///
    /// Cold and out of line, taking `kind` by value: formatted inline, the kind's `Display`
    /// borrows it from a stack slot and `format!`'s arguments want a frame, so every
    /// `expect` — a hit is all but every call — would save registers and spill `kind` for an
    /// error it never builds.
    #[cold]
    #[inline(never)]
    pub(super) fn error_expected_kind(&self, kind: TokenKind) -> Error {
        self.error_expected_found(&kind.to_string())
    }

    /// Check if the next tag matches the given name (e.g., "script", "style")
    /// Returns true if we're at `<tagname`, false otherwise
    /// Does not allocate - compares directly against source
    ///
    /// ⚠️ Compares the whole tag-name **run** ([`tag_name_end`]), not the peeked identifier
    /// token: the lexer's identifier scan is narrower than the run, so a token-only compare
    /// answers yes for `<script%x>` / `<style%x>` / `<svelte:options%x>` and routes a name
    /// Svelte rejects into the raw-text or options parser, which never grades it again.
    pub(super) fn is_next_tag(&mut self, tag_name: &str) -> Result<bool, Error> {
        if !self.check(TokenKind::LeftAngle) {
            return Ok(false);
        }

        self.fill_peek()?;
        if let Some(peek) = &self.peek
            && peek.kind == TokenKind::Identifier
        {
            // Compare directly without allocating.
            let name_start = peek.start as usize;
            let name_end = tag_name_end(self.source, peek.end as usize);
            return Ok(&self.source[name_start..name_end] == tag_name);
        }

        Ok(false)
    }

    /// Peek at the next token to check if it matches the given kind
    /// Does not consume current token or advance parser
    /// Returns true if next token matches kind, false otherwise
    pub(super) fn is_next_token(&mut self, kind: TokenKind) -> Result<bool, Error> {
        self.fill_peek()?;
        Ok(self.peek.as_ref().is_some_and(|p| p.kind == kind))
    }

    /// Parse a text node if there's a gap between the last position and current position.
    /// The Svelte lexer skips whitespace, so gaps represent text/whitespace content.
    /// The node is pushed onto the fragment frame in progress.
    pub(super) fn capture_text_if_gap(&mut self, last_end: usize) -> Result<(), Error> {
        if self.current_start() > last_end {
            let text = self.parse_text(last_end, self.current_start())?;
            self.push_node(FragmentNode::Text(text));
        }
        Ok(())
    }

    /// Advance the lexer to a specific position in the source, used after a manual byte
    /// scan (e.g. `{@attach}` / RCDATA / raw-text parsing).
    ///
    /// Preserves the current `inside_tag` state. ⚠️ After a scan that jumped the cursor
    /// forward, that state is a **stale** artifact of wherever the lexer's last token
    /// happened to land (the scan ignored it), so "preserve" gives the right mode only
    /// when `pos` resumes adjacent to that token, or when the mode genuinely carries (an
    /// `{expr}` tag, a JS comment, a mid-tag attribute resync). A caller resuming into a
    /// KNOWN mode past an unrelated token must set `self.lexer.inside_tag` explicitly
    /// first — see `parse_rcdata_content`, which states template mode after `</textarea>`.
    pub(super) fn advance_to_position(&mut self, pos: usize) -> Result<(), Error> {
        // Resume the lexer at the new position (its mode is kept); any lookahead was lexed
        // from the old one.
        self.lexer.seek(pos);
        self.peek = None;

        // Get the next token at the new position
        self.lexer.next_token_into(&mut self.current)?;

        Ok(())
    }

    /// Resync the lexer past a name run ending at `name_end`. Fast path (`name_end` == the
    /// current Identifier token's end) is a plain `advance()`; when the name was extended
    /// past the token, re-lex at `name_end`.
    ///
    /// Both name readers that mirror Svelte's `read_tag` need this — the tag name
    /// (`parser/element.rs`) and the attribute/directive name (`parser/attribute.rs`) — since
    /// each reads a raw run the lexer's narrower identifier scan can stop short of.
    pub(super) fn advance_past_name(&mut self, name_end: usize) -> Result<(), Error> {
        if name_end == self.current_end() {
            self.advance()
        } else {
            self.advance_to_position(name_end)
        }
    }

    /// Try to read a JS-style comment (`//` or `/* */`) at the current position.
    ///
    /// Called when the current token is `Slash`, to check whether the slash begins
    /// a comment rather than a self-closing `/>`. If a comment is found, it is pushed
    /// to the template's comment frame and the lexer is advanced past the comment.
    ///
    /// Returns `true` if a comment was consumed, `false` if it's a regular slash.
    pub(super) fn try_read_js_comment(&mut self) -> Result<bool, Error> {
        let pos = self.current_start();
        let bytes = self.source.as_bytes();

        if pos + 1 >= bytes.len() {
            return Ok(false);
        }

        match bytes[pos + 1] {
            b'/' => {
                // Line comment: // ... up to \n
                let content_start = pos + 2;
                let mut end = content_start;
                while end < bytes.len() && bytes[end] != b'\n' {
                    end += 1;
                }

                let content = &self.source[content_start..end];
                self.push_template_comment(expression_comment(
                    Span::new(pos as u32, end as u32),
                    Span::new(content_start as u32, end as u32),
                    false,
                    content,
                    true,
                ));

                self.advance_to_position(end)?;
                Ok(true)
            }
            b'*' => {
                // Block comment: /* ... */
                let content_start = pos + 2;
                let mut end = content_start;
                while end + 1 < bytes.len() {
                    if bytes[end] == b'*' && bytes[end + 1] == b'/' {
                        break;
                    }
                    end += 1;
                }

                if end + 1 >= bytes.len() {
                    return Err(self.error_unclosed_at("block comment", pos));
                }

                let content = &self.source[content_start..end];
                let comment_end = end + 2; // past */
                self.push_template_comment(expression_comment(
                    Span::new(pos as u32, comment_end as u32),
                    Span::new(content_start as u32, end as u32),
                    true,
                    content,
                    true,
                ));

                self.advance_to_position(comment_end)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    // Error Construction Helpers
    // Note: No #[inline] - error paths are cold paths, inlining would just bloat code size

    /// Create error with custom message at current position
    pub(super) fn error_msg(&self, message: &str) -> Error {
        Error::invalid_syntax(message.to_string(), self.current_start())
    }

    /// Create error with custom message at specified position
    pub(super) fn error_msg_at(&self, message: &str, position: usize) -> Error {
        Error::invalid_syntax(message.to_string(), position)
    }

    /// Create "Expected X" error at specified position
    pub(super) fn error_expected_at(what: &str, position: usize) -> Error {
        Error::invalid_syntax(format!("Expected {what}"), position)
    }

    /// Create "Expected X, found Y" error at current position
    pub(super) fn error_expected_found(&self, what: &str) -> Error {
        Error::invalid_syntax(
            // The field, not `current_kind()`: formatting borrows it in place, where the
            // accessor's copy would take a stack slot in every frame this inlines into.
            format!("Expected {what}, found {}", self.current.kind),
            self.current_start(),
        )
    }

    /// Create "Unclosed X" error at specified position
    pub(super) fn error_unclosed_at(&self, what: &str, position: usize) -> Error {
        Error::invalid_syntax(format!("Unclosed {what}"), position)
    }

    /// Create "Duplicate X found" error at current position
    fn error_duplicate(&self, what: &str) -> Error {
        self.error_duplicate_at(what, self.current_start())
    }

    /// Create "Duplicate X found" error at `position` — the repeated construct's start,
    /// for a repeat that is only known once the whole construct has been read.
    pub(super) fn error_duplicate_at(&self, what: &str, position: usize) -> Error {
        Error::invalid_syntax(format!("Duplicate {what} found"), position)
    }

    /// Create "Duplicate {:kw} clause found" error at current position — a block
    /// continuation REPEATING one the block already has.
    ///
    /// The `{:…}` braces are spelled here rather than by the caller so the continuation
    /// guards (`{:then}`, `{:catch}`, `{:else}`) share one wording, and so no call site
    /// carries a literal that reads as a format argument.
    pub(super) fn error_duplicate_clause(&self, keyword: &str) -> Error {
        self.error_duplicate(&format!("{{:{keyword}}} clause"))
    }

    /// Create "{:a} cannot follow {:b}" error at current position — the sibling of
    /// [`Self::error_duplicate_clause`] for a continuation that is **not** a repeat but
    /// still lands on a slot its predecessor filled.
    ///
    /// The distinction is the whole point: `{#if a}1{:else}2{:else if b}3{/if}` holds one
    /// `{:else}` and one `{:else if}`, so calling either a duplicate names a thing the
    /// author did not write. What is taken is the block's single alternate, and the
    /// clearest way to say so is to name the pair.
    pub(super) fn error_clause_after(&self, clause: &str, predecessor: &str) -> Error {
        Error::invalid_syntax(
            format!("{{:{clause}}} cannot follow {{:{predecessor}}}"),
            self.current_start(),
        )
    }

    /// Read a JS identifier off the front of `s`, exactly as Svelte's `read_identifier`
    /// does (`1-parse/index.js`): an `ID_Start` char, then an `ID_Continue` run, then
    /// a rejection if the result is a reserved word. `offset` is the absolute source
    /// offset of `s[0]`.
    ///
    /// `Ok(None)` means *no identifier starts here* — the caller decides whether that is
    /// an error (a `{#snippet}` name is mandatory, a shorthand attribute's is too) or
    /// simply the absence of an optional piece (an `{#each}` index, where a non-start
    /// leaves the comma unconsumed so the trailing check reports it). Only the reserved
    /// word is an error the reader itself can raise, because it is the one case where an
    /// identifier WAS read.
    ///
    /// ⚠️ The character class is `tsv_ts`'s `is_id_start` / `is_id_continue`, the
    /// ECMAScript one canonical reaches through acorn (`isIdentifierStart(code, true)` /
    /// `isIdentifierChar(code, true)`), never a local approximation. Rust's
    /// `char::is_alphabetic` / `is_alphanumeric` is NOT this class and misses in **both**
    /// directions: U+2118 is `ID_Start` but not alphabetic, and U+00B2 is alphanumeric but
    /// not `ID_Continue`. This function is their only reader in the crate, which is what
    /// keeps that answer in one place. Its ASCII path reads the two classes' ASCII members as
    /// bytes, exact by construction (a debug assert holds it to the Unicode reading), and hands
    /// the rest of the name to that reading at its first non-ASCII byte.
    ///
    /// The single reader for all six positions canonical reads this way, since an inline copy
    /// drifts: one that runs `is_id_continue` from the FIRST character joins a leading digit
    /// to the name, one that leaves out the reserved question accepts a reserved word, and
    /// one that spells the class as `is_alphanumeric() || '_' || '$'` diverges in both of
    /// the directions above (`{℘}` rejected though canonical accepts it, `{a²}` accepted
    /// though canonical stops the identifier at the `²` and then fails to eat `}`).
    pub(super) fn read_identifier(
        &self,
        s: &'a str,
        offset: usize,
    ) -> Result<Option<&'a str>, Error> {
        // The ASCII members of both classes are `[A-Za-z_$]` and `[A-Za-z0-9_$]`, read as bytes;
        // the Unicode reading takes over from the first non-ASCII byte.
        let is_ascii_continue = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$';
        let bytes = s.as_bytes();
        let end = match bytes.first() {
            Some(&b) if b.is_ascii_alphabetic() || b == b'_' || b == b'$' => {
                let mut end = 1;
                while bytes.get(end).is_some_and(|&b| is_ascii_continue(b)) {
                    end += 1;
                }
                if bytes.get(end).is_some_and(|b| !b.is_ascii()) {
                    id_continue_run_end(s, end)
                } else {
                    end
                }
            }
            Some(b) if b.is_ascii() => return Ok(None),
            None => return Ok(None),
            Some(_) => {
                let Some(first) = s.chars().next().filter(|c| is_id_start(*c)) else {
                    return Ok(None);
                };
                debug_assert!(is_id_continue(first), "ID_Start is a subset of ID_Continue");
                id_continue_run_end(s, first.len_utf8())
            }
        };
        debug_assert_eq!(
            end,
            s.find(|c: char| !is_id_continue(c)).unwrap_or(s.len()),
            "the byte reading of the identifier at {offset} ends where the Unicode one does"
        );
        let name = &s[..end];
        if is_reserved_word(name) {
            return Err(self.error_msg_at(&format!("Unexpected reserved word '{name}'"), offset));
        }
        Ok(Some(name))
    }

    /// Create "Unknown X: Y" error at specified position
    pub(super) fn error_unknown_at(&self, kind: &str, value: &str, position: usize) -> Error {
        Error::invalid_syntax(format!("Unknown {kind}: {value}"), position)
    }

    // TypeScript Expression Parsing Helpers
    // These helpers wrap tsv_ts parsing functions and automatically collect comments.

    /// Parse a TypeScript expression and collect any comments.
    ///
    /// Comments are added to the template's comment frame for later inclusion in
    /// `Root.comments`.
    ///
    /// ⚠️ **`source` must keep its trailing whitespace.** A head reader may trim the LEADING
    /// run — Svelte reaches every one of these reads through `allow_whitespace()`, so acorn
    /// starts at the first non-whitespace byte either way — but the trailing run is not the
    /// head's to remove: a line comment runs to the line terminator, so in
    /// `{@html expr // c ⏎}` the space before the newline is the COMMENT's own text. Trimming
    /// the end hands this a slice one byte short, and the comment comes back clipped
    /// (`value: " c"`, `end` one back) along with every node that ends at it — `{@const}`'s
    /// `VariableDeclarator`, say. Canonical never shortens one: Svelte hands acorn the rest of
    /// the document and reads back how far it got. `subslice_offset` is start-keyed, so
    /// keeping the run costs a caller no offset arithmetic; a caller that also asks "is this
    /// head EMPTY?" asks a both-ends-trimmed value for that one question alone.
    ///
    /// The extents of the whole family are pinned by
    /// `tests/fixtures/svelte/syntax/comments/head_final_line_comment_extent`.
    ///
    /// `end` names the delimiter the slice ends at — `'}'` for a tag or block head (the
    /// `{#each}` iterable included, whose slice stops at the binding's `as`: a token left
    /// there is reported as Svelte reports it, wanting the head's `}`), `')'` for an
    /// `{#each}` key — which is what a token left after the expression is reported as wanting
    /// (`{a b}` → `Expected '}'`): the island's own parser sees only its end of input there,
    /// while the document goes on past it. A slice bounded by a construct rather than a
    /// delimiter names the construct (`end of snippet name`).
    pub(super) fn parse_ts_expression(
        &mut self,
        source: &str,
        base_offset: usize,
        end: &str,
    ) -> Result<ExprId, Error> {
        // The common island, one plain name or a `.`-path of them, is pushed without a parse.
        // Only the unchecked entry takes it: a host check judges the parsed expression, which
        // this skips.
        let host = self.island_host();
        if let Some(expr) = tsv_ts::__private::parse_bare_name_expression(
            source,
            base_offset,
            host,
            self.stores_mut(),
        ) {
            return Ok(expr);
        }
        self.parse_ts_expression_checked(source, base_offset, end, |_, _, _| Ok(()))
    }

    /// [`Self::parse_ts_expression`] for a head whose grammar refuses some expressions
    /// (`{@render}` takes only a call, `{@const}` no bare second declarator).
    ///
    /// ⚠️ **A refusal of the parsed island goes in `host_check`, never after the call.**
    /// The island's parse reads a type-argument list followed by a token tsc's
    /// `canFollowTypeArgumentsInExpression` refuses as tsc's comparison, and re-reads the
    /// text as acorn-typescript does — as Svelte reads it — when that reading fails; a
    /// host refusal run inside the parse is such a failure, while one run after it leaves
    /// the comparison standing and rejects a head Svelte compiles
    /// (`{@render f<T, U><V>(x)}`, which tsc's reading makes a sequence).
    pub(super) fn parse_ts_expression_checked(
        &mut self,
        source: &str,
        base_offset: usize,
        end: &str,
        host_check: impl Fn(&Self, AstView<'_>, ExprId) -> Result<(), Error>,
    ) -> Result<ExprId, Error> {
        let (expr, comments) = self.with_island_stores(|this, stores| {
            tsv_ts::__private::parse_expression(
                source,
                base_offset,
                this.island_host(),
                stores,
                end,
                |view, expr| host_check(this, view, expr),
            )
        })?;
        self.merge_island_comments(comments);
        Ok(expr)
    }

    /// Parse a partial TypeScript expression — one assignment expression stopping at the
    /// first top-level comma, or a whole expression reading it as the comma operator
    /// (`level`, [`PartialLevel`]).
    ///
    /// `top_level_as` is the block head's answer to "is a top-level `as` mine or
    /// TypeScript's" (`tsv_ts::__private::TopLevelAs`). There is no default to fall back on —
    /// `{#each}` and `{#await}` answer it oppositely, and each answer carries an
    /// obligation the other does not. Neither head is ever asked about `satisfies`: no
    /// Svelte separator is spelled that way, so it stays TypeScript's in both.
    ///
    /// Comments are collected, and the slice's trailing whitespace is the caller's to keep —
    /// see [`Self::parse_ts_expression`], whose warning holds for every region handed to a
    /// sub-parse, this one and [`Self::parse_ts_pattern`] included.
    ///
    /// `host_check` is the head's refusal of where the parse stopped — the `as` / `then` /
    /// `, index` it must continue with — given the expression and that stop, and it runs
    /// inside the island's parse for the reason [`Self::parse_ts_expression_checked`]
    /// states: under tsc's comparison `{#each f<T, U><V>(x) as item}` stops at the `,`.
    fn parse_ts_expression_partial(
        &mut self,
        source: &str,
        base_offset: usize,
        top_level_as: TopLevelAs,
        level: PartialLevel,
        host_check: impl Fn(&Self, AstView<'_>, ExprId, usize) -> Result<(), Error>,
    ) -> Result<(ExprId, usize), Error> {
        let (expr, end_pos, comments) = self.with_island_stores(|this, stores| {
            tsv_ts::__private::parse_expression_partial(
                source,
                base_offset,
                this.island_host(),
                stores,
                top_level_as,
                level,
                |view, expr, end_pos| host_check(this, view, expr, end_pos),
            )
        })?;
        self.merge_island_comments(comments);
        Ok((expr, end_pos))
    }

    /// Parse a block head's expression — `{#await}`'s promise, `{#each}`'s iterable — as
    /// one assignment expression ([`Self::parse_ts_expression_partial`]), and only where
    /// that fails, as a bare sequence (`{#await a, b then v}`, `{#each a, b as item}`).
    ///
    /// Canonical reads both heads as a whole `Expression`, so a top-level `,` is the comma
    /// operator wherever the head goes on as its grammar requires after the sequence —
    /// `sequence_check`, given where the sequence parse stopped. The assignment read comes
    /// first because it is the one every other head takes: `{#each items, i (key)}` keeps
    /// its `,` as the index separator, and a head only tsc's comparison stops at a `,`
    /// (`{#await f<T, U><V>(x) then v}`) is still re-read as acorn-typescript reads the list
    /// rather than taken as a sequence of comparisons. The fallback runs on that read's
    /// failure alone, behind a rewind to `mark` — taken by the caller before the head, so a
    /// caller that re-reads the head later shares it — and takes nothing but a
    /// `SequenceExpression`: a head it cannot read keeps the assignment read's error.
    ///
    /// Returns the expression, where the parse stopped, and — for a head read as a bare
    /// sequence — the assignment read's error. A caller that goes on to refuse the
    /// sequence head reports that error instead of its own: the head was never readable
    /// as one assignment expression, and that read's error is the one a head with no
    /// sequence reading reports (`{#each a, b as A[] as item}` takes `Expected '}'` at its
    /// first `as`, as it does with no fallback, and as Svelte reports it in a `ts`
    /// document).
    pub(super) fn parse_head_expression_partial(
        &mut self,
        source: &str,
        base_offset: usize,
        top_level_as: TopLevelAs,
        mark: EmbeddedParseMark,
        host_check: impl Fn(&Self, AstView<'_>, ExprId, usize) -> Result<(), Error>,
        sequence_check: impl Fn(&Self, AstView<'_>, ExprId, usize) -> bool,
    ) -> Result<(ExprId, usize, Option<Error>), Error> {
        let error = match self.parse_ts_expression_partial(
            source,
            base_offset,
            top_level_as,
            PartialLevel::Assignment,
            host_check,
        ) {
            Ok((expr, end_pos)) => return Ok((expr, end_pos, None)),
            Err(error) if error.kind() == ErrorKind::TooDeep => return Err(error),
            Err(error) => error,
        };
        match self.fallback_sequence_head(source, base_offset, top_level_as, mark, sequence_check) {
            Some((expr, end_pos)) => Ok((expr, end_pos, Some(error))),
            None => Err(error),
        }
    }

    /// The bare-sequence arm of [`Self::parse_head_expression_partial`], out of line: a
    /// head that fails its assignment read is rare, and a bare sequence rarer still.
    #[cold]
    #[inline(never)]
    fn fallback_sequence_head(
        &mut self,
        source: &str,
        base_offset: usize,
        top_level_as: TopLevelAs,
        mark: EmbeddedParseMark,
        sequence_check: impl Fn(&Self, AstView<'_>, ExprId, usize) -> bool,
    ) -> Option<(ExprId, usize)> {
        self.rewind_embedded_parses(mark);
        self.parse_ts_expression_partial(
            source,
            base_offset,
            top_level_as,
            PartialLevel::Sequence,
            |this, view, expr, end_pos| {
                if matches!(view.expr(expr).kind, ExpressionKind::SequenceExpression(_))
                    && sequence_check(this, view, expr, end_pos)
                {
                    Ok(())
                } else {
                    Err(Self::error_expected_at("'}'", end_pos))
                }
            },
        )
        .ok()
    }

    /// Parse a standalone type annotation (`: Type`) and collect any comments.
    ///
    /// The annotation of every `read_pattern` binding (`{#each}`'s context, a `{:then}` /
    /// `{:catch}` value, the `{@const}` id) is read through it, by the one reader of those
    /// positions (`SvelteParser::parse_block_pattern`). The pattern beside it is read apart
    /// ([`Self::parse_ts_pattern`], or a plain name pushed with no parse), as it is for
    /// canonical Svelte.
    ///
    /// Returns only the annotation: its `span.end` is the consumed extent, and
    /// the sub-parser's own stop position is not offered because the lexer's
    /// lookahead has already swallowed the trailing trivia by then (see
    /// `tsv_ts::__private::parse_type_annotation_partial`).
    pub(super) fn parse_ts_type_annotation(
        &mut self,
        source: &str,
        base_offset: usize,
    ) -> Result<TSTypeAnnotation, Error> {
        let (ta, comments) = self.with_island_stores(|this, stores| {
            tsv_ts::__private::parse_type_annotation_partial(
                source,
                base_offset,
                this.island_host(),
                stores,
            )
        })?;
        self.merge_island_comments(comments);
        Ok(ta)
    }

    /// Parse a TypeScript pattern (destructuring) and collect any comments.
    ///
    /// `source` is the BARE pattern — a name or a matched bracket, as
    /// `SvelteParser::parse_block_pattern` bounds it. A trailing `: T` is a second acorn parse
    /// for canonical (`read_pattern` calls `read_type_annotation` after it), so the caller
    /// reads it through [`Self::parse_ts_type_annotation`].
    ///
    /// That reader attaches the separately-parsed annotation by appending the annotated row
    /// in the bare one's place (`attach_pattern_type_annotation`).
    pub(super) fn parse_ts_pattern(
        &mut self,
        source: &str,
        base_offset: usize,
    ) -> Result<ExprId, Error> {
        let (pattern, comments) = self.with_island_stores(|this, stores| {
            tsv_ts::__private::parse_pattern(source, base_offset, this.island_host(), stores)
        })?;
        debug_assert!(
            tsv_ts::__private::pattern_type_annotation(
                self.ts_view(),
                self.ts_view().expr(pattern)
            )
            .is_none(),
            "a block pattern's `: T` is its own sub-parse (`parse_block_pattern`)"
        );
        self.merge_island_comments(comments);
        Ok(pattern)
    }

    /// How far every ledger an embedded parse appends to had filled before it ran,
    /// so a **re-parse over the same region** can rewind them together.
    ///
    /// One value rather than a mark per ledger because the ledgers fail differently
    /// and only one of the failures is loud: a comment registered twice is printed
    /// twice, while a repeated [`ast::SnippetWireParameters`] entry is a second list
    /// under one key that the writer's binary search may or may not pick — so rewinding
    /// one and forgetting the other reads as correct until the entries stop being
    /// identical.
    pub(super) fn embedded_parse_mark(&self) -> EmbeddedParseMark {
        EmbeddedParseMark {
            comments: self.own.comment_scratch.mark(),
            snippet_wire_parameters: self.own.runs.wire_param_scratch.mark(),
            #[cfg(feature = "_internal_ast_census")]
            ast_census_mark: tsv_lang::ast_census_probe::mark(),
        }
    }

    /// Drop everything the embedded parses since `mark` registered, leaving the
    /// parser as if they had not run. See [`embedded_parse_mark`](Self::embedded_parse_mark).
    pub(super) fn rewind_embedded_parses(&mut self, mark: EmbeddedParseMark) {
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::rewind(mark.ast_census_mark);
        self.own.comment_scratch.truncate(mark.comments);
        self.own
            .runs
            .wire_param_scratch
            .truncate(mark.snippet_wire_parameters);
    }

    /// Parse a TypeScript statement (the body of a `{const}`/`{let}` tag is a
    /// `VariableDeclaration`) and collect any comments. `host_check` is the tag's refusal
    /// of the statement, run inside the island's parse for the reason
    /// [`Self::parse_ts_expression_checked`] states.
    pub(super) fn parse_ts_statement(
        &mut self,
        source: &str,
        base_offset: usize,
        host_check: impl Fn(&Self, AstView<'_>, &tsv_ts::ast::Statement) -> Result<(), Error>,
    ) -> Result<tsv_ts::ast::Statement, Error> {
        let (stmt, comments) = self.with_island_stores(|this, stores| {
            tsv_ts::__private::parse_statement(
                source,
                base_offset,
                this.island_host(),
                stores,
                |view, stmt| host_check(this, view, stmt),
            )
        })?;
        self.merge_island_comments(comments);
        Ok(stmt)
    }
}

/// Sorts a gathered comment list by start: the release fallback behind
/// [`SvelteParser::flush_root_comments`]'s order assertion.
#[cold]
#[inline(never)]
fn sort_comments(comments: &mut [Comment]) {
    comments.sort_by_key(|comment| comment.span.start);
}

/// `scripts` and `template` merged into one run of `stores`' comments, ascending by start,
/// each input already ascending. A tie keeps the inputs' order — the instance script's
/// comments, the module script's, then the template's — as a stable sort of their
/// concatenation would. A lone non-empty script run is handed back as it is.
///
/// A script's comments are copied a block at a time: each block is the run of its comments
/// that sort ahead of every other input's next one.
fn merge_root_comments(
    stores: &mut AstStores,
    scripts: [Run<Comment>; 2],
    template: &[Comment],
) -> Run<Comment> {
    if template.is_empty() {
        match scripts {
            [only, other] | [other, only] if other.is_empty() => return only,
            _ => {}
        }
    }
    // the next comment of each input as (start, input), the inputs in tie order
    let next = |stores: &AstStores, cursors: &[usize; 3], input: usize| {
        let comment = match input {
            0 | 1 => stores.view().comments(scripts[input]).get(cursors[input]),
            _ => template.get(cursors[2]),
        };
        comment.map(|comment| (comment.span.start, input))
    };
    let mut cursors = [0usize; 3];
    let mark = tsv_ts::__private::open::<Comment>(stores);
    loop {
        let heads = [0, 1, 2].map(|input| next(stores, &cursors, input));
        let Some((_, input)) = heads.iter().flatten().min().copied() else {
            break;
        };
        // every other input's next comment bounds how far this one runs
        let bound = heads
            .iter()
            .flatten()
            .filter(|&&(_, other)| other != input)
            .min()
            .copied();
        let runs_ahead = |start: u32| bound.is_none_or(|bound| (start, input) < bound);
        if input == 2 {
            let block = template[cursors[2]..]
                .iter()
                .take_while(|comment| runs_ahead(comment.span.start))
                .count();
            for &comment in &template[cursors[2]..cursors[2] + block] {
                tsv_ts::__private::push_item(stores, comment);
            }
            cursors[2] += block;
        } else {
            let from = cursors[input];
            let block = stores.view().comments(scripts[input])[from..]
                .iter()
                .take_while(|comment| runs_ahead(comment.span.start))
                .count();
            tsv_ts::__private::extend_from_run(stores, scripts[input], from..from + block);
            cursors[input] += block;
        }
    }
    tsv_ts::__private::flush(stores, mark)
}

#[cfg(test)]
mod tests {
    use crate::__private::parse;

    /// `Root.comments` read as each comment's source text, in order.
    fn root_comment_texts(source: &str) -> Vec<String> {
        let parsed = parse(source).expect("the document parses");
        parsed
            .view()
            .ts()
            .comments(parsed.comments)
            .iter()
            .map(|comment| comment.span.text(source).to_owned())
            .collect()
    }

    /// One top-level script alone holding comments is `Root.comments` as it stands: the
    /// script's own run, not a copy.
    #[test]
    fn a_lone_script_run_is_the_root_comments_run() {
        for source in [
            "<script>\n\t// a\n\tlet x = 1; /* b */\n</script>\n\n<p>{x}</p>\n",
            "<script module>\n\t// a\n</script>\n\n<script>\n\tlet x = 1;\n</script>\n",
        ] {
            let parsed = parse(source).expect("the document parses");
            let script = [&parsed.instance, &parsed.module]
                .into_iter()
                .flatten()
                .find(|script| !script.content.comments.is_empty())
                .expect("one script holds the comments");
            assert_eq!(parsed.comments, script.content.comments, "{source:?}");
        }
    }

    /// The scripts' runs and the template's comments merge into source order, whatever
    /// order the parser reads them in, each listed once.
    #[test]
    fn the_inputs_merge_into_source_order() {
        let source = "{a /* t1 */}\n\n<script module>\n\t/* m1 */\n\t// m2\n</script>\n\n\
            <div class={b /* t2 */} /* t3 */></div>\n\n<script>\n\t// i1\n\tlet c = 1; /* i2 */\n\
            </script>\n\n{c // t4\n}\n";
        assert_eq!(
            root_comment_texts(source),
            [
                "/* t1 */", "/* m1 */", "// m2", "/* t2 */", "/* t3 */", "// i1", "/* i2 */",
                "// t4",
            ]
        );
        assert_eq!(
            root_comment_texts("<p class={a /* x */}>{b // y\n}</p>\n"),
            ["/* x */", "// y"]
        );
        assert!(root_comment_texts("<p>{a}</p>\n").is_empty());
    }

    /// A region parsed twice registers its comments once: the re-parse rewinds the
    /// template's comment frame to the mark taken before the first parse.
    #[test]
    fn a_reparsed_region_lists_its_comments_once() {
        assert_eq!(
            root_comment_texts("{#each xs /* c */ as A[] as item}{item}{/each}\n"),
            ["/* c */"]
        );
    }
}
