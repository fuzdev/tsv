// Entry points: whole-program parse and the driver functions

use super::{BraceIsland, PartialLevel, TopLevelAs, expression_assignable, scan, statement};
use super::{Parser, PeekSlot};
use crate::Goal;
use crate::ast::*;
use crate::dialect::{Dialect, IslandHost};
use crate::lexer::TokenKind;
use tsv_lang::DepthBudget;
use tsv_lang::{Error, Span};

impl<'a, const V: bool> Parser<'a, V> {
    pub(crate) fn parse(&mut self) -> Result<Program, Error> {
        self.parse_program()
            .map_err(|error| self.mark_await_operand_gate(error))
    }

    /// Mark a Script error sitting exactly at the operand a module would have read after
    /// a name `await` (`await_name_operand`, noted by `parse_await_name_reference`) as a
    /// goal gate: the parse died there only because `await` is a name at this goal, so
    /// the source was written as a module and the format fallback reports the module
    /// attempt's error (`parse_or_fallback`). Applied once, here, rather than
    /// where the error is raised, because any kind of error can land on that token.
    fn mark_await_operand_gate(&self, error: Error) -> Error {
        if self.await_name_operand.is_some() && error.position() == self.await_name_operand {
            error.into_goal_gate()
        } else {
            error
        }
    }

    fn parse_program(&mut self) -> Result<Program, Error> {
        let start = self.base_offset; // Start at base_offset for embedded contexts

        // The outermost strictness scope: a Script's `"use strict"` prologue turns
        // strict mode on for everything after it, and the flag is restored on the way
        // out so a re-used parser starts from the goal's own seed again.
        let body = self.with_strict_scope(|p| {
            // a program's statements are a level of the depth count and no indent
            p.add_indents(-1);
            p.statement_list(1, |p, frame| {
                let mark = p.stores.stmt_list_scratch.mark();
                let mut in_prologue = true;
                while p.current.kind != TokenKind::Eof {
                    let mut item = p.parse_module_item(statement::ModuleItemContext::TopLevel)?;
                    frame.next(p);
                    if in_prologue {
                        in_prologue = p.note_directive(&mut item, mark)?;
                    }
                    let id = p.push_stmt(item);
                    p.stores.stmt_list_scratch.push(id);
                }
                Ok(p.flush_stmt_list(mark))
            })
        })?;

        // Use current_pos() to get global position (includes base_offset)
        let (_, end) = self.current_pos();

        Ok(Program {
            body,
            comments: self.take_comments(),
            span: Span::new(start as u32, end as u32),
            goal: self.goal,
            dialect: self.dialect,
        })
    }

    /// Parse a single expression, WITHOUT requiring it to fill the input slice — the raw
    /// parse the pattern path builds on: `crate::__private::parse_pattern` parses here,
    /// converts the result to a Svelte pattern, then enforces end-of-input itself. (Expression
    /// tags use `crate::__private::parse_expression`, which requires full consumption via
    /// `expect_end_of_input`.)
    pub(crate) fn parse_expression_unbounded(&mut self) -> Result<ExprId, Error> {
        Ok(self.parse_expression()?.id())
    }

    /// Require that parsing has consumed the whole input slice — the current token must
    /// be `Eof`. Trailing trivia (comments, whitespace) is consumed by the lexer, so only
    /// a stray *token* trips this.
    ///
    /// The Svelte embedders parse an expression or pattern from a slice bounded by `}`
    /// (`{@html expr}`, `{@const id = init}`, `{:then pattern}`, …) and require it to fill
    /// the slice exactly — Svelte's `eat('}', true)`. Without this check a trailing token
    /// is silently dropped (`{@html a b}` → `{@html a}`), which loses content rather than
    /// diverging visibly.
    ///
    /// `end` is what the message says was expected in the stray token's place: the slice's
    /// end as the caller knows it. For an island that is the host's delimiter (`'}'`,
    /// `')'`), since the document goes on past it and the delimiter is what is missing.
    /// The island's parser knows nothing else of its host, and the name is handed to this
    /// check alone rather than stored on the parser.
    pub(crate) fn expect_end_of_input(&self, end: &str) -> Result<(), Error> {
        if self.current.kind == TokenKind::Eof {
            Ok(())
        } else {
            Err(self.error_expected_found(end))
        }
    }

