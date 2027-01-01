// Token matching: error construction, operator reads and expectations

use super::{Parser, PeekSlot};
use crate::ast::*;
use crate::lexer::{KeywordKind, TokenKind};
use tsv_lang::Error;

impl<'a, const V: bool> Parser<'a, V> {
    // Error construction helpers - reduce boilerplate for common error patterns

    /// Create an error with custom message at current position
    pub(super) fn error_msg(&self, message: &str) -> Error {
        Error::invalid_syntax(message.to_string(), self.current_pos().0)
    }

    /// Create an error with custom message at custom position
    pub(super) fn error_msg_at(&self, message: &str, position: usize) -> Error {
        Error::invalid_syntax(message.to_string(), position)
    }

    /// Create a **goal-gate** error at `position`: the construct is one only a module
    /// holds (`import` / `export` / `import.meta`, a top-level `for await`) met at
    /// `Goal::Script`. Marked so the format
    /// fallback can read the script attempt's death here as proof the source is a
    /// module rather than as one more position to compare
    /// (`Error::is_goal_gated`; `parse_or_fallback`).
    pub(super) fn error_goal_gate_at(&self, message: &str, position: usize) -> Error {
        Error::goal_gate(message.to_string(), position)
    }

    /// [`Parser::error_goal_gate_at`] at the current position.
    pub(super) fn error_goal_gate(&self, message: &str) -> Error {
        self.error_goal_gate_at(message, self.current_pos().0)
    }

    /// Create an error: "Expected X"
    pub(super) fn error_expected(&self, what: &str) -> Error {
        Error::invalid_syntax(format!("Expected {what}"), self.current_pos().0)
    }

    /// Create an error: "Expected X, found Y"
    pub(super) fn error_expected_found(&self, what: &str) -> Error {
        let kind = &self.current.kind;
        Error::invalid_syntax(
            format!("Expected {what}, found {kind}"),
            self.current_pos().0,
        )
    }

    /// Create an error: "Expected X, found Y" at custom position
    pub(super) fn error_expected_found_at(&self, what: &str, position: usize) -> Error {
        let kind = &self.current.kind;
        Error::invalid_syntax(format!("Expected {what}, found {kind}"), position)
    }

    /// Create an error: "Expected X after Y, found Z"
    pub(super) fn error_expected_after(&self, what: &str, after: &str) -> Error {
        let kind = &self.current.kind;
        Error::invalid_syntax(
            format!("Expected {what} after '{after}', found {kind}"),
            self.current_pos().0,
        )
    }

    /// Create an error: "Unexpected keyword 'X'"
    pub(super) fn error_unexpected_keyword(&self, kw: KeywordKind) -> Error {
        Error::invalid_syntax(format!("Unexpected keyword '{kw}'"), self.current_pos().0)
    }

    /// Create an error for the `with` statement in strict code. Named rather than folded
    /// into `error_unexpected_keyword` so the message says *why* the word is refused; a
    /// bare "unexpected keyword" reads like a parser gap for a construct that sloppy
    /// Script code accepts.
    pub(super) fn error_with_statement(&self) -> Error {
        Error::invalid_syntax(
            "The 'with' statement is not allowed in strict mode".to_owned(),
            self.current_pos().0,
        )
    }

    /// Create an error: `Expected ',' or '}' after list element, found …` — the quotes
    /// come from the punctuators' own `Display`, not from this template.
    pub(super) fn error_list_separator(
        &self,
        separator: &TokenKind,
        terminator: &TokenKind,
    ) -> Error {
        let kind = &self.current.kind;
        Error::invalid_syntax(
            // `TokenKind`'s `Display` already quotes a punctuator, so no quotes here.
            format!("Expected {separator} or {terminator} after list element, found {kind}"),
            self.current_pos().0,
        )
    }

    pub(super) fn check(&self, kind: &TokenKind) -> bool {
        &self.current.kind == kind
    }

