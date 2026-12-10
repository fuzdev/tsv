// CSS parser - parse CSS content from <style> tags

mod atrules;
pub(crate) use atrules::is_keyframes_atrule;
mod attributes;
mod decl_scan;
mod declarations;
mod pseudo;
mod selectors;
mod value;
pub(crate) use value::operators::is_whole_value_block;

use crate::ast::{Comment, CssNode, CssStores, CssStyleSheet, CssText};
use crate::lexer::{Lexer, Token, TokenKind};
use decl_scan::{ScannedDeclaration, TerminatorKind};
use std::cell::Cell;
use tsv_lang::store::{PoolText, flush_run};
use tsv_lang::{DepthBudget, DepthLimit, Error, NESTING_LIMIT, Span};

pub(crate) struct CssParser<'a> {
    source: &'a str,
    lexer: Lexer<'a>,
    /// The current token. A fresh lex in [`advance`](Self::advance) has the lexer write it
    /// in place (`Lexer::next_token_into`); every other writer assigns a whole token. Read
    /// through [`current_kind`](Self::current_kind), [`current_start`](Self::current_start)
    /// and [`current_end`](Self::current_end), the last two widening its `u32` offsets to the
    /// `usize` every `source` index takes.
    current: Token,
    /// Decoded value for the current token (only set for escaped identifiers), pushed into
    /// the stores' text pool at receipt so it is a `Copy` handle rather than an owned
    /// `String` — the lexer decodes into a reused scratch buffer and the parser copies it
    /// into the pool immediately, so no per-identifier `String` survives.
    current_decoded: Option<PoolText<CssText>>,
    /// One-token lookahead. Holds the raw lexer token; the decoded value of an
    /// escaped peeked identifier stays **parked on the lexer scratch** (claimed at
    /// consume time in `advance`), so this slot carries no decode.
    peek: Option<Token>,
    base_offset: usize, // Offset in full source (when parsing embedded CSS)
    /// True while parsing inside functional pseudo-class arguments (`:is(...)`,
    /// `:not(...)`, an unknown `:foo(...)`), where a bare `<number>`/`<an+b>` token is
    /// an `Nth` simple selector — Svelte's `read_selector` gates its Nth production on
    /// `inside_pseudo_class` the same way, so top-level selectors keep rejecting bare
    /// numbers. Saved/restored around the two selector-list arg arms in `pseudo.rs`.
    pub(crate) in_pseudo_args: bool,
    /// The parse's depth counts against `tsv_lang`'s nesting limit ([`DepthBudget`]),
    /// seeded with the host markup's nesting for a Svelte `<style>`. CSS builds no left
    /// spine, so only the nesting half is used.
    depth: DepthBudget,
    pub(crate) comments: Vec<Comment>,
    /// The stylesheet's stores, which every list and string this parser builds lands in:
    /// each list through its element type's scratch stack, flushed into that type's store as
    /// a run when it closes, and each string in the text pool. Handed to the value parser.
    pub(crate) stores: &'a mut CssStores,
    /// A declaration located and measured speculatively by the rule/declaration
    /// disambiguation scan — its head and its value's facts — for the `parse_declaration`
    /// that immediately follows to take instead of lexing its head and re-walking its value.
    ///
    /// Every disambiguation that reaches a `:` sets or clears it: `decl_scan`'s
    /// `scan_rule_or_declaration` sets it for a declaration and clears it for a rule, and its
    /// `rule_or_declaration_by_tokens` clears it where a byte walk declined. It is keyed on the property's end offset, and
    /// [`take_declaration`](Self::take_declaration) states what the key guards. A `Cell`,
    /// because the scan runs behind `&CssParser` (the disambiguation is a read-only
    /// lookahead).
    speculative_declaration: Cell<Option<(usize, ScannedDeclaration)>>,
    /// The buffer a raw at-rule prelude is built in before its text is copied into the
    /// stores' text pool (`atrules::raw::parse_raw_prelude_content`), reused across the
    /// parse's preludes as the lexer's decode scratch is across its identifiers: the reader
    /// takes it, clears it, and puts it back once the pool holds the text. Its contents
    /// between preludes are stale and never read.
    pub(in crate::parser) prelude_scratch: String,
}

impl<'a> CssParser<'a> {
    pub(crate) fn new(
        source: &'a str,
        base_offset: usize,
        host_nesting: u32,
        stores: &'a mut CssStores,
    ) -> Result<Self, Error> {
        // The lexer scans `source` (the island) but reports errors against the document
        // it sits in, so it carries the same `base_offset` the spans below are shifted by.
        let mut lexer = Lexer::at_offset(source, base_offset);
        let token = lexer.next_token()?;
        let decoded = lexer.decoded_str().map(|s| stores.text.push(s));
        Ok(Self {
            source,
            lexer,
            current: token,
            current_decoded: decoded,
            peek: None,
            base_offset,
            in_pseudo_args: false,
            depth: DepthBudget::at(host_nesting),
            comments: Vec::new(),
            stores,
            speculative_declaration: Cell::new(None),
            prelude_scratch: String::new(),
        })
    }

    /// Record (or clear) the declaration the disambiguation scan located, keyed on the end of
    /// its property — see [`take_declaration`](Self::take_declaration).
    pub(in crate::parser) fn stash_declaration(
        &self,
        scanned: Option<(usize, ScannedDeclaration)>,
    ) {
        self.speculative_declaration.set(scanned);
    }

    /// Take the stashed declaration, but only if it was located from the property ending at
    /// `property_end`.
    ///
    /// The key guards ORDER, not content: a stash is taken only by the `parse_declaration`
    /// that immediately follows the disambiguation of the same property, and an entry located
    /// from any other property is never reused. Content needs no guard — the stash is a pure
    /// function of the source and its key (the byte scan reads nothing else), so even a stale
    /// entry carrying this key would hold exactly this declaration's head and facts. The parse
    /// does move backwards ([`rewind_to`](Self::rewind_to)), but never back across a stashed
    /// key: its callers undo an at-rule prelude's trial parse (a `selector()` argument in a
    /// condition query — `@supports`, `@import supports()`, `@container` — or a
    /// `@custom-selector` list), which parses selectors and never a block child, so no rewound
    /// region holds a declaration or reaches the disambiguation.
    ///
    /// A byte-located head — taken from here, or located by `parse_declaration` itself on a
    /// miss — is trusted as it stands in release; only the debug oracle re-lexes it. That is
    /// sound because the byte head (`decl_scan::scan_declaration_head_bytes`) accepts nothing
    /// the token head could read another way: ASCII whitespace, terminated comments and the
    /// `:`, with the value's first byte ASCII or end-of-source. Everything else declines to
    /// the token head.
    pub(in crate::parser) fn take_declaration(
        &self,
        property_end: usize,
    ) -> Option<ScannedDeclaration> {
        match self.speculative_declaration.take() {
            Some((key, scanned)) if key == property_end => Some(scanned),
            _ => None,
        }
    }