    /// Parse a single expression and return it with any collected comments.
    /// Used for expressions in Svelte templates where comments need to be preserved.
    /// The expression must fill the whole slice, whose end `end` names (see
    /// `expect_end_of_input`).
    pub(crate) fn parse_expression_with_comments(
        &mut self,
        end: &str,
    ) -> Result<(ExprId, Run<Comment>), Error> {
        let expr = self.parse_expression()?.id();
        self.expect_end_of_input(end)?;
        let comments = self.take_comments();
        Ok((expr, comments))
    }

    /// Record the current `/` or `/=` token, read as a regular expression's opening (`regex`)
    /// or as a division, while `prev_end` is the end of the token before it
    /// ([`Parser::slash_unlike_scans`]).
    #[inline]
    pub(super) fn note_slash(&mut self, regex: bool) {
        if !scan::scans_read_slash_alike(
            self.source.as_bytes(),
            self.prev_end,
            self.current.start as usize,
            regex,
        ) {
            self.slash_unlike_scans = true;
        }
    }

    /// Parse a single expression from a source that runs on past it — a host's island whose
    /// end the host has not found — and accept it only where it stops at a `}` the expression
    /// leaves as the current token: returns the expression, that `}`'s offset in the host
    /// document, whether a `/` it read stands where the raw scans may read it the other way
    /// ([`Parser::slash_unlike_scans`]), and the comments collected.
    ///
    /// Accepting means three things at once, each refused otherwise (an error the caller
    /// discards for its own scan and slice parse): the current token is `BraceClose`, no
    /// token past it was read (the peek cache is empty), and no lexer error is held — so the
    /// comments taken are exactly those before the `}`, and nothing after it was consumed.
    pub(crate) fn parse_expression_to_brace(&mut self) -> Result<BraceIsland, Error> {
        let expr = self.parse_expression()?.id();
        if self.current.kind != TokenKind::BraceClose
            // defensive: no expression path is known to leave a peek behind its last token,
            // and one would mean a token past the `}` was read
            || !matches!(self.peek, PeekSlot::Empty)
        {
            return Err(self.error_expected_found("'}'"));
        }
        let close = self.current.start as usize + self.base_offset;
        Ok((expr, close, self.slash_unlike_scans, self.take_comments()))
    }

    /// Hand the collected comments to the caller as a `Run<Comment>`, flushing the ledger
    /// into the stores' comment rows. The parser drains no comment after it: every caller
    /// takes them once, at the end of its parse.
    pub(crate) fn take_comments(&mut self) -> Run<Comment> {
        let stores = &mut *self.stores;
        let run = stores
            .comment_scratch
            .flush_copy(self.comment_mark, &mut stores.comments);
        #[cfg(feature = "_internal_ast_census")]
        if !run.is_empty() {
            tsv_lang::ast_census_probe::mint::<Comment>(run.len());
        }
        run
    }

    /// Parse an expression from a source that runs on past it and return the position
    /// where parsing stopped.
    ///
    /// `level` says whether the parse stops at a top-level comma — the host's separator in
    /// `{#each items as pattern, index}` — or reads it as the comma operator
    /// ([`PartialLevel`]).
    ///
    /// `top_level_as` decides whether a top-level `as` belongs to this parse or to the
    /// host's own grammar — see [`TopLevelAs`], which states the rule and names both
    /// callers. `satisfies` is unaffected either way.
    ///
    /// Returns (expression, end_position) where end_position is where the next
    /// unparsed content begins (in absolute source coordinates with base_offset).
    pub(crate) fn parse_expression_partial(
        &mut self,
        top_level_as: TopLevelAs,
        level: PartialLevel,
    ) -> Result<(ExprId, usize), Error> {
        let saved = std::mem::replace(
            &mut self.top_level_as_is_assertion,
            top_level_as == TopLevelAs::Assertion,
        );
        let result = match level {
            PartialLevel::Assignment => self.parse_assignment_expression(),
            PartialLevel::Sequence => self.parse_expression(),
        };
        self.top_level_as_is_assertion = saved;

        let expr = result?.id();
        // Return the start of the current (unconsumed) token
        let next_pos = self.current.start as usize + self.base_offset;
        Ok((expr, next_pos))
    }

