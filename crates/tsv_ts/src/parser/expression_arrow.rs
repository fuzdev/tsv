// Arrow function parsing: predicate scans (`x =>`, `(...) =>`, `<T>() =>`) and
// the builders for parenthesized, single-param, generic, and async arrows. The
// Pratt kernel in `expression.rs` calls into these; they never call back into it.

use crate::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, Expression, ExpressionKind, Identifier, Run,
};
use crate::dialect::Dialect;
use crate::lexer::TokenKind;
use tsv_lang::source_scan::OperandGrammar;
use tsv_lang::store::push_row;
use tsv_lang::{Error, Span};

use super::expression_lookahead::{ArrowHead, scan_arrow_after_identifier};
use super::{ExprRet, Parser};

impl<'a, const V: bool> Parser<'a, V> {
    /// A value run of the one parameter of a parenless arrow.
    #[inline]
    fn single_param_run(&mut self, param: Expression) -> Run<Expression> {
        let mark = self.stores.expr_scratch.mark();
        self.stores.expr_scratch.push(param);
        self.flush_expr_run(mark)
    }

    /// Consume the arrow `=>`, enforcing `ArrowFunction`'s `[no LineTerminator here]`
    /// restriction (ecma262): no line terminator between the arrow parameters (or
    /// return type) and `=>`. A bare newline, a line comment, or a block comment
    /// containing or followed by a newline in that gap is a syntax error — acorn
    /// rejects it (the cover grammar reinterprets the `(…)` as a parenthesized
    /// expression, leaving `=>` unexpected), and as a drop-in replacement tsv must
    /// too. The byte-scan arrow predicates skip newlines, so this is the single
    /// enforcement point, shared by the paren, single-param, generic, and async
    /// arrow builders. A same-line block comment (`(a) /* c */ =>`) carries no line
    /// terminator and stays valid.
    /// Consume the arrow's `=>` and return the byte offset of its `=` (the arrow
    /// token start), so builders can record it on the node instead of the printer
    /// re-scanning source for it.
    fn expect_arrow(&mut self) -> Result<u32, Error> {
        if self.check(&TokenKind::Arrow) && self.had_line_terminator {
            return Err(self.error_msg("Line terminator not permitted before '=>'"));
        }
        // Full-document coordinate (`current_pos` adds `base_offset`), matching the
        // AST spans the printer indexes with — NOT the raw `self.current.start`, which
        // is slice-relative under Svelte embedding. Same reason `params_start` does this.
        let arrow_token = self.current_pos().0 as u32;
        self.expect(&TokenKind::Arrow)?;
        Ok(arrow_token)
    }

