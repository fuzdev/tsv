// CSS printer - converts internal AST back to formatted source code
//
// ## Architecture
//
// This module is organized by concern to support future expansion:
//
// - **mod.rs** (this file): Orchestration - core Printer, top-level node printing, and
//   the shared block-body routine (`print_css_block_children`, used by rules + at-rules)
// - **boundary_ws.rs**: Boundary-whitespace preservation — the printer half of the run the
//   parser skips at every `allow_whitespace()` juncture (used by every module below)
// - **selectors.rs**: Selector printing (reusable across rules and at-rules)
// - **rules.rs**: CSS rule printing (selector + block structure)
// - **declarations.rs**: Declaration printing + wrapping logic
// - **values.rs**: CSS value printing (all value types)
// - **atrules.rs**: At-rule printing (@media, @keyframes, etc., uses selectors and rules)
//
// ## Design Principles
//
// 1. **Match Prettier**: Output matches prettier for compatibility
// 2. **Preserve Semantics**: Never change CSS rendering semantics
// 3. **Modularity**: Each module has single responsibility for future maintainability
// 4. **Reusability**: Shared printing logic (selectors, block-body iteration) used by multiple modules
// 5. **Hierarchy-Following**: Module structure mirrors CSS spec (rules → declarations → values)

mod atrules;
mod boundary_ws;
pub(crate) use boundary_ws::source_holds_boundary_ws;
mod declarations;
mod rules;
mod selectors;
pub(crate) mod value_normalization;
mod values;

use crate::ast::{Comment, CssBlockChild, CssDeclaration, CssNode, CssView, ParsedCssRef};
use crate::lexer::{Lexer, TokenKind};
use std::borrow::Cow;
use tsv_lang::{
    CommentFreeWindow, INDENT, OutputBuffer, Span, TAB_WIDTH, comments_to_emit_from,
    doc::{
        self,
        arena::{DocArena, DocId},
    },
    has_comments_to_emit_from, is_format_ignore_directive,
    printing::{self, FoldedSource, LineBreaks, LineTable},
};

/// `text`'s first line — what a text written after a doc adds to the doc's last line, and so
/// what the doc is fitted against. It spans lines only through a multi-line comment.
pub(crate) fn first_line(text: &str) -> &str {
    text.split('\n').next().unwrap_or(text)
}

/// Printer state for building output
pub(crate) struct Printer<'a> {
    /// Output buffer
    buffer: OutputBuffer,
    /// Current indentation level
    pub(crate) indent_level: usize,
    /// Arena allocator for doc nodes (borrowed so a multi-file driver can reuse
    /// one arena across files; see [`DocArena::reset`]).
    pub(crate) arena: &'a DocArena,
    /// Original source (for blank line detection and raw value extraction)
    pub(crate) source: &'a str,
    /// All comments sorted by span.start
    pub(crate) comments: &'a [Comment],
    /// Reads what the stores of the tree being printed hold.
    pub(crate) view: CssView<'a>,
    /// The document's line-break table with its builder's verdict — what the two line
    /// questions below read, by a bounded scan of `source` with the table as the fallback
    /// (`printing::is_same_line_scan` and siblings).
    pub(crate) line_table: LineTable<'a>,
    /// True while printing the body of an `@keyframes` block, so the `from`/`to`
    /// keyframe-selector keywords can be lowercased (they're case-insensitive
    /// keywords there; outside keyframes a `from`/`to` type selector is preserved).
    pub(crate) in_keyframes: bool,
    /// Where the value being printed sits, as its separator rule reads it: inside an
    /// `@utility` block (Tailwind's directive, whose `--value(--name-*)` glues its
    /// trailing `*`), and whether the declaration is a `font` shorthand or a custom
    /// property. Both are fixed before the value is reached, so they are parked here for
    /// the declaration's duration rather than threaded through every value doc builder;
    /// the one genuinely value-scoped bit, an enclosing `calc()`, rides the recursion
    /// instead (`values::ValueCtx`).
    pub(crate) value_scope: values::ValueScope,
    /// Whether `source` holds a boundary-whitespace member ANYWHERE — the document-level
    /// precondition every claim in [`boundary_ws`] is gated on. See
    /// [`boundary_ws::source_holds_boundary_ws`] for why one scan can answer for all of them.
    pub(crate) holds_boundary_ws: bool,
    /// The comment-free window this printer's searches drew (`tsv_lang::CommentFreeWindow`):
    /// every comment lookup here reads it ahead of the search, through the two wrappers
    /// below rather than the free function over `self.comments`. A stylesheet's array is
    /// its own — a `<style>` block's printer shares nothing with the Svelte printer around
    /// it — so the window starts empty here and is never handed across.
    comment_free_gap: CommentFreeWindow<'a>,
    /// The anchor whose LEAD gap a container has already printed whole, if any — a selector
    /// list's comma, a pseudo-argument list's `(`, an `of` keyword claims the gap ahead of
    /// the selector it opens when that gap holds a boundary member, and the selector's own
    /// first anchor must then claim nothing. See `boundary_ws::Printer::claim_lead_gap`.
    pub(crate) claimed_lead: std::cell::Cell<Option<u32>>,
}

impl<'a> Printer<'a> {
    /// Create a new printer for a standalone stylesheet with source, comments and the
    /// document's line table.
    pub(crate) fn new(
        arena: &'a DocArena,
        source: &'a str,
        comments: &'a [Comment],
        view: CssView<'a>,
        line_table: LineTable<'a>,
    ) -> Self {
        let holds_boundary_ws = source_holds_boundary_ws(source);
        Self::with_boundary_scan(arena, source, comments, view, line_table, holds_boundary_ws)
    }

    /// Create a new printer given the document's boundary-whitespace verdict. `source` is
    /// always a whole document — a standalone stylesheet, or the Svelte host every `<style>`
    /// island (top level or nested in markup) is spanned against — so a U+FEFF at its offset
    /// 0 is a byte-order mark, and an island's content never sits there. `holds_boundary_ws` is
    /// [`source_holds_boundary_ws`] over that whole `source` — taken by the caller so a host
    /// with several islands scans once (`crate::__private::HostBoundaryScan`).
    fn with_boundary_scan(
        arena: &'a DocArena,
        source: &'a str,
        comments: &'a [Comment],
        view: CssView<'a>,
        line_table: LineTable<'a>,
        holds_boundary_ws: bool,
    ) -> Self {
        Self {
            buffer: OutputBuffer::with_capacity(source.len()),
            indent_level: 0,
            arena,
            source,
            comments,
            view,
            line_table,
            in_keyframes: false,
            value_scope: values::ValueScope::default(),
            holds_boundary_ws,
            claimed_lead: std::cell::Cell::new(None),
            comment_free_gap: CommentFreeWindow::new(comments),
        }
    }

    /// The index a comment walk over `[start, end)` starts at: `len` (an empty walk) for a
    /// gap too narrow to hold a comment or lying inside the comment-free window
    /// ([`Self::comment_free_gap`]), else the outlined search — the same inline gate over
    /// one `#[inline(never)]` body the `tsv_ts` printer spells (see `CommentFreeWindow`).
    #[inline]
    fn first_index_between(&self, start: u32, end: u32) -> usize {
        if self.comment_free_gap.known_comment_free(start, end) {
            self.comment_free_gap.comments().len()
        } else {
            self.first_index_between_wide(start)
        }
    }

    /// The search half of [`Self::first_index_between`] — one outlined copy, taking the
    /// printer.
    #[inline(never)]
    fn first_index_between_wide(&self, start: u32) -> usize {
        self.comment_free_gap.search_from(start)
    }

