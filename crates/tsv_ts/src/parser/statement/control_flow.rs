// Control flow statement parsing (if, for, while, switch, try, throw, break, continue, labeled)

use crate::ast::*;
use crate::lexer::{KeywordKind, TokenKind};
use tsv_lang::store::{flush_run, push_row};
use tsv_lang::{Error, Span};

use super::super::{Parser, RootEnd};

impl<'a, const V: bool> Parser<'a, V> {
    /// Parse if statement: `if (test) consequent` or `if (test) consequent else alternate`
    pub(super) fn parse_if_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'if' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::If)
        ));
        self.advance();

        // Parse condition: (test)
        self.expect(&TokenKind::ParenOpen)?;
        let test = self.indented(1, Self::parse_expression)?.id();
        self.expect(&TokenKind::ParenClose)?;

        // Parse consequent (can be any statement, including block)
        let consequent = self.parse_body_statement()?;
        let consequent_end = consequent.span().end;
        let consequent = self.push_stmt(consequent);

        // Check for optional else clause
        let (alternate, end) =
            if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Else)) {
                self.advance(); // consume 'else'
                // an `else if` is a level of the depth count and no indent
                let chained = matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::If));
                let alt = self.indented(-i32::from(chained), Self::parse_body_statement)?;
                let alt_end = alt.span().end;
                (Some(self.push_stmt(alt)), alt_end)
            } else {
                (None, consequent_end)
            };

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::IfStatement(IfStatement {
                test,
                consequent,
                alternate,
            }),
        })
    }

    /// Parse for statement: `for (init; test; update) body` or `for (left in/of right) body`
    /// Also handles `for await (left of right) body`
    pub(super) fn parse_for_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'for' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::For)
        ));
        self.advance();

        // Check for 'await' keyword: `for await (...)`
        let is_await = matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Await));
        // the keyword's own position: where a non-of head reports its rejection
        let await_at = if is_await {
            Some(self.current_pos().0)
        } else {
            None
        };
        if let Some(at) = await_at {
            // `for await` is an `[+Await]` production, so an `[~Await]` position rejects it,
            // read off `in_await` as the `await` expression reads it. At `Script` goal a
            // position a module would take it in — the top level, and the blocks under it —
            // refuses it with a goal gate: only a module holds the loop there, so the format
            // fallback reads the file as one (`parse_or_fallback`). A non-async
            // function body takes it at neither goal, a plain rejection. A class static
            // block is `[+Await]` and takes it; the bar there is the static-semantics early
            // error on any `await` in the block, deferred as `await x` there is.
            if !self.in_await {
                if self.in_await_if_module {
                    return Err(self.error_goal_gate_at(
                        "'for await' at the top level is only allowed in a module",
                        at,
                    ));
                }
                return Err(self.error_msg_at(
                    "'for await' is only allowed inside an async function or at the top level of a module",
                    at,
                ));
            }
            self.advance();
        }

        self.expect(&TokenKind::ParenOpen)?;

        // Parse init/left part - could be:
        // 1. Empty (for (;;))
        // 2. Variable declaration (for (let x = 0; ...))
        // 3. Expression (for (x = 0; ...))
        // 4. Variable declaration for-in/of (for (let x of ...))
        // 5. Expression pattern for-in/of (for (x of ...))

        if self.check(&TokenKind::Semicolon) {
            // Empty init: `for (;;)`. The for-await bar is read at each of the three
            // non-of grammar exits, always before the exit's own `;` — see
            // `reject_for_await_without_of`.
            self.reject_for_await_without_of(await_at)?;
            self.advance();
            return self.parse_for_standard(start, None);
        }

        // Read ahead of the head's parse: the for-of `[lookahead ∉ { let, … }]` below
        // is a rule about the head's leftmost token, whatever the head turns out to be.
        let starts_with_let = matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Let));

        if let Some(kind) = self.for_head_declaration_kind(starts_with_let) {
            let var_decl = self.parse_for_head_declaration(kind)?;

            let Some(form) = self.for_in_of_separator() else {
                // Standard for loop with a declaration as init, whose patterns take an
                // initializer as a declaration statement's do — checked past the
                // `for await` bar, which reports on the keyword ahead of anything else
                // ([`Self::reject_for_await_without_of`]).
                self.reject_for_await_without_of(await_at)?;
                self.reject_uninitialized_pattern(var_decl.declarations)?;
                let init = push_row(
                    &mut self.stores.payloads.for_heads,
                    ForInit::VariableDeclaration(var_decl),
                );
                return self.parse_c_style_for(start, await_at, Some(init));
            };

            // The rules a declaration owes a for-in/of head, stated once here — the
            // one place a declaration reaches `parse_for_in` / `parse_for_of` from.
            //
            // `ForDeclaration` is a single `ForBinding`, so a head binds exactly one
            // declarator; `for (let a, b of …)` is a syntax error (acorn reports an
            // unexpected token at the `in`/`of`).
            if var_decl.declarations.len() != 1 {
                return Err(self.error_expected_found("a single binding in a for-in/of header"));
            }
            if form == ForInOf::In
                && matches!(
                    kind,
                    VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing
                )
            {
                return Err(self.error_msg(&format!(
                    "'{}' declarations are not allowed in for-in loops",
                    kind.as_str()
                )));
            }
            // A `ForBinding` carries no `Initializer` either. A default *inside* a
            // binding pattern (`for (const {x = 1} of [])`) is a pattern default, not
            // a declarator initializer, and stays valid. The one extension is Annex
            // B's for-in `var` head (`for (var x = 1 in o)`, sloppy, a plain
            // identifier), out of scope at both goals — so every keyword and both
            // forms reject, as acorn and prettier do. The initializer's own `[~In]`
            // (`DeclaratorSite::ForHead`) is what brings a for-in head here at all
            // rather than letting the initializer swallow the `in`.
            if self
                .stores
                .view()
                .declarators(var_decl.declarations)
                .first()
                .is_some_and(|declarator| declarator.init.is_some())
            {
                return Err(self.error_msg(&format!(
                    "{} loop variable declaration may not have an initializer",
                    form.loop_name()
                )));
            }

            self.advance();
            let left = push_row(
                &mut self.stores.payloads.for_lefts,
                ForInOfLeft::VariableDeclaration(var_decl),
            );
            return match form {
                ForInOf::In => self.parse_for_in(start, await_at, left),
                ForInOf::Of => self.parse_for_of(start, left, is_await),
            };
        }

        // `for await (async of …)` — here `async` is a plain IdentifierReference
        // LHS, not the start of an `async … =>` arrow (which the generic
        // expression path would assume on seeing `async` followed by `of`). The
        // for-of `[lookahead ∉ { async of }]` restriction applies ONLY to the
        // non-await for-of, so this is gated on `is_await`; plain
        // `for (async of …)` keeps falling through to the normal path and stays
        // rejected (matching acorn).
        if is_await
            && matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Async))
            && self.peek_is_identifier()
            && self.peek_value() == "of"
        {
            let (id_start, id_end) = self.current_pos();
            let name = self.current_ident_name();
            self.advance(); // consume 'async'
            let async_ident = Expression::from_identifier(Identifier::simple(
                name,
                Span::new(id_start as u32, id_end as u32),
            ));
            self.advance(); // consume 'of'
            let async_ident = self.push_expr(async_ident);
            let left = push_row(
                &mut self.stores.payloads.for_lefts,
                ForInOfLeft::Pattern(async_ident),
            );
            return self.parse_for_of(start, left, is_await);
        }

        // Parse expression (could be init or left-hand side)
        // Use parse_expression_no_in to prevent `in` from being parsed as binary operator
        // a bare assignment as the init prints bare ([`Parser::self_pair`])
        let expr = self
            .pair_free_root(RootEnd::ForClause, Self::parse_expression_no_in)?
            .id();

        // A no-declaration for-in/of LHS is refined through `refine_assignable` (the
        // cover-grammar conversion): per the spec an `ObjectLiteral`/`ArrayLiteral` LHS
        // must cover an `AssignmentPattern` (enforcing the rest constraints + producing
        // the deep internal pattern, `ArrayExpression` → `ArrayPattern`), and any other
        // LHS must have a valid (non-`invalid`) assignment-target type — and, as the
        // WHOLE head, never an `AssignmentPattern` (`for ((a = b) of xs)`).
        let Some(form) = self.for_in_of_separator() else {
            // Standard for loop with expression init.
            let init = push_row(
                &mut self.stores.payloads.for_heads,
                ForInit::Expression(expr),
            );
            return self.parse_c_style_for(start, await_at, Some(init));
        };
        // `ForInOfStatement`'s of-forms carry `[lookahead ∉ { let, async of }]` (and
        // `[lookahead ≠ let]` for the for-await form), a restriction on the head's
        // leftmost TOKEN whatever shape follows it: `for (let of x)`, `for (let.x of y)`
        // and `for (let[0] of a)` are all syntax errors, and only `for ((let) … of x)`
        // says what they mean. The in-form restricts only `let [` (`[lookahead ≠ let
        // []`), so `for (let in o)` and `for (let.x in o)` are legal there while
        // `for (let[0] in o)` is not. acorn spells this the same way, off the token it
        // recorded before parsing the head. Of the three of-heads only `let.x` reaches
        // this check — `let of` reads as a declaration of `of` and dies at the missing
        // `;`, `let[0]` as an invalid binding pattern.
        if form == ForInOf::Of && starts_with_let {
            return Err(
                self.error_msg("The left-hand side of a for-of loop may not start with 'let'")
            );
        }
        // the pair the printer keeps around a `let` heading the clause (`for ((let) in o)`),
        // a level of the output's nesting
        if starts_with_let {
            self.printer_pair()?;
        }
        self.advance();
        let left = self.refine_for_head_target(expr)?.id();
        let left = push_row(
            &mut self.stores.payloads.for_lefts,
            ForInOfLeft::Pattern(left),
        );
        match form {
            ForInOf::In => self.parse_for_in(start, await_at, left),
            ForInOf::Of => self.parse_for_of(start, left, is_await),
        }
    }

    /// The declaration keyword a `for` head opens with, if it opens with one —
    /// `starts_with_let` is whether its first token is `let`.
    ///
    /// Every declaration keyword takes the same three heads, and one dispatch states
    /// them: the for-of `ForDeclaration` and the C-style init for all of them, the
    /// for-in `ForDeclaration` for `var`/`let`/`const` alone. A using declaration is a
    /// `LexicalDeclaration`, so it is the `let` case minus for-in, which the proposal's
    /// `ForInOfStatement` reserves for `let`/`const`; tsc parses both of its heads, and
    /// acorn does from ES2026, one edition past the oracle's pin (a cataloged
    /// divergence).
    ///
    /// `const` and `var` are declaration keywords outright; `let` is one only when a
    /// binding follows it ([`Parser::at_let_declaration`]) — `for (let in o)`,
    /// `for (let; ;)`, `for (let = 3; ;)` and `for (let.x in o)` are expression heads
    /// whose leftmost token happens to be the `IdentifierReference` `let`.
    ///
    /// The shared dispatch predicates own the using heads' `[no LineTerminator here]`
    /// restrictions; a head adds one rule of its own — the for-of form's `[lookahead ≠
    /// using of]`, which makes `for (using of items)` a for-of whose LHS is the plain
    /// identifier `using`. It restricts the for-of `ForDeclaration` alone, so a
    /// C-style init may still bind `of` (`for (using of = a; ; )`): one token past
    /// `of` decides, as tsc reads it
    /// ([`Parser::peek_followed_by_declarator_continuation`]).
    fn for_head_declaration_kind(
        &mut self,
        starts_with_let: bool,
    ) -> Option<VariableDeclarationKind> {
        if matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Const | KeywordKind::Var)
        ) || (starts_with_let && self.at_let_declaration())
        {
            Some(self.current_variable_kind())
        } else if self.at_await_using_declaration() {
            Some(VariableDeclarationKind::AwaitUsing)
        } else if self.at_using_declaration()
            && (self.peek_value() != "of" || self.peek_followed_by_declarator_continuation())
        {
            Some(VariableDeclarationKind::Using)
        } else {
            None
        }
    }

    /// The for-in/of separator the head's left side stopped at, if any — `None` is
    /// a C-style head.
    fn for_in_of_separator(&self) -> Option<ForInOf> {
        if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::In)) {
            Some(ForInOf::In)
        } else if self.current_is("of") {
            Some(ForInOf::Of)
        } else {
            None
        }
    }

    /// `for await` heads exactly one production: `ForInOfStatement`'s
    /// `for await ( … of AssignmentExpression ) Statement` and its two binding
    /// spellings. There is no for-await-in head and no for-await C-style head, so every
    /// head that fails to reach a for-of rejects — and the head parse has exactly three
    /// such exits, each of which asks here **before** consuming anything of its own: the
    /// empty init (`for (;;)`), the C-style separator ([`Self::parse_c_style_for`], both
    /// spellings of the init), and the for-in head ([`Self::parse_for_in`], whose entry
    /// *is* its exit).
    ///
    /// "Before" is the load-bearing word, and it is a **diagnostic** requirement rather
    /// than a grammatical one: a malformed head (`for await (a b)`) dies on the separator
    /// first, and that error would report at the stray token instead of on the `await`
    /// keyword acorn puts it on. Pinned by `tests/for_await_rejection.rs`.
    ///
    /// The rejection is a **content** obligation as much as a grammar one: `await` is
    /// printed off the `ForOfStatement`'s own flag, and a `ForInStatement` /
    /// `ForStatement` carries no such field, so a head accepted here would format to
    /// `for (x in o)` with the keyword simply gone. acorn spells the same bar as an
    /// `unexpected(awaitAt)` at each of its exits, and the error lands on the `await`
    /// keyword here too.
    fn reject_for_await_without_of(&self, await_at: Option<usize>) -> Result<(), Error> {
        if let Some(at) = await_at {
            return Err(self.error_msg_at("'for await' can only be used in for-of loops", at));
        }
        Ok(())
    }

    /// The C-style exit shared by both init spellings: reject a `for await` head, then
    /// take the separator the exit owes and build. Split out so the two callers cannot
    /// disagree about that order — the rejection has to precede the `expect`, per
    /// [`Self::reject_for_await_without_of`].
    fn parse_c_style_for(
        &mut self,
        start: usize,
        await_at: Option<usize>,
        init: Option<ForHeadId>,
    ) -> Result<Statement, Error> {
        self.reject_for_await_without_of(await_at)?;
        self.expect(&TokenKind::Semicolon)?;
        self.parse_for_standard(start, init)
    }

    /// Parse standard for loop: `for (init; test; update) body`. Carries no `await_at`:
    /// a `for await` head is barred at each of the three exits that reach a non-for-of
    /// builder, all of them before this is called
    /// ([`Self::reject_for_await_without_of`]).
    fn parse_for_standard(
        &mut self,
        start: usize,
        init: Option<ForHeadId>,
    ) -> Result<Statement, Error> {
        // Parse test (optional)
        let test = if self.check(&TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?.id())
        };
        self.expect(&TokenKind::Semicolon)?;

        // Parse update (optional)
        let update = if self.check(&TokenKind::ParenClose) {
            None
        } else {
            // a bare assignment as the update prints bare ([`Parser::self_pair`])
            Some(
                self.pair_free_root(RootEnd::ForClause, Self::parse_expression)?
                    .id(),
            )
        };
        self.expect(&TokenKind::ParenClose)?;
        // (the head's parts may stand on lines of their own)
        self.refuse_since(start);

        // Parse body
        let body = self.parse_body_statement()?;
        let end = body.span().end;
        let body = self.push_stmt(body);

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::ForStatement(ForStatement {
                init,
                test,
                update,
                body,
            }),
        })
    }

    /// Parse for-in loop: `for (left in right) body`. `await_at` is the head's `await`
    /// keyword if it had one — rejected here, since this is not a for-of
    /// (`reject_for_await_without_of`).
    fn parse_for_in(
        &mut self,
        start: usize,
        await_at: Option<usize>,
        left: ForLeftId,
    ) -> Result<Statement, Error> {
        self.reject_for_await_without_of(await_at)?;

        let right = self.parse_expression()?.id();
        self.expect(&TokenKind::ParenClose)?;

        let body = self.parse_body_statement()?;
        let end = body.span().end;
        let body = self.push_stmt(body);

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::ForInStatement(ForInStatement { left, right, body }),
        })
    }

    /// Parse for-of loop: `for (left of right) body`. The iterable is an
    /// `AssignmentExpression[+In]`, where a for-in object is a full `Expression`, so a bare
    /// comma ends it and the `)` it expects rejects the rest.
    fn parse_for_of(
        &mut self,
        start: usize,
        left: ForLeftId,
        r#await: bool,
    ) -> Result<Statement, Error> {
        let right = self.parse_assignment_expression()?.id();
        self.expect(&TokenKind::ParenClose)?;

        let body = self.parse_body_statement()?;
        let end = body.span().end;
        let body = self.push_stmt(body);

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::ForOfStatement(ForOfStatement {
                left,
                right,
                r#await,
                body,
            }),
        })
    }

    /// Parse while statement: `while (test) body`
    pub(super) fn parse_while_statement(&mut self) -> Result<Statement, Error> {
        let (test, body, span) = self.parse_paren_head_statement(KeywordKind::While)?;
        Ok(Statement {
            span,
            kind: StatementKind::WhileStatement(WhileStatement { test, body }),
        })
    }

    /// Parse with statement: `with (object) body`
    ///
    /// Sloppy-mode Script code only — the caller reads `Parser::strict` and rejects
    /// ahead of this. Its shape is `while`'s exactly, which is also how prettier
    /// prints it (one printer keyed on the node type).
    pub(super) fn parse_with_statement(&mut self) -> Result<Statement, Error> {
        let (object, body, span) = self.parse_paren_head_statement(KeywordKind::With)?;
        Ok(Statement {
            span,
            kind: StatementKind::WithStatement(WithStatement { object, body }),
        })
    }

    /// Parse the `keyword (expression) body` shape shared by `while` and `with` — the
    /// two statements whose head is one parenthesized expression and whose body is a
    /// single statement. Returns the head expression, the body, and the whole span.
    fn parse_paren_head_statement(
        &mut self,
        keyword: KeywordKind,
    ) -> Result<(ExprId, StmtId, Span), Error> {
        let (start, _) = self.current_pos();

        debug_assert_eq!(self.current_kind(), &TokenKind::Keyword(keyword));
        self.advance();

        // Parse the head: (expression)
        self.expect(&TokenKind::ParenOpen)?;
        let head = self.indented(1, Self::parse_expression)?.id();
        self.expect(&TokenKind::ParenClose)?;

        // Parse body
        let body = self.parse_body_statement()?;
        let end = body.span().end;
        let body = self.push_stmt(body);

        Ok((head, body, Span::new(start as u32, end)))
    }

    /// Parse do-while statement: `do body while (test);`
    pub(super) fn parse_do_while_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'do' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Do)
        ));
        self.advance();

        // Parse body
        let body = self.parse_body_statement()?;
        let body = self.push_stmt(body);

        // Expect 'while'
        if !matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::While)) {
            return Err(self.error_expected_after("'while'", "do statement body"));
        }
        self.advance();

        // The test stands past the body, which is a statement of its own: its `<` regions
        // do not reach it (`Parser::lt_regions_statement_base`).
        self.reset_lt_region_for_statement();

        // Parse condition: (test)
        self.expect(&TokenKind::ParenOpen)?;
        let test = self.indented(1, Self::parse_expression)?.id();
        self.expect(&TokenKind::ParenClose)?;

        // A semicolon is automatically inserted after a do-while's `)`
        // *unconditionally* (ASI rule 1, third bullet) — unlike ordinary
        // statement termination it needs no preceding line terminator and no
        // `}`/EOF lookahead, so this never errors. Consume an explicit `;` if
        // present; otherwise insert one implicitly. Local to do-while, so the
        // shared `semicolon()` helper stays restricted.
        if !self.eat(TokenKind::Semicolon)? {
            self.mark_do_while_end();
        }
        let end = self.prev_token_end() as u32;

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::DoWhileStatement(DoWhileStatement { body, test }),
        })
    }

    /// Parse switch statement: `switch (discriminant) { cases }`
    pub(super) fn parse_switch_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'switch' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Switch)
        ));
        self.advance();

        // Parse discriminant: (expr)
        self.expect(&TokenKind::ParenOpen)?;
        let discriminant = self.indented(1, Self::parse_expression)?.id();
        self.expect(&TokenKind::ParenClose)?;

        // Parse cases: { case ... }
        self.expect(&TokenKind::BraceOpen)?;
        // The clauses stand past the discriminant's `) {`: its `<` regions do not reach
        // their tests (`Parser::lt_regions_statement_base`).
        self.reset_lt_region_for_statement();
        let mark = self.stores.runs.case_scratch.mark();

        // the cases are siblings (`ListFrame`)
        let mut frame = self.list_frame();
        // `CaseBlock` holds at most one `DefaultClause` — a production, so a second one
        // rejects at its keyword. The count is per `CaseBlock`: a nested switch keeps its own.
        let mut seen_default = false;
        let heads = self.open_items();
        while !matches!(self.current_kind(), TokenKind::BraceClose | TokenKind::Eof) {
            if matches!(
                self.current_kind(),
                TokenKind::Keyword(KeywordKind::Default)
            ) {
                if seen_default {
                    return Err(self.error_msg(
                        "A 'default' clause cannot appear more than once in a 'switch' statement",
                    ));
                }
                seen_default = true;
            }
            let len = self.stores.runs.case_scratch.len_since(mark);
            frame.element(self, len);
            self.open_item();
            // one wire level: the `SwitchCase` (the depth limit's count)
            let case = self.nested(1, Self::parse_switch_case)?;
            self.stores.runs.case_scratch.push(case);
        }
        self.close_items(heads);
        frame.close(self);

        let (_, end) = self.current_pos();
        self.expect(&TokenKind::BraceClose)?;
        let cases = flush_run(
            &mut self.stores.runs.case_scratch,
            &mut self.stores.runs.cases,
            mark,
        );

        Ok(Statement {
            span: Span::new(start as u32, end as u32),
            kind: StatementKind::SwitchStatement(SwitchStatement {
                discriminant,
                cases,
            }),
        })
    }

    /// Parse switch case: `case test: consequent` or `default: consequent`
    fn parse_switch_case(&mut self) -> Result<SwitchCase, Error> {
        let (start, _) = self.current_pos();

        // Check for 'case' or 'default'
        let test = if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Case)) {
            self.advance();
            Some(
                self.with_case_test_return_type(Self::parse_expression)?
                    .id(),
            )
        } else if matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Default)
        ) {
            self.advance();
            None
        } else {
            return Err(self.error_expected("'case' or 'default'"));
        };

        self.expect(&TokenKind::Colon)?;
        let colon_end = self.prev_token_end();

        // Parse consequent statements until next case/default or closing brace
        let (consequent, end) = self.statement_list(1, |p, frame| {
            let mark = p.stores.stmt_list_scratch.mark();
            let mut last_end = colon_end;
            while !matches!(
                p.current_kind(),
                TokenKind::Keyword(KeywordKind::Case)
                    | TokenKind::Keyword(KeywordKind::Default)
                    | TokenKind::BraceClose
                    | TokenKind::Eof
            ) {
                let stmt = p.parse_statement()?;
                last_end = stmt.span().end_usize();
                let id = p.push_stmt(stmt);
                p.stores.stmt_list_scratch.push(id);
                frame.next(p);
            }
            Ok((p.flush_stmt_list(mark), last_end))
        })?;
        // The next clause's test stands past this clause's statements, whose `<` regions
        // do not reach it. A clause with NO statement ends none: only a `:` and a keyword
        // part its test from the next one, and tsv's own type-argument scan reads through
        // both (`case a < b < c:⏎case d >> (e):` is a list to it), so those two tests
        // stay one region.
        if !consequent.is_empty() {
            self.reset_lt_region_for_statement();
        }

        Ok(SwitchCase {
            test,
            consequent,
            span: Span::new(start as u32, end as u32),
        })
    }

    /// Parse try statement: `try { block } catch (param) { handler } finally { finalizer }`
    pub(super) fn parse_try_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'try' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Try)
        ));
        self.advance();

        // Parse try block
        let block = self.parse_block_statement()?;

        // Parse optional catch clause
        let handler: Option<CatchId> =
            if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Catch)) {
                // one wire level: the `CatchClause` over its parameter and block
                let handler = self.indented(-1, |p| p.nested(1, Self::parse_catch_clause))?;
                Some(push_row(&mut self.stores.payloads.catches, handler))
            } else {
                None
            };

        // Parse optional finally clause
        let finalizer = if matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Finally)
        ) {
            self.advance();
            Some(self.parse_block_statement()?)
        } else {
            None
        };

        // Must have at least catch or finally
        if handler.is_none() && finalizer.is_none() {
            return Err(self.error_msg("Missing catch or finally after try"));
        }

        let end = finalizer.as_ref().map_or_else(
            || handler.map_or(block.span.end, |h| self.stores.view().catch(h).span.end),
            |f| f.span.end,
        );

        let try_stmt = TryStatement {
            block,
            handler,
            finalizer,
        };
        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::TryStatement(push_row(
                &mut self.stores.payloads.try_stmts,
                try_stmt,
            )),
        })
    }

    /// Parse catch clause: `catch (param) { body }` or `catch { body }`
    fn parse_catch_clause(&mut self) -> Result<CatchClause, Error> {
        let (start, _) = self.current_pos();

        // Consume 'catch' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Catch)
        ));
        self.advance();

        // Parse optional parameter: (param) or (param: type) or ({destructuring}) or ({destructuring}: Type)
        let param = if self.eat(TokenKind::ParenOpen)? {
            // A catch binding is a `BindingIdentifier` — a plain identifier, a
            // contextual type keyword (`catch (any)`), or `await` at Script
            // `[~Await]` (all covered by `try_binding_name`) — with an optional
            // `: type` annotation; or a destructuring pattern.
            let param = if let Some(name) = self.try_binding_name() {
                let (id_start, id_end) = self.current_pos();
                self.advance();

                // Check for type annotation: param: type
                let (extra, param_end) = if self.check(&TokenKind::Colon) {
                    let ta = self.parse_type_annotation()?;
                    let end = ta.span.end as usize;
                    (Some(self.typed_extra(ta)), end)
                } else {
                    (None, id_end)
                };

                Expression::from_identifier(Identifier {
                    escaped_name: name.escaped,
                    name_len: name.identifier_len(),
                    name_plain_ascii: name.plain_ascii,
                    optional: false,
                    extra,
                    span: Span::new(id_start as u32, param_end as u32),
                })
            } else {
                match self.current_kind() {
                    // Destructuring binding with an optional type annotation:
                    // catch ({message}) / catch ([x, y]) / catch ({message}: ErrorType).
                    // A catch binding takes no optional `?` marker.
                    TokenKind::BraceOpen | TokenKind::BracketOpen => {
                        self.parse_destructured_binding(false)?
                    }
                    _ => {
                        return Err(self.error_expected("catch parameter"));
                    }
                }
            };

            self.expect(&TokenKind::ParenClose)?;
            Some(param)
        } else {
            None
        };

        #[cfg(feature = "_internal_ast_census")]
        if param.is_some() {
            tsv_lang::ast_census_probe::built_inline::<Expression>(1);
        }

        // Parse body
        let body = self.parse_block_statement()?;
        let end = body.span.end;

        Ok(CatchClause {
            param,
            body,
            span: Span::new(start as u32, end),
        })
    }

    /// Parse throw statement: `throw expr;`
    pub(super) fn parse_throw_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'throw' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Throw)
        ));
        self.advance();

        // throw must have an argument (no line terminator allowed between throw and expr)
        // ASI: `throw\nexpr` is a syntax error, not `throw; expr;`
        if self.can_insert_semicolon() {
            return Err(self.error_msg("Illegal newline after throw"));
        }

        let argument_token = self.current_pos().0;
        let argument = self.parse_expression()?.id();
        self.restricted_argument_pair(argument, argument_token)?;
        let end = self.semicolon_end()?;

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::ThrowStatement(ThrowStatement { argument }),
        })
    }

    /// Take the optional `LabelIdentifier` of a `break` / `continue`, or `None`
    /// when ASI ends the statement first (`break [no LineTerminator here]
    /// LabelIdentifier`, so a newline means the label-less form).
    ///
    /// The label set is [`Parser::at_reference_name`] — plain identifiers, the contextual
    /// keywords the lexer turns into `Keyword` tokens (`break async`, `continue
    /// string`), `let` (barred only by the deferred strict-mode early error), `await`
    /// exactly where the goal axis makes it an identifier (`break await` at Script
    /// `[~Await]`, reserved at Module), and `yield` only outside a generator. A bare
    /// `TokenKind::Identifier` test saw only the first group, so a label the
    /// *declaration* site accepted could not be referenced.
    ///
    /// Shared by both statements so the two cannot drift. The *declaration* side
    /// asks the same predicate, but at the statement dispatcher rather than inside
    /// [`Parser::parse_labeled_statement`] — see that function's note.
    fn take_optional_label_reference(&mut self) -> Result<Option<Identifier>, Error> {
        if self.can_insert_semicolon() || !self.at_reference_name() {
            return Ok(None);
        }
        let (label_start, label_end) = self.current_pos();
        let name = self.current_ident_name();
        self.advance();
        Ok(Some(Identifier::simple(
            name,
            Span::new(label_start as u32, label_end as u32),
        )))
    }

    pub(super) fn parse_break_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'break' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Break)
        ));
        self.advance();

        let label = self.take_optional_label_reference()?;

        let end = self.semicolon_end()?;

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::BreakStatement(BreakStatement { label }),
        })
    }

    /// Parse continue statement: `continue;` or `continue label;`
    pub(super) fn parse_continue_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        // Consume 'continue' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Continue)
        ));
        self.advance();

        let label = self.take_optional_label_reference()?;

        let end = self.semicolon_end()?;

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::ContinueStatement(ContinueStatement { label }),
        })
    }

    /// Parse debugger statement: `debugger;`
    pub(super) fn parse_debugger_statement(&mut self) -> Result<Statement, Error> {
        let (start, _) = self.current_pos();

        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Debugger)
        ));
        self.advance();

        let end = self.semicolon_end()?;

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::DebuggerStatement(DebuggerStatement),
        })
    }

    /// Parse labeled statement: `label: statement`
    pub(super) fn parse_labeled_statement(&mut self) -> Result<Statement, Error> {
        let (start, label_end) = self.current_pos();

        // Parse the label identifier. The `LabelIdentifier` set is
        // `Parser::at_reference_name` — plain identifiers plus every keyword-lexed word
        // the lexer produces that may still be a name here (`async:`, `string:`,
        // `let:`, `await:` at Script `[~Await]`, `yield:` only outside a generator).
        //
        // ⚠️ The gate lives at the *caller* — `parse_statement` dispatches here only
        // when `at_reference_name()` holds — and `try_ident_or_contextual_name` below is
        // a name-BUILDING channel, strictly wider: it applies neither the goal axis
        // to `await` nor the `[~Yield]` production guard to `yield`. So a second
        // caller that skipped the gate would accept `function* g() { yield: ; }`,
        // which must reject. The assert pins that contract at the one caller there
        // is (mirroring `expression_arrow.rs`'s `at_binding_name` assert);
        // `at_reference_name` is a pure `&self` predicate, so it is safe here.
        debug_assert!(self.at_reference_name());
        let name = self
            .try_ident_or_contextual_name()
            .ok_or_else(|| self.error_expected("label"))?;
        self.advance();

        let label = Identifier::simple(name, Span::new(start as u32, label_end as u32));

        // Consume ':'
        self.expect(&TokenKind::Colon)?;

        // Parse the labeled statement. Not `parse_body_statement`: the labelled item takes
        // the same rule, but reports its own message.
        let body_stmt = self.parse_single_statement()?;

        // `LabelledItem : Statement | FunctionDeclaration`. A lexical declaration
        // (`let`/`const`) and a class declaration are not labelable statements, and
        // neither is a function declaration: the `FunctionDeclaration` arm carries the
        // "It is a Syntax Error if any source text is matched by this production"
        // early error, and the relaxation that lifts it is Annex B §B.3.2 (Labelled
        // Function Declarations) — normative but optional for a non-browser host, and
        // out of tsv's grammar at both goals. So the rejection holds in strict code by
        // the core early error and in sloppy code for want of the carve-out (acorn
        // reports an unexpected token). The TypeScript declarations pass as they pass in
        // every single-statement position (`Parser::single_statement_declaration`): an
        // `enum`/`interface`/`type`/`namespace`, an `abstract` class and every `declare`
        // form, which tsc's parser and acorn-typescript accept (tsc's "a label is not
        // allowed here" is its binder's). A bodiless overload signature (async and
        // generator included) is a function declaration too, refused with the rest.
        let label_target_invalid = self.single_statement_declaration(&body_stmt).is_some();
        if label_target_invalid {
            return Err(self.error_msg_at(
                "A label can only precede a statement, not a declaration",
                body_stmt.span().start as usize,
            ));
        }

        let end = body_stmt.span().end;
        let body = self.push_stmt(body_stmt);

        Ok(Statement {
            span: Span::new(start as u32, end),
            kind: StatementKind::LabeledStatement(push_row(
                &mut self.stores.payloads.labeled_stmts,
                LabeledStatement { label, body },
            )),
        })
    }
}

/// The two for-in/of heads a `for` head's left side can end at
/// ([`Parser::for_in_of_separator`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ForInOf {
    In,
    Of,
}

impl ForInOf {
    /// The loop's name, for a diagnostic.
    const fn loop_name(self) -> &'static str {
        match self {
            Self::In => "for-in",
            Self::Of => "for-of",
        }
    }
}
