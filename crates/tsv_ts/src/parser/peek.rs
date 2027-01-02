// Peek helpers: lookahead over the next code token

use super::{Parser, PeekSlot};
use super::{comment_from_token, scan};
use crate::ast::*;
use crate::lexer::is_es_line_terminator;
use crate::lexer::{KeywordKind, TokenKind};
use tsv_lang::{Error, Span};

impl<'a, const V: bool> Parser<'a, V> {
    // Peek helpers for lookahead (needed for type annotations, operators, etc.)
    // Lazily computes peek token on first access.
    // Stores lexer errors to be returned on next advance() call.
    //
    // Comment tokens are drained into the ledger (mirroring
    // `collect_comments()`) so the cached token — and every peek-based
    // decision — is the next CODE token. Line terminators seen while
    // draining are recorded in `peek_had_line_terminator` for the
    // advance() that later consumes the cached token.
    pub(super) fn peek_kind(&mut self) -> TokenKind {
        if matches!(self.peek, PeekSlot::Empty) {
            self.peek_had_line_terminator = false;
            loop {
                match self.lexer.next_token() {
                    Ok(token) => {
                        if self.lexer.had_line_terminator() {
                            self.peek_had_line_terminator = true;
                        }
                        if token.kind.is_comment() {
                            let is_block = matches!(token.kind, TokenKind::BlockComment);
                            let content_start = crate::lexer::comment_content_start(
                                self.source,
                                token.start as usize,
                            );
                            // ECMAScript spec: a MultiLineComment containing a line
                            // terminator counts as one for ASI purposes.
                            let (comment, has_line_terminator) = comment_from_token(
                                self.source,
                                token.start as usize,
                                token.end as usize,
                                content_start,
                                is_block,
                                self.base_offset,
                            );
                            if has_line_terminator {
                                self.peek_had_line_terminator = true;
                            }
                            // Set for every block comment here: the token after it is not
                            // lexed yet, so whether a line terminator follows is unknown.
                            if is_block {
                                self.glued_block_seen = true;
                            }
                            self.stores.comment_scratch.push(comment);
                            self.mark_comment();
                            continue;
                        }
                        self.peek = PeekSlot::Token(token);
                        self.peek_decoded = self.peek_decoded_to_pool();
                    }
                    Err(err) => {
                        // Store error to be returned on next advance().
                        self.peek = PeekSlot::Error(err);
                    }
                }
                break;
            }
        }
        self.peek.token().map_or(TokenKind::Eof, |t| t.kind.clone())
    }

    /// Get the value of the peek token as a string slice
    pub(super) fn peek_value(&self) -> &str {
        self.peek
            .token()
            .map_or("", |t| &self.source[t.start as usize..t.end as usize])
    }

    /// Check if peek token is an identifier (used for contextual keyword disambiguation)
    pub(super) fn peek_is_identifier(&mut self) -> bool {
        matches!(self.peek_kind(), TokenKind::Identifier)
    }

    /// Check if peek token is a specific kind
    pub(super) fn peek_is(&mut self, kind: &TokenKind) -> bool {
        self.peek_kind() == *kind
    }

    /// Whether the peek token can begin a function parameter binding: an
    /// identifier, a destructuring pattern (`[`/`{`), a rest element (`...`),
    /// `this`, or a contextual keyword usable as a binding name (e.g. another
    /// modifier like `readonly`). Used to disambiguate a contextual modifier
    /// keyword (`override`, `readonly`) from a parameter that happens to be
    /// named the same.
    pub(super) fn peek_starts_parameter_binding(&mut self) -> bool {
        let kind = self.peek_kind();
        kind.is_binding_name_word()
            || matches!(
                kind,
                TokenKind::BracketOpen
                    | TokenKind::BraceOpen
                    | TokenKind::DotDotDot
                    | TokenKind::Keyword(KeywordKind::This)
            )
    }

    /// Get the start position of the peek token (cache must be populated via peek_kind() first)
    pub(super) fn peek_start(&self) -> usize {
        self.peek.token().map_or(0, |t| t.start as usize)
    }

    /// Get the end position of the peek token (cache must be populated via peek_kind() first)
    pub(super) fn peek_end(&self) -> usize {
        self.peek.token().map_or(0, |t| t.end as usize)
    }

