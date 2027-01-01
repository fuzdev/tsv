// Names: position and token-text readers, identifier-name and legacy-escape checks

use super::{Parser, PeekSlot};
use crate::Goal;
use crate::ast::*;
use crate::lexer::escapes::{LegacyEscape, find_legacy_escape};
use crate::lexer::{KeywordKind, TokenKind};
use tsv_lang::store::PoolText;
use tsv_lang::{Error, Span};

impl<'a, const V: bool> Parser<'a, V> {
    /// Convert a raw `source`-relative offset into an absolute `Span` coordinate:
    /// `base_offset`-shifted and narrowed to `u32`. Raw offsets index `self.source`
    /// (e.g. `self.current.start as usize`, a captured scan position); `Span` fields
    /// store the shifted `u32`. Centralizes the `(base_offset + pos) as u32` boundary
    /// cast — the `u32` sibling of `current_pos` (which stays `usize` for indexing).
    #[inline]
    pub(super) fn span_pos(&self, raw: usize) -> u32 {
        (self.base_offset + raw) as u32
    }

    /// The inverse of [`Parser::span_pos`]: an absolute `Span` coordinate back to a raw
    /// offset into `self.source`.
    ///
    /// Stored spans are **host** coordinates while `self.source` is the local (possibly
    /// embedded) slice, so a span read back as an index has to shift — indexing with one
    /// directly reads the wrong bytes under Svelte embedding, or past the slice end. The
    /// same hazard [`Parser::resolve_cooked`] names, and the reason a byte scan keyed on a
    /// node's span goes through here.
    ///
    /// A position BELOW the base is the wrong base, not a clamp: the saturation would hand
    /// back offset 0, where a byte scan simply finds nothing and reports no verdict —
    /// exactly the silent miss this function exists to prevent. Asserted rather than
    /// returned, since every caller holds a span this parser itself produced.
    #[inline]
    pub(super) fn local_pos(&self, span_pos: u32) -> usize {
        debug_assert!(
            span_pos as usize >= self.base_offset,
            "span position {span_pos} is below the parser's base offset {} — a host \
             coordinate from another parse, or a base that moved",
            self.base_offset,
        );
        (span_pos as usize).saturating_sub(self.base_offset)
    }

    /// Get the end position of the previously consumed token (with base_offset).
    ///
    /// Useful for determining where statements end after consuming optional tokens
    /// like semicolons (via ASI or explicit).
    #[inline]
    pub(super) fn prev_token_end(&self) -> usize {
        self.prev_end + self.base_offset
    }

    /// Consume an optional `?` marker, extending a binding's end to cover it.
    /// Returns `(present, end)`: when the `?` is eaten, `end` advances to
    /// `prev_token_end` (so a `?` with no following type annotation still
    /// extends the identifier span); otherwise `end` passes through unchanged.
    #[inline]
    pub(super) fn eat_optional_marker(&mut self, end: usize) -> Result<(bool, usize), Error> {
        Ok(if self.eat(TokenKind::Question)? {
            (true, self.prev_token_end())
        } else {
            (false, end)
        })
    }

    /// Get the raw end position (without base_offset) for lexer operations
    pub(super) fn current_raw_end(&self) -> usize {
        self.current.end as usize
    }

    /// Resolve a `StringCooked` during parse. Stored spans are in **host**
    /// coordinates (`base_offset` added), but `self.source` is the local
    /// (possibly embedded) slice — so the span shifts back before slicing.
    /// Resolving a host span directly against `self.source` reads the wrong
    /// bytes under Svelte embedding, or panics past the slice end.
    pub(super) fn resolve_cooked<'s>(&'s self, cooked: &'s StringCooked, span: Span) -> &'s str {
        let local = Span::new(
            span.start - self.base_offset as u32,
            span.end - self.base_offset as u32,
        );
        cooked.resolve(local, self.source, self.stores.view())
    }