    /// Parse the arrow function whose head a byte-scan predicate just matched, under
    /// tsc's one context rule about its return type — the
    /// `allowReturnTypeInArrowFunction` check in
    /// `parseParenthesizedArrowFunctionExpression`.
    ///
    /// In a conditional's consequent the `:` after a parenthesized head may be the
    /// conditional's own: `a ? (b) : c => d` is `a ? b : (c => d)`, not an arrow
    /// `(b): c => d` with nothing left to end the conditional. tsc parses the arrow
    /// anyway and keeps it only when **another `:` follows** it (`a ? (b): c => d : e`
    /// — a syntax error read any other way, since JS has no second colon
    /// there); otherwise it rewinds and reads the head as a parenthesized expression.
    /// The same here: while the return type is barred
    /// ([`Parser::arrow_return_type_barred`]) the parse runs from a
    /// [`Parser::checkpoint`], and an annotated arrow not followed by `:` is rewound
    /// — `None` hands the head back for the caller to read as what it otherwise is
    /// (a grouped expression, a type assertion, a call to `async`). Outside a
    /// consequent, and for an arrow without an annotation, `parse` is the whole
    /// story. The bar reaches only heads at the consequent's own grouping depth;
    /// inside any delimiter opened since the `?`, and in a `[+In]` body or a
    /// `yield` argument, the annotation is always allowed, as tsc passes `true`
    /// there.
    ///
    /// Only an **annotated** head is ever in question (tsc's `hasReturnColon` gate),
    /// and the annotation is read off the bytes ([`ArrowHead::has_return_type`])
    /// before the parse rather than off the node after it, because an annotated head
    /// that fails to parse as an arrow is rewound too — `a ? (b + c) : d => e` is a
    /// head tsc never reads as a signature, and its `tryParse` rewinds where tsv's
    /// parameter parse errors. A body error rewinds the same way, to a verdict tsc
    /// shares: the parenthesized reading hands the same body to the alternate's
    /// arrow, which fails on it again. A head without an annotation parses straight,
    /// so a body error there keeps its message. Two errors are handed back instead of
    /// rewound. A **goal gate** ([`Error::is_goal_gated`]) fires on an
    /// `import.meta` token the parenthesized reading has to consume as well, so the
    /// file is no script either way, and rewinding would trade the one mark the format
    /// fallback reads for a position-only error further on. A **depth refusal**
    /// (`ErrorKind::TooDeep`) is no verdict on the reading.
    ///
    /// An **unambiguous** head — one tsc reads as a signature without asking
    /// ([`ArrowHead::commits_to_signature`], its `Tristate.True`) — is not
    /// speculated on at all: tsc parses it committed and with
    /// `allowReturnTypeInArrowFunction: true`, and that `true` reaches the arrow's
    /// BODY, so an annotated head inside the body keeps its own annotation and the
    /// conditional runs out of `:`. Speculating instead would parse the body under
    /// the bar, truncate it, find the `:` the inner annotation would have taken and
    /// keep the outer arrow — accepting `a ? (b: B): c => (d): e => f;`, which
    /// neither tsc nor acorn reads any way at all. So the commit is not an
    /// optimization: it is the rule for those heads, and the lifted flag is the
    /// point of it.
    ///
    /// **JS** has no return types, so the `:` behind any other barred head is always the
    /// enclosing construct's and the head is handed back without a parse
    /// (`x ? (a) ? (b) : c => d : e`, which TypeScript reads as `x ? (a) ? ((b): c => d) : e`
    /// and refuses). A `case` clause's test is barred there too, since its `:` follows the test
    /// (`case (a): b => c`), as is a `yield` argument in a consequent
    /// ([`Parser::with_yield_argument_return_type`]). An annotated head anywhere else, or one
    /// that commits, is one no JS text holds, and parses as TypeScript.
    ///
    /// `parse` is a plain `fn` pointer rather than a generic closure so the cold
    /// half below has ONE body across the three head sites; the fast path inlines
    /// here, where the pointer is a constant and the call stays direct.
    #[inline]
    pub(super) fn parse_arrow_or_rewind(
        &mut self,
        head: ArrowHead,
        parse: fn(&mut Self) -> Result<ExprRet, Error>,
    ) -> Result<Option<ExprRet>, Error> {
        if !self.arrow_return_type_barred() || !head.has_return_type(self.source.as_bytes()) {
            return parse(self).map(Some);
        }
        self.parse_annotated_arrow_in_consequent(head, parse)
    }

    /// The cold half of [`Parser::parse_arrow_or_rewind`]: an annotated head in a
    /// barred context, either committed with the bar lifted (an unambiguous head)
    /// or parsed from a checkpoint and kept only when `:` follows.
    #[cold]
    #[inline(never)]
    fn parse_annotated_arrow_in_consequent(
        &mut self,
        head: ArrowHead,
        parse: fn(&mut Self) -> Result<ExprRet, Error>,
    ) -> Result<Option<ExprRet>, Error> {
        if head.commits_to_signature(self.source.as_bytes()) {
            return self.with_arrow_return_type_allowed(parse).map(Some);
        }
        if self.dialect == Dialect::Js {
            return Ok(None);
        }
        let checkpoint = self.checkpoint();
        let parsed = parse(self);
        match self.settle(parsed) {
            Ok(arrow) if self.check(&TokenKind::Colon) => Ok(Some(arrow)),
            // a goal gate fires on a module-only token the parenthesized reading has to
            // consume too, so rewinding would only trade it for whatever error that
            // reading hits first — and the format fallback reads the gate, not the position
            Err(error) if error.is_goal_gated() => Err(error),
            // a depth limit is no verdict on the reading: the other one would be taken for
            // the stack's sake, not the grammar's
            Err(error) if error.kind() == tsv_lang::ErrorKind::TooDeep => Err(error),
            Ok(_) | Err(_) => {
                self.rewind(checkpoint);
                Ok(None)
            }
        }
    }