    /// Whether a line terminator separates the current token from the peeked one.
    ///
    /// Scans the raw inter-token slice, so a comment containing a newline counts
    /// as a line terminator (per ASI rules). Used for `[no LineTerminator here]`
    /// restrictions like `using [no LineTerminator here] BindingIdentifier`.
    pub(super) fn peek_preceded_by_line_terminator(&mut self) -> bool {
        self.peek_kind(); // populate the cache
        let to = self.peek_start();
        let from = (self.current.end as usize).min(to);
        self.source[from..to].contains(is_es_line_terminator)
    }

    /// Whether the peeked token is an identifier on the same line as the current
    /// token (tsc's `nextTokenIsIdentifierOnSameLine`).
    ///
    /// The shared shape behind the contextual-keyword declaration starters
    /// (`type`/`interface`/`namespace`/`module`): a line break before the
    /// name demotes the keyword to a plain identifier and ASI splits the statement.
    pub(super) fn peek_is_same_line_identifier(&mut self) -> bool {
        self.peek_is_identifier() && !self.peek_preceded_by_line_terminator()
    }

    /// Whether the peeked token is a same-line *declaration name word* — a plain
    /// identifier or a keyword-lexed word valid as a binding name (`string`,
    /// `number`, `any`, … plus `let` / `yield`; the set
    /// `KeywordKind::can_be_binding_name` accepts). Used by the
    /// `interface`/`namespace`/`module` dispatch, which commits to a declaration
    /// only when a name follows on the same line (tsc
    /// `nextTokenIsIdentifier…OnSameLine`, whose `isBindingIdentifier` is likewise
    /// true for the contextual keywords *and* for the strict-mode-reserved words it
    /// defers). So `interface let {}` / `namespace let {}` commit, matching tsc; a
    /// word barred by a *production* rather than an early error (`void`, `enum`)
    /// fails the gate, leaving the contextual keyword an ordinary identifier.
    /// Mirrors the `try_binding_name` name-capture predicate the declaration
    /// parsers use for the name itself.
    pub(super) fn peek_is_same_line_name_word(&mut self) -> bool {
        self.peek_kind().is_binding_name_word() && !self.peek_preceded_by_line_terminator()
    }

    /// Demand a same-line name for a contextual declaration head already committed to
    /// — `interface` / `type` / `namespace` / `module` behind `declare` or `export`.
    ///
    /// The statement path asks [`Self::peek_is_same_line_name_word`] one token earlier,
    /// where failing it DEMOTES the head to a plain identifier and ASI splits the
    /// statement. Behind a modifier there is no demotion to fall back on — the modifier
    /// would be left with nothing to attach to — so the same question becomes an error
    /// rather than a fork, and every oracle agrees there is no reading: tsc rejects
    /// (TS1434, or TS1142 "Line break not permitted here" for `declare type`), as do
    /// acorn and prettier. Without it the two lines welded into ONE declaration and the
    /// line terminator simply vanished, tsv alone.
    ///
    /// `head` names the construct for the message ONLY — the string-name allowance is
    /// read off the token, never off this word, so a reworded message cannot change
    /// what parses. One helper for all four heads so they cannot drift apart — they
    /// had, which is how `declare interface` and `declare type` kept welding while
    /// `declare namespace` did not.
    pub(super) fn require_same_line_declaration_name(&mut self, head: &str) -> Result<(), Error> {
        if self.peek_is_same_line_declaration_name() {
            Ok(())
        } else {
            Err(self.same_line_declaration_name_error(head))
        }
    }

    /// The question [`Self::require_same_line_declaration_name`] asks, split out for the
    /// one caller that must ask it *before* consuming the head keyword: `export type`
    /// decides between the alias and the `{`/`*` re-export forms only after the advance,
    /// and those two forms take the break in every oracle (tsc's
    /// `canFollowExportModifier` exempts exactly `*` and `{`).
    ///
    /// Asked while `current` is still the head keyword, which is what lets it read the
    /// string-name allowance from the token: only `module` takes one
    /// (`declare module 'x' {}`).
    pub(super) fn peek_is_same_line_declaration_name(&mut self) -> bool {
        self.peek_is_same_line_name_word()
            || (self.current_is("module")
                && self.peek_kind() == TokenKind::String
                && !self.peek_preceded_by_line_terminator())
    }

    /// The error [`Self::require_same_line_declaration_name`] raises, so the split
    /// caller above reports it in the same words.
    pub(super) fn same_line_declaration_name_error(&self, head: &str) -> Error {
        self.error_msg(&format!("{head} name must be on the same line"))
    }