    /// The source text a host `span` covers (the parser's own slice, `base_offset` taken
    /// off).
    pub(super) fn source_slice(&self, span: Span) -> &'a str {
        &self.source[span.start as usize - self.base_offset..span.end as usize - self.base_offset]
    }

    /// The current token's verbatim source text. Returns `&'a str` (borrowing the
    /// immutable source), not `&self` — so callers can hold it across `advance()`
    /// without a borrow-escape `.to_string()`.
    #[inline]
    pub(super) fn current_value(&self) -> &'a str {
        &self.source[self.current.start as usize..self.current.end as usize]
    }

    /// Whether the current token's verbatim source text is `text` — `current_value() == text`
    /// without slicing the `str`: the length settles most asks (a contextual-keyword test
    /// against an ordinary name), and the bytes the rest, with none of a `str` range's
    /// char-boundary checks (bytes equal to a `&str`'s are that `&str`). Like
    /// `current_value`, it reads the raw source, so an escaped name never matches its word.
    #[inline]
    pub(super) fn current_is(&self, text: &str) -> bool {
        let (start, end) = (self.current.start as usize, self.current.end as usize);
        end.wrapping_sub(start) == text.len()
            && self.source.as_bytes().get(start..end) == Some(text.as_bytes())
    }

    /// Get the decoded string value for the current token (for strings with escapes)
    ///
    /// Used for:
    /// - Identifiers with unicode escapes (\u0066oo → "foo")
    /// - Expression evaluation (computing const values)
    /// - Type analysis (analyzing string literal types)
    /// - Linting (analyzing string content for patterns)
    pub(super) fn current_decoded(&self) -> Option<&str> {
        self.current_decoded
            .map(|decoded| self.stores.view().text(decoded))
    }

    /// Whether the current token's raw bytes are plain one-column ASCII. Asked of the
    /// lexer by the token's start offset: the lexer keeps the starts of the last two
    /// NON-plain identifier tokens, which is enough because it is never more than the
    /// one `peek` token ahead of `current` — so nothing is snapshotted at `advance` and
    /// nothing is saved when the peek is filled (see `Lexer::nonplain_ident_starts`).
    #[inline]
    fn current_name_plain_ascii(&self) -> bool {
        self.lexer.ident_is_plain_ascii(self.current.start)
    }

    /// The current word token's name channel — the one name constructor, for an
    /// identifier and for a keyword token read as a name alike. Span-identity
    /// (`escaped: None`, name = the raw token bytes) unless the token carries a decoded
    /// unicode escape (`\u0066oo` → `foo`; an escaped keyword such as `\u0069f`, which
    /// the lexer reads as `if`, decodes the same) or is longer than an `Identifier`'s
    /// `u16` name length — only those rare cases carry an escaped-name row.
    ///
    /// The oversized-name arm's pool copy is out of line
    /// ([`Parser::oversized_raw_name`]): inline, every call here would save and
    /// restore the registers the copy needs, on a path no real identifier
    /// takes. The copy is why every name constructor takes `&mut self`.
    pub(super) fn current_ident_name(&mut self) -> IdentName {
        if let Some(decoded) = self.current_decoded {
            return self.escaped_name(decoded);
        }
        let len = self.current.end - self.current.start;
        if len > u16::MAX as u32 {
            return IdentName {
                escaped: Some(self.oversized_raw_name()),
                raw_len: 0,
                plain_ascii: false,
            };
        }
        IdentName {
            escaped: None,
            raw_len: len,
            plain_ascii: self.current_name_plain_ascii(),
        }
    }

    /// The current token's raw text, copied into the text pool — the escape hatch
    /// [`Parser::current_ident_name`] carries for an absurdly long name
    /// (> 64 KiB), which an `Identifier`'s `u16` `name_len` can't hold (essentially
    /// unreachable — no real identifier is this long).
    ///
    /// It hands back the handle alone, which returns in a register, rather than
    /// the whole `IdentName`, which would return through a stack slot each
    /// caller this inlines into had to reserve — in parse functions that
    /// recurse.
    #[cold]
    #[inline(never)]
    fn oversized_raw_name(&mut self) -> EscapedNameId {
        let raw = self.current_value();
        let text = self.stores.text.push(raw);
        self.stores.push_escaped_name(text)
    }

    /// The name of the current `\u`-escaped word, its decoded text already in the pool —
    /// [`Parser::current_ident_name`]'s escaped arm. Reading the name is what consumes an
    /// escaped KEYWORD token as a name, so the token turns `Identifier` here and its note
    /// clears ([`Parser::escaped_keyword`]): an escaped keyword token that leaves still
    /// noted is one the parse read as the keyword. Cold and out of line for the reason
    /// [`Parser::oversized_raw_name`] is.
    #[cold]
    #[inline(never)]
    fn escaped_name(&mut self, decoded: PoolText<Text>) -> IdentName {
        self.current.kind = TokenKind::Identifier;
        if self.escaped_keyword == Some(self.current.start) {
            self.escaped_keyword = self.noted_peek_keyword();
        }
        IdentName {
            escaped: Some(self.stores.push_escaped_name(decoded)),
            raw_len: 0,
            plain_ascii: false,
        }
    }

    /// The peek token's start when it is an escaped keyword — the note that a name read
    /// of the current token hands on, since a peek lexed while the current token held
    /// the note could not take it ([`Parser::escaped_keyword`]).
    fn noted_peek_keyword(&self) -> Option<u32> {
        match &self.peek {
            PeekSlot::Token(peek)
                if self.peek_decoded.is_some() && matches!(peek.kind, TokenKind::Keyword(_)) =>
            {
                Some(peek.start)
            }
            _ => None,
        }
    }

    /// Whether a private identifier's name (the part after `#`) equals `expected` (an
    /// ASCII name like `"constructor"`). An escaped name compares its pool text; a
    /// span-identity name compares its raw source bytes, which begin one byte past the
    /// node span's start — the `#` — in host coordinates, shifted back to the local
    /// slice. Used to reject the reserved `#constructor` class-element name.
    pub(super) fn private_name_is(
        &self,
        pid: &PrivateIdentifier,
        span: Span,
        expected: &str,
    ) -> bool {
        match pid.name.escaped {
            Some(id) => self.stores.view().escaped_text(id) == expected,
            None => {
                let start = span.start as usize + 1 - self.base_offset;
                let raw = start..start + pid.name.raw_len as usize;
                self.source.as_bytes().get(raw) == Some(expected.as_bytes())
            }
        }
    }

    /// Refuse the current keyword token where the parse reads it as the keyword but
    /// builds a name for it all the same (a `this` type predicate's subject), when it is
    /// spelled with a unicode escape (tsc TS1260; [`Parser::escaped_keyword`] is the
    /// general refusal, which the name read here would clear).
    pub(super) fn refuse_escaped_current_keyword(&self) -> Result<(), Error> {
        if self.current_decoded.is_some() && matches!(self.current_kind(), TokenKind::Keyword(_)) {
            return Err(self.error_msg_at(
                "Keywords cannot contain escape characters",
                self.current_pos().0,
            ));
        }
        Ok(())
    }

    /// Name channel for the current token as an identifier — the set
    /// `KeywordKind::can_be_identifier` admits (`from`, `as`, `satisfies`, the type
    /// keywords, … plus `let` / `yield` / `await`). Used at positions where an
    /// unconditionally-reserved word would be read as a keyword instead (a
    /// specifier local name, a label, a qualified type name's right side).
    ///
    /// ⚠️ This is a **name-building** channel, not a gate: it is deliberately wider
    /// than [`Parser::at_binding_name`] / [`Parser::at_reference_name`] and applies
    /// neither the goal axis to `await` nor the `[~Yield]` guard to `yield`. Every
    /// caller must already have decided the word is legal here — a label site, for
    /// instance, is admitted by `at_reference_name` at the statement dispatcher, and
    /// calling this without that gate would accept `yield:` inside a generator.
    ///
    /// Handles `TokenKind::Identifier` with unicode escape decoding. Returns `None`
    /// if the current token is not identifier-like.
    ///
    /// ⚠️ For a position the grammar spells `IdentifierName` — where every reserved
    /// word is valid — use [`Parser::try_identifier_name`] instead.
    pub(super) fn try_ident_or_contextual_name(&mut self) -> Option<IdentName> {
        let is_name = match self.current_kind() {
            TokenKind::Identifier => true,
            TokenKind::Keyword(kw) => kw.can_be_identifier(),
            _ => false,
        };
        is_name.then(|| self.current_ident_name())
    }

    /// Name channel for the current token as a function declaration name — a
    /// `BindingIdentifier`, so it asks [`Parser::await_is_binding_name`]: `await`
    /// names a function at `Goal::Script` (whatever the `[Await]` context, that bar
    /// being a deferred early error) and is reserved at `Module`, so `function
    /// await(){}` / `export function await(){}` reject there, matching
    /// acorn-as-module. Other keyword-lexed names (`async`, `from`, `let`, `yield`,
    /// the type keywords) stay valid.
    pub(super) fn try_function_name(&mut self) -> Option<IdentName> {
        if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Await))
            && !self.await_is_binding_name()
        {
            return None;
        }
        self.try_ident_or_contextual_name()
    }

    /// Whether the current token is binding-name-eligible — the allocation-free
    /// classification behind `try_binding_name().is_some()`, without building the
    /// name. Pure `&self` (no allocation), so it is safe inside a `debug_assert!`
    /// (the name-building path `try_binding_name` takes may push an oversized name
    /// into the text pool, which is why it takes `&mut self`).
    ///
    /// The set is [`KeywordKind::can_be_binding_name`] plus `await` where the goal
    /// axis makes it an identifier — so `let` and `yield` are in, their only bar
    /// being a strict-mode early error tsv defers.
    ///
    /// This also guards the two **`IdentifierReference` heads** that tsv checks
    /// before committing — a heritage element's `TypeName` (`interface A extends X`,
    /// `class C implements X`) and an import-equals module reference (`import x =
    /// A.B`) — which want the same set for the same reason: in strict mode the bar
    /// on `let`/`yield` is an early error in the reference and binding spellings
    /// alike, while a genuine `ReservedWord` (`void`) is excluded by the
    /// `Identifier` production in both. tsc and prettier accept `let`/`yield` at
    /// both heads; acorn accepts them at the heritage head and rejects them at the
    /// module reference, but it is the shape oracle, not the validity one. The
    /// heritage head once needed a wider predicate of its own purely because this
    /// set was missing `let`.
    ///
    /// ⚠️ An *expression*-position reader wants
    /// [`Parser::keyword_is_expression_identifier`] instead — inside a generator
    /// `yield` is the operator there, which is a production guard rather than a
    /// deferrable early error.
    pub(super) fn at_binding_name(&self) -> bool {
        match self.current_kind() {
            TokenKind::Identifier => true,
            TokenKind::Keyword(kw) if kw.can_be_binding_name() => true,
            TokenKind::Keyword(KeywordKind::Await) => self.await_is_binding_name(),
            _ => false,
        }
    }

    /// The current token's name channel when it is a binding name
    /// ([`Parser::at_binding_name`]). `await` is one at Script goal, whatever the
    /// `[Await]` context: the goal bullet is enforced, the `[Await]` one is a deferred
    /// early error like the `[Yield]` twin (`await_is_binding_name`). One call reads the
    /// name, so the escape-decoding read is inlined once.
    pub(super) fn try_binding_name(&mut self) -> Option<IdentName> {
        self.at_binding_name().then(|| self.current_ident_name())
    }

    /// Take the current token as a declaration-name `BindingIdentifier` — an
    /// identifier or a contextual keyword valid as a binding name (`enum string {}`,
    /// `type any = …`, `namespace number {}`) — advancing past it. Returns `Ok(None)`
    /// *without advancing* when the current token can't be a binding name, so the
    /// caller emits its own position-specific error. The single home for the
    /// "a declaration name is a `BindingIdentifier`" policy shared by the interface /
    /// namespace-segment / declare-module / enum / type-alias name parsers. The class
    /// paths capture inline instead (they additionally exclude the heritage-starting
    /// `implements`), and the import path captures the name across a following branch.
    pub(super) fn take_binding_identifier(&mut self) -> Result<Option<Identifier>, Error> {
        let Some(name) = self.try_binding_name() else {
            return Ok(None);
        };
        let (id_start, id_end) = self.current_pos();
        self.advance();
        Ok(Some(Identifier::simple(
            name,
            Span::new(id_start as u32, id_end as u32),
        )))
    }

    /// Whether `await` reads as a plain identifier at an **expression or label**
    /// position: only at `Goal::Script` and outside any `[+Await]` context.
    ///
    /// Both halves are real here, for different reasons. The goal half is the early
    /// error tsv enforces (`IdentifierReference : await` is a Syntax Error when the
    /// goal is `Module`). The `!in_await` half is not a deferral question at all —
    /// `IdentifierReference[Await] : [~Await] await` and `LabelIdentifier[Await] :
    /// [~Await] await` carry the guard **in their productions**, and inside a
    /// `[+Await]` context `await` is the operator, so the identifier reading is
    /// unreachable rather than merely invalid. Exactly parallel to
    /// [`Parser::yield_is_identifier`].
    ///
    /// ⚠️ A **binding** position wants [`Parser::await_is_binding_name`] instead —
    /// there the `[Await]` bar is a deferrable early error, not a production guard.
    pub(super) fn await_is_identifier(&self) -> bool {
        self.goal == Goal::Script && !self.in_await
    }

    /// Whether `await` may name a `BindingIdentifier` here: at `Goal::Script`,
    /// whatever the `[Await]` context.
    ///
    /// [`Parser::await_is_identifier`] minus the `!in_await` half, and the
    /// difference is the same one that lets `yield` be a binding name inside a
    /// generator. §sec-identifiers gives `BindingIdentifier[Yield, Await] :
    /// Identifier | `yield` | `await`` with **no** guard on either word, and writes
    /// both context bars as early errors instead (so ASI cannot split `let ⏎ await
    /// 0;`):
    ///
    /// ```text
    /// BindingIdentifier[Yield, Await] : `await`
    ///   It is a Syntax Error if this production has an [Await] parameter.
    /// ```
    ///
    /// tsv defers that one, exactly as it defers the `[Yield]` twin — so `async
    /// function h() { var await = 1; }` and `async function h(await) {}` parse at
    /// Script goal. Deferring is what the reject-vs-defer line prescribes: the bar
    /// is a Static Semantics early error ("…if this production has an `[Await]`
    /// parameter"), not a production. tsc's parser agrees — its
    /// `isBindingIdentifier` deliberately admits `await`/`yield` and leaves the bar
    /// to the grammar checker (TS1359), the same bucket as TS1212 `let`. acorn
    /// rejects, but it is the shape oracle, not the validity one.
    ///
    /// The **goal** bullet is a different early error and stays enforced: `await` is
    /// a Syntax Error as a name when the goal is `Module`, which is what makes the
    /// goal axis observable at all.
    pub(super) fn await_is_binding_name(&self) -> bool {
        self.goal == Goal::Script
    }

    /// Whether `yield` reads as a plain identifier here rather than as the operator:
    /// outside a generator only.
    ///
    /// This is the `[~Yield]` guard that `IdentifierReference` and `LabelIdentifier`
    /// carry **in their productions** — and that `BindingIdentifier` deliberately does
    /// NOT (ecma262 §sec-identifiers gives it `Identifier | `yield` | `await`` with no
    /// guard and writes the `[Yield]` bar as an early error instead, so ASI cannot
    /// split `let ⏎ await 0;`). That asymmetry is the whole reason the three channels
    /// differ: `function* g() { var yield = 1; }` parses (binding, deferred early
    /// error) while `function* g() { o = { yield }; }` and `function* g() { yield: ; }`
    /// reject (reference / label, production guard). Real tsc and test262 both draw the
    /// line there. The `await` counterpart is [`Parser::await_is_identifier`].
    pub(super) fn yield_is_identifier(&self) -> bool {
        !self.in_yield
    }

    /// Whether `kw` reads as a plain identifier at an **expression** position —
    /// [`KeywordKind::can_be_binding_name`] narrowed by the one word whose
    /// expression reading differs from its binding reading (see
    /// [`Parser::yield_is_identifier`]).
    ///
    /// `await` is outside this set entirely: its callers ask
    /// [`Parser::await_is_identifier`] on arms of their own, ordered after the arm
    /// that calls this. The bare parameter of an async arrow
    /// ([`Parser::peek_is_keyword_arrow_param`]) has no such arm: `await` is never one.
    pub(super) fn keyword_is_expression_identifier(&self, kw: KeywordKind) -> bool {
        kw.can_be_binding_name()
            && (!matches!(kw, KeywordKind::Yield) || self.yield_is_identifier())
    }

    /// Whether the current token may name an `IdentifierReference` **or** a
    /// `LabelIdentifier` — one predicate because ecma262 gives the two productions
    /// character-for-character identical guards:
    ///
    /// ```text
    /// IdentifierReference[Yield, Await] : Identifier | [~Yield] `yield` | [~Await] `await`
    /// LabelIdentifier[Yield, Await]     : Identifier | [~Yield] `yield` | [~Await] `await`
    /// ```
    ///
    /// [`Parser::at_binding_name`] with both context guards *applied* rather than
    /// deferred, and that is the whole difference between the two channels:
    /// `BindingIdentifier` carries no guard and puts the same bars in the early
    /// errors, which tsv defers. So inside a generator or async function the binding
    /// channel admits `yield` / `await` (`function* g() { var yield = 1; }`) while
    /// this one does not (`function* g() { yield: ; }`, `async function h() { await:
    /// ; }`). A guard is not a deferrable early error: in a `[+Yield]` / `[+Await]`
    /// context the word is the **operator**, so the name reading is unreachable, not
    /// merely invalid.
    ///
    /// Two of the non-label callers are the `IdentifierReference` heads tsv checks
    /// before committing — a heritage element's `TypeName` (`interface A extends X`,
    /// `class C implements X`) and an import-equals module reference (`import x =
    /// A.B`). tsc draws the same line by parsing heritage with its *expression*
    /// parser, so `function* g() { interface A extends yield {} }` and `async
    /// function h() { interface A extends await {} }` are TS1109 there — while a
    /// plain type annotation (`function* g() { let x: yield; }`) is fine, since that
    /// one never reaches an expression parser in either implementation. The third, the bare
    /// parameter of an async arrow, is a binding, with the guards applied because
    /// `async yield => …` in a generator is no arrow.
    pub(super) fn at_reference_name(&self) -> bool {
        self.at_binding_name()
            && match self.current_kind() {
                TokenKind::Keyword(KeywordKind::Yield) => self.yield_is_identifier(),
                TokenKind::Keyword(KeywordKind::Await) => self.await_is_identifier(),
                _ => true,
            }
    }

    /// Like `try_binding_name`, but also accepts the `this` keyword as the
    /// TypeScript `this` parameter (`function f(this: T)`, `(this: T) => U`).
    pub(super) fn try_param_name(&mut self) -> Option<IdentName> {
        match self.try_binding_name() {
            Some(name) => Some(name),
            None => self.this_as_name(),
        }
    }

    /// The `this` keyword used as a name channel — the TypeScript `this`
    /// parameter (`function f(this: T)`) and the subject of a `this` type
    /// predicate (`this is T`, `asserts this`). `None` when the current token is
    /// not `this`.
    pub(super) fn this_as_name(&mut self) -> Option<IdentName> {
        if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::This)) {
            Some(self.current_ident_name())
        } else {
            None
        }
    }

    /// Name channel for the current token as an `IdentifierName`, accepting ANY
    /// keyword — `ReservedWord` is a subset of `IdentifierName`, so a position
    /// spelled `IdentifierName` in the grammar takes `if` / `default` / `class`
    /// as freely as `a`.
    ///
    /// Two such positions, both single-token productions where the reserved word
    /// cannot be misread as a keyword:
    ///
    /// - `ModuleExportName : IdentifierName | StringLiteral` (`export { x as if }`)
    ///   — this handles only the `IdentifierName` arm; callers test for
    ///   `TokenKind::String` first and build a `ModuleExportName::Literal`.
    /// - `PrivateIdentifier :: # IdentifierName` (`#default`).
    ///
    /// ⚠️ Not to be confused with [`Parser::try_ident_or_contextual_name`], which is
    /// *narrower* despite the broader-sounding name: it admits only the contextual
    /// keywords. Reaching for that one at an `IdentifierName` position is what made
    /// `#default` an over-rejection.
    pub(super) fn try_identifier_name(&mut self) -> Option<IdentName> {
        match self.current_kind() {
            TokenKind::Identifier => Some(self.current_ident_name()),
            TokenKind::Keyword(_) => Some(self.current_ident_name()),
            _ => None,
        }
    }

    /// Decoded form of the current string-literal token, as a [`StringCooked`]. Assumes the
    /// current token is `TokenKind::String`.
    ///
    /// `Verbatim` (no escapes) carries no allocation — the decoded value equals the inner
    /// source slice (recovered later via `StringCooked::resolve(span, source, view)`).
    /// `Decoded` (escapes present) holds the lexer's decoded value, copied into the text pool
    /// when the token was received. The quote char is not stored — recover it via
    /// `Literal::string_quote(source)`.
    ///
    /// Every string literal in the grammar is consumed here — an expression, an object or
    /// class key, a type-literal member key, a literal type, an import type's specifier,
    /// a module specifier — which is why the strict-mode legacy-escape gate
    /// ([`Parser::legacy_escape_error`]) rides here for every literal as its token
    /// becomes a node; the gate's one other asker is the retroactive prologue walk
    /// (`Parser::note_directive`), over literals whose tokens are already gone.
    pub(super) fn extract_string_cooked(&self) -> Result<StringCooked, Error> {
        match self.current_decoded {
            Some(decoded) => {
                if self.strict
                    && let Some(err) = self.legacy_escape_error_in_current_string()
                {
                    return Err(err);
                }
                Ok(StringCooked::Decoded(decoded))
            }
            None => Ok(StringCooked::Verbatim),
        }
    }

    /// The strict-mode legacy-escape check over the current `TokenKind::String` token,
    /// reached from [`Parser::extract_string_cooked`] only on the escape arm — a literal
    /// the lexer decoded. A literal with no escapes carries no backslash and so cannot
    /// hold one of these forms, which is what keeps the walk off the common path.
    fn legacy_escape_error_in_current_string(&self) -> Option<Error> {
        let start = self.current.start as usize;
        let end = self.current.end as usize;
        // Quotes excluded. `get` rather than an index: the token is a well-formed string
        // literal at every caller, and a malformed one should read as "no legacy escape"
        // rather than panic (the `fuzz` gate reaches this seam).
        let inner = self.source.get(start + 1..end.saturating_sub(1))?;
        self.legacy_escape_error(inner, start + 1 + self.base_offset)
    }

    /// The one gate on the **legacy string escapes** — `LegacyOctalEscapeSequence` (`\7`,
    /// `\101`, `\0` followed by a decimal digit) and `NonOctalDecimalEscapeSequence`
    /// (`\8`, `\9`). Strict code disallows both by early error over the *production*
    /// (ecma262 sec-literals-string-literals, restated in Annex C), so the lexer decodes
    /// them under every mode and the rejection belongs here, where the token becomes a
    /// node and the enclosing code's strictness is settled — the same shape as the
    /// leading-zero numeric gate in [`Parser::parse_number_or_bigint_literal`].
    ///
    /// `raw` is a string literal's inner source with its quotes excluded, and `raw_start`
    /// that slice's position in the document the error is rendered against.
    pub(super) fn legacy_escape_error(&self, raw: &str, raw_start: usize) -> Option<Error> {
        let (offset, form) = find_legacy_escape(raw)?;
        let message = match form {
            LegacyEscape::NonOctalDecimal => {
                "The '\\8' and '\\9' escape sequences are not allowed in strict mode."
            }
            LegacyEscape::LegacyOctal => {
                "Octal escape sequences are not allowed in strict mode. Use '\\x' or '\\u'."
            }
        };
        Some(self.error_msg_at(message, raw_start + offset))
    }
}