    /// Check if current token is an assignment operator and return it.
    ///
    /// Returns `Some(operator)` for: `=`, `+=`, `-=`, `*=`, `/=`, `%=`, `**=`,
    /// `<<=`, `>>=`, `>>>=`, `&=`, `|=`, `^=`, `&&=`, `||=`, `??=`
    ///
    /// `inline(always)` because each `inline(always)` copy of
    /// [`Parser::parse_expression_operators`] holds a call site, and with two the hot one in
    /// [`Parser::parse_expression_bp`] stops inlining it.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(super) fn try_assignment_operator(&self) -> Option<AssignmentOperator> {
        match &self.current.kind {
            TokenKind::Equals => Some(AssignmentOperator::Assign),
            TokenKind::PlusEquals => Some(AssignmentOperator::AddAssign),
            TokenKind::MinusEquals => Some(AssignmentOperator::SubtractAssign),
            TokenKind::StarEquals => Some(AssignmentOperator::MultiplyAssign),
            TokenKind::SlashEquals => Some(AssignmentOperator::DivideAssign),
            TokenKind::PercentEquals => Some(AssignmentOperator::RemainderAssign),
            TokenKind::StarStarEquals => Some(AssignmentOperator::ExponentiateAssign),
            TokenKind::LeftShiftEquals => Some(AssignmentOperator::LeftShiftAssign),
            TokenKind::RightShiftEquals => Some(AssignmentOperator::RightShiftAssign),
            TokenKind::UnsignedRightShiftEquals => {
                Some(AssignmentOperator::UnsignedRightShiftAssign)
            }
            TokenKind::AmpersandEquals => Some(AssignmentOperator::BitwiseAndAssign),
            TokenKind::PipeEquals => Some(AssignmentOperator::BitwiseOrAssign),
            TokenKind::CaretEquals => Some(AssignmentOperator::BitwiseXorAssign),
            TokenKind::AmpersandAmpersandEquals => Some(AssignmentOperator::LogicalAndAssign),
            TokenKind::PipePipeEquals => Some(AssignmentOperator::LogicalOrAssign),
            TokenKind::QuestionQuestionEquals => Some(AssignmentOperator::NullishAssign),
            _ => None,
        }
    }

    pub(super) fn expect(&mut self, kind: &TokenKind) -> Result<(), Error> {
        if self.check(kind) {
            self.advance();
            Ok(())
        } else {
            Err(self.unexpected_token_err(kind))
        }
    }

    /// Construct the `UnexpectedToken` error for a failed `expect`. Cold-outlined
    /// out of the hot `expect` body: valid input never takes this branch, so the
    /// two `to_string` allocations + struct build shouldn't inflate the caller.
    #[cold]
    #[inline(never)]
    fn unexpected_token_err(&self, kind: &TokenKind) -> Error {
        Error::unexpected_token(
            kind.to_string(),
            self.current.kind.to_string(),
            self.current_pos().0,
        )
    }

    /// Expect `>` in type context, handling compound token splitting
    ///
    /// In TypeScript, compound tokens starting with `>` can appear in type contexts where
    /// they need to be split (e.g., `Array<Map<K, V>>`, `const k: <T>() => T = ...`).
    ///
    /// This method:
    /// - Consumes `>` normally if current token is `>`
    /// - Splits `>>` into `>` + `>`, consuming the first
    /// - Splits `>>>` into `>` + `>>`, consuming the first
    /// - Splits `>=` into `>` + re-lex (may become `=>`)
    /// - Splits `>>=` into `>` + re-lex (may become `>=` or `>` + `=`)
    /// - Splits `>>>=` into `>` + re-lex (may become `>>=`)
    ///   Consume a `>` in type context and return the end position of the consumed `>`.
    ///   Handles `>>`, `>>>`, `>=`, etc. by splitting the token.
    pub(super) fn greater_than_end_in_type(&mut self) -> Result<u32, Error> {
        let end = (self.current_pos().0 + 1) as u32;
        self.expect_greater_than_in_type()?;
        Ok(end)
    }

    pub(super) fn expect_greater_than_in_type(&mut self) -> Result<(), Error> {
        match self.current.kind {
            TokenKind::GreaterThan => {
                // Normal case: single `>`
                self.mark_type_args_close();
                self.advance();
                Ok(())
            }
            TokenKind::RightShift => {
                self.mark_type_args_close();
                // `>>` - split into `>` + `>`
                // Consume first `>` by advancing start position. The split
                // only narrows the current token — `current.end` and every
                // later token boundary are unchanged — so a cached peek (lexed
                // from `current.end`) stays valid and MUST be kept: clearing
                // it would desync the cache from the lexer's cursor (the next
                // fill would silently skip the peeked token). `prev_end` moves to
                // the consumed `>`'s end, as `advance` would have set it.
                self.current.start += 1;
                self.prev_end = self.current.start as usize;
                self.current.kind = TokenKind::GreaterThan;
                Ok(())
            }
            TokenKind::UnsignedRightShift => {
                self.mark_type_args_close();
                // `>>>` - split into `>` + `>>`
                // Consume first `>` by advancing start position; the cached
                // peek stays valid (see the `>>` arm).
                self.current.start += 1;
                self.prev_end = self.current.start as usize;
                self.current.kind = TokenKind::RightShift;
                Ok(())
            }
            TokenKind::GreaterThanEquals
            | TokenKind::RightShiftEquals
            | TokenKind::UnsignedRightShiftEquals => {
                // `>=`, `>>=`, `>>>=` - consume `>`, re-lex from next position
                // The remainder might combine with subsequent chars (e.g., `>=` -> `=>`)
                let new_start = self.current.start as usize + 1;
                self.prev_end = new_start;
                self.mark_odd();
                // Drop comments drained by a discarded peek — the seek below
                // re-lexes that region, and they'd be collected twice.
                //
                // They lie past this token, so only a peek taken while it is current
                // drained them, and no checkpoint is taken on a `>=`-family token: every
                // one stands on an arrow head, a `<` or a `@` (`parse_arrow_or_rewind`,
                // `parse_type_arguments_or_rewind`, `type_arguments_follower_settled`,
                // `parse_parameter`). So every live checkpoint's comment mark sits at or
                // below the ledger's top after the pop, and a rewind's `truncate` never
                // meets a mark above it. The pop moves no mark.
                let relex_from = self.span_pos(new_start);
                let ledger = self.comment_mark;
                while self
                    .stores
                    .comment_scratch
                    .frame(ledger)
                    .last()
                    .is_some_and(|c| c.span.start >= relex_from)
                {
                    self.stores.comment_scratch.pop(ledger);
                }
                let token = self.lexer.seek_and_next_token(new_start)?;
                self.current = token;
                self.current_decoded = self.current_decoded_to_pool();
                // Clear peek cache since token changed; a note on the dropped peek goes with
                // it, to be taken again as the token is lexed anew
                if let PeekSlot::Token(peek) = &self.peek
                    && self.escaped_keyword == Some(peek.start)
                {
                    self.escaped_keyword = None;
                }
                self.peek = PeekSlot::Empty;
                self.peek_decoded = None;
                Ok(())
            }
            _ => Err(Error::unexpected_token(
                "'>'".to_string(),
                self.current.kind.to_string(),
                self.current_pos().0,
            )),
        }
    }

    /// Whether the current token is `<` or the `<<` shift token, whose first
    /// `<` can open a type-argument list (`f<<T>(v: T) => void>()`) — the
    /// opening mirror of `check_greater_than_in_type`. `<<=` never splits: the
    /// `<=` remainder cannot continue a type-argument list (matches acorn).
    pub(super) fn check_less_than_in_type(&self) -> bool {
        matches!(
            self.current.kind,
            TokenKind::LessThan | TokenKind::LeftShift
        )
    }

    /// Expect `<` opening a type-argument list, splitting `<<` into `<` + `<`
    /// — the opening mirror of `expect_greater_than_in_type`.
    pub(super) fn expect_less_than_in_type(&mut self) -> Result<(), Error> {
        match self.current.kind {
            TokenKind::LessThan => {
                self.mark_type_args_open();
                self.advance();
                Ok(())
            }
            TokenKind::LeftShift => {
                // Consume the first `<` by advancing the token start; the
                // remainder is the inner `<`. The cached peek stays valid
                // (see `expect_greater_than_in_type`'s `>>` arm), and `prev_end`
                // moves to the consumed `<`'s end, as `advance` would have set it.
                self.current.start += 1;
                self.prev_end = self.current.start as usize;
                self.current.kind = TokenKind::LessThan;
                // judged as a shift, with a space due on each side
                self.mark_odd();
                Ok(())
            }
            _ => Err(Error::unexpected_token(
                "'<'".to_string(),
                self.current.kind.to_string(),
                self.current_pos().0,
            )),
        }
    }

    /// Check if current token is `>` or can be split to produce `>` (for type contexts)
    pub(super) fn check_greater_than_in_type(&self) -> bool {
        matches!(
            self.current.kind,
            TokenKind::GreaterThan
                | TokenKind::RightShift
                | TokenKind::UnsignedRightShift
                | TokenKind::GreaterThanEquals
                | TokenKind::RightShiftEquals
                | TokenKind::UnsignedRightShiftEquals
        )
    }

    /// Consume a token if it matches the given kind (optional token consumption)
    ///
    /// Returns `true` if the token was consumed, `false` otherwise. Consuming it lexes
    /// the token after it, and a lexer error there is returned at once — acorn's timing,
    /// where consuming a token reads the next. Held back instead, the error would read as
    /// the optional token's absence — a stray `=` in `function f(a = '\x4') {}`.
    ///
    /// Useful for optional syntax elements like:
    /// - Trailing commas: `[1, 2, 3,]` - eat(Comma) at end
    /// - Optional semicolons in some contexts
    /// - Optional type annotations: eat(Colon) to check presence
    ///
    /// # Example
    /// ```ignore
    /// let has_init = if self.eat(TokenKind::Equals)? {
    ///     Some(self.parse_expression()?.id())
    /// } else {
    ///     None
    /// };
    /// ```
    pub(super) fn eat(&mut self, kind: TokenKind) -> Result<bool, Error> {
        if self.check(&kind) {
            self.advance();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Consume a contextual keyword if present (identifier with specific value).
    /// Returns true if consumed, false otherwise; a lexer error on the token after it is
    /// returned, as [`Parser::eat`] returns one.
    #[inline]
    pub(super) fn eat_contextual_keyword(&mut self, keyword: &str) -> Result<bool, Error> {
        if matches!(self.current_kind(), TokenKind::Identifier) && self.current_is(keyword) {
            self.advance();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Check if the next (peek) token is a contextual keyword.
    /// Does not consume any tokens (only peeks).
    #[inline]
    pub(super) fn peek_is_contextual_keyword(&mut self, keyword: &str) -> bool {
        matches!(self.peek_kind(), TokenKind::Identifier) && self.peek_value() == keyword
    }

    /// Whether a type-predicate `is` follows the current subject token — the
    /// `parameterName [no LineTerminator here] is Type` rule (a newline before
    /// `is` makes it a stray token, matching acorn-typescript's
    /// `hasPrecedingLineBreak` guard, like the arrow `=>` / conditional
    /// `extends`). Assumes the current token is the predicate subject
    /// (`x` / `this`). Shared by the return-position predicate parser and the
    /// `this is T` primary-type sites. Does not consume any tokens (only peeks).
    #[inline]
    pub(super) fn peek_predicate_is_ahead(&mut self) -> bool {
        self.peek_is_contextual_keyword("is") && !self.peek_preceded_by_line_terminator()
    }

    /// Eat a leading `asserts` type-predicate keyword, committing only when an
    /// identifier or keyword follows it. Mirrors tsc's `parseNonArrayType`
    /// dispatch (`parser.ts`): `asserts` is a type-predicate prefix iff
    /// `nextTokenIsIdentifierOrKeyword` — otherwise (punctuation/literal: `{`,
    /// `[`, `<`, `.`, `|`, `&`, `;`, …) it stays an ordinary type name
    /// (`: asserts`, `: asserts[]`, `: asserts<T>`, `: asserts.Foo`), left
    /// unconsumed for the caller to parse as a regular type. When a *reserved*
    /// keyword follows (`asserts extends …`), the prefix commits and the caller
    /// then rejects it as a missing parameter name — matching tsc, which parses
    /// the keyword as the asserted identifier and errors.
    /// The asserted name must also be on the SAME line: tsc gates the whole reading on
    /// `lookAhead(nextTokenIsIdentifierOrKeywordOnSameLine)`, so across a break `asserts`
    /// is the ordinary type reference of that name and what follows begins nothing valid
    /// (TS1434; prettier rejects with it). acorn instead welds into the very
    /// `TSTypePredicate` it builds for the same-line spelling, discarding the line
    /// terminator — the shape target is not the validity oracle, so tsv follows tsc.
    /// Per ecma262 §sec-comments a block comment holding a line terminator IS one, so
    /// `asserts /*⏎*/ a` declines on the same rule.
    pub(super) fn eat_type_predicate_asserts(&mut self) -> Result<bool, Error> {
        if matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is("asserts")
            && self.peek_is_identifier_or_keyword()
            && !self.peek_preceded_by_line_terminator()
        {
            self.advance();
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Check if a semicolon can be inserted at the current position (ASI).
    ///
    /// Returns true if:
    /// - Current token is EOF, OR
    /// - Current token is `}`, OR
    /// - A line terminator occurred between the previous token and current token
    ///
    /// This is the core ASI detection per ECMAScript spec section 12.9.
    pub(super) fn can_insert_semicolon(&self) -> bool {
        matches!(self.current.kind, TokenKind::Eof | TokenKind::BraceClose)
            || self.had_line_terminator
    }

    /// Consume a semicolon, or accept if ASI allows one.
    ///
    /// This is the main ASI entry point for statement termination.
    /// Use this instead of `expect(&TokenKind::Semicolon)` for statement-ending semicolons.
    ///
    /// Returns Ok(()) if:
    /// - A semicolon token was consumed, OR
    /// - ASI conditions allow implicit semicolon insertion
    ///
    /// Returns Err if neither explicit semicolon nor ASI conditions are met.
    /// Consume a semicolon and return the end position (including the semicolon).
    /// Use this for statement spans that include the trailing semicolon.
    pub(super) fn semicolon_end(&mut self) -> Result<u32, Error> {
        self.semicolon()?;
        Ok(self.prev_token_end() as u32)
    }

    pub(super) fn semicolon(&mut self) -> Result<(), Error> {
        if self.eat(TokenKind::Semicolon)? {
            return Ok(());
        }
        if self.can_insert_semicolon() {
            return Ok(());
        }
        Err(self.error_expected("';'"))
    }

    /// Handle list separator (comma) and terminator in list parsing
    ///
    /// Consolidates comma/terminator handling across:
    /// - Object properties: `{ a: 1, b: 2 }`
    /// - Array elements: `[1, 2, 3]`
    /// - Function parameters: `fn(a, b, c)`
    /// - Type parameters: `Array<T, U>`
    ///
    /// Returns:
    /// - `Ok(true)` if more elements expected (found separator, not at terminator)
    /// - `Ok(false)` if list ended (found terminator or trailing separator)
    /// - `Err(Error)` if neither separator nor terminator found
    ///
    /// Handles trailing separators uniformly: `[1, 2,]` is valid
    ///
    /// # Example
    /// ```ignore
    /// loop {
    ///     properties.push(self.parse_property()?);
    ///     if !self.expect_list_separator(&TokenKind::Comma, &TokenKind::BraceClose)? {
    ///         break;
    ///     }
    /// }
    /// ```
    pub(super) fn expect_list_separator(
        &mut self,
        separator: &TokenKind,
        terminator: &TokenKind,
    ) -> Result<bool, Error> {
        if self.check(separator) {
            self.advance();
            if self.check(terminator) {
                Ok(false) // Trailing separator, end of list
            } else {
                Ok(true) // More elements expected
            }
        } else if self.check(terminator) {
            Ok(false) // End of list
        } else {
            Err(self.error_list_separator(separator, terminator))
        }
    }
}