    /// Whether a `let` in a `StatementListItem` or a for-head heads a
    /// `LexicalDeclaration` rather than an expression — acorn's `isLet` with no
    /// context: a binding name, `{`, or `[` follows.
    ///
    /// `let` is the one word that is neither a `ReservedWord` nor purely contextual:
    /// `Identifier : IdentifierName but not ReservedWord` admits it, so `let` is a
    /// perfectly good `IdentifierReference` (`let;`, `x = let`, `let.x = 1`,
    /// `typeof let`), barred only by the strict-mode early error tsv defers. What
    /// keeps the two readings apart is a *lookahead*, and ecma262 spells one half of
    /// it out — `ExpressionStatement` carries `[lookahead ∉ { …, `let` `[` }]`, so
    /// `let [` can never begin an expression statement. That is why `let[0] = 1` is
    /// **not** an indexed assignment but a declaration with an invalid array binding
    /// pattern, and stays a syntax error (tsc TS1181) even though `let.x = 1` parses.
    ///
    /// A **for-head** asks the same question, and each head reads it off its own
    /// production: `ForStatement`'s init carries that same `[lookahead ∉ { let [ }]`,
    /// so `for (let; ;)` and `for (let = 3; ;)` are expression inits, and the for-in
    /// production carries `[lookahead ≠ let []` on its `LeftHandSideExpression`, so
    /// `for (let in o)` and `for (let.x in o)` are expression lefts. (tsc instead
    /// commits `for (let` to a declaration on the keyword alone,
    /// `parseForOrForInOrForOfStatement` testing `token() === LetKeyword` with no
    /// lookahead; the drop-in oracle and the grammar agree against it.) A for-of head's
    /// own `[lookahead ∉ { let }]` is a separate, wider bar, enforced where the head is
    /// read — see `Parser::parse_for_statement`.
    ///
    /// ⚠️ A **single-statement position** (an `if` arm, a loop or `with` body, a
    /// labelled item) does NOT ask this: no declaration is admissible there at all, so
    /// only `let [` — barred from the expression reading by the lookahead above — is a
    /// declaration, and it is a syntax error rather than a second reading. That fork is
    /// `Parser::parse_single_statement`.
    ///
    /// Two of acorn's `isLet` arms are absent here because tokenization already
    /// answers them: `in` / `instanceof` never reach the binding-name set (acorn
    /// re-reads the raw word to exclude them), and an identifier written with a
    /// unicode escape (`let \u0061 = 1`) is an ordinary `Identifier` token, so this
    /// reads the declaration acorn reads. acorn's raw scan cannot decode an escape,
    /// so it takes a following `\` as a declaration in **every** position — the
    /// single-statement one included, where no declaration is admissible — and
    /// over-rejects the escaped spelling alone: `L: let ⏎ \u0061 = 1;` is a syntax
    /// error there while the unescaped `L: let ⏎ a = 1;` parses, as it does here.
    /// ASI licenses this reading for both spellings — `let a` is underivable in a
    /// `LabelledItem : Statement` position, so the identifier is an offending token
    /// preceded by a `LineTerminator` and rule 1 of
    /// §sec-rules-of-automatic-semicolon-insertion inserts the semicolon.
    pub(super) fn at_let_declaration(&mut self) -> bool {
        let kind = self.peek_kind();
        kind.is_binding_name_word()
            || matches!(kind, TokenKind::BraceOpen | TokenKind::BracketOpen)
            || (matches!(kind, TokenKind::Keyword(KeywordKind::Await))
                && self.await_is_binding_name())
    }

    /// Whether the peeked token is a same-line *binding word* for a `using`
    /// declaration: any identifier-shaped word — a plain identifier or a
    /// keyword-lexed contextual name (`async`, `undefined`, …) — except the
    /// words that continue the *expression* reading of `using` instead:
    /// the word-shaped binary operators (`using in b`, `using instanceof C`)
    /// and the cast keywords (`using as T`, `using satisfies T` — acorn at the
    /// canonical parsers' ES2025, where `using` is no keyword, reads these as
    /// casts of the identifier `using`; tsc and acorn at ES2026 commit to a
    /// declaration binding `as`/`satisfies`. The drop-in oracle wins, and the
    /// printer keeps a pair around the word so every edition reads its output
    /// as the cast — `head_parens.rs`'s statement-head set).
    /// Reserved words (`function`, `let`, …) pass the gate and are rejected by
    /// the binding parser, matching acorn's rejection of both readings. The
    /// one-past-peek sibling is `peek_followed_by_same_line_binding_word`.
    pub(super) fn peek_is_same_line_binding_word(&mut self) -> bool {
        self.peek_is_identifier_or_keyword()
            && !self.peek_preceded_by_line_terminator()
            && !matches!(self.peek_value(), "in" | "instanceof" | "as" | "satisfies")
    }