    /// The grammar the raw scans ahead of the parse read its text by
    /// (`crate::__private::operand_grammar`).
    #[inline]
    pub(super) fn operand_grammar(&self) -> &'static OperandGrammar {
        crate::__private::operand_grammar(self.dialect)
    }

    /// Check if current position starts an arrow function
    ///
    /// Scans ahead looking for pattern: `(` ... `)` `=>`. Returns the head
    /// (slice-relative, like `self.current.start`) when it is one — what
    /// `parse_arrow_or_rewind` asks its two byte questions of.
    pub(super) fn paren_arrow_function_start(&self) -> Option<ArrowHead> {
        ArrowHead::at_paren(
            self.source.as_bytes(),
            self.current.start as usize,
            self.operand_grammar(),
        )
    }

    /// Check if current position starts a single-param arrow function: `x =>`
    ///
    /// Scans ahead looking for pattern: `identifier` `=>`
    pub(super) fn is_single_param_arrow_start(&self) -> bool {
        // The current token IS the identifier, so its end is already known — see
        // `scan_arrow_after_identifier`, which no longer re-walks the name to find it.
        // Slice-relative like `self.source`, matching the byte slice this indexes.
        scan_arrow_after_identifier(self.source.as_bytes(), self.current.end as usize)
    }

    /// Whether the peeked token, after an `async` on its line, is a keyword-lexed word that
    /// is the single unparenthesized parameter of an async arrow: `async from => …`. The
    /// peeked twin of [`Parser::is_single_param_arrow_start`].
    ///
    /// The `=>` is required, where a plain identifier needs none: `async as T` and
    /// `async satisfies T` are assertions on a name `async`. `await` is not taken, though
    /// the parenthesized `async (await) => …` is at Script goal
    /// ([`Parser::await_is_binding_name`]): the bare spelling is a syntax error at either goal.
    pub(super) fn peek_is_keyword_arrow_param(&self, peek: &TokenKind) -> bool {
        matches!(peek, TokenKind::Keyword(kw) if self.keyword_is_expression_identifier(*kw))
            && scan_arrow_after_identifier(self.source.as_bytes(), self.peek_end())
    }

    /// Check if current position starts a generic arrow function: `<T>() =>`
    ///
    /// Scans ahead looking for pattern: `<` ... `>` `(` ... `)` `=>`. Asked at a `<` token.
    ///
    /// Returns the head (slice-relative, like `self.current.start`) when it is one
    /// — what `parse_arrow_or_rewind` asks its two byte questions of.
    pub(super) fn generic_arrow_function_start(&self) -> Option<ArrowHead> {
        ArrowHead::at_type_parameters(
            self.source.as_bytes(),
            self.current.start as usize,
            self.operand_grammar(),
        )
    }

    /// Check if the peeked token, a `(` or a `<` behind an `async` on its line, starts an
    /// async arrow function's head: `async (…) =>`, `async <T>(…) =>`. Behind any other name
    /// the same text is a call, a list of type arguments or a comparison, and so it is behind
    /// an `async` without the `=>`.
    pub(super) fn peek_async_arrow_function_start(&mut self) -> Option<ArrowHead> {
        let peek = self.peek_kind();
        let start = self.peek_start();
        let bytes = self.source.as_bytes();
        let grammar = self.operand_grammar();
        match peek {
            TokenKind::ParenOpen => ArrowHead::at_paren(bytes, start, grammar),
            TokenKind::LessThan => ArrowHead::at_type_parameters(bytes, start, grammar),
            _ => None,
        }
    }

    /// Parse generic arrow function: `<T>() => ...`, `<T, U extends V>() => ...`
    pub(super) fn parse_generic_arrow_function(&mut self) -> Result<ExprRet, Error> {
        let (start, _) = self.current_pos();

        // Parse type parameters: <T, U extends V, ...>
        let type_parameters = self.parse_type_parameters()?;

        // Capture paren position before parsing params
        let (params_start, _) = self.current_pos();

        // Params + body in the arrow's own `[~Await, ~Yield]` context (an arrow is
        // never async/generator itself; the return type between them is await-free,
        // and `yield` in an arrow inside a generator is a plain identifier).
        let (params, return_type, body, arrow_token) = self.with_fn_context(false, false, |p| {
            let params = p.parse_parameter_list_no_decorators()?;
            // Return type annotation: <T>(): type => ... or type predicate
            let return_type = p.parse_optional_return_type()?;
            p.arrow_return_pair(return_type.as_ref())?;
            let arrow_token = p.expect_arrow()?; // consume '=>' (no LineTerminator before it)
            let body = p.parse_arrow_body()?;
            Ok((params, return_type, body, arrow_token))
        })?;
        let end = self.prev_token_end() as u32;
        debug_assert!(
            body.span(self.stores.view()).end <= end,
            "an arrow's extent encloses its body"
        );

        let arrow = push_row(
            &mut self.stores.payloads.arrow_fns,
            ArrowFunctionExpression {
                type_parameters: Some(type_parameters),
                params,
                body,
                return_type,
                r#async: false,
                params_start: Some(params_start as u32),
                arrow_token,
            },
        );
        Ok(self.push_head_ret(Expression {
            span: Span::new(start as u32, end),
            kind: ExpressionKind::ArrowFunctionExpression(arrow),
        }))
    }

    /// Parse arrow function body: expression or block statement
    ///
    /// The body is one wire level below the arrow (the depth limit's count,
    /// [`Parser::nested`]): the recursion `a => b => c` passes no grouping delimiter. A block
    /// body enters it with the body's own levels, in one count.
    fn parse_arrow_body(&mut self) -> Result<ArrowFunctionBody, Error> {
        if self.check(&TokenKind::BraceOpen) {
            // A block body is a `FunctionBody` (`[+In]`) — `in` is the binary
            // operator even when this arrow sits in a for-header init — and a fresh
            // frame for a parenthesized arrow's return type.
            let block = self.with_body_frame(|p| p.parse_function_body_levels(3))?;
            Ok(ArrowFunctionBody::BlockStatement(block))
        } else {
            // A concise body is `AssignmentExpression[?In]` — it inherits the
            // outer In context, so `for (a = () => x in y;;)` still rejects.
            // Use assignment_expression so comma doesn't consume next object property
            let body_start = self.current_pos().0;
            let body = self.nested(1, Self::parse_assignment_expression)?.id();
            // a bare body the printer parenthesizes — a conditional (`() => (a ? b : c)`),
            // or one its position takes a pair around (`() => (@dec class {})`, asked of
            // the printer's predicate) — a level of the output's nesting
            if V && matches!(
                self.expr(body).kind,
                ExpressionKind::ArrowFunctionExpression(_)
            ) {
                self.mark_odd();
            }
            let view = self.stores.view();
            let body_node = view.expr(body);
            if body_node.span().start as usize == body_start
                && (matches!(body_node.kind, ExpressionKind::ConditionalExpression(_))
                    || crate::printer::printer_adds_operand_pair(
                        view,
                        body_node,
                        crate::printer::ParenContext::ArrowBody,
                        self.in_for_header,
                    ))
            {
                self.printer_pair()?;
            }
            Ok(ArrowFunctionBody::Expression(body))
        }
    }

    /// Parse arrow function with parentheses: `() => expr` or `(x, y) => expr` or `() => { ... }`
    ///
    /// Supports:
    /// - No parameters: `() => expr`
    /// - Single parameter: `(x) => expr`
    /// - Multiple parameters: `(x, y) => expr`
    /// - Destructuring parameters: `([a, b]) => ...`, `({x, y}) => ...`
    /// - Default values: `(a = 1) => ...`
    /// - Expression body: `() => expr`
    /// - Block body: `() => { ... }`
    ///
    /// Note: Single parameter without parens (`x => expr`) is handled by
    /// `parse_single_param_arrow_function()`.
    pub(super) fn parse_arrow_function(&mut self) -> Result<ExprRet, Error> {
        let (start, _) = self.current_pos();

        // Capture paren position before parsing params
        let (params_start, _) = self.current_pos();

        // Params + body in the arrow's own `[~Await, ~Yield]` context (an arrow is
        // never async/generator itself).
        let (params, return_type, body, arrow_token) = self.with_fn_context(false, false, |p| {
            let params = p.parse_parameter_list_no_decorators()?;
            // Return type annotation: (): type => ... or type predicate
            let return_type = p.parse_optional_return_type()?;
            p.arrow_return_pair(return_type.as_ref())?;
            let arrow_token = p.expect_arrow()?; // consume '=>' (no LineTerminator before it)
            let body = p.parse_arrow_body()?;
            Ok((params, return_type, body, arrow_token))
        })?;
        let end = self.prev_token_end() as u32;
        debug_assert!(
            body.span(self.stores.view()).end <= end,
            "an arrow's extent encloses its body"
        );

        let arrow = push_row(
            &mut self.stores.payloads.arrow_fns,
            ArrowFunctionExpression {
                // Generic arrows like <T>() => {} are handled by parse_generic_arrow_function()
                type_parameters: None,
                params,
                body,
                return_type,
                // Non-async arrow function; async ones are parsed via parse_async_arrow_function
                r#async: false,
                params_start: Some(params_start as u32),
                arrow_token,
            },
        );
        Ok(self.push_head_ret(Expression {
            span: Span::new(start as u32, end),
            kind: ExpressionKind::ArrowFunctionExpression(arrow),
        }))
    }

    /// Parse single-parameter arrow function without parentheses: `x => expr`
    pub(super) fn parse_single_param_arrow_function(&mut self) -> Result<ExprRet, Error> {
        let (start, _) = self.current_pos();

        // Parse the single parameter: a plain identifier, a contextual type keyword
        // (`any => …`), or `await` as a `BindingIdentifier` at Script `[~Await]`
        // (`await => …`) — the dispatcher gates every reachable case through the
        // `try_binding_name` binding-name predicate.
        debug_assert!(self.at_binding_name());
        let (id_start, id_end) = self.current_pos();
        let name = self.current_ident_name();
        // the parameter's levels in the format's output, which writes it in a pair
        // (`(a) => …`): its `Identifier` and the pair's grouping — a step that returns before
        // the body (the depth limit's count, `Parser::nested`)
        self.nested(2, |_| Ok(()))?;
        self.advance();

        let params = self.single_param_run(Expression::from_identifier(Identifier::simple(
            name,
            Span::new(id_start as u32, id_end as u32),
        )));

        let arrow_token = self.expect_arrow()?; // consume '=>' (no LineTerminator before it)

        // Non-async single-param arrow body is `[~Await]`.
        let body = self.with_fn_context(false, false, Self::parse_arrow_body)?;
        let end = self.prev_token_end() as u32;
        debug_assert!(
            body.span(self.stores.view()).end <= end,
            "an arrow's extent encloses its body"
        );

        let arrow = push_row(
            &mut self.stores.payloads.arrow_fns,
            ArrowFunctionExpression {
                type_parameters: None,
                params,
                body,
                return_type: None, // Single-param without parens can't have return type
                r#async: false,
                params_start: None, // No parens for single-param arrows
                arrow_token,
            },
        );
        Ok(self.push_head_ret(Expression {
            span: Span::new(start as u32, end),
            kind: ExpressionKind::ArrowFunctionExpression(arrow),
        }))
    }

    /// Parse async arrow function after 'async' has been consumed: `() => ...`, `x => ...`, or
    /// `<T>() => ...`
    pub(super) fn parse_async_arrow_function_after_async(
        &mut self,
        start: usize,
    ) -> Result<ExprRet, Error> {
        // Check for type parameters: `async <T>() => ...`
        let type_parameters = self.parse_optional_type_parameters()?;

        // Parse parameter list or single parameter
        // Note: with type parameters, must have parentheses
        let (params, params_start): (Run<Expression>, Option<u32>) =
            if self.check(&TokenKind::ParenOpen) {
                let (paren_pos, _) = self.current_pos();
                (
                    // Async arrow params are `[+Await]`.
                    self.with_fn_context(true, false, Self::parse_parameter_list_no_decorators)?,
                    Some(paren_pos as u32),
                )
            } else if type_parameters.is_none() && self.at_reference_name() {
                // Single parameter without parens: `async x => ...`
                // (Not allowed with type parameters)
                let (id_start, id_end) = self.current_pos();
                let name = self.current_ident_name();
                // its levels in the format's output, `async (x) => …` (the depth limit's count)
                self.nested(2, |_| Ok(()))?;
                self.advance();
                let params = self.single_param_run(Expression::from_identifier(
                    Identifier::simple(name, Span::new(id_start as u32, id_end as u32)),
                ));
                (params, None)
            } else {
                return Err(self.error_expected_after("'(' or identifier", "async"));
            };

        // Check for return type annotation or type predicate
        let return_type = self.parse_optional_return_type()?;
        self.arrow_return_pair(return_type.as_ref())?;

        let arrow_token = self.expect_arrow()?; // consume '=>' (no LineTerminator before it)

        // Async arrow body is `[+Await]`.
        let body = self.with_fn_context(true, false, Self::parse_arrow_body)?;
        let end = self.prev_token_end() as u32;
        debug_assert!(
            body.span(self.stores.view()).end <= end,
            "an arrow's extent encloses its body"
        );

        let arrow = push_row(
            &mut self.stores.payloads.arrow_fns,
            ArrowFunctionExpression {
                type_parameters,
                params,
                body,
                return_type,
                r#async: true,
                params_start,
                arrow_token,
            },
        );
        Ok(self.push_head_ret(Expression {
            span: Span::new(start as u32, end),
            kind: ExpressionKind::ArrowFunctionExpression(arrow),
        }))
    }
}