    /// **to emit**: the comments in `[start, end)` that *this* caller must print — the
    /// printer's form of `tsv_lang::comments_to_emit_in_range`, reading the comment-free
    /// window ([`Self::comment_free_gap`]) ahead of the search.
    #[inline]
    pub(crate) fn comments_to_emit_between(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + use<'a> {
        comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// **to emit**: whether *this* caller has a comment to print in `[start, end)` — the
    /// existence form of [`Self::comments_to_emit_between`].
    #[inline]
    pub(crate) fn has_comments_to_emit_between(&self, start: u32, end: u32) -> bool {
        has_comments_to_emit_from(
            self.comment_free_gap.comments(),
            self.first_index_between(start, end),
            end,
        )
    }

    /// Get a reference to the doc arena (convenience for `self.arena`).
    #[inline]
    pub(crate) fn d(&self) -> &DocArena {
        self.arena
    }

    /// Check if two positions are on the same line (a bounded scan of the source, the
    /// line table as the fallback — `printing::is_same_line_scan`)
    ///
    /// Deliberately the shared (ECMAScript) class, unlike
    /// [`Self::has_blank_line_between`]: this one decides whether a comment TRAILS a node,
    /// where the wider reading is the conservative one (the comment gets its own line) and
    /// nothing is regenerated beside it. It is also a RANGE question where prettier's
    /// `hasNewline` is positional (`skipSpaces(" \t")`, then one terminator), and the two can
    /// only disagree when something outside `" \t"` sits between the node and the newline —
    /// an input prettier's own CSS parser **rejects** (`a { color: red;<NBSP>⏎ /* c */ }` →
    /// `CssSyntaxError: Unknown word`). There is no oracle to match there, which is why this
    /// stays a range question and the blank-line rule does not.
    #[inline]
    pub(crate) fn is_same_line(&self, prev_end: u32, curr_start: u32) -> bool {
        printing::is_same_line_scan(
            self.source.as_bytes(),
            self.line_table,
            prev_end,
            curr_start,
        )
    }

    /// Is there a blank line between two positions? — the **formatter oracle's** rule, read
    /// straight off the source bytes.
    ///
    /// ⚠️ The oracle here is prettier, not css-syntax-3. A blank line is cosmetic, so the
    /// question is "what does the printer that owns this decision do", and prettier's answer
    /// is `isNextLineEmpty` (`src/utilities/is-next-line-empty.js`), which is **positional and
    /// not a count**: skip `,; \t`, take **one** terminator, skip `" \t"`, require a second.
    /// Its terminator class is `\n` / `\r` / `\r\n` / `<LS>` / `<PS>`, and `<FF>` is in
    /// neither that class nor the `" \t"` it skips between the two. So a form feed **ends the
    /// search** rather than counting: `}\n<FF>\n{` is one line to prettier, where css-syntax-3
    /// §3.3 (which folds `<FF>` to `<LF>` in input preprocessing) would call it two.
    /// [`css_blank_line_between`] is that rule, and reading §3.3 into it instead was the whole
    /// of tsv's disagreement with prettier over ASCII gaps — three shapes, all of them a
    /// `<FF>` standing between two newlines.
    ///
    /// ⚠️ `<LS>` / `<PS>` are the one place tsv cannot follow, and the reason the class is
    /// re-derived rather than read off the shared table. The printer **preserves** a boundary
    /// run's non-ASCII members into its output (see `preserved_boundary_ws`) while
    /// regenerating the line break beside them, so an authored `a {…}<LS>b {…}` — one line
    /// break either way — comes back as `}\n<LS>b`, which a class holding `<LS>` then counts
    /// as TWO and turns into a blank line on the *next* pass. The document formats two ways:
    /// an F1 violation, and one no fixture can carry (no fixture holds a raw `<LS>`).
    /// Counting them is prettier's answer and tsv declines it — a cataloged divergence, see
    /// [conformance_prettier_css.md](../../../../docs/conformance_prettier_css.md) §CSS:
    /// Comments and whitespace.
    ///
    /// ⚠️ **The shared line table (`line_table`) cannot answer this and is deliberately not
    /// asked.** It counts terminators of the ECMAScript class anywhere in the gap, where this rule
    /// needs the first two things the walk meets, so it accepts strictly more — and `{<LF>, <CR>,
    /// <CR><LF>}` is a subset of its class, so it can refuse nothing the walk accepts. Consulting
    /// it as a pre-filter (`printing::has_blank_line_between_scan`, a bounded scan with the table
    /// search as fallback) is therefore a second read of the gap bought ahead of a walk that reads
    /// a handful of bytes and rejects most of the time on its own. The `debug_assert` is what keeps
    /// the subset relation under test rather than merely asserted here. `is_same_line` deliberately
    /// keeps the shared class: it decides whether a comment TRAILS a node, where the wider reading
    /// is the conservative one (its own line) and nothing is regenerated beside it.
    pub(crate) fn has_blank_line_between(&self, prev_end: u32, curr_start: u32) -> bool {
        let blank = css_blank_line_between(self.source, prev_end, curr_start);
        debug_assert!(
            !blank
                || printing::has_blank_line_between_scan(
                    self.source.as_bytes(),
                    self.line_table,
                    prev_end,
                    curr_start
                ),
            "the positional rule accepted a gap the shared line-break table holds no pair for"
        );
        blank
    }

    /// Check if a declaration has value comments (comments inside the value, not property name)
    ///
    /// Value comments are comments that appear after the colon, e.g., `color: /* comment */ red;`
    /// Detected by scanning the source text directly (value comments are not stored in the Vec).
    ///
    /// The gate is inline and the scan is one outlined copy
    /// ([`Self::has_value_comments_in_decl_scan`]) — the inline-gate-over-outlined-body split
    /// every comment lookup in the printers spells. `has_block_comment` is false for nearly
    /// every declaration of a real stylesheet, and as one function the whole body was outlined
    /// at its three sites, so each ask paid a call, four callee-saved pushes and the epilogue
    /// for a one-byte answer.
    #[inline]
    pub(crate) fn has_value_comments_in_decl(&self, decl: &CssDeclaration) -> bool {
        // Free O(1) negative gate: `has_block_comment` (recorded at parse time from the
        // lexer's comment tokens) is false iff no `/* … */` appears anywhere in the
        // declaration — property→colon gap or value/`!important`/trailing region. No block
        // comment anywhere ⟹ no value comment, so skip the colon scan + `/*` substring check
        // + value re-lex entirely on the common comment-free path (this fn runs up to 3× per
        // declaration). When a comment is present the scan runs unchanged, so the result is
        // byte-identical.
        if !decl.has_block_comment {
            return false;
        }
        self.has_value_comments_in_decl_scan(decl)
    }

    /// The scan half of [`Self::has_value_comments_in_decl`], reached only by a declaration
    /// that holds a block comment somewhere: the colon scan, the `/*` substring check and the
    /// value re-lex.
    #[inline(never)]
    fn has_value_comments_in_decl_scan(&self, decl: &CssDeclaration) -> bool {
        let decl_source = decl.span.text(self.source);
        let value_start = decl.colon_pos() + 1;
        let value_part = &decl_source[value_start..];
        // Fast path: no `/*` at all → no block comment possible.
        if !value_part.contains("/*") {
            return false;
        }
        // A `/*` is present, but it's only a real value comment when it isn't opaque
        // token content — inside a string (`content: "a/*b"`) or an unquoted `url()`
        // (`url(a/*b)`) the `/*` is literal, not a comment start. Lex the value and look
        // for an actual `Comment` token (the lexer consumes String/Url tokens whole), so
        // the naive substring scan can't false-positive there.
        let mut lexer = Lexer::at_offset(value_part, decl.span.start as usize + value_start);
        loop {
            match lexer.next_token() {
                Ok(t) if t.kind == TokenKind::Comment => return true,
                Ok(t) if t.kind == TokenKind::Eof => return false,
                Ok(_) => {}
                // A lex error (e.g. a genuinely unterminated `/* …`) — fall back to the
                // conservative substring answer rather than dropping a real comment.
                Err(_) => return true,
            }
        }
    }

    /// How many **nodes** the value spanning `span` holds at the comma list's top level
    /// (paren-depth 0), counting from `from` on — or from the span's own start when `from`
    /// is `None`.
    ///
    /// This is prettier's unit of value structure, and the one thing its comma-list
    /// layout turns on: `shouldBreakList` breaks a list when some element is still a
    /// `value-comma_group` after `flattenGroups` collapses the single-node ones — i.e.
    /// when some element holds more than one node. A node is a comment, or a run of
    /// non-comment tokens with no whitespace inside it — where a **function's closing `)`
    /// ends the run**: prettier splits `f(x)g` into two nodes and prints `f(x) g`, so the
    /// count must too. That falls out of `prev_end` tracking only depth-0 tokens: the
    /// argument list is skipped wholesale, leaving `prev_end` at the `(`, so the token
    /// after the `)` reads as gapped and opens a node. Do not "fix" that by updating
    /// `prev_end` on every token — it would fuse `f(x)g` into one node and stop matching
    /// prettier.
    ///
    /// Counting comments as nodes is what makes the glued and spaced authorings agree:
    /// `x,/* c */y` and `x, /* c */ y` both give element 1 two nodes, so both break in
    /// one pass. Keying the break on the space-separated `List` the value parser builds
    /// *only* when a space follows the comment would flip the break between passes —
    /// the value normalizer inserts a space after a comment's `*/`, which is the F1
    /// 2-cycle the `css-normalize-value-text-context-blind` class produces.
    ///
    /// Lexing (not a raw `/*` substring scan) is what keeps it honest: the lexer
    /// consumes strings and unquoted `url(...)` whole, so a `/*` inside them is not a
    /// comment token, and a `(` inside a comment is part of the one Comment token —
    /// neither can miscount the depth.
    pub(crate) fn value_node_count(&self, span: Span, from: Option<u32>) -> usize {
        let start = from.map_or(span.start, |from| span.start.max(from));
        if start >= span.end {
            return 0;
        }
        let text = Span::new(start, span.end).text(self.source);
        let mut lexer = Lexer::at_offset(text, start as usize);
        let mut paren_depth: u32 = 0;
        let mut count = 0usize;
        // End of the previous depth-0 token, and whether it was a comment — a token
        // opens a new node when whitespace precedes it, or when either side of the
        // boundary is a comment (a comment is always its own node, glued or not).
        let mut prev_end: Option<u32> = None;
        let mut prev_was_comment = false;
        loop {
            // A lex error (e.g. an unterminated `/* …`): report what was counted so far
            // rather than guess. This governs only layout, never content.
            let Ok(token) = lexer.next_token() else {
                return count;
            };
            match token.kind {
                TokenKind::Eof => return count,
                // Whitespace is a node *boundary*, not a node; the gap it leaves is
                // what `prev_end` detects.
                TokenKind::Whitespace => continue,
                _ => {}
            }
            if paren_depth == 0 {
                let is_comment = token.kind == TokenKind::Comment;
                if prev_end.is_none_or(|end| end < token.start) || is_comment || prev_was_comment {
                    count += 1;
                }
                prev_was_comment = is_comment;
                prev_end = Some(token.end);
            }
            match token.kind {
                TokenKind::LeftParen => paren_depth += 1,
                TokenKind::RightParen => paren_depth = paren_depth.saturating_sub(1),
                _ => {}
            }
        }
    }

    /// The block-comment run a value opens with: the text to emit after the
    /// declaration's `:`, and the absolute offset where the value's own content starts.
    /// `None` when the value does not open with a comment, or holds nothing but
    /// comments.
    ///
    /// postcss keeps everything between a declaration's property and its value in
    /// `raws.between`, so a comment right after the colon is not part of the value at
    /// all — which is why prettier neither counts it toward the list's node counts nor
    /// indents it with the first element, but leaves it on the colon's line
    /// (`font-family: /* c */⏎\tcolor 0.3s,⏎\tb;`). tsv keeps such a comment inside the
    /// value span (the wire `value` is source-sliced, so the span is a printer-internal
    /// boundary), and recovers the same split here.
    ///
    /// Returns the run's own span and the absolute offset where content begins. The
    /// caller emits the run through `normalize_css_whitespace`, so multiple comments are
    /// joined single-spaced — the same normalizer every other comment-bearing value path
    /// uses, and the same rule the property→colon gap takes
    /// (`multi_comment_before_colon`). Spans rather than built text keeps this allocation-
    /// free, so the predicate path can ask the question as cheaply as the emit path.
    pub(crate) fn leading_value_comment_run(&self, value_span: Span) -> Option<(Span, u32)> {
        let text = value_span.text(self.source);
        let mut lexer = Lexer::at_offset(text, value_span.start as usize);
        let mut run_end = None;
        loop {
            let token = lexer.next_token().ok()?;
            match token.kind {
                TokenKind::Comment => run_end = Some(token.end),
                TokenKind::Whitespace => {}
                // A value of nothing but comments has no content to separate them from.
                TokenKind::Eof => return None,
                _ => {
                    let run_end = run_end?;
                    let run = Span::new(value_span.start, value_span.start + run_end);
                    return Some((run, value_span.start + token.start));
                }
            }
        }
    }

    /// Write a string to the buffer
    pub(crate) fn write(&mut self, s: &str) {
        self.buffer.write(s);
    }

    /// Write a block opener: `" {"` — or a bare `"{"` when the prelude already ends in
    /// a space.
    ///
    /// Only one thing can leave a space there: a selector (or at-rule prelude) ending
    /// in a CSS **escape's payload** — `.a\ ` is a class named `a `, and that space is
    /// content, so it survives the render (see `write_arena_doc`). It also
    /// already separates the prelude from the brace, so adding a second space would
    /// emit `.a\  {` where every other formatter emits `.a\ {`. Absorbing the separator
    /// is the fix; trimming the payload instead is not — that strands the backslash
    /// onto the `{`, which it would then escape.
    ///
    /// This is the literal-escape twin of the hex-escape rule in
    /// `selectors.rs::span_leaf_doc`: a *terminator* is dropped because the following
    /// separator re-terminates the escape, while a *payload* is kept and the separator
    /// is dropped instead. Either way exactly one space reaches the output.
    pub(crate) fn write_block_open(&mut self) {
        if self.buffer.ends_with(' ') {
            self.write("{\n");
        } else {
            self.write(" {\n");
        }
    }

    /// Write indentation based on current indent level
    ///
    /// Used for printing nested structures like CSS rules.
    pub(crate) fn write_indent(&mut self) {
        tsv_lang::write_indent(&mut self.buffer, self.indent_level, INDENT);
    }

    /// Write indentation at the current level plus `extra` additional levels.
    ///
    /// For continuation lines in the imperative `@import` media-query list wrap, which
    /// indents one or two levels past the statement. The caller writes the preceding
    /// newline; this only emits the (deeper) indentation.
    pub(crate) fn write_indent_extra(&mut self, extra: usize) {
        self.indent_level += extra;
        self.write_indent();
        self.indent_level -= extra;
    }

    /// A leaf printed from its own source bytes — a name, a selector — its hex-escape
    /// terminators written as spaces ([`escapes::respace_hex_terminators`](crate::escapes::respace_hex_terminators)).
    ///
    /// The gate is the width measure the leaf takes anyway: a leaf it finds plain holds no
    /// `\t` / `\n` for such a terminator to be.
    #[inline(never)]
    pub(crate) fn leaf_span_doc(&self, span: Span) -> DocId {
        let (start, end) = (span.start_usize(), span.end_usize());
        if printing::next_width_relevant_in(self.source.as_bytes(), start, end) == end {
            self.d().source_span_plain(span)
        } else {
            self.respaced_leaf_doc(span)
        }
    }

    /// [`Self::leaf_span_doc`] for a leaf whose width is not its byte length.
    #[cold]
    #[inline(never)]
    pub(crate) fn respaced_leaf_doc(&self, span: Span) -> DocId {
        match crate::escapes::respace_hex_terminators(span.text(self.source)) {
            Cow::Borrowed(_) => self.d().source_span(span, self.source),
            Cow::Owned(text) => self.d().text_pooled(&text),
        }
    }

    /// `separator` behind a token whose hex escape's terminator stands ahead of it: the
    /// terminator's space, then the separator. A separator that breaks trims the space away,
    /// and its newline is the terminator
    /// ([`hex_terminator_then_gap`](crate::escapes::hex_terminator_then_gap)).
    pub(crate) fn behind_hex_terminator(&self, separator: DocId) -> DocId {
        let d = self.d();
        d.concat(&[d.text(" "), separator])
    }

    /// Remove trailing newline from buffer (for inline comment handling)
    fn buffer_remove_trailing_newline(&mut self) {
        self.buffer.pop_if_ends_with('\n');
    }

    /// The current column position (for doc-builder width calculations).
    pub(crate) fn current_column(&self) -> usize {
        self.buffer.current_column(TAB_WIDTH)
    }

    /// Get the visual width of current indentation in characters
    ///
    /// Converts indent level to actual character width based on tab_width.
    pub(crate) fn indent_width(&self) -> usize {
        self.indent_level * TAB_WIDTH
    }

    /// Write a value DocId to the buffer, accounting for current column and indent level.
    ///
    /// This handles the common pattern of:
    /// 1. Get current column position
    /// 2. Print doc with indent-aware width calculations
    /// 3. Write the result to the buffer
    ///
    /// # A doc that fits its line is written without a render
    ///
    /// Nearly every piece this printer writes — a selector, a value list, a function —
    /// fits the rest of its line, and the renderer would print it flat: its texts in
    /// order, a space for each `line`. `doc::arena_try_print_flat_into` writes exactly
    /// that straight onto the buffer in one walk, charging widths as it goes, and
    /// refuses any doc it cannot prove the renderer prints the same way (a doc too wide
    /// for the line above all); only a refused doc pays for the render below — the
    /// scratch, the command stack, the fits walks. The proof and the debug twin that
    /// holds it are in `tsv_lang`'s `doc/arena_render_flat.rs`. The renderer's audit
    /// seams lose nothing: that walk refuses a doc holding a line-comment text or a
    /// tagged comment node while the matching check is armed, and this printer builds
    /// neither (a comment in its docs is plain text, and the ledger is fed where the
    /// comment is written) — so the refusal never fires here, and in an audit build
    /// the twin is what grades the flat path.
    ///
    /// # Trailing whitespace is preserved
    ///
    /// A rendered piece's last line can end in whitespace that is **content** rather than
    /// layout: a CSS escape's payload may be a space (`width: 50px\ ;` — css-syntax-3
    /// §4.3.4/§4.3.7 make `\` + whitespace a valid escape whose escaped code point IS that
    /// whitespace). The value renders as its own piece and the terminator (`;`, the
    /// `!important` tail) is appended to the buffer *afterwards* by `write_declaration_end`,
    /// so that escaped space sits at the very end of the piece. The default entry point's
    /// final-line trim would strip it and strand the backslash onto the `;`, whose output no
    /// longer parses — so this uses the CSS entry point (`arena_print_css_doc_into`),
    /// which skips the final-line trim as the HTML `<pre>`/`<textarea>` entry does.
    ///
    /// The same payload can end an **interior** line too, where a break lands right after
    /// it (the last argument of a wrapped `f(…, b\ )` or `:not(…, .c\ )`, a value fill
    /// breaking after `b\ `): that entry's line-break trim spares the one whitespace byte
    /// an odd run of `\` escapes, and trims as everywhere else otherwise. An ordinary
    /// value's rendered piece never ends in whitespace, so the final-line rule is a no-op
    /// everywhere else — except a selector, which can end in an escaped
    /// space too (`.a\ `, a class named `a `), with the `,` / ` {` its caller appends landing
    /// right after it: trim the payload and the stranded backslash escapes that punctuation
    /// instead (`.a\ , .b` → `.a\,`, one class named `a,` — the selector list is gone).
    /// [`Self::write_arena_doc_before`] — selectors and at-rule preludes — does the same, for
    /// the same reason.
    pub(crate) fn write_arena_doc(&mut self, d: DocId) {
        self.write_arena_doc_before(d, "");
    }

    /// The flat write-out every writer here tries first: `true` when the doc fit the rest
    /// of its line, `reserve` columns short of the print width, and was appended; `false`
    /// (buffer untouched) when it is left to [`Self::render_arena_doc`].
    fn try_write_arena_doc_flat(&mut self, d: DocId, reserve: usize) -> bool {
        let current_col = self.current_column();
        doc::arena_try_print_flat_into(
            self.arena,
            d,
            reserve,
            current_col,
            self.indent_level,
            self.source,
            self.buffer.as_append_target(),
        )
    }

    /// Render a doc through the CSS entry point (escape-aware line trims, no final-line
    /// trim) and write it, less the `tail` it ends in: text its caller put there to be
    /// measured and writes itself ([`Self::write_arena_doc_before`]).
    fn render_arena_doc(&mut self, d: DocId, tail: &str) {
        let current_col = self.current_column();
        // Render into the arena-parked scratch: one warm buffer across the
        // file's rules instead of an alloc/free per rule.
        let mut output = self.arena.take_render_scratch();
        // The render cannot see the buffer's line it opens on, so its fresh-line drop asks us
        // whether that line holds only indentation — a comma-list element, opened by its own
        // `write_indent`, gains nothing by dropping an over-wide first member below it.
        let opens_on_indentation = self
            .buffer
            .as_append_target()
            .as_bytes()
            .iter()
            .rev()
            .take_while(|&&b| b != b'\n')
            .all(|&b| b == b' ' || b == b'\t');
        doc::arena_print_css_doc_into(
            self.arena,
            d,
            current_col,
            self.indent_level,
            self.source,
            &mut output,
            opens_on_indentation,
        );
        debug_assert!(output.ends_with(tail), "the doc ends in its tail");
        self.write(&output[..output.len() - tail.len()]);
        self.arena.park_render_scratch(output);
    }

    /// Write a doc its caller follows with `tail` on the doc's **last line** — a selector's
    /// `,` or ` {`, the ` {` or `;` after an at-rule prelude, a declaration's `;` — fitted with
    /// that text behind it. The tail is one line, and it stays the caller's to write.
    ///
    /// The render gets the tail as ordinary text after the doc. A group whose flat line runs
    /// to the doc's end reaches it and counts it, but a group a later break separates from it
    /// (a nested `calc`, a pseudo's argument list followed by another one, a `:global(…)`
    /// argument's inner line) stops its look-ahead at that break and does not — prettier's
    /// rule, where the punctuation is printed after the doc and only the line it lands on
    /// carries it.
    ///
    /// ⚠️ A **fill** whose last item can open (a function) needs the tail inside that item:
    /// `Printer::append_to_last_item` puts it there and has the reason, and
    /// [`Self::write_arena_doc_holding`] writes such a doc.
    ///
    /// The rendered tail is dropped rather than kept, because what the caller writes is not
    /// always the text it measures: a comment can stand between a selector and its ` {`, and
    /// the block opener gives up its space to a selector ending in one
    /// ([`Self::write_block_open`]).
    ///
    /// The flat write-out is tried first with the tail's width charged against its budget, so
    /// the doc that fits — nearly every one — builds no node for it: a doc written flat is one
    /// line, its last, and the two accept the same docs.
    ///
    /// Preserves the rendered piece's trailing whitespace for the same reason
    /// [`Self::write_arena_doc`] does — and the tail is *precisely* the punctuation that makes
    /// it matter: a selector can end in an escaped space (`.a\ `), and the `,` or ` {` lands
    /// right after it.
    pub(crate) fn write_arena_doc_before(&mut self, doc: DocId, tail: &str) {
        debug_assert!(!tail.contains('\n'), "a tail is one line");
        if self.try_write_arena_doc_flat(doc, printing::visual_width(tail, TAB_WIDTH)) {
            return;
        }
        let doc = if tail.is_empty() {
            doc
        } else {
            let d = self.d();
            d.concat(&[doc, d.text_pooled(tail)])
        };
        self.render_arena_doc(doc, tail);
    }

    /// Write a doc that ends in its own `tail`, less that tail:
    /// [`Self::write_arena_doc_before`] for a doc holding the text its caller writes.
    fn write_arena_doc_holding(&mut self, doc: DocId, tail: &str) {
        if self.try_write_arena_doc_flat(doc, 0) {
            let buffer = self.buffer.as_append_target();
            debug_assert!(buffer.ends_with(tail), "the doc ends in its tail");
            buffer.truncate(buffer.len() - tail.len());
        } else {
            self.render_arena_doc(doc, tail);
        }
    }

    /// Get the formatted output
    pub(crate) fn into_string(self) -> String {
        self.buffer.into_string()
    }

    /// Print a list of CSS nodes (rules) with comments interspersed by position
    fn print_css_nodes(&mut self, nodes: &[CssNode]) {
        // Use comment index for efficient traversal (comments are sorted)
        let mut comment_idx = 0;
        let mut prev_end: u32 = 0;
        let mut printed_any = false;

        for (i, node) in nodes.iter().enumerate() {
            let node_start = node.span().start;
            let node_end = node.span().end;
            // The next sibling's start bounds this node's trailing claim (see
            // `print_inline_comments_after_node`); the last node's runs to the end.
            let next_start = nodes.get(i + 1).map(|next| next.span().start);

            // Print comments between prev_end and this node
            let idx_before = comment_idx;
            let comments_before =
                self.print_leading_comments(prev_end, node_start, &mut comment_idx);

            // Check printed comments for a format-ignore directive (O(k) where k = comments_before)
            let has_ignore = self.comments[idx_before..comment_idx]
                .iter()
                .any(|c| is_format_ignore_directive(c.content(self.source)));

            // Add separator before node
            if printed_any || comments_before > 0 {
                // Determine where to measure blank line from
                let gap_start = if comments_before > 0 {
                    self.comments
                        .get(comment_idx.saturating_sub(1))
                        .map_or(prev_end, |c| c.span.end)
                } else {
                    prev_end
                };

                if self.has_blank_line_between(gap_start, node_start) {
                    self.write("\n\n");
                } else {
                    self.write("\n");
                }
            }

            // Leading indent for this top-level node (matches the nested
            // `print_css_block_children` pattern). No-op at `indent_level` 0
            // (standalone); the embedded stylesheet renders at the wrapper level.
            self.write_indent();

            // format-ignore: emit raw source instead of formatting
            if has_ignore {
                self.write_verbatim_span(self.frozen_slice_span(node.span()));
            } else {
                self.print_css_node(node);
            }

            // Check for inline comments on same line as node's closing brace
            let inline_count =
                self.print_inline_comments_after_node(node_end, next_start, &mut comment_idx);

            prev_end = if inline_count > 0 {
                self.comments
                    .get(comment_idx - 1)
                    .map_or(node_end, |c| c.span.end)
            } else {
                node_end
            };

            printed_any = true;
        }

        // Print trailing comments after all nodes
        let had_trailing = self.print_trailing_comments(prev_end, &mut comment_idx);
        if had_trailing {
            printed_any = true;
        }

        // Add trailing newline (only if there's content — empty files stay empty)
        if printed_any {
            self.write("\n");
        }
    }

    /// Print leading comments between prev_end and curr_start
    /// Returns the number of comments printed
    fn print_leading_comments(
        &mut self,
        prev_end: u32,
        curr_start: u32,
        comment_idx: &mut usize,
    ) -> usize {
        let mut printed = 0;
        let mut last_end = prev_end;

        while *comment_idx < self.comments.len() {
            let comment = &self.comments[*comment_idx];
            if comment.span.start >= curr_start {
                break;
            }

            // Skip comments that are inside previous node's span (e.g., prelude comments in at-rules)
            // These are handled by the node's own printing logic via comments_to_emit_between()
            if comment.span.end <= prev_end {
                *comment_idx += 1;
                continue;
            }

            // A comment on the previous node's line is never here: `print_inline_comments_after_node`
            // claimed the whole same-line run before this scan started, with the same
            // `is_same_line` test and the same cursor, and `prev_end` is that run's end. (This
            // scan once re-classified each comment and SKIPPED a `Trailing` one — a silent drop
            // had the two ever disagreed; 5.3M injections never reached it.)

            // Print with proper spacing
            let mut starts_line = true;
            if printed > 0 {
                // Check if this comment is on the same line as the previous comment
                if self.is_same_line(last_end, comment.span.start) {
                    self.write(" ");
                    starts_line = false;
                } else if self.has_blank_line_between(last_end, comment.span.start) {
                    self.write("\n\n");
                } else {
                    self.write("\n");
                }
            } else if prev_end > 0 {
                // First comment after a node
                if self.has_blank_line_between(last_end, comment.span.start) {
                    self.write("\n\n");
                } else {
                    self.write("\n");
                }
            }

            // Leading indent for a top-level comment that starts its own line
            // (skip a mid-line comment joined to the previous by a space; no-op
            // at indent_level 0 / standalone).
            if starts_line {
                self.write_indent();
            }
            self.write_head_boundary_ws(comment.span.start);
            self.print_css_comment(comment);
            last_end = comment.span.end;
            *comment_idx += 1;
            printed += 1;
        }

        printed
    }

    /// Print inline comments on the same line after a node
    /// Returns the number of comments printed
    ///
    /// The claim runs from the node's end to the NEXT sibling's start, never past it: a
    /// comment on this line but inside the next node — a prelude comment of an `@import` /
    /// `@supports` / `@container` / `@scope` glued on after `;` or `}` — belongs to that
    /// node's own emitter, which prints it again. Unbounded, this scan claimed every such
    /// comment to the end of the line and each printed twice (the statement-gap seam's
    /// rule: the trailing claim stops where the next statement begins). The nested block
    /// loops need no such bound — they walk the child list, where a comment is a child
    /// and the next rule is the stop by construction.
    fn print_inline_comments_after_node(
        &mut self,
        node_end: u32,
        next_start: Option<u32>,
        comment_idx: &mut usize,
    ) -> usize {
        let mut printed = 0;
        let mut last_end = node_end;

        while *comment_idx < self.comments.len() {
            let comment = &self.comments[*comment_idx];

            // Skip comments inside the node's span (e.g. at-rule prelude comments,
            // block-interior comments). These are emitted by the node's own printing
            // logic via comments_to_emit_between(); without this guard the loop would break on
            // an interior comment (its start precedes node_end, so is_same_line reverses
            // to false) and the genuine trailing comment after `;`/`}` would be dropped.
            if comment.span.end <= node_end {
                *comment_idx += 1;
                continue;
            }

            if next_start.is_some_and(|next| comment.span.start >= next)
                || !self.is_same_line(last_end, comment.span.start)
            {
                break;
            }

            self.write(" ");
            self.write_head_boundary_ws(comment.span.start);
            self.print_css_comment(comment);
            last_end = comment.span.end;
            *comment_idx += 1;
            printed += 1;
        }

        printed
    }

    /// Print trailing comments after all nodes
    /// Returns true if any comments were printed
    fn print_trailing_comments(&mut self, prev_end: u32, comment_idx: &mut usize) -> bool {
        let mut last_end = prev_end;
        let mut printed = false;

        while *comment_idx < self.comments.len() {
            let comment = &self.comments[*comment_idx];

            // Skip comments that are inside previous node's span (e.g., prelude comments in at-rules)
            // These are handled by the node's own printing logic via comments_to_emit_between()
            if comment.span.end <= prev_end {
                *comment_idx += 1;
                continue;
            }

            // Skip inline comments (same line as last item) - already handled
            // But only if there was a last item (prev_end > 0) - otherwise this is the first content
            if prev_end > 0 && self.is_same_line(prev_end, comment.span.start) {
                *comment_idx += 1;
                last_end = comment.span.end;
                continue;
            }

            // Print with proper spacing (but no leading newline for first content)
            if last_end > 0 {
                if self.has_blank_line_between(last_end, comment.span.start) {
                    self.write("\n\n");
                } else {
                    self.write("\n");
                }
            }

            // Leading indent for this top-level trailing comment (no-op standalone).
            self.write_indent();
            self.write_head_boundary_ws(comment.span.start);
            self.print_css_comment(comment);
            last_end = comment.span.end;
            *comment_idx += 1;
            printed = true;
        }

        printed
    }

    /// Print a single CSS node
    fn print_css_node(&mut self, node: &CssNode) {
        match node {
            CssNode::Rule(rule) => self.print_css_rule(rule),
            CssNode::Atrule(atrule) => self.print_css_atrule(atrule),
        }
    }

    /// Print a CSS comment
    /// Write `span` of the source **verbatim**.
    ///
    /// The format-ignore seam: the ignored node's own comments ride out inside the raw
    /// slice, never reaching a comment emitter, so the ledger is told the range is
    /// covered (see `tsv_lang::comment_ledger`). Doc-side raw slices —
    /// `d.source_span(…)` for a glued compound selector or an unparseable one — record
    /// through `record_verbatim_range` at their own sites.
    pub(crate) fn write_verbatim_span(&mut self, span: Span) {
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_verbatim_range(self.source, span.start, span.end);

        self.write(span.text(self.source));
    }

    pub(crate) fn print_css_comment(&mut self, comment: &Comment) {
        // One of the crate's two comment-emission seams (the other is
        // `comment_blocks_in_range`). Also prints the *AST-node* comments — a
        // `CssBlockChild::Comment` — whose span is registered too (by
        // `register_stylesheet_comments` at the format entry), so this emit matches a
        // registered entry and this seam records it, same as for a detached comment.
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_emitted(self.source, comment.span);

        // Write comment with delimiters - content is preserved exactly as written
        self.write("/*");
        self.write(comment.content(self.source));
        self.write("*/");
    }

    /// Join the comments fully within `[start, end)` as space-separated `/*…*/`
    /// blocks (empty string when there are none). The single source-to-string form of
    /// a comment run, shared by the at-rule prelude and selector comment interleaving.
    /// Multi-line comment interiors stay verbatim under Svelte `<style>` embedding:
    /// the CSS renders at its final indent, so an interior line keeps its content at
    /// column 0 with no post-hoc re-indent.
    pub(crate) fn comment_blocks_in_range(&self, start: u32, end: u32) -> String {
        let mut out = String::new();
        self.push_comment_blocks_in_range(&mut out, start, end, " ");
        out
    }

    /// [`Self::comment_blocks_in_range`] appended in place, with the run's own separator
    /// named.
    ///
    /// Every ordinary gap joins single-spaced; the empty separator is for the
    /// **whitespace-forbidden** selector gaps — the components of a `<wq-name>` or an
    /// `<attr-matcher>` — where the space would be a `<whitespace-token>` the grammar
    /// rejects, so a glued run must stay glued (the same rule that keeps
    /// `.a/* c *//* d */.b` a compound).
    ///
    /// Appends rather than returning a `String` because the attribute selector's rebuild
    /// asks this once per interior gap, into one buffer it is already building.
    pub(crate) fn push_comment_blocks_in_range(
        &self,
        out: &mut String,
        start: u32,
        end: u32,
        sep: &str,
    ) {
        let mut first = true;
        for comment in self.comments_to_emit_between(start, end) {
            // The crate's other comment-emission seam (see `print_css_comment`). Sound to
            // record at build time: the CSS printer builds each doc once and renders it
            // once — no `conditional_group` candidate rebuilds.
            #[cfg(feature = "_internal_comment_check")]
            tsv_lang::comment_ledger::record_emitted(self.source, comment.span);

            if first {
                first = false;
            } else {
                out.push_str(sep);
            }
            out.push_str("/*");
            out.push_str(comment.content(self.source));
            out.push_str("*/");
        }
    }

    /// Try to print inline comments after the current item
    ///
    /// Checks if the next item is a comment on the same line as `prev_end`.
    /// If so, prints it inline and returns the number of comments consumed.
    ///
    /// This consolidates the repeated pattern across rules.rs and atrules.rs.
    fn try_print_inline_comments(
        &mut self,
        children: &[CssBlockChild],
        current_idx: usize,
        prev_end: u32,
    ) -> usize {
        let mut consumed = 0;
        let mut last_end = prev_end;

        while let Some(CssBlockChild::Comment(next_comment)) =
            children.get(current_idx + 1 + consumed)
            && self.is_same_line(last_end, next_comment.span.start)
        {
            self.write(" ");
            self.write_head_boundary_ws(next_comment.span.start);
            self.print_css_comment(next_comment);
            last_end = next_comment.span.end;
            consumed += 1;
        }

        consumed
    }

    /// Try to print inline comments after a declaration
    ///
    /// Like `try_print_inline_comments`, but a declaration ends with its own `\n`:
    /// pull that newline back before trailing the first same-line comment, then
    /// re-add it after. Delegates the per-comment loop so the two stay in lockstep.
    fn try_print_inline_comments_after_decl(
        &mut self,
        children: &[CssBlockChild],
        current_idx: usize,
        prev_end: u32,
    ) -> usize {
        // Only a same-line comment trails the declaration; if the next child isn't
        // one, leave the declaration's trailing newline in place.
        let has_inline = matches!(
            children.get(current_idx + 1),
            Some(CssBlockChild::Comment(next)) if self.is_same_line(prev_end, next.span.start)
        );
        if !has_inline {
            return 0;
        }

        self.buffer_remove_trailing_newline();
        let consumed = self.try_print_inline_comments(children, current_idx, prev_end);
        self.write("\n");
        consumed
    }

    /// Print a declaration — honoring a pending format-ignore directive — then any
    /// same-line trailing comments, returning the number of comments consumed (advance
    /// the loop index by it). Shared by the three CSS block-body loops (top-level rule
    /// body, nested-rule body, at-rule direct-declaration body) so their declaration
    /// handling stays in lockstep; drift between two of them was the at-rule
    /// trailing-comment bug.
    ///
    /// The pending-ignore flag is passed by `&mut` and **consumed here** (read, then
    /// reset to false) so the directive applies to exactly this one declaration. Folding
    /// the reset into the helper means a caller cannot honor the flag without also
    /// clearing it — the failure mode that left the at-rule body loop ignoring the
    /// directive (it hardcoded `false`, skipping both honor and reset).
    fn print_decl_with_inline_comments(
        &mut self,
        children: &[CssBlockChild],
        index: usize,
        decl: &CssDeclaration,
        format_ignore_next: &mut bool,
    ) -> usize {
        if std::mem::take(format_ignore_next) {
            self.write_format_ignore_declaration(decl);
        } else {
            self.print_css_declaration(decl);
        }
        self.try_print_inline_comments_after_decl(children, index, decl.span.end)
    }

    /// Print the children of a CSS block body — a rule's declaration list or an
    /// at-rule block's child list — applying the per-child policy that the three
    /// former block loops (top-level rule body, nested-rule body, at-rule direct
    /// body) each re-implemented and drifted on: source-blank-line preservation, a
    /// trailing-newline separator, inline trailing-comment capture after a nested
    /// rule/at-rule, and a pending format-ignore directive.
    ///
    /// `start_index` skips any pre-`{` comments the caller already consumed inline
    /// before the opening brace (0 for an at-rule block, whose prelude owns that
    /// region). Centralizing the loop is what makes that drift impossible: every
    /// child type is handled in exactly one place. The two earlier drift bugs —
    /// a trailing comment after a nested at-rule's `}` and a format-ignore inside
    /// an at-rule body — were each "one of the three loops handled case X, another
    /// didn't"; with a single routine there is no "another".
    pub(crate) fn print_css_block_children(
        &mut self,
        children: &[CssBlockChild],
        start_index: usize,
    ) {
        let mut i = start_index;
        let mut format_ignore_next = false;
        while i < children.len() {
            // Preserve a source blank line before any child (uniform across types).
            if i > start_index && self.has_blank_line_before_child(children, i) {
                self.write("\n");
            }
            match &children[i] {
                CssBlockChild::Declaration(decl) => {
                    i += self.print_decl_with_inline_comments(
                        children,
                        i,
                        decl,
                        &mut format_ignore_next,
                    );
                }
                CssBlockChild::Comment(comment) => {
                    // A format-ignore directive applies to the next child.
                    if is_format_ignore_directive(comment.content(self.source)) {
                        format_ignore_next = true;
                    }
                    self.write_indent();
                    self.write_head_boundary_ws(comment.span.start);
                    self.print_css_comment(comment);
                    // A run of comments sharing this line stays on it, as at the top level
                    // (`print_leading_comments`) and as prettier keeps it. A directive in the
                    // run arms the next child exactly as it would on a line of its own.
                    let consumed = self.try_print_inline_comments(children, i, comment.span.end);
                    for joined in &children[i + 1..=i + consumed] {
                        if let CssBlockChild::Comment(c) = joined
                            && is_format_ignore_directive(c.content(self.source))
                        {
                            format_ignore_next = true;
                        }
                    }
                    i += consumed;
                    self.write("\n");
                }
                CssBlockChild::Rule(rule) => {
                    self.write_indent();
                    if std::mem::take(&mut format_ignore_next) {
                        self.write_verbatim_span(self.frozen_slice_span(rule.span));
                    } else {
                        self.print_css_rule(rule);
                    }
                    // Keep a same-line comment after the closing `}` on its line.
                    i += self.try_print_inline_comments(children, i, rule.span.end);
                    self.write("\n");
                }
                CssBlockChild::Atrule(atrule) => {
                    self.write_indent();
                    if std::mem::take(&mut format_ignore_next) {
                        self.write_verbatim_span(self.frozen_slice_span(atrule.span));
                    } else {
                        self.print_css_atrule(atrule);
                    }
                    i += self.try_print_inline_comments(children, i, atrule.span.end);
                    self.write("\n");
                }
            }
            i += 1;
        }
    }

    /// Where a declaration's text really ends: one past its `;`, or its span end when there
    /// is none (a block's last child, terminated by the `}`).
    ///
    /// A declaration's internal span stops at its parsed VALUE, so the `;` is outside it —
    /// and so is everything Svelte's `read_declaration` counts as the declaration's tail:
    /// whitespace, block comments, and `!important`. The gap this end opens is the one
    /// [`Self::has_blank_line_between`] reads, and that reader is positional, so a tail left
    /// inside the gap is not skipped over but *answered on* — `color: red !important;` handed
    /// it a gap beginning ` !important;` and lost the author's blank line, on real code.
    ///
    /// ⚠️ Hence [`crate::comments::scan_to_terminator`] rather than a whitespace loop: it is
    /// the one definition of that tail, shared with the wire writer's declaration extent. Its
    /// contract is exactly this region — see the ⚠️ there before pointing it anywhere else.
    /// Only a `;` is stepped past; a `}` terminator belongs to the enclosing block, not to
    /// this child.
    fn end_after_semicolon(&self, span_end: u32) -> u32 {
        let at = crate::comments::scan_to_terminator(self.source, span_end as usize);
        if self.source.as_bytes().get(at) == Some(&b';') {
            (at + 1) as u32
        } else {
            span_end
        }
    }

    /// Check if there's a blank line before a block child, accounting for the
    /// previous sibling's trailing `;` (not included in declaration spans).
    fn has_blank_line_before_child(&self, children: &[CssBlockChild], index: usize) -> bool {
        let Some(prev) = children.get(index.wrapping_sub(1)) else {
            return false;
        };
        let curr_start = children[index].span().start;
        let prev_end = prev.span().end;
        let effective_end = if matches!(prev, CssBlockChild::Declaration(_)) {
            self.end_after_semicolon(prev_end)
        } else {
            prev_end
        };
        self.has_blank_line_between(effective_end, curr_start)
    }
}

/// Does `[from, to)` open a blank line? — prettier's `isNextLineEmpty`, in bytes.
///
/// The confirming half of [`Printer::has_blank_line_between`], and a transcription rather than
/// a re-derivation: prettier's `src/utilities/is-next-line-empty.js` skips `,; \t`
/// (`skipToLineEnd`, which subsumes its `skipSpaces` loop once comments are out of the
/// picture), takes **one** terminator (`skipNewline`), then asks `hasNewline` — `skipSpaces`
/// over `" \t"` and one more terminator. Two things fall out of the shape that a count gets
/// wrong, and both were live:
///
/// - a character in **neither** set ENDS the search rather than being stepped over, so a
///   `<FF>` between two newlines is not a blank line (`}\n<FF>\n{`), and neither is one
///   *before* them (`}<FF>\n\n{`);
/// - the two terminators must be the FIRST two things the walk meets, so a count over the
///   whole gap can answer `true` where the walk stops early.
///
/// ⚠️ The terminator class here is prettier's **minus `<LS>` / `<PS>`** — see
/// [`Printer::has_blank_line_between`] for why counting those would fabricate a blank line on
/// the next pass. `<CR>` cannot actually reach this scan (every parse-then-format entry folds
/// it first, `tsv_lang::printing::normalize_carriage_returns`); it is spelled anyway so the
/// class reads as the oracle's, with one documented exclusion rather than two undocumented
/// ones. Byte-wise on purpose: every member is a single ASCII byte, so no UTF-8 decode is
/// needed and a multi-byte `<LS>` cannot be mistaken for one.
///
/// Comments never reach here either — prettier's walk skips them because a node's own span can
/// be followed by a trailing `//`-style comment, where CSS makes every comment a child of its
/// own, so the gap between two children is whitespace and separators alone.
fn css_blank_line_between(source: &str, from: u32, to: u32) -> bool {
    let Some(gap) = source
        .as_bytes()
        .get(from as usize..(to as usize).min(source.len()))
    else {
        return false;
    };
    // `skipToLineEnd` — the separators a child's own span can leave behind (a declaration's
    // `;`, a selector list's `,`) plus the spaces prettier's loop folds into the same step.
    let mut i = 0;
    while matches!(gap.get(i), Some(b',' | b';' | b' ' | b'\t')) {
        i += 1;
    }
    let Some(first) = css_terminator_len(gap, i) else {
        return false;
    };
    i += first;
    // `hasNewline`'s own `skipSpaces` — `" \t"` ONLY, which is what makes a `<FF>` here an
    // answer rather than a step.
    while matches!(gap.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    css_terminator_len(gap, i).is_some()
}

/// The length of the line terminator at `gap[i]`, or `None` — prettier's `skipNewline` over
/// the class [`css_blank_line_between`] documents, with `<CR><LF>` taken as one.
fn css_terminator_len(gap: &[u8], i: usize) -> Option<usize> {
    match gap.get(i)? {
        b'\n' => Some(1),
        b'\r' => Some(if gap.get(i + 1) == Some(&b'\n') { 2 } else { 1 }),
        _ => None,
    }
}

/// Register a stylesheet's comments with the print-once ledger: the **detached** comments on
/// `CssStyleSheet.comments`, plus every in-block `CssBlockChild::Comment` AST node (the CSS
/// analog of a Svelte `<!-- -->`), collected by recursing into nested rules and at-rule
/// blocks. Both `print_css_comment` seams already record the emits, so registering the
/// in-block comments here is what turns a dropped/double-printed one into a ledger finding
/// instead of a silent, unregistered emit. A declaration's *value* comments are never lexed
/// as `Comment`s, so they stay out of scope by construction.
#[cfg(feature = "_internal_comment_check")]
fn register_stylesheet_comments(parsed: ParsedCssRef<'_>, source: &str) {
    let stylesheet = parsed.stylesheet;
    tsv_lang::comment_ledger::register_parsed(source, &stylesheet.comments);
    let mut block_comment_spans = Vec::new();
    collect_block_comment_spans(
        parsed.view.nodes(stylesheet.nodes),
        parsed.view,
        &mut block_comment_spans,
    );
    tsv_lang::comment_ledger::register_parsed_spans(source, block_comment_spans);
}

/// Collect the spans of every in-block `CssBlockChild::Comment` under the top-level nodes.
#[cfg(feature = "_internal_comment_check")]
fn collect_block_comment_spans(nodes: &[CssNode], view: CssView<'_>, out: &mut Vec<Span>) {
    for node in nodes {
        match node {
            CssNode::Rule(rule) => {
                collect_block_child_comment_spans(
                    view.block_children(rule.declarations),
                    view,
                    out,
                );
            }
            CssNode::Atrule(atrule) => {
                if let Some(block) = &atrule.block {
                    collect_block_child_comment_spans(
                        view.block_children(block.children),
                        view,
                        out,
                    );
                }
            }
        }
    }
}

/// Recurse a block's children, collecting `Comment` spans and descending into nested rules
/// and at-rule blocks.
#[cfg(feature = "_internal_comment_check")]
fn collect_block_child_comment_spans(
    children: &[CssBlockChild],
    view: CssView<'_>,
    out: &mut Vec<Span>,
) {
    for child in children {
        match child {
            CssBlockChild::Comment(comment) => out.push(comment.span),
            CssBlockChild::Rule(rule) => {
                collect_block_child_comment_spans(
                    view.block_children(rule.declarations),
                    view,
                    out,
                );
            }
            CssBlockChild::Atrule(atrule) => {
                if let Some(block) = &atrule.block {
                    collect_block_child_comment_spans(
                        view.block_children(block.children),
                        view,
                        out,
                    );
                }
            }
            CssBlockChild::Declaration(_) => {}
        }
    }
}

/// Format CSS stylesheet to a string
/// Requires source for blank line preservation and raw value extraction
pub(crate) fn format_css(parsed: ParsedCssRef<'_>, source: &str) -> String {
    let arena = DocArena::for_source(source);
    format_css_in(parsed, source, &arena)
}

/// Format a CSS stylesheet into a caller-provided doc arena (the reuse path).
pub(crate) fn format_css_in(parsed: ParsedCssRef<'_>, source: &str, arena: &DocArena) -> String {
    // The document's line verdict, over the arena-parked table (one warm table across a
    // multi-file driver's files instead of a fresh Vec per file — filled only if a line
    // question falls back to it).
    let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
    format_stylesheet(parsed, source, line_breaks, arena)
}

/// [`format_css_in`] over a document the caller folded ahead of the parse: the line
/// verdict comes from the fold's own pass (`LineBreaks::of_folded`), not a second walk.
pub(crate) fn format_css_folded_in(
    parsed: ParsedCssRef<'_>,
    folded: &FoldedSource<'_>,
    arena: &DocArena,
) -> String {
    let line_breaks = LineBreaks::of_folded(folded, arena.take_line_breaks_scratch());
    format_stylesheet(parsed, folded.text(), line_breaks, arena)
}

/// The shared body of the standalone entry points: register the stylesheet's comments,
/// build the printer on its line table, print, park the table, and write a BOM ahead of a
/// leading content U+FEFF (`tsv_lang::printing::encode_leading_zwnbsp`).
fn format_stylesheet(
    parsed: ParsedCssRef<'_>,
    source: &str,
    line_breaks: LineBreaks<'_>,
    arena: &DocArena,
) -> String {
    let stylesheet = parsed.stylesheet;
    debug_assert!(
        !source.contains('\r'),
        "a format entry point takes CR-folded text (`tsv_lang::printing::normalize_carriage_returns`)"
    );
    // The print-once comment ledger's expectation for this stylesheet — detached comments
    // plus in-block `CssBlockChild::Comment` AST nodes (diagnostic; see
    // `tsv_lang::comment_ledger`).
    #[cfg(feature = "_internal_comment_check")]
    register_stylesheet_comments(parsed, source);

    let mut printer = Printer::new(
        arena,
        source,
        &stylesheet.comments,
        parsed.view,
        line_breaks.table(),
    );
    printer.print_css_nodes(parsed.view.nodes(stylesheet.nodes));
    let output = printer.into_string();
    arena.park_line_breaks_scratch(line_breaks.into_scratch());
    // A content U+FEFF at output byte 0 needs a BOM ahead of it, or the next read strips it.
    printing::encode_leading_zwnbsp(output)
}

/// Embedded CSS formatting into a caller-provided doc arena — the arena-sharing
/// path the Svelte host uses so a `<style>` block reuses the host document's
/// `DocArena` instead of allocating a second whole-host-sized one per block.
///
/// The embedded CSS still renders through its own column-0 render pass to an
/// owned `String`; only the doc-node *storage* is shared. The arena is not
/// reset, so the host's in-flight nodes remain valid, and the CSS's transient
/// nodes are reclaimed at the host driver's next `DocArena::reset()` (between
/// files) like any other island's.
pub(crate) fn format_css_embedded_in(
    parsed: ParsedCssRef<'_>,
    source: &str,
    line_table: LineTable<'_>,
    indent_level: usize,
    host_scan: crate::__private::HostBoundaryScan,
    arena: &DocArena,
) -> String {
    let stylesheet = parsed.stylesheet;
    // Render at the host's final indentation directly (`indent_level` is the
    // printer's starting indent level), mirroring how the `<script>` embed
    // renders the TS doc at `start_indent_level=1`. Structural lines get the
    // wrapper indent from `write_indent` / hardlines; verbatim
    // content (raw at-rule preludes, comment interiors, `Invalid` selector text)
    // is written with no indent, so its embedded newlines stay at column 0 — the
    // same as standalone, matching prettier. This retires the Svelte host's
    // post-hoc line re-indenter, which compounded a preserved newline one indent
    // level per format pass (an F1 non-idempotency; see script_style.rs).
    // The print-once comment ledger's expectation for this stylesheet — detached comments
    // plus in-block `CssBlockChild::Comment` AST nodes (diagnostic; see
    // `tsv_lang::comment_ledger`). The Svelte host's `Root.comments` deliberately excludes
    // `<style>` comments, so this is their only registration.
    #[cfg(feature = "_internal_comment_check")]
    register_stylesheet_comments(parsed, source);

    let mut printer = Printer::with_boundary_scan(
        arena,
        source,
        &stylesheet.comments,
        parsed.view,
        line_table,
        host_scan.holds_boundary_ws,
    );
    printer.indent_level = indent_level;
    printer.print_css_nodes(parsed.view.nodes(stylesheet.nodes));
    printer.into_string()
}