    /// Whether the token after a `declare` modifier begins an ambient declaration
    /// on the same line.
    ///
    /// `declare` is a contextual keyword: a following line terminator (ASI) or a
    /// non-declaration token demotes it to a plain identifier (`declare;`,
    /// `declare = x`). Mirrors tsc's `isDeclaration` modifier handling
    /// (`nextToken(); if (hasPrecedingLineBreak()) return false; continue;`): the
    /// next token must be a declaration starter on the same line. The contextual
    /// starters (`abstract`/`namespace`/`module`/`interface`/`type`/`global`) are
    /// matched by source value since they lex as plain identifiers.
    pub(super) fn peek_starts_ambient_declaration(&mut self) -> bool {
        if self.peek_preceded_by_line_terminator() {
            return false;
        }
        match self.peek_kind() {
            TokenKind::Keyword(
                KeywordKind::Const
                | KeywordKind::Let
                | KeywordKind::Var
                | KeywordKind::Function
                | KeywordKind::Class
                | KeywordKind::Enum,
            ) => true,
            // `declare async function` — the one starter carrying a `[no
            // LineTerminator here]` of its OWN, so the ambient reading is refused
            // here when `function` does not sit on the `async`'s line. Asking a
            // token later is what keeps this out of the `declare abstract⏎class`
            // trap (see `parse_declare_statement_kind`), where the ambient reading
            // is already committed and can no longer split into statements.
            TokenKind::Keyword(KeywordKind::Async) => {
                self.peek_followed_by_same_line_function_keyword()
            }
            TokenKind::Identifier => matches!(
                self.peek_value(),
                "abstract" | "namespace" | "module" | "interface" | "type" | "global"
            ),
            _ => false,
        }
    }

    /// The byte scan the one-past-peek predicates share: where the next token
    /// begins past the peeked one (skipping whitespace and comments), and whether
    /// that gap holds no line terminator — the answer a `[no LineTerminator here]`
    /// predicate needs. A comment spanning a line counts as one (per ASI rules).
    fn scan_past_peek(&mut self) -> (usize, bool) {
        self.peek_kind(); // populate the cache
        let after_peek = self.peek_end();
        let pos = scan::skip_whitespace_and_comments(self.source.as_bytes(), after_peek);
        (
            pos,
            !self.source[after_peek..pos].contains(is_es_line_terminator),
        )
    }

    /// Whether the peeked token is followed on the same line by an identifier.
    ///
    /// Used for `await using [no LineTerminator here] BindingIdentifier`, where
    /// the binding sits one token past the peek horizon.
    pub(super) fn peek_followed_by_same_line_binding_word(&mut self) -> bool {
        let (pos, same_line) = self.scan_past_peek();
        let bytes = self.source.as_bytes();
        same_line && scan::identifier_starts_at(bytes, pos) && {
            // A word continuing the *expression* reading instead of binding:
            // `await using in b` / `await using instanceof C` are await
            // expressions (`in`/`instanceof` are the word-shaped binary
            // operators), and `await using as T` / `await using satisfies T`
            // are casts of `await using` (acorn's reading at the canonical
            // ES2025; tsc would commit to a declaration binding
            // `as`/`satisfies`, but the drop-in oracle wins). Every other word
            // is a binding attempt — including
            // contextual keywords that are valid binding names (`async`,
            // `undefined`, `of`). Mirrors `peek_is_same_line_binding_word`.
            let end = scan::skip_identifier(bytes, pos);
            let word = &bytes[pos..end];
            word != b"in" && word != b"instanceof" && word != b"as" && word != b"satisfies"
        }
    }

    /// Whether the peeked token is followed by `=`, `;` or `:` — the tokens that
    /// continue a declarator whose binding is the peek (an initializer, the end
    /// of a C-style head's init, a type annotation).
    ///
    /// Used where `using of` reads two ways in a `for` head: a declaration of
    /// `of` (`for (using of = a; ;)`), or — the proposal's `[lookahead ≠ using
    /// of]`, which restricts the for-of `ForDeclaration` alone — a for-of over
    /// the identifier `using` (`for (using of items)`). tsc's
    /// `nextTokenIsEqualsOrSemicolonOrColonToken` draws the line at the same
    /// three tokens; an `=` opening `==` / `===` / `=>` is no initializer. A
    /// break before the token is fine: nothing past the binding carries `[no
    /// LineTerminator here]`.
    pub(super) fn peek_followed_by_declarator_continuation(&mut self) -> bool {
        let (pos, _) = self.scan_past_peek();
        let bytes = self.source.as_bytes();
        match bytes.get(pos) {
            Some(b';' | b':') => true,
            Some(b'=') => !matches!(bytes.get(pos + 1), Some(b'=' | b'>')),
            _ => false,
        }
    }

