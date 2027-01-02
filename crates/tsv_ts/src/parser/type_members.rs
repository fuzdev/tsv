// TypeScript type-literal / interface-body member grammar: the run of type
// elements shared by type literals (`{ … }`) and interface bodies — property,
// method, call/construct/index signatures. Type *expression* syntax lives in
// `parser/types.rs`.

use crate::ast::*;
use crate::lexer::{KeywordKind, TokenKind};
use tsv_lang::store::{flush_run, push_row};
use tsv_lang::{Error, Span};

use super::Parser;

impl<'a, const V: bool> Parser<'a, V> {
    /// Parse the body of an index signature after `[identifier` has been consumed.
    /// Expects current token to be `:` (the colon after the parameter name).
    /// Returns the completed `TSTypeElement::IndexSignature`.
    fn parse_index_signature_body(
        &mut self,
        sig_start: usize,
        param_name: IdentName,
        id_start: usize,
        readonly: bool,
    ) -> Result<TSTypeElement, Error> {
        let param_colon_start = self.current_pos().0;
        self.expect(&TokenKind::Colon)?;
        // two wire levels: the parameter's `Identifier` and its `TSTypeAnnotation` (the
        // depth limit's count, `Parser::nested`)
        let param_type = self.nested(2, Self::parse_type)?.id();
        let param_type_end = self.ty(param_type).span().end;

        let extra = push_row(
            &mut self.stores.payloads.binding_extras,
            BindingExtra {
                type_annotation: Some(TSTypeAnnotation {
                    type_annotation: param_type,
                    span: Span::new(param_colon_start as u32, param_type_end),
                }),
                decorators: None,
            },
        );
        let param = Identifier {
            escaped_name: param_name.escaped,
            name_len: param_name.identifier_len(),
            name_plain_ascii: param_name.plain_ascii,
            optional: false,
            extra: Some(extra),
            span: Span::new(id_start as u32, param_type_end),
        };

        self.expect(&TokenKind::BracketClose)?;
        let bracket_end = self.prev_token_end() as u32;

        // The value type annotation is optional. A typeless index signature
        // (`[key: string]`) is valid grammar — acorn parses it and omits
        // `typeAnnotation`; the missing type is a deferred tsc checker error
        // (TS1021), not a parse error.
        let type_annotation = if self.check(&TokenKind::Colon) {
            Some(self.parse_type_annotation()?)
        } else {
            None
        };
        let member_end = type_annotation.as_ref().map_or(bracket_end, |t| t.span.end);

        let mark = self.stores.runs.index_param_scratch.mark();
        self.stores.runs.index_param_scratch.push(param);
        let parameters = flush_run(
            &mut self.stores.runs.index_param_scratch,
            &mut self.stores.runs.index_params,
            mark,
        );
        Ok(TSTypeElement::IndexSignature(TSIndexSignature {
            parameters,
            type_annotation,
            decorators: None,
            is_static: false,
            readonly,
            span: Span::new(sig_start as u32, member_end),
        }))
    }

    /// Parse a run of type members up to (but not consuming) the closing `}`.
    /// Each member's span is extended over a trailing `;`/`,` separator when one
    /// is present. Shared by type literals (`{ … }`) and interface bodies.
    pub(in crate::parser) fn parse_type_members(&mut self) -> Result<Run<TSTypeElement>, Error> {
        let mark = self.stores.runs.type_member_scratch.mark();
        // the members are siblings (`ListFrame`)
        let mut frame = self.list_frame();
        while !matches!(self.current_kind(), TokenKind::BraceClose | TokenKind::Eof) {
            let len = self.stores.runs.type_member_scratch.len_since(mark);
            frame.element(self, len);
            // one wire level: the member (the depth limit's count, `Parser::nested`)
            let mut element = self.nested(1, Self::parse_type_element)?;
            // A type member ends at a `;`/`,` separator, the body's `}`/EOF, or a
            // line terminator (ASI) — acorn's `tsExpectStatementEnd`. Without one,
            // two members are glued on the same line (`interface I { a b }`,
            // `interface I { async x() }`, `type T = { m() n() }`), which acorn and
            // tsc reject; there is no valid parse, so tsv rejects too rather than
            // silently splitting the run into separate signatures. Same class as
            // the class-field ASI check in `finish_property_member`.
            if self.eat(TokenKind::Semicolon)? || self.eat(TokenKind::Comma)? {
                element.extend_span_to(self.prev_token_end() as u32);
            } else if !self.can_insert_semicolon() {
                return Err(self.error_expected("';'"));
            }
            self.stores.runs.type_member_scratch.push(element);
        }
        frame.close(self);
        Ok(flush_run(
            &mut self.stores.runs.type_member_scratch,
            &mut self.stores.runs.type_members,
            mark,
        ))
    }