    /// How far the assignment expression at the current position reaches when every
    /// top-level `as` starting before the absolute offset `host_as_from` is TypeScript's
    /// and every later one the host's — its semantic end and where the parse stopped,
    /// both absolute. The extent, not the node.
    ///
    /// The measurement behind Svelte's `{#each}` head split, which walks the head's
    /// assertion run one type at a time (`tsv_svelte`'s `each_binding_separator`) and
    /// then asks whether the expression goes on past the run with an operator
    /// (`{#each xs as A[] ?? [] as item}`). The reasoning lives with that caller; this
    /// side only measures. Like [`Parser::type_extent`], the end is the node's own
    /// `span.end`, never the stop position, which the lexer's lookahead has carried past
    /// any trailing trivia.
    pub(crate) fn expression_extent(
        &mut self,
        host_as_from: usize,
    ) -> Result<(usize, usize), Error> {
        let local_from =
            u32::try_from(host_as_from.saturating_sub(self.base_offset)).unwrap_or(u32::MAX);
        let saved_from = std::mem::replace(&mut self.host_as_from, local_from);
        let result =
            self.parse_expression_partial(TopLevelAs::HostSeparator, PartialLevel::Assignment);
        self.host_as_from = saved_from;
        let (expr, stop) = result?;
        Ok((self.expr(expr).span().end as usize, stop))
    }

    /// Convert an expression to a Svelte block or tag pattern — an `{#each}` context, a
    /// `{:then}` / `{:catch}` value, a `{@const}` id
    /// (`crate::__private::parse_pattern`).
    ///
    /// This converts ObjectExpression to ObjectPattern, ArrayExpression to ArrayPattern,
    /// etc., under Svelte's reading of the pattern as an assignment target. A
    /// declaration's or parameter's binding pattern never comes through here; it is read
    /// by `parse_binding_pattern`.
    ///
    /// # Arguments
    ///
    /// * `expr` - The expression to convert (typically an ObjectExpression or ArrayExpression)
    ///
    /// # Returns
    ///
    /// * `Ok(Expression)` - The converted pattern (ObjectPattern, ArrayPattern, etc.)
    /// * `Err(Error)` - If the expression cannot be converted to a valid pattern
    pub(crate) fn expression_to_svelte_pattern(&mut self, expr: ExprId) -> Result<ExprId, Error> {
        // Svelte block and `{@const}` patterns, which Svelte reads as assignment
        // targets: a member or parenthesized target is accepted, a type-assertion
        // target still rejects (see `AssignableContext::SveltePattern`).
        Ok(self
            .refine_placed_assignable(
                expr,
                expression_assignable::AssignableContext::SveltePattern,
            )?
            .id())
    }

    /// Parse a string literal into a Literal node.
    ///
    /// Most callers first confirm a `String` token, but the module `from`/source
    /// paths (`export * from …`, `export { … } from …`) reach here directly on
    /// arbitrary input, so a non-`String` token is returned as a clean parse error
    /// rather than panicking (debug) or mis-extracting a "string" from the wrong
    /// token (release, where a bare `debug_assert!` would be elided). Surfaced by
    /// the `fuzz` gate (`tsv_debug fuzz`).
    pub(super) fn parse_string_literal(&mut self) -> Result<Literal, Error> {
        if !matches!(self.current_kind(), TokenKind::String) {
            return Err(self.error_expected("string literal"));
        }

        let (start, end) = self.current_pos();
        let cooked = self.extract_string_cooked()?;
        self.advance();

        Ok(Literal {
            value: LiteralValue::String(cooked),
            span: Span::new(start as u32, end as u32),
        })
    }
}