    /// Whether the peeked token is followed on the same line by the `function`
    /// keyword.
    ///
    /// Used for `declare async [no LineTerminator here] function`, where the
    /// keyword sits one token past the peek horizon. tsc's modifier lookahead
    /// bails on a break before `function`, so `declare async⏎function f(): void;`
    /// is not one ambient async signature there — and asking a token ahead is what
    /// lets that reading be declined *before* the `declare` dispatch commits to one
    /// it could no longer undo, the trap `declare abstract⏎class` sits in.
    ///
    /// What becomes of the residue is the ordinary expression-statement path's ASI
    /// question, which this predicate does not touch: tsc recovers into three
    /// statements, tsv rejects — as it did before `declare async` was accepted at all.
    pub(super) fn peek_followed_by_same_line_function_keyword(&mut self) -> bool {
        let (pos, same_line) = self.scan_past_peek();
        let bytes = self.source.as_bytes();
        same_line
            && pos < bytes.len()
            && &bytes[pos..scan::skip_identifier(bytes, pos)] == b"function"
    }

    /// Whether the cursor sits at a `using` declaration head — the contextual
    /// keyword followed on the same line by a binding word (`using [no
    /// LineTerminator here] BindingIdentifier`; a break, or an
    /// expression-continuation word, demotes `using` to a plain identifier —
    /// `peek_is_same_line_binding_word` spells both).
    ///
    /// One question, one predicate: every dispatch site asks exactly this, and a
    /// for head then adds only the for-of form's `[lookahead ≠ using of]`, which
    /// a C-style init's declaration of `of` escapes.
    pub(super) fn at_using_declaration(&mut self) -> bool {
        *self.current_kind() == TokenKind::Identifier
            && self.current_is("using")
            && self.peek_is_same_line_binding_word()
    }

    /// Whether the cursor sits at an `await using` declaration head. **Both** gaps
    /// carry `[no LineTerminator here]` — `await [no LT] using [no LT]
    /// BindingIdentifier` — so a break at either leaves an `await using`
    /// *expression* behind; a statement then splits under ASI, while a for head,
    /// having no ASI, is a syntax error. Splitting this question across the two
    /// dispatch sites is what let the for head lose both restrictions.
    ///
    /// Whether `await` may be an ordinary identifier here (`Goal::Script`) is the
    /// caller's question, not this one's — statement dispatch settles it first
    /// via `await_is_identifier`.
    pub(super) fn at_await_using_declaration(&mut self) -> bool {
        *self.current_kind() == TokenKind::Keyword(KeywordKind::Await)
            && self.peek_is_same_line_identifier()
            && self.peek_value() == "using"
            && self.peek_followed_by_same_line_binding_word()
    }