    /// The current token's source text, pushed into the stores' text pool: for a node that
    /// keeps the token's verbatim spelling as text of its own.
    ///
    /// `inline(always)`: LLVM declines plain `#[inline]` here, and the out-of-line copy is a
    /// call on every verbatim-text token, its body two loads, a slice whose boundary checks
    /// are cold edges, and the pool push. Forced in, each caller absorbs the call and its
    /// argument setup.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(crate) fn push_current_value(&mut self) -> PoolText<CssText> {
        let source = self.source;
        self.stores
            .text
            .push(&source[self.current_start()..self.current_end()])
    }

    /// Copy the lexer's just-produced decoded value (escaped identifiers only) into the
    /// stores' text pool, yielding a `Copy` handle. The lexer decodes into a reused scratch
    /// that the next lex overwrites, so this runs immediately after each lex; `None` for the
    /// common escape-free token. One copy into the pool, the only one the parser keeps on
    /// the escape path.
    ///
    /// Only the test inlines; the copy is [`CssParser::copy_decoded_to_pool`]'s. Inlined,
    /// the pool push and its `memcpy` call kept callee-saved registers live in
    /// [`CssParser::advance`], which then saved and restored them on every token.
    #[inline]
    fn decoded_to_pool(&mut self) -> Option<PoolText<CssText>> {
        if self.lexer.decoded_str().is_some() {
            self.copy_decoded_to_pool()
        } else {
            None
        }
    }

    /// [`CssParser::decoded_to_pool`]'s copy, for the rare token that decoded an escape.
    /// It hands back the handle alone, which returns in registers.
    #[cold]
    #[inline(never)]
    fn copy_decoded_to_pool(&mut self) -> Option<PoolText<CssText>> {
        let text = &mut self.stores.text;
        self.lexer.decoded_str().map(|s| text.push(s))
    }

    /// Add a comment to the comments Vec
    pub(crate) fn add_comment(&mut self, comment: Comment) {
        self.comments.push(comment);
    }

    /// Build a `Comment` for the current block-comment token, delimiters excluded
    /// from `content_span`. Does not advance — callers decide whether to register it
    /// (`register_current_comment`) or consume and return it (`parse_block_comment`).
    fn build_current_comment(&self) -> Comment {
        debug_assert!(matches!(self.current_kind(), TokenKind::Comment));
        // Content excludes the `/* */` delimiters; recovered on demand as a
        // source slice rather than copied.
        let multiline = Comment::content_is_multiline(
            true,
            &self.source[self.current_start() + 2..self.current_end() - 2],
        );
        let comment = Comment {
            content_span: Span {
                start: self.span_pos(self.current_start() + 2),
                end: self.span_pos(self.current_end() - 2),
            },
            is_block: true,
            multiline,
            span: Span {
                start: self.span_pos(self.current_start()),
                end: self.span_pos(self.current_end()),
            },
            from_template_reader: false,
            owned_by_node: false,
        };
        comment.debug_assert_span_len();
        comment
    }

    /// Register the current token as a comment.
    /// Assumes current token is a Comment. Extracts content without `/* */` delimiters.
    pub(crate) fn register_current_comment(&mut self) {
        let comment = self.build_current_comment();
        self.add_comment(comment);
    }

    // `inline(never)`: with the escape copy out of line the body is small enough to
    // inline into every parse function that consumes a token, and each copy brings the
    // lexer call's spills into its caller's frame — in `parse_atrule`,
    // `parse_complex_selector`, `parse_selector_list_with`, `parse_rule` and
    // `parse_declaration`, which sit on the recursive path. One shared body keeps those frames as they are.
    #[inline(never)]
    pub(crate) fn advance(&mut self) -> Result<(), Error> {
        // The token comes either from the lookahead slot (lexed during a prior
        // `peek_kind()`) or fresh from the lexer. In both cases the decoded escape
        // value of the most-recently-lexed token is parked on the lexer's scratch and
        // copied into the pool below — for the peeked token nothing re-lexes between the
        // peek and this consume, so the scratch is still intact. Without this copy a
        // peeked-then-consumed escaped identifier would silently lose its decode and
        // fall back to the verbatim slice. Near-free: `decoded_str` is `None` for the
        // common no-escape token, so `decoded_to_pool` writes nothing.
        match self.peek.take() {
            Some(token) => self.current = token,
            // Lexed straight into the current slot (`&mut self.current` is disjoint from
            // `&mut self.lexer`), so no intermediate token is returned and re-scattered.
            None => self.lexer.next_token_into(&mut self.current)?,
        }
        self.current_decoded = self.decoded_to_pool();
        Ok(())
    }

    /// Make a declaration value's terminator the current token, without lexing it.
    ///
    /// The counterpart to a scan that ran ahead of the parser: the value's boundary scan
    /// walks bytes to its terminator, and in stopping there it already established which
    /// token that is. Re-lexing the byte would only re-derive the kind and the extent that
    /// [`TerminatorKind`] already pins, so seat the token directly and leave the lexer just
    /// past it, exactly where `advance()` would have. Any lookahead is dropped: it was
    /// lexed from before the jump.
    ///
    /// Under debug the terminator is re-lexed and checked against the seated token, so the
    /// test suite re-proves that a construction still agrees with the lexer it replaces.
    pub(in crate::parser) fn seat_at_terminator(
        &mut self,
        terminator: usize,
        terminator_kind: TerminatorKind,
    ) {
        let (kind, width) = terminator_kind.token();
        let end = terminator + width;

        #[cfg(debug_assertions)]
        {
            let mut probe = Lexer::at_offset(self.source(), self.base_offset);
            probe.seek(terminator);
            let relexed = probe.next_token();
            assert!(
                relexed.as_ref().is_ok_and(|token| token.kind == kind
                    && token.start as usize == terminator
                    && token.end as usize == end),
                "seated terminator disagreed with the lexer at {terminator}: seated \
                 {kind:?} [{terminator}, {end}), lexer said {relexed:?}"
            );
        }

        self.peek = None;
        // `seek` also drops the lexer's parked decode — a `;` / `}` / EOF never carries one.
        self.lexer.seek(end);
        self.current = Token {
            kind,
            start: terminator as u32,
            end: end as u32,
        };
        self.current_decoded = None;
    }

    /// Byte length of the boundary whitespace run at the head of the current token, or `0`.
    ///
    /// The non-consuming half of [`skip_boundary_whitespace`](Self::skip_boundary_whitespace),
    /// split out so its step loop reads as "measure the run, then step it" rather than doing
    /// both in one expression. Two other readers take the measurement without the step:
    /// [`step_boundary_trivia_registering_comments`](Self::step_boundary_trivia_registering_comments),
    /// which reports whether a run was among what it skipped, and the compound chain loop in
    /// `parser/selectors.rs` — `read_selector` runs `allow_comment_or_whitespace` after
    /// **every** simple selector, so a run standing there ends the compound, and the step is
    /// `parse_combinator`'s, which turns the same run into the descendant combinator that
    /// replaces the break.
    pub(in crate::parser) fn boundary_run_len(&self) -> usize {
        if !self.at_non_ascii_identifier() {
            return 0;
        }
        crate::whitespace::boundary_prefix_len(
            &self.source[self.current_start()..self.current_end()],
        )
    }

    /// Step over `parseCss`'s `allow_whitespace()` — whose class is JS `\s`
    /// ([`tsv_lang::is_js_whitespace`]) and therefore includes every code point at or above
    /// U+00A0 that the lexer has just read as the head of an identifier, alongside the
    /// ordinary whitespace the lexer does tokenize.
    ///
    /// The two readings are both right and only position separates them. `read_identifier`
    /// takes `<NBSP>`, every `Zs`, `<LS>`, `<PS>` and `<ZWNBSP>` as identifier content —
    /// correct inside a value (`css/values/boundary_nonascii_space_prettier_divergence` pins
    /// exactly that) and correct for a name glued to its `.` / `#` / `:` / `|` / `@` sigil,
    /// or to the END of a name (`[a<NBSP>]`, `.a<NBSP>b` — one name on both sides), where
    /// Svelte reaches `read_identifier` with no skip in front of it. At a **boundary** the
    /// skip runs first and the same character is a separator. Only the parser knows which it
    /// is at, which is why this lives here and not in the lexer: putting the class there
    /// changed values and the BOM too.
    ///
    /// The boundaries are one per position `parseCss`'s two skips occupy, and the callers are
    /// the enumeration: a selector-list start and each `,` (`parser/selectors.rs`), each child
    /// of a stylesheet / style-rule / at-rule block (via `skip_html_comment_markers` and
    /// `parse_block_comment`), the **compound break** after every simple selector and a
    /// combinator's two gaps — the one before its symbol and the one after it, comments
    /// included (`parse_combinator` / `parse_explicit_combinator` / `skip_combinator_gap`) —
    /// a pseudo-argument list's start and its `)` (`parser/pseudo.rs`), the attribute
    /// selector's `[`, name, matcher→value, value→flags and flags→`]` gaps
    /// (`parser/attributes.rs`), and a declaration's property→colon gap
    /// (`skip_boundary_whitespace_and_comments`). A declaration's VALUE is not among them —
    /// `read_value` scans it raw, so the run is content there — and neither is the tail of a
    /// bare attribute value or of a case flag, where the run ends a token the lexer read
    /// longer (`parser/attributes.rs`, `boundary_prefix_len`'s twin `boundary_split_offset`).
    ///
    /// Each of those is also a position the PRINTER owes the run back at — see
    /// `Printer::gap_boundary_ws` and `Printer::write_head_boundary_ws`. Adding a caller here
    /// without adding the restore there trades a graceful over-rejection for content loss.
    ///
    /// ⚠️ The compound break is the one boundary that also needs a *replacement*:
    /// `read_selector` ends the compound and `read_combinator` turns the same run into a
    /// descendant combinator, so the break and the combinator have to land together — doing
    /// only the break makes `&<NBSP>b` and `*<NBSP>b` parse errors.
    ///
    /// This is the **whole** `allow_whitespace()`, not the non-ASCII half: it skips ordinary
    /// whitespace tokens too, and loops, because a boundary run is one run however its
    /// members are spelled. `<NBSP><SP>` is a single `allow_whitespace()` to `parseCss`;
    /// stepping only the non-ASCII half leaves an ASCII gap standing where a name is due,
    /// which moved every offset captured after it and made `[<NBSP> a]` and `a ><NBSP> b`
    /// parse **errors** on input canonical accepts. So callers use this in place of
    /// [`skip_whitespace`](Self::skip_whitespace) at a boundary rather than beside it.
    ///
    /// ⚠️ It stops **on** a comment, exactly where the plain skip does. That is what keeps
    /// the disposition of a comment with its juncture — the stylesheet body registers one,
    /// a block pushes it as a child, a selector list has its own rule — and it is why the
    /// call belongs at the top of those loops rather than after their comment arm: a run
    /// stepped later lands the cursor on a comment the arm has already been passed, where
    /// the block's stray-token arm rejects it — a valid comment refused.
    ///
    /// ⚠️ `<NEL>` (U+0085) is no member: `White_Space` to Rust and **not** JS `\s`, so it is
    /// identifier content like every other C1 control, which a selector's name refuses
    /// ([`selector_name_end`](Self::selector_name_end)).
    ///
    /// Inline where it provably answers nothing: the head asks only whether the current token
    /// could open a run at all ([`may_open_boundary_run`](Self::may_open_boundary_run)), and
    /// off any token that could not, the loop's first pass changes no state — its
    /// `skip_whitespace` steps nothing off a non-whitespace token and `boundary_run_len` is `0`
    /// off anything but a non-ASCII-headed identifier. Most asks land on a token that is
    /// neither, and those pay a compare or two instead of a call into the loop.
    #[inline]
    pub(in crate::parser) fn skip_boundary_whitespace(&mut self) -> Result<(), Error> {
        if !self.may_open_boundary_run() {
            return Ok(());
        }
        self.step_boundary_run()
    }

    /// Whether the current token could open a boundary run: a whitespace token, or an
    /// identifier whose head byte is non-ASCII — the only tokens
    /// [`skip_boundary_whitespace`](Self::skip_boundary_whitespace)'s step loop can move off.
    #[inline]
    fn may_open_boundary_run(&self) -> bool {
        self.check(TokenKind::Whitespace) || self.at_non_ascii_identifier()
    }

    /// Whether the current token is an identifier whose head byte is non-ASCII — the only
    /// token [`boundary_run_len`](Self::boundary_run_len) measures a run in.
    ///
    /// Every member of the run's class is non-ASCII, so an ASCII head byte settles the
    /// question before the `str` range index in [`boundary_run_len`](Self::boundary_run_len)
    /// (two char-boundary checks) and before any decode. Asked of every IDENTIFIER token at
    /// every juncture — the densest token in a stylesheet — where the answer is `false` in
    /// every document that holds no member at all.
    #[inline]
    fn at_non_ascii_identifier(&self) -> bool {
        self.check(TokenKind::Identifier)
            && !self.source.as_bytes()[self.current_start()].is_ascii()
    }

    /// The step loop behind [`skip_boundary_whitespace`](Self::skip_boundary_whitespace)'s
    /// inline head, reached only once the current token could open a run.
    #[inline(never)]
    fn step_boundary_run(&mut self) -> Result<(), Error> {
        loop {
            self.skip_whitespace()?;
            let run = self.boundary_run_len();
            if run == 0 {
                return Ok(());
            }
            let at = self.current_start() + run;
            if at != self.current_end() {
                // Any lookahead was lexed from past this token and is void once the cursor
                // moves (`resume_at` drops it on the other arm).
                self.peek = None;
                // A token follows the run inside this same token: re-read from past it.
                // `token_at` runs the WHOLE dispatch, not `read_identifier` — the run glues to
                // a digit as readily as to a letter, so `{<NBSP>0%` must come back a
                // `<percentage-token>` and not an identifier.
                self.current = self.lexer.token_at(at)?;
                self.current_decoded = self.decoded_to_pool();
                return Ok(());
            }
            // The whole identifier was the run — there is no name here at all. Consume it
            // and ask again from the top: the two classes can alternate any number of times
            // inside one run, and the loop's own leading skip is what steps the ASCII half.
            self.resume_at(at)?;
        }
    }

    /// The whole of `parseCss`'s `allow_comment_or_whitespace` bar its `<!--` arm: step the
    /// boundary run, register a `/* */` comment, and go round again.
    ///
    /// [`skip_boundary_whitespace`](Self::skip_boundary_whitespace) deliberately stops **on**
    /// a comment, leaving each juncture's own arm to decide that comment's disposition. Where
    /// the disposition is simply *register it for the printer*, that arm is this loop, and
    /// spelling it as `skip_boundary_whitespace` + a one-shot
    /// `skip_whitespace_registering_comments` is the bug: the plain skip past the comment
    /// cannot step a boundary run, so a run **behind** a comment stands where a name, a `,`
    /// or a `{` is due. `a /* c */<NBSP>, b` and `a /* c */<NBSP>{` were parse errors on input
    /// canonical accepts, and `:is(b /* c */<NBSP>)` silently DROPPED its selector — the
    /// juncture is one run of trivia to `parseCss`, however its whitespace and comments
    /// interleave, so the reader has to loop like it does.
    ///
    /// The `<!--` arm stays with [`skip_html_comment_markers`](Self::skip_html_comment_markers),
    /// which is a superset of this at the three junctures that admit a legacy marker.
    ///
    /// Returns whether whitespace was among what it skipped — the boundary-aware reading of
    /// the same question [`skip_whitespace_registering_comments`](Self::skip_whitespace_registering_comments)
    /// answers, and the right one for the caller that asks it (the attribute selector's
    /// name→`|` gap): the run is `allow_whitespace()` material there too, so `[svg <NBSP>|a]`
    /// separates a `<wq-name>`'s components exactly as `[svg |a]` does.
    ///
    /// Inline where it answers nothing, like `skip_boundary_whitespace`: a token that could
    /// open no boundary run ([`may_open_boundary_run`](Self::may_open_boundary_run)) and is not
    /// a comment is where the loop's first pass sees no whitespace, steps nothing and returns,
    /// so the head answers `false` before the call into the outlined loop.
    #[inline]
    pub(in crate::parser) fn skip_boundary_whitespace_registering_comments(
        &mut self,
    ) -> Result<bool, Error> {
        if !self.may_open_boundary_run() && !self.check(TokenKind::Comment) {
            return Ok(false);
        }
        self.step_boundary_trivia_registering_comments()
    }

    /// The loop behind
    /// [`skip_boundary_whitespace_registering_comments`](Self::skip_boundary_whitespace_registering_comments)'s
    /// inline head, reached only once the current token could open a boundary run or is a
    /// comment.
    #[inline(never)]
    fn step_boundary_trivia_registering_comments(&mut self) -> Result<bool, Error> {
        let mut saw_whitespace = false;
        loop {
            saw_whitespace |= self.check(TokenKind::Whitespace) || self.boundary_run_len() > 0;
            self.skip_boundary_whitespace()?;
            if !matches!(self.current_kind(), TokenKind::Comment) {
                return Ok(saw_whitespace);
            }
            self.register_current_comment();
            self.advance()?;
        }
    }

    /// Peek at the next token's kind without consuming it. Returns the kind by
    /// value (`TokenKind` is `Copy`) — like `tsv_ts`'s `peek_kind`, not a borrow of
    /// `self`. Result is cached so repeated peeks are efficient. (Named `peek_kind`,
    /// not `peek`, to match `tsv_ts` and avoid shadowing the `peek` field.)
    pub(crate) fn peek_kind(&mut self) -> Result<TokenKind, Error> {
        if let Some(token) = &self.peek {
            return Ok(token.kind);
        }
        // Lexed straight into the lookahead slot, as `advance` lexes into the current one.
        // A failed lex leaves the slot empty, as it found it.
        let slot = self.peek.insert(Token {
            kind: TokenKind::Eof,
            start: 0,
            end: 0,
        });
        if let Err(err) = self.lexer.next_token_into(slot) {
            self.peek = None;
            return Err(err);
        }
        Ok(slot.kind)
    }

    /// [`peek_kind`](Self::peek_kind), kept out of line — for a caller inlined into a frame
    /// that recursion stacks, where the lex `peek_kind` inlines would grow that frame.
    #[inline(never)]
    pub(crate) fn peek_kind_outlined(&mut self) -> Result<TokenKind, Error> {
        self.peek_kind()
    }

    /// Peek past a run of `/* */` comments — and **only** comments — to the next
    /// token's kind, without consuming anything.
    ///
    /// The comments-only twin of [`Self::peek_past_boundary_whitespace`], for the selector
    /// positions where a comment is inter-token trivia but a `<whitespace-token>` is
    /// forbidden by the grammar: the components of a `<wq-name>` (`svg/* c */|rect`) and
    /// of an `<attr-matcher>` (`[attr~/* c */='value']`). Skipping whitespace here would
    /// widen the accepted grammar, not just the trivia.
    ///
    /// Answers from the cached [`Self::peek_kind`] slot whenever the very next token is
    /// not a comment, which is every type selector in a real stylesheet: the temp-lexer
    /// walk below caches nothing, so taking it unconditionally would re-lex that token
    /// again at the following `advance()`.
    pub(crate) fn peek_past_comments(&mut self) -> Result<TokenKind, Error> {
        let next = self.peek_kind()?;
        if !matches!(next, TokenKind::Comment) {
            return Ok(next);
        }
        let (_, mut temp_lexer) = self.lookahead_lexer();
        loop {
            let token = temp_lexer.next_token()?;
            if !matches!(token.kind, TokenKind::Comment) {
                return Ok(token.kind);
            }
        }
    }

    /// Peek past a run of trivia as `allow_comment_or_whitespace` sees it — comments,
    /// whitespace tokens, **and** the boundary run hiding at the head of an identifier — to
    /// the kind of the next real token. A temporary lexer from the current token's end, so
    /// parser state (the `peek` slot included) is untouched.
    ///
    /// For the lookaheads that ask "what does this gap lead to?" and act on the answer: the
    /// two selector ones — whether a gap comment continues the selector, and whether a
    /// comment sits before a `,` — and the declaration-vs-rule disambiguation's token walk
    /// (`decl_scan::identifier_child_is_rule`, behind its ASCII byte walk). Each was reading a
    /// `<NBSP>` in the gap as an identifier — a selector start, a non-comma, the token that
    /// should have been a `:` — and so classified `a /* c */<NBSP>{` as a descendant
    /// combinator, `a /* c */<NBSP>, b` as a list that had ended, and `a { color <NBSP>: red }`
    /// as a nested rule. A lookahead whose whitespace class is narrower than the skip it
    /// predicts is the same defect as one wider than the lexer's.
    pub(crate) fn peek_past_boundary_whitespace(&self) -> Result<TokenKind, Error> {
        let (remaining, mut temp_lexer) = self.lookahead_lexer();
        loop {
            let token = temp_lexer.next_token()?;
            match &token.kind {
                TokenKind::Comment | TokenKind::Whitespace => continue,
                TokenKind::Identifier => {
                    let text = &remaining[token.start as usize..token.end as usize];
                    let run = crate::whitespace::boundary_prefix_len(text);
                    if run == 0 {
                        return Ok(token.kind);
                    }
                    let at = token.start as usize + run;
                    if at == token.end as usize {
                        // The whole identifier was run; the trivia may continue past it.
                        temp_lexer.seek(at);
                        continue;
                    }
                    // A real token starts inside this one, and it cannot itself be trivia
                    // (the identifier lexer would not have consumed whitespace or a `/*`).
                    return Ok(temp_lexer.token_at(at)?.kind);
                }
                _ => return Ok(token.kind),
            }
        }
    }

    /// A temporary lexer seated at the current token's end, with the source it reads from —
    /// the seam the `peek_past_*` lookaheads and the selector compound scan spell, so parser
    /// state (the `peek` slot included) is untouched.
    pub(in crate::parser) fn lookahead_lexer(&self) -> (&'a str, Lexer<'a>) {
        let remaining = &self.source()[self.current_end()..];
        let lexer = Lexer::at_offset(remaining, self.base_offset + self.current_end());
        (remaining, lexer)
    }

    /// Advance past a run of `/* */` comments — and **only** comments — registering each
    /// into `self.comments`.
    ///
    /// The consuming counterpart of [`Self::peek_past_comments`], with the same reason for
    /// leaving whitespace alone. Registration (rather than
    /// [`Self::skip_boundary_whitespace_and_comments`]'s drop) is what lets the printer
    /// re-emit the comment at its authored position.
    pub(crate) fn register_and_skip_comments(&mut self) -> Result<(), Error> {
        while matches!(self.current_kind(), TokenKind::Comment) {
            self.register_current_comment();
            self.advance()?;
        }
        Ok(())
    }

    pub(crate) fn check(&self, kind: TokenKind) -> bool {
        self.current_kind() == kind
    }

    /// True at the end of an at-rule prelude: a block `{`, a statement `;`, or EOF.
    /// The shared stop condition for the prelude-consuming loops.
    pub(crate) fn at_prelude_end(&self) -> bool {
        matches!(
            self.current_kind(),
            TokenKind::LeftBrace | TokenKind::Semicolon | TokenKind::Eof
        )
    }

    pub(crate) fn expect(&mut self, kind: TokenKind) -> Result<(), Error> {
        if !self.check(kind) {
            return Err(self.error_expected_found(&kind.to_string()));
        }
        self.advance()
    }

    /// Expect a token and capture its end position before advancing.
    /// Used for nodes whose span should end at the delimiter token.
    pub(crate) fn expect_and_capture(&mut self, kind: TokenKind) -> Result<u32, Error> {
        if !self.check(kind) {
            return Err(self.error_expected_found(&kind.to_string()));
        }
        let end = self.span_pos(self.current_end());
        self.advance()?;
        Ok(end)
    }

    /// Whether any identifier lexed so far holds an unescaped C1 control — the gate ahead of
    /// the two names that end at one.
    #[inline]
    pub(in crate::parser) fn names_hold_control(&self) -> bool {
        self.lexer.names_hold_control()
    }

    /// The current identifier's end, as the end of a SELECTOR's name — an error where it holds
    /// an unescaped C1 control, which `parseCss`'s `read_identifier` ends a name at and no
    /// juncture then steps ([`first_control`](crate::lexer::first_control)).
    #[inline]
    pub(in crate::parser) fn selector_name_end(&self) -> Result<u32, Error> {
        if self.names_hold_control() {
            self.refuse_control_in_name()?;
        }
        Ok(self.span_pos(self.current_end()))
    }

    /// [`selector_name_end`](Self::selector_name_end) past its gate.
    #[cold]
    #[inline(never)]
    fn refuse_control_in_name(&self) -> Result<(), Error> {
        match crate::lexer::first_control(self.current_value()) {
            Some(_) => Err(self.error_expected("selector name")),
            None => Ok(()),
        }
    }

    pub(crate) fn skip_whitespace(&mut self) -> Result<(), Error> {
        while self.check(TokenKind::Whitespace) {
            self.advance()?;
        }
        Ok(())
    }

    /// Step the property→colon gap of a declaration: boundary whitespace and comments,
    /// **dropping** the comments.
    ///
    /// A comment skipped here never reaches `self.comments`, so the printer's
    /// `comments_to_emit_in_range` lookups cannot reconstruct it — in any gap the printer
    /// rebuilds from the AST (rather than emitting verbatim source), that is
    /// silent content loss. Use `skip_whitespace_registering_comments` in those
    /// positions; this variant is only safe where the skipped range is re-emitted
    /// verbatim or comments are recovered by other means: its one caller is the declaration
    /// property→colon gap, reconstructed by the svelte-compat property split.
    ///
    /// Boundary-aware, because that gap is an `allow_whitespace()` juncture: `read_declaration`
    /// ends the property with `read_until(/[\s:]/)` — JS `\s`, so a `<NBSP>` ends the name
    /// there exactly as a space does — and skips to the colon. The lexer read the run as an
    /// identifier (`color <NBSP>: red`), and the plain skip left it standing where the `:`
    /// was due. Looped like `skip_boundary_whitespace_registering_comments`, since a run may
    /// sit on either side of a comment in the gap (`color /* c */<NBSP>: red`).
    ///
    /// Returns whether any comment was skipped — the declaration property→colon
    /// gap uses this to fold into `CssDeclaration::has_block_comment` without a
    /// re-scan.
    pub(crate) fn skip_boundary_whitespace_and_comments(&mut self) -> Result<bool, Error> {
        let mut saw_comment = false;
        loop {
            self.skip_boundary_whitespace()?;
            if !matches!(self.current_kind(), TokenKind::Comment) {
                return Ok(saw_comment);
            }
            saw_comment = true;
            self.advance()?;
        }
    }

    /// Skip whitespace and **register** any comments encountered into `self.comments`.
    ///
    /// Used by structured preludes (e.g. `@import`) where comments are valid between
    /// the parsed tokens and must survive for the printer to reconstruct, even though
    /// they're stripped from the public-AST prelude string (matching Svelte). Unlike
    /// `skip_boundary_whitespace_and_comments`, this preserves the comments rather than
    /// dropping them.
    ///
    /// ⚠️ **Not the one to reach for at a SELECTOR juncture** — an at-rule prelude is a raw
    /// scan to `parseCss` (`read_value`), so the boundary class does not apply there, which is
    /// what leaves this variant a legitimate spelling rather than a leftover. Its callers are
    /// now exactly the at-rule preludes (`parser/atrules/preludes.rs`), and a new caller
    /// anywhere else is the question this warning exists for. Where
    /// `parseCss` would have run an `allow_whitespace()` first, the run has to be stepped
    /// too: use
    /// [`skip_boundary_whitespace_registering_comments`](Self::skip_boundary_whitespace_registering_comments),
    /// which is this loop plus that step and answers the same `bool`.
    ///
    /// Returns whether a `<whitespace-token>` was among what it skipped — the boundary twin
    /// generalizes that answer to "whitespace at this juncture", boundary members included.
    pub(crate) fn skip_whitespace_registering_comments(&mut self) -> Result<bool, Error> {
        let mut saw_whitespace = false;
        loop {
            if self.check(TokenKind::Whitespace) {
                saw_whitespace = true;
                self.advance()?;
            } else if matches!(self.current_kind(), TokenKind::Comment) {
                self.register_current_comment();
                self.advance()?;
            } else {
                break;
            }
        }
        Ok(saw_whitespace)
    }

    /// Abandon a speculative parse: reposition at `pos` (a `source`-relative byte
    /// offset) and re-lex from there, discarding every comment registered since
    /// `comments_len`.
    ///
    /// Both halves are the operation — a rewind that keeps the registrations would
    /// leave phantom entries in `self.comments` for a region the caller is about to
    /// re-read, and the printer's `comments_to_emit_in_range` lookups are keyed on
    /// source position, not on which attempt produced them, so a comment inside the
    /// abandoned region would print twice. Take the snapshot with
    /// `self.comments.len()` **before** the trial call.
    ///
    /// Clearing `peek` is likewise not optional: a lookahead lexed from the
    /// abandoned position would otherwise be consumed by the next `advance`.
    pub(in crate::parser) fn rewind_to(
        &mut self,
        pos: usize,
        comments_len: usize,
    ) -> Result<(), Error> {
        self.comments.truncate(comments_len);
        self.peek = None;
        self.lexer.seek(pos);
        self.advance()
    }

    /// Re-seat the parser at `pos`, making the token that begins there current.
    ///
    /// For a reader that established a position by scanning source AHEAD of the token
    /// stream — the `:nth-*()` An+B scanner (`nth_arg_terminator`) and Svelte's `Nth`
    /// production (`match_nth_value`) — whose stopping point can fall inside the current
    /// token: a boundary run is name content to `read_identifier`, so `1<NBSP>of` is one
    /// dimension token and `of<NBSP>b` one identifier, and no sequence of `advance` calls
    /// lands on the `of` in the first or past it in the second. The boundary skip's own
    /// whole-token arm, the CDO/CDC marker skip, and the attribute selector's value and
    /// case-flag readers (through [`advance_from`](Self::advance_from)) re-seat the same way.
    /// Only ever moves forward, so unlike [`rewind_to`](Self::rewind_to) every comment
    /// registered so far stands; any lookahead was lexed from before the jump and is dropped.
    pub(in crate::parser) fn resume_at(&mut self, pos: usize) -> Result<(), Error> {
        debug_assert!(
            pos >= self.current_start(),
            "resume_at moves forward only ({pos} < {})",
            self.current_start()
        );
        self.peek = None;
        // `seek` also drops the lexer's parked decode, which belonged to the token left behind.
        self.lexer.seek(pos);
        self.advance()
    }

    /// Make current the token that begins at `end`: the current token's own end, a split
    /// INSIDE it that a reader established by scanning the token's source — the attribute
    /// selector's value and case flag, which `parseCss` ends before the lexer does — or a
    /// point PAST it that a reader extended the token to (a wildcard custom-property name,
    /// `declarations::extend_wildcard_name`).
    ///
    /// The whole-token case is a plain [`advance`](Self::advance), which keeps a cached
    /// lookahead; a split or an extension re-seats through [`resume_at`](Self::resume_at), which
    /// drops it.
    pub(in crate::parser) fn advance_from(&mut self, end: usize) -> Result<(), Error> {
        if end == self.current_end() {
            self.advance()
        } else {
            self.resume_at(end)
        }
    }

    /// Skip a run of legacy HTML-comment markers `<!-- ... -->` (CDO/CDC) at a
    /// stylesheet statement or selector-list boundary, mirroring Svelte `parseCss`'s
    /// `allow_comment_or_whitespace`. The whole span — **including any CSS between the
    /// markers** — is discarded (no AST node), diverging from the CSS Syntax spec
    /// (where `<!--`/`-->` are independent no-op tokens and content between them parses
    /// as ordinary CSS); tsv matches `parseCss`. See `../../docs/conformance_svelte.md`
    /// §CSS Compat Behaviors.
    ///
    /// Recognized only where the current token begins `<!--`, so a bare `<` (a
    /// container-query range operator) is untouched, and `<!--`/`-->` in value or
    /// at-rule-prelude position stay raw text — those readers scan raw and never call
    /// this, so a `;`/`{` between the markers there stays significant, matching
    /// `parseCss`. Unterminated (`-->` missing) is an error, like Svelte's
    /// `eat('-->', true)`.
    ///
    /// Skips leading whitespace itself, so it is a self-sufficient drop-in at any
    /// boundary (the `<!--`-preceding whitespace need not already be consumed) — and it
    /// skips it through [`skip_boundary_whitespace`](Self::skip_boundary_whitespace),
    /// because every call site of this is an `allow_comment_or_whitespace` juncture, which
    /// is where the two whitespace classes are one class. Does **not** handle `/* */`
    /// comments — their disposition (register vs. push as a block child) is context-specific
    /// and stays with each call site, which is precisely why the boundary run has to be
    /// stepped *here*, before that site's comment arm, rather than after it.
    ///
    /// Inline where it answers nothing, like `skip_boundary_whitespace`: a token that could
    /// open no boundary run ([`may_open_boundary_run`](Self::may_open_boundary_run)) and is not
    /// a `<` leaves the boundary skip nothing to step and the marker loop nothing to match, so
    /// the head returns before the call into the outlined loop.
    #[inline]
    pub(crate) fn skip_html_comment_markers(&mut self) -> Result<(), Error> {
        if !self.may_open_boundary_run() && !self.check(TokenKind::LessThan) {
            return Ok(());
        }
        self.step_html_comment_markers()
    }

    /// The loop behind [`skip_html_comment_markers`](Self::skip_html_comment_markers)'s inline
    /// head, reached only once the current token could open a boundary run or a marker.
    #[inline(never)]
    fn step_html_comment_markers(&mut self) -> Result<(), Error> {
        self.skip_boundary_whitespace()?;
        while self.check(TokenKind::LessThan)
            && self.source[self.current_start()..].starts_with("<!--")
        {
            // Scan raw for the required `-->` terminator — trivia-unaware, exactly like
            // Svelte's `read_until(/-->/)`: a `-->` inside a string/comment between the
            // markers still ends the span. ASCII, so a plain byte scan is boundary-safe.
            let bytes = self.source.as_bytes();
            let mut i = self.current_start() + 4; // past `<!--`
            let after = loop {
                if bytes[i..].starts_with(b"-->") {
                    break i + 3;
                }
                if i >= bytes.len() {
                    return Err(self.error_msg("Unterminated HTML comment"));
                }
                i += 1;
            };
            self.resume_at(after)?;
            self.skip_boundary_whitespace()?;
        }
        Ok(())
    }

    /// Get the current token's value from source (for most tokens)
    #[inline]
    pub(crate) fn current_value(&self) -> &str {
        &self.source[self.current_start()..self.current_end()]
    }

    /// Get the current identifier's resolved text.
    ///
    /// Returns the decoded value when the identifier contained escapes, otherwise
    /// the verbatim source slice (the no-escape common case, where the lexer keeps
    /// `current_decoded` `None` to avoid an allocation). Only meaningful when the
    /// current token is an `Identifier`; for other tokens it returns the raw token
    /// slice, so callers gate on the kind first (as they already did).
    #[inline]
    pub(crate) fn current_identifier(&self) -> &str {
        match self.current_decoded {
            Some(decoded) => self.stores.text.get(decoded),
            None => self.current_value(),
        }
    }

    /// Whether the current identifier's resolved text begins `--` — a custom property's name
    /// (css-variables-1 §2) — asked of [`current_identifier`](Self::current_identifier)'s own
    /// text: the decode where the identifier held an escape, else its source bytes, read as
    /// bytes so the common name pays no `str` slice's char-boundary checks. Only meaningful
    /// when the current token is an `Identifier`.
    #[inline]
    pub(in crate::parser) fn current_identifier_is_custom_property(&self) -> bool {
        match self.current_decoded {
            Some(decoded) => self.stores.text.get(decoded).starts_with("--"),
            None => self
                .source
                .as_bytes()
                .get(self.current_start()..self.current_end())
                .is_some_and(|raw| raw.starts_with(b"--")),
        }
    }

    /// The current identifier's resolved text as a pool handle, for callers that store it
    /// as a node field. When the identifier was escaped the decoded value is already in the
    /// pool (`current_decoded`), so its handle is returned directly — no second copy;
    /// otherwise the verbatim source slice is pushed.
    #[inline]
    pub(crate) fn current_identifier_in_pool(&mut self) -> PoolText<CssText> {
        match self.current_decoded {
            Some(decoded) => decoded,
            None => self.push_current_value(),
        }
    }

    /// The current token's kind.
    #[inline]
    pub(in crate::parser) fn current_kind(&self) -> TokenKind {
        self.current.kind
    }

    /// The current token's start, a `source`-relative byte offset.
    #[inline]
    pub(in crate::parser) fn current_start(&self) -> usize {
        self.current.start as usize
    }

    /// The current token's end, a `source`-relative byte offset.
    #[inline]
    pub(in crate::parser) fn current_end(&self) -> usize {
        self.current.end as usize
    }

    pub(crate) fn base_offset(&self) -> usize {
        self.base_offset
    }

    pub(crate) fn source(&self) -> &'a str {
        self.source
    }

    /// Get current position (base_offset + current_start)
    #[inline]
    pub(crate) fn current_pos(&self) -> usize {
        self.base_offset + self.current_start()
    }

    /// Convert a raw `source`-relative offset into an absolute `Span` coordinate:
    /// `base_offset`-shifted and narrowed to `u32`. Raw offsets index `self.source`
    /// (e.g. `current_start`, a captured scan position); `Span` fields store the
    /// shifted `u32`. Centralizes the `(base_offset + pos) as u32` boundary cast.
    #[inline]
    pub(crate) fn span_pos(&self, raw: usize) -> u32 {
        (self.base_offset + raw) as u32
    }

    /// Parse the current comment token into a `Comment` and advance past it.
    /// Caller must verify `current_kind` is `TokenKind::Comment` before calling.
    ///
    /// The three callers — a rule's pre-`{` run, a style-rule block's children, an at-rule
    /// block's — are all `allow_comment_or_whitespace` junctures, and each is a LOOP whose
    /// next turn re-asks the same question. So the trailing skip is the boundary one: it is
    /// the second half of `parseCss`'s own loop body (`read_comment` then
    /// `allow_whitespace()`), and a plain skip there leaves a run **behind** the comment
    /// standing where the `{` or the next child is due — `a /* c */<NBSP>{` was a parse
    /// error. Ordering is safe: this runs with the comment already consumed and pushed, and
    /// stops on the NEXT one, which is the caller's arm to take.
    pub(crate) fn parse_block_comment(&mut self) -> Result<Comment, Error> {
        let comment = self.build_current_comment();
        self.advance()?;
        self.skip_boundary_whitespace()?;
        Ok(comment)
    }

    // Error Helpers

    /// Create an error with custom message at current position
    pub(crate) fn error_msg(&self, message: &str) -> Error {
        Error::invalid_syntax(message.to_string(), self.current_pos())
    }

    /// Whether the current token opens a `//` — a `/` delim with a second `/` glued to it.
    ///
    /// CSS has one comment syntax, `/* … */` (css-syntax-3 §4.3.2); `//` is two delim tokens,
    /// and where the grammar expects a rule, a declaration, a selector or a block's `{`, they
    /// are almost always a comment from another language (SCSS, Less, JavaScript). The sites
    /// that meet one there report [`Self::line_comment_error`] at it
    /// ([`Self::or_line_comment`]), rather than whatever the parser meets once it has read past
    /// it. Two byte reads, asked only on a path that is already failing.
    pub(crate) fn at_line_comment(&self) -> bool {
        self.current.kind == TokenKind::Slash
            && self.source.as_bytes().get(self.current_start() + 1) == Some(&b'/')
    }

    /// The error for a `//` ([`Self::at_line_comment`]), at its first `/`.
    pub(crate) fn line_comment_error(&self) -> Error {
        self.error_msg("CSS has no '//' comments; use '/* ... */'")
    }

    /// `err`, the error a failing site would report at the current token, unless that token
    /// opens a `//` ([`Self::at_line_comment`]): then the error that names the comment.
    ///
    /// A site routes its failure through this rather than asking ahead of its own check, so
    /// the question stays off every path that parses.
    #[cold]
    #[inline(never)]
    pub(crate) fn or_line_comment(&self, err: Error) -> Error {
        if self.at_line_comment() {
            self.line_comment_error()
        } else {
            err
        }
    }

    /// Create an error with custom message at custom position
    pub(crate) fn error_msg_at(&self, message: &str, position: usize) -> Error {
        Error::invalid_syntax(message.to_string(), position)
    }

    /// Create an error: "Expected X"
    pub(crate) fn error_expected(&self, what: &str) -> Error {
        Error::invalid_syntax(format!("Expected {what}"), self.current_pos())
    }

    /// Create an error: "Expected X" at custom position
    pub(crate) fn error_expected_at(&self, what: &str, position: usize) -> Error {
        Error::invalid_syntax(format!("Expected {what}"), position)
    }

    /// Create an error: "Expected X, found Y"
    pub(crate) fn error_expected_found(&self, what: &str) -> Error {
        let kind = self.current_kind();
        Error::invalid_syntax(format!("Expected {what}, found {kind}"), self.current_pos())
    }

    /// Create an error: "Expected X after 'Y'"
    pub(crate) fn error_expected_after(&self, what: &str, after: &str) -> Error {
        Error::invalid_syntax(
            format!("Expected {what} after '{after}'"),
            self.current_pos(),
        )
    }

    /// Run `f` `units` wire levels deeper — the depth limit's count ([`DepthBudget`]),
    /// refused at the current token where it would pass `tsv_lang::NESTING_LIMIT`, and
    /// left on every path out.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(crate) fn nested<T>(
        &mut self,
        units: u32,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if !self.depth.try_enter(units) {
            return Err(self.too_deep(self.current_pos()));
        }
        let result = f(self);
        self.depth.leave(units);
        result
    }

    /// The levels of nesting left before the limit — what a declaration value's parse may
    /// enter (`value::parse_value_from_source_into`).
    #[inline]
    pub(crate) fn nesting_room(&self) -> u32 {
        NESTING_LIMIT - self.depth.nesting()
    }

    /// The depth-limit error at `position` (host coordinates).
    #[cold]
    #[inline(never)]
    pub(crate) fn too_deep(&self, position: usize) -> Error {
        Error::too_deep(DepthLimit::Nesting, position)
    }

    /// Create an error: "Unexpected X"
    pub(crate) fn error_unexpected(&self, what: &str) -> Error {
        Error::invalid_syntax(format!("Unexpected {what}"), self.current_pos())
    }

    pub(crate) fn parse(&mut self) -> Result<CssStyleSheet, Error> {
        let mark = self.stores.runs.node_scratch.mark();

        // The stylesheet body is a `read_body` boundary: whitespace, `/*` comments,
        // and legacy `<!-- ... -->` markers may separate items. `skip_html_comment_markers`
        // covers whitespace + markers; `/*` comments are registered inside the loop.
        self.skip_html_comment_markers()?;

        while !self.check(TokenKind::Eof) {
            // Handle comments at top level - add to comments Vec
            if matches!(self.current_kind(), TokenKind::Comment) {
                self.register_current_comment();
                self.advance()?;
                self.skip_html_comment_markers()?;
                continue;
            }

            // Handle at-rules (@media, @keyframes, etc.)
            if self.check(TokenKind::AtSign) {
                // Top-level at-rules are not nested in rules
                let atrule = atrules::parse_atrule(self, false)?;
                self.stores.runs.node_scratch.push(CssNode::Atrule(atrule));
                self.skip_html_comment_markers()?;
                continue;
            }

            // Parse rules (selector { declarations })
            declarations::parse_rule(self, false, declarations::RuleSink::Node)?;

            self.skip_html_comment_markers()?;
        }

        // Comments are already sorted by span.start since we add them in order during parsing

        let nodes = flush_run(
            &mut self.stores.runs.node_scratch,
            &mut self.stores.runs.nodes,
            mark,
        );
        Ok(CssStyleSheet {
            nodes,
            comments: std::mem::take(&mut self.comments),
        })
    }
}