/// Build a parser of `source` at `base_offset` against `goal`, prime it and run `f` — the
/// driver every parse entry point runs through, standalone ([`parse_typescript_with_goal`])
/// and embedded (`crate::with_embedding_parser`, which Svelte's entry points take). What
/// `f` returns borrows nothing. Error context (`with_context`) is applied by the
/// public `crate::parse*` wrappers, not here.
///
/// **The acorn re-parse.** A whole type-argument list followed by a token only tsc refuses
/// (a `<`, or a `+` / `-` past a line break) is given up to tsc's comparison wherever that
/// comparison parses as an expression, and kept where it does not
/// ([`Parser::type_arguments_follower_settled`]). That reading is tsc's only where tsc
/// accepts the text, and where tsc rejects a text acorn-typescript accepts, tsv keeps
/// acorn's reading — of the whole text, every list read as acorn reads it. So a parse
/// that gave a list up is run once more with none given up ([`Parser::tsc_followers`]
/// off) when tsc rejects the text, which it does in two ways:
///
/// - **The parse kept a list too.** tsc's comparison does not parse there, so tsc
///   rejects the text, and every list given up elsewhere in it is acorn's —
///   `f<() => A><U><V>(x)` calls `f<() => A><U>` with `<V>`, never
///   `(f<() => A> < U) > <V>(x)`, and in `f<string[]><U>(g<T><V>(y))` the argument is
///   acorn's call too. The re-parse's result is taken; should it fail, the first one is.
/// - **The parse failed.** The speculation cannot see the context around the expression,
///   which may refuse what it read: in `const a = f<T, U><V>(x)` the comparison's `,`
///   ends the declarator ahead of a second one that is no binding, and in an arrow body,
///   a conditional branch or a property value the `,` ends the expression where none may
///   follow. tsc rejects those texts and acorn parses them. The re-parse's result is
///   taken if it parses.
///
/// A text tsc accepts gives lists up and keeps none, so it never pays for the second
/// parse, and neither does a failed parse that gave nothing up.
///
/// **The host's refusals are part of the parse.** An embedder whose grammar refuses what
/// the parse returned — a Svelte head whose `as` / `then` boundary is missing, a
/// `{@const}` init that reads as a second declarator, a `{@render}` that is no call — is
/// the context around the expression in the same sense, so it hands that refusal in as
/// `host_check`, which runs on each parse's result; a refusal fails that parse, and the
/// failed tsc-reading parse is retried like any other. Run after the parse rather than
/// inside `f`, a refusal never trades places with an abandoned type-argument list's error
/// (`Parser::prefer_abandoned_type_arguments_error`), which is the parse's own.
///
/// **Which error a text both readings fail reports** follows who reads the text.
/// `embedded` says a host document holds it — a Svelte `<script>` or template island,
/// every embedding entry point's text. Svelte reads each of those with acorn-typescript,
/// so the re-parse's error, acorn's reading's, is the one reported, whether a refusal
/// of the host's or the parse's own failure: it lands where Svelte's does —
/// `{const a = f<T, U><V>(x) /* c */}` reports the content after the declaration and
/// `{a ? f<T, U><V>(x) : }` the missing alternate, not tsc's stop at the `,` or the
/// `<V>`. A standalone text has no host to read it as acorn does, and tsc's reading is the
/// one it is given, so where each failed inside the parse itself the first parse's error
/// is reported (`a ? f<T, U><V>(x) : ;` stops at tsc's `,`).
///
/// `host` holds the nesting the host document has spent where the text sits (`0`
/// standalone): both parses start their depth count there ([`DepthBudget::at`]), so an
/// island deep in Svelte markup has only what the markup left of the document's budget. Its
/// dialect is the one both parses read the text in.
///
/// **The depth count's two tiers.** Every parse counts its spine in the cheap tier
/// (`Parser::depth_exact`), which never counts below the exact one, so a parse that
/// refuses no depth there is the exact tier's parse; one that does — anywhere, a
/// refusal a speculation rewound past included — is run again, the whole driver, in the
/// exact tier, whose verdict, tree and error are the ones reported. The cheap run's rows
/// stay behind in `stores`, as a failed first reading's do.
// Every argument is a distinct input of the one driver both parses share; bundling two of
// them into a struct would only move the count.
#[expect(clippy::too_many_arguments)]
pub(crate) fn parse_retrying_acorn_followers<T, const V: bool>(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    goal: Goal,
    stores: &mut AstStores,
    embedded: bool,
    f: impl Fn(&mut Parser<'_, V>) -> Result<T, Error>,
    host_check: impl Fn(AstView<'_>, &T) -> Result<(), Error>,
) -> Result<T, Error> {
    #[cfg(feature = "_internal_ast_census")]
    let ast_census_mark = tsv_lang::ast_census_probe::mark();
    let (outcome, refused) = parse_in_tier(
        source,
        base_offset,
        host,
        goal,
        stores,
        embedded,
        false,
        &f,
        &host_check,
    );
    if !refused {
        return outcome;
    }
    #[cfg(feature = "_internal_ast_census")]
    tsv_lang::ast_census_probe::abandon_range(ast_census_mark, tsv_lang::ast_census_probe::mark());
    parse_in_tier(
        source,
        base_offset,
        host,
        goal,
        stores,
        embedded,
        true,
        &f,
        &host_check,
    )
    .0
}

/// The parse a format's program takes: [`parse_proving`]'s type.
pub(crate) type ProvingParse =
    fn(&str, usize, IslandHost, Goal, &mut AstStores, bool) -> Result<Program, Error>;

/// Parse a program, keeping the proof of which statements print as their own source
/// (`parser/verbatim.rs`).
pub(crate) fn parse_proving(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    goal: Goal,
    stores: &mut AstStores,
    embedded: bool,
) -> Result<Program, Error> {
    parse_retrying_acorn_followers(
        source,
        base_offset,
        host,
        goal,
        stores,
        embedded,
        |parser: &mut Parser<'_, true>| parser.parse(),
        |_, _| Ok(()),
    )
}

/// [`parse_retrying_acorn_followers`] in one tier of the depth count (`exact`), with
/// whether either parse refused a depth in the cheap tier.
#[expect(clippy::too_many_arguments)]
fn parse_in_tier<T, const V: bool>(
    source: &str,
    base_offset: usize,
    host: IslandHost,
    goal: Goal,
    stores: &mut AstStores,
    embedded: bool,
    exact: bool,
    f: &impl Fn(&mut Parser<'_, V>) -> Result<T, Error>,
    host_check: &impl Fn(AstView<'_>, &T) -> Result<(), Error>,
) -> (Result<T, Error>, bool) {
    // Each failure carries whether the host refused it (`true`) or the parse itself did.
    let checked = |view: AstView<'_>, parsed: T| {
        host_check(view, &parsed)
            .map(|()| parsed)
            .map_err(|error| (error, true))
    };
    // Every scratch stack is empty between parses, so the driver marks none of them: each
    // exit below leaves them empty again, and a caller may go on to another parse of the
    // document past a failure (a goal retry, a host's own fallback).
    #[cfg(debug_assertions)]
    debug_assert!(
        stores.scratch_is_empty(),
        "a parse began over an open list frame"
    );
    #[cfg(feature = "_internal_ast_census")]
    let ast_census_mark = tsv_lang::ast_census_probe::mark();
    if V {
        stores.clear_verbatim(base_offset, base_offset + source.len());
    }
    let mut parser = Parser::<V>::new(source, base_offset, goal, host.dialect, stores);
    parser.depth = DepthBudget::at(host.nesting);
    if exact {
        parser.count_depth_exactly();
    }
    // priming drains the comments ahead of the first token, so a lexer error there leaves
    // them on the ledger
    parser.prime();
    if let Some(error) = parser.lex_error.clone() {
        return (finish_driver_parse(stores, Err(error)), false);
    }
    let first = f(&mut parser);
    let first = parser
        .settle(first)
        .map_err(|error| (parser.prefer_abandoned_type_arguments_error(error), false))
        .and_then(|parsed| checked(parser.stores.view(), parsed));
    let first_refused = parser.refused_cheap_depth();
    if !parser.gave_up_list_to_tsc_follower
        || (first.is_ok() && !parser.kept_list_past_tsc_follower)
    {
        return (
            finish_driver_parse(stores, first.map_err(|(error, _)| error)),
            first_refused,
        );
    }
    // a failed first reading leaves its open frames behind the re-read
    if first.is_err() {
        stores.clear_scratch();
    }
    #[cfg(feature = "_internal_ast_census")]
    let ast_census_retry_mark = tsv_lang::ast_census_probe::mark();
    // No rewind of the stores between the two parses: the first's rows stay valid, since
    // its result is kept when the second one fails.
    if V {
        stores.clear_verbatim(base_offset, base_offset + source.len());
    }
    let mut retry = Parser::<V>::new(source, base_offset, goal, host.dialect, stores);
    retry.depth = DepthBudget::at(host.nesting);
    if exact {
        retry.count_depth_exactly();
    }
    retry.tsc_followers = false;
    retry.prime();
    let second = if let Some(error) = retry.lex_error.clone() {
        Err(error)
    } else {
        let parsed = f(&mut retry);
        retry.settle(parsed)
    };
    let second = second
        .map_err(|error| (error, false))
        .and_then(|parsed| checked(retry.stores.view(), parsed));
    let refused = first_refused || retry.refused_cheap_depth();
    // A failed re-read leaves its open frames behind whichever parse is kept.
    if second.is_err() {
        stores.clear_scratch();
        if V {
            // its proofs are of its own reading, not of the one kept
            let end = base_offset + source.len();
            stores.clear_verbatim(base_offset, end);
            tsv_lang::verbatim_probe::forget_indents(base_offset as u32, end as u32);
        }
    }
    // the parse kept is the second if it succeeded, else the first; the other's rows are
    // abandoned
    #[cfg(feature = "_internal_ast_census")]
    match (&second, &first) {
        (Ok(_), _) => {
            tsv_lang::ast_census_probe::abandon_range(ast_census_mark, ast_census_retry_mark);
        }
        (Err(_), Ok(_)) => tsv_lang::ast_census_probe::rewind(ast_census_retry_mark),
        (Err(_), Err(_)) => tsv_lang::ast_census_probe::rewind(ast_census_mark),
    }
    let outcome = match (second, first) {
        (Ok(parsed), _) | (Err(_), Ok(parsed)) => Ok(parsed),
        (Err((_, false)), Err((error, false))) if !embedded => Err(error),
        (Err((error, _)), Err(_)) => Err(error),
    };
    (finish_driver_parse(stores, outcome), refused)
}

/// The driver's exit, which leaves every scratch stack empty, as its entry found them: a
/// failed parse leaves no open frame behind it, for whatever the caller goes on to parse,
/// and a parse that never took its comments (`crate::__private::parse_type_extent`) leaves
/// none of them: a parser's comment ledger is dropped with it unless it was taken. A parse
/// that succeeded has flushed every other frame it opened.
#[inline]
fn finish_driver_parse<T>(stores: &mut AstStores, outcome: Result<T, Error>) -> Result<T, Error> {
    if outcome.is_err() {
        stores.clear_scratch();
    } else {
        stores.clear_comment_scratch();
        #[cfg(debug_assertions)]
        debug_assert!(stores.scratch_is_empty(), "a parse left an open list frame");
    }
    outcome
}

/// Parse a standalone source, in `dialect` at `goal`, into an AST in `stores`.
// `Parser::parse` (clippy's method-path suggestion) fails the higher-ranked
// lifetime check on `parse_retrying_acorn_followers`'s `f` bound; the closure infers it.
#[expect(clippy::redundant_closure_for_method_calls)]
pub(crate) fn parse_typescript_with_goal(
    source: &str,
    goal: Goal,
    dialect: Dialect,
    stores: &mut AstStores,
) -> Result<Program, Error> {
    let host = IslandHost::standalone(dialect);
    if let Some(parse) = stores.proving {
        return parse(source, 0, host, goal, stores, false);
    }
    parse_retrying_acorn_followers::<_, false>(
        source,
        0,
        host,
        goal,
        stores,
        false,
        |parser| parser.parse(),
        |_, _| Ok(()),
    )
}

/// [`parse_typescript_with_goal`] at `Goal::Module` with grouping parens preserved as
/// `ParenthesizedExpression` nodes (acorn's `preserveParens: true`). Standalone analog of
/// `crate::__private::parse_embedded_preserve_parens` — the binding audit
/// (`tsv_debug binding_audit`) reparses formatted output this way so the paren structure a glued
/// comment binds to is visible in the wire JSON.
pub(crate) fn parse_typescript_preserve_parens(
    source: &str,
    dialect: Dialect,
    stores: &mut AstStores,
) -> Result<Program, Error> {
    parse_retrying_acorn_followers::<_, false>(
        source,
        0,
        IslandHost::standalone(dialect),
        Goal::Module,
        stores,
        false,
        |parser| {
            parser.preserve_parens = true;
            parser.parse()
        },
        |_, _| Ok(()),
    )
}