    /// Parse type element: property, method, call signature, construct signature, or index signature
    pub(in crate::parser) fn parse_type_element(&mut self) -> Result<TSTypeElement, Error> {
        let start = self.current_pos().0;

        // `readonly` is a modifier only when a property key follows on the same line — an
        // identifier, keyword, string/number literal, or `[` (a computed key or index
        // signature): the same `LiteralPropertyName`-or-computed test `get`/`set` use
        // (`peek_is_property_name`), matching tsc's `nextTokenIsOnSameLineAndCanFollowModifier`.
        // Otherwise `readonly` is the member's own name: `readonly: T` / `readonly?: T`
        // (property), `readonly(): T` / `readonly<T>()` (method) — a following `(`/`<` keeps
        // it a name, and a following string/number key (`readonly 'a': T`, `readonly 1: T`)
        // is a modifier, not a parse error. Across a line break it is a property of its own
        // and the next line another member (`readonly⏎x: T` is two members, to tsc and
        // acorn alike).
        //
        // The modifier is carried by whatever member follows: a property or index
        // signature, and a method signature too, accessors included — tsc's parser takes
        // `readonly x(): void` and leaves it to the checker (TS1024), so the member keeps
        // the token rather than losing it.
        let readonly = matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is("readonly")
            && self.peek_is_property_name()
            && !self.peek_preceded_by_line_terminator();
        if readonly {
            self.advance(); // consume the `readonly` modifier
        }

        // Check for call signature: `(): T` or `<T>(): T`
        if self.check(&TokenKind::ParenOpen) || self.check(&TokenKind::LessThan) {
            // Parse optional type parameters: <T>
            let type_parameters = self.parse_optional_type_parameters()?;
            let params = self.parse_signature_parameter_list()?;
            self.check_signature_params(params)?;
            let (return_type, end) = self.parse_signature_return_type(true)?;
            return Ok(TSTypeElement::CallSignature(TSCallSignatureDeclaration {
                type_parameters,
                params,
                return_type,
                span: Span::new(start as u32, end),
            }));
        }

        // Check for construct signature: `new (): T` or `new <T>(): T`
        // But NOT when `new` is used as a property name: `{ new: string }`, nor behind a
        // `readonly` modifier — tsc tests for a construct signature at the member's first
        // token, so `readonly new (): T` is a method named `new`.
        if !readonly && self.check(&TokenKind::Keyword(KeywordKind::New)) {
            // Peek ahead to distinguish construct signature from property named 'new'
            // Construct signature: new() or new<T>() — skipping comments, so
            // `new /* c */ (): T` stays a construct signature
            // Property: new: or new?
            if matches!(self.peek_kind(), TokenKind::ParenOpen | TokenKind::LessThan) {
                self.advance();
                // Parse optional type parameters: <T>
                let type_parameters = self.parse_optional_type_parameters()?;
                let params = self.parse_signature_parameter_list()?;
                self.check_signature_params(params)?;
                let (return_type, end) = self.parse_signature_return_type(false)?;
                return Ok(TSTypeElement::ConstructSignature(
                    TSConstructSignatureDeclaration {
                        type_parameters,
                        params,
                        return_type,
                        span: Span::new(start as u32, end),
                    },
                ));
            }
            // Otherwise fall through - 'new' is a property name
        }

        // Check for index signature: `[key: string]: T` vs computed property: `[sym]: T`
        // Index signature has `:` after identifier inside brackets, computed property has `]`
        if self.check(&TokenKind::BracketOpen) {
            // Peek ahead to distinguish index signature from computed property
            // Index signature: [id: type]: T
            // Computed property: [expr]: T
            if self.is_index_signature_start() {
                self.advance(); // consume '['

                let (param_start, _) = self.current_pos();
                let param_name = self.current_ident_name();
                self.advance();

                return self.parse_index_signature_body(start, param_name, param_start, readonly);
            }
            // If not an index signature, fall through to computed property handling below
        }

        // Check for accessor signatures: `get x(): T` or `set x(v: T)`
        // These are contextual keywords - only treated as get/set when followed by a property name
        let accessor_kind = if *self.current_kind() == TokenKind::Identifier {
            let is_get = self.current_is("get");
            let is_set = self.current_is("set");
            if (is_get || is_set) && self.peek_is_property_name() {
                let kind = if is_get {
                    MethodKind::Get
                } else {
                    MethodKind::Set
                };
                self.advance(); // consume 'get' or 'set'
                Some(kind)
            } else {
                None
            }
        } else {
            None
        };

        // Whether the member opens on a name a call could, where the tokens are a block
        // body's: a keyword's `(` groups an operand (`return (c => d)`).
        let names_a_call =
            !readonly && accessor_kind.is_none() && *self.current_kind() == TokenKind::Identifier;

        // Parse property/method name
        // Property key: identifier, keyword, string literal, number literal, or computed [expr]
        // Keywords are valid property names in type literals: { class: string }
        let (computed, key) = if self.eat(TokenKind::BracketOpen)? {
            // The key is an expression standing in a type, and its brackets are its
            // grouping: `ComputedPropertyName : [ AssignmentExpression[+In] ]`
            // (ecma262), whatever the type itself stands in — a `for` header, a
            // conditional's consequent. An object literal's key takes the same from
            // the literal's own braces.
            self.enter_grouping()?;
            let start = self.current_pos().0;
            let key = self.parse_computed_member_key()?.id();
            self.exit_grouping();
            // the types around it indent a function body in it further than they nest
            self.refuse_since(start);
            (true, key)
        } else if self.current_is_identifier_or_keyword() {
            let key = self.parse_identifier_name_node()?;
            (false, self.push_expr(Expression::from_identifier(key)))
        } else if self.check(&TokenKind::String) {
            // String literal key: {'multi-word': number}
            let key = self.parse_string_literal()?;
            (false, self.push_expr(Expression::from_literal(key)))
        } else if self.check(&TokenKind::Number) {
            // Number literal key: {0: string, 1: number}. Routed through the one
            // numeric-literal reader so this key reads its radix prefixes, separators
            // and BigInt suffix like every other position — and is graded by the same
            // strict-mode leading-zero gate.
            let literal = self.parse_number_or_bigint_literal()?;
            self.advance();
            (false, self.push_expr(Expression::from_literal(literal)))
        } else {
            return Err(self.error_expected("property name"));
        };

        // Check for optional: ?
        let optional = self.eat(TokenKind::Question)?;

        // Check for method signature: `()` or `<T>()` or accessor signature
        // Also check for `<` to handle generic methods like `method<T>(x: T): T`
        if accessor_kind.is_some()
            || self.check(&TokenKind::ParenOpen)
            || self.check(&TokenKind::LessThan)
        {
            // Parse type parameters if present: `<T>` or `<T, U extends V>`
            let type_parameters = self.parse_optional_type_parameters()?;

            // An accessor signature cannot declare type parameters (acorn's
            // `AccesorCannotHaveTypeParameters`) — `get a<T>()` / `set a<T>(v)`.
            if accessor_kind.is_some() && type_parameters.is_some() {
                return Err(self.error_msg("An accessor cannot have type parameters"));
            }

            let params = self.parse_signature_parameter_list();
            // A `=>` behind the list is an arrow function's in a conditional
            // (`g ? (c) => d : h`), and no signature's.
            if names_a_call && (params.is_err() || self.check(&TokenKind::Arrow)) {
                self.call_arguments_stop = self.current.start;
            }
            let params = params?;
            // Every signature param must be a plain binding (no default / parameter
            // property) — acorn's `tsParseBindingListForSignature`.
            self.check_signature_params(params)?;

            // A `get`/`set` accessor signature must obey the accessor param grammar
            // (arity + no `this` + no optional setter param) — see
            // `check_type_member_accessor_params`.
            if let Some(k) = accessor_kind {
                self.check_type_member_accessor_params(k, params)?;
            }

            let (return_type, end) = self.parse_signature_return_type(true)?;
            // A `set` accessor signature cannot declare a return type (acorn's
            // `SetAccesorCannotHaveReturnType`) — `set a(v): T`.
            if matches!(accessor_kind, Some(MethodKind::Set)) && return_type.is_some() {
                return Err(self.error_msg("A 'set' accessor cannot have a return type"));
            }

            return Ok(TSTypeElement::MethodSignature(TSMethodSignature {
                key,
                computed,
                optional,
                readonly,
                kind: accessor_kind.unwrap_or(MethodKind::Method),
                type_parameters,
                params,
                return_type,
                span: Span::new(start as u32, end),
            }));
        }

        // Property signature
        let type_annotation = self.parse_optional_type_annotation()?;

        // Without a type annotation, prev_token_end() extends past the key when an
        // optional `?` was consumed (`interface I { a? }`), matching acorn's span.
        let end = type_annotation.as_ref().map_or_else(
            || self.expr(key).span().end.max(self.prev_token_end() as u32),
            |ta| ta.span.end,
        );

        Ok(TSTypeElement::PropertySignature(TSPropertySignature {
            key,
            computed,
            optional,
            readonly,
            type_annotation,
            span: Span::new(start as u32, end),
        }))
    }

    /// Parse an optional `: ReturnType` for a signature member, returning the
    /// return type (when a `:` is present) and the member's end offset (the
    /// return type's end, or the current position when there's no annotation).
    ///
    /// Call and method signatures allow type predicates (`x is T`, `asserts x`);
    /// construct signatures pass `allow_type_predicate = false` since `new` can't
    /// assert.
    fn parse_signature_return_type(
        &mut self,
        allow_type_predicate: bool,
    ) -> Result<(Option<TSTypeAnnotation>, u32), Error> {
        let return_type = if self.check(&TokenKind::Colon) {
            Some(if allow_type_predicate {
                self.parse_return_type_annotation()?
            } else {
                self.parse_type_annotation()?
            })
        } else {
            None
        };
        // Without a return type the signature ends at the params' `)` — the next
        // token's start would overshoot past trailing comments or onto the next
        // line when no separator follows (`bar(/* c */) // c2`)
        let end = return_type
            .as_ref()
            .map_or_else(|| self.prev_token_end() as u32, |rt| rt.span.end);
        Ok((return_type, end))
    }
}