/// Parse CSS source into AST nodes
/// base_offset is the position of the CSS source in a larger file (for embedded CSS)
///
/// `host_nesting` is the nesting the host document has spent around the stylesheet (`0`
/// standalone), the start of this parse's depth count.
///
/// Every scratch stack is empty between parses, so the driver marks none of them: it finds
/// them empty and leaves them so, whether the parse succeeded — which flushed every frame it
/// opened — or failed, leaving open frames the exit clears, for whatever the caller goes on to
/// parse into the same stores.
pub(crate) fn parse_css(
    source: &str,
    base_offset: usize,
    host_nesting: u32,
    stores: &mut CssStores,
) -> Result<CssStyleSheet, Error> {
    #[cfg(debug_assertions)]
    debug_assert!(
        stores.scratch_is_empty(),
        "a parse began over an open list frame"
    );
    let outcome = CssParser::new(source, base_offset, host_nesting, stores)
        .and_then(|mut parser| parser.parse());
    if outcome.is_err() {
        stores.clear_scratch();
    } else {
        #[cfg(debug_assertions)]
        debug_assert!(stores.scratch_is_empty(), "a parse left an open list frame");
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the current identifier names a custom property, beside the resolved text it is
    /// the question of: an escape-spelled `--` counts, a `--` its escapes spell otherwise
    /// does not.
    #[test]
    fn custom_property_names_are_read_from_the_resolved_text() {
        let cases = [
            ("--x: 1", true),
            ("--: 1", true),
            ("-x: 1", false),
            ("x--: 1", false),
            ("-\\-x: 1", true),
            ("\\2d\\2d x: 1", true),
            ("\\2d x: 1", false),
            ("-\\2d x: 1", true),
            ("\\-x: 1", false),
        ];
        for (source, expected) in cases {
            let mut stores = CssStores::new();
            let parser = CssParser::new(source, 0, 0, &mut stores).expect("test source lexes");
            assert_eq!(parser.current_kind(), TokenKind::Identifier, "{source:?}");
            assert_eq!(
                parser.current_identifier_is_custom_property(),
                parser.current_identifier().starts_with("--"),
                "{source:?}"
            );
            assert_eq!(
                parser.current_identifier_is_custom_property(),
                expected,
                "{source:?}"
            );
        }
    }
}