    /// Check if peek token could be a property name (identifier, keyword, string, or computed key)
    ///
    /// Used to detect getter/setter syntax where `get` and `set` are contextual keywords:
    /// - `{ get x() {} }` - getter (peek is `x` = identifier)
    /// - `{ get [expr]() {} }` - computed getter (peek is `[`)
    /// - `{ get }` - shorthand property (peek is `}`, not a property name, so NOT a getter)
    pub(super) fn peek_is_property_name(&mut self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Identifier
                | TokenKind::BracketOpen
                | TokenKind::String
                | TokenKind::Number
                | TokenKind::Keyword(_)
        )
    }

    /// Check if current token is an identifier or keyword.
    ///
    /// In JS/TypeScript, reserved words (keywords) can be used as property names
    /// in member expressions: `obj.class`, `obj.if`, `obj.default()`.
    ///
    /// This is distinct from `peek_is_property_name` which also allows `[` and strings.
    /// After `.` or `?.`, we expect just an identifier or keyword (not computed/string).
    pub(super) fn current_is_identifier_or_keyword(&self) -> bool {
        matches!(
            self.current.kind,
            TokenKind::Identifier | TokenKind::Keyword(_)
        )
    }

    /// Peek sibling of `current_is_identifier_or_keyword`: whether the next token
    /// is an identifier or any keyword (acorn/tsc `tokenIsIdentifierOrKeyword`).
    pub(super) fn peek_is_identifier_or_keyword(&mut self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Identifier | TokenKind::Keyword(_)
        )
    }

    /// Get the property name string from current token (identifier or keyword).
    ///
    /// Returns the string representation for property name contexts where both
    /// identifiers and keywords are valid (e.g., after `.` in member access).
    ///
    /// # Precondition
    /// Current token must be an identifier or keyword. Call `current_is_identifier_or_keyword()`
    /// to verify before calling this method.
    pub(super) fn current_property_name(&self) -> &'a str {
        match &self.current.kind {
            TokenKind::Identifier => self.current_value(),
            TokenKind::Keyword(kw) => kw.as_str(),
            _ => {
                debug_assert!(
                    false,
                    "current_property_name called on non-identifier/keyword token"
                );
                // Return empty string as fallback in release builds
                ""
            }
        }
    }

    /// Consume the current `IdentifierName` token — an identifier or any keyword —
    /// as an [`Identifier`] node spanning exactly that token.
    ///
    /// The consuming counterpart of [`Parser::current_is_identifier_or_keyword`],
    /// shared by the *key* positions that take an `IdentifierName`: the property
    /// after `.` / `?.` (`obj.class`, including a `new` callee's chain), a class
    /// member key, and a type-member key. `\u` escapes decode (`x.a` → name
    /// `a`; ecma262 `IdentifierName` StringValue) — acorn parity.
    ///
    /// # Precondition
    /// Current token must satisfy [`Parser::current_is_identifier_or_keyword`], so
    /// callers own the "not a name here" error and its wording.
    pub(super) fn parse_identifier_name_node(&mut self) -> Result<Identifier, Error> {
        debug_assert!(self.current_is_identifier_or_keyword());
        let (start, end) = self.current_pos();
        let name = self.current_ident_name();
        self.advance();
        Ok(Identifier::simple(
            name,
            Span::new(start as u32, end as u32),
        ))
    }

    /// Check if peek token could be a class member name (identifier, keyword, computed key, or private identifier)
    ///
    /// Used to detect accessor syntax in class bodies:
    /// - `get x() {}` - getter (peek is `x` = identifier)
    /// - `get #x() {}` - private getter (peek is `#`)
    /// - `get [expr]() {}` - computed getter (peek is `[`)
    pub(super) fn peek_is_class_member_name(&mut self) -> bool {
        matches!(
            self.peek_kind(),
            TokenKind::Identifier
                | TokenKind::BracketOpen
                | TokenKind::String
                | TokenKind::Number
                | TokenKind::Keyword(_)
                | TokenKind::Hash
        )
    }

    /// Parse a private identifier: `#name`
    ///
    /// Current token must be `#`. ecma262 `PrivateIdentifier :: # IdentifierName`
    /// is a single *lexical* token, which pins both halves of what may follow:
    ///
    /// - the name is an `IdentifierName`, so **every** reserved word is a valid
    ///   private name (`#default`, `#class`, `#true`) — not just the contextual
    ///   keywords a `BindingIdentifier` admits. The one reserved private name,
    ///   `#constructor`, is rejected by the `ClassElementName` early error at the
    ///   class-member key site, on decoded StringValue.
    /// - the name is *glued* to the `#`: `# a`, `#/*c*/a` and `#⏎a` are two tokens,
    ///   not a private name (acorn rejects them in the lexer). Without the check
    ///   tsv accepted them and reprinted `#a` — rewriting invalid code as valid.
    ///
    /// Returns the PrivateIdentifier beside its span, which includes the `#`.
    pub(super) fn parse_private_identifier(&mut self) -> Result<(PrivateIdentifier, Span), Error> {
        debug_assert!(matches!(self.current_kind(), TokenKind::Hash));
        let (start, hash_end) = self.current_pos();
        self.advance(); // consume '#'

        // The `IdentifierName` name channel decodes `\u` escapes, so an escaped
        // spelling names the same private name (`#\u0061` is `#a`) — acorn parity.
        let (name_start, end) = self.current_pos();
        let Some(name) = self.try_identifier_name() else {
            return Err(self.error_expected_after("identifier", "#"));
        };
        if name_start != hash_end {
            return Err(self.error_msg_at("A private name must follow '#' immediately", hash_end));
        }
        self.advance();

        Ok((
            PrivateIdentifier { name },
            Span::new(start as u32, end as u32),
        ))
    }
}
