// Grammar contexts: grouping, speculation and flag-scoped combinators

use super::Parser;
use super::{Checkpoint, LtRegion};
use crate::dialect::Dialect;
use tsv_lang::DepthLimit;
use tsv_lang::Error;

impl<'a, const V: bool> Parser<'a, V> {
    /// Enter a grouping delimiter — `(…)`, `[…]`, `{…}`, `${…}` — having just
    /// consumed its opener. Pairs with [`Parser::exit_grouping`] on the closer.
    ///
    /// The two calls are what maintain [`Parser::grouping_depth`], and every
    /// consumer of that counter is documented on the field: a *baseline* decides
    /// what a reading means, and the two questions it answers use different ones
    /// ([`Parser::no_in_depth`] vs the parse root's literal 0). The pairs across
    /// `expression.rs` / `expression_literals.rs` / `expression_template.rs` /
    /// `parameters.rs` are hand-balanced across early returns and are deliberately
    /// NOT unwound on the error path — a rejected parse propagates straight out, and
    /// the one place that abandons a parse and continues, [`Parser::rewind`],
    /// restores the depth itself. Wrapping them in a combinator (so the pair is balanced
    /// by construction) wants body extraction at several sites and is its own change.
    ///
    /// The grouping depth is also part of the depth limit's nesting count: a grouping
    /// delimiter is where most of the expression grammar's recursion passes (a paren, an
    /// array, an object, a call's arguments, a template's `${`, a computed member), so its
    /// level is the one this increment already pays for, and the limit is tested against
    /// it beside [`Parser::depth`] (`DepthBudget::check_beside`) — refused at the current
    /// token where the two together would pass `tsv_lang::NESTING_LIMIT`.
    #[inline]
    pub(super) fn enter_grouping(&mut self) -> Result<(), Error> {
        self.grouping_depth += 1;
        if !self.depth.check_beside(self.grouping_depth) {
            return Err(self.too_deep(DepthLimit::Nesting));
        }
        Ok(())
    }

    /// Leave a grouping delimiter, having just consumed its closer. See
    /// [`Parser::enter_grouping`].
    #[inline]
    pub(super) fn exit_grouping(&mut self) {
        debug_assert!(
            self.grouping_depth > 0,
            "exit_grouping without a matching enter_grouping"
        );
        self.grouping_depth -= 1;
        // The delimiter a `<` region opened in has closed, and its closer is a token the
        // printed form always holds ([`LtRegion`]).
        self.lt_regions.close_above(self.grouping_depth);
    }

    /// [`Parser::exit_grouping`] for a GROUPING paren, the one delimiter the printer may
    /// strip: a `<` region opened inside it survives the `)`, re-anchored at the depth the
    /// paren sat in ([`LtRegion`]).
    #[inline]
    pub(super) fn exit_stripped_grouping(&mut self) {
        self.lt_regions
            .reanchor_above(self.grouping_depth.saturating_sub(1));
        self.exit_grouping();
    }

    /// Record a binary `<` / `<<` just consumed, at `lt_pos`: a `<` opens one region and a
    /// `<<` two, the second `<` being a nested list's to the parse that re-scans it
    /// ([`LtRegion`]).
    #[inline]
    pub(super) fn open_lt_regions(&mut self, lt_pos: usize, count: usize) {
        for _ in 0..count {
            self.lt_regions.open(LtRegion {
                floor: self.grouping_depth,
                lt_pos,
            });
        }
    }

    /// How many `<` regions are open at the current token with their `<` ahead of
    /// `operand_start` — the start of the left operand of the `>` / `>>` / `>>>` being
    /// reduced ([`LtRegion::lt_pos`]).
    #[inline]
    pub(super) fn lt_regions_open_before(&self, operand_start: usize) -> usize {
        self.lt_regions.open_before(operand_start)
    }

    /// Whether a `<` region is open around the current list, whose `<` stands at the grouping
    /// depth `depth`: one of an enclosing bracket's, or one the body it stands in was written
    /// inside ([`Parser::lt_regions_statement_base`]). A region of the list's own siblings
    /// (`fn(a < b, c < d, …)`) is not.
    pub(super) fn lt_region_encloses(&self, depth: u32) -> bool {
        self.lt_regions_statement_base.len > 0
            || self.lt_regions.len > 0 && self.lt_regions.open[0].floor < depth
    }

    /// A statement or class member begins: the regions of whatever came before it in this
    /// body are dead ([`Parser::lt_regions_statement_base`]).
    #[inline]
    pub(super) fn reset_lt_region_for_statement(&mut self) {
        self.lt_regions = self.lt_regions_statement_base;
    }

    /// Run `f` as a **body** written inside whatever `<` regions are open: its statements
    /// start from those regions rather than from none
    /// ([`Parser::lt_regions_statement_base`]), and both are restored afterward (on
    /// success and error alike), where the body's own regions are dead.
    pub(super) fn with_lt_region_inherited<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved = self.lt_regions;
        let saved_base = std::mem::replace(&mut self.lt_regions_statement_base, saved);
        let result = f(self);
        self.lt_regions_statement_base = saved_base;
        self.lt_regions = saved;
        result
    }

    /// Shared body of the `with_*` context combinators: run `f` with the
    /// boolean context flag selected by `flag` set to `value`, restoring the
    /// prior value afterward (on success and error alike).
    pub(super) fn with_context_flag<T>(
        &mut self,
        flag: fn(&mut Self) -> &mut bool,
        value: bool,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved = std::mem::replace(flag(self), value);
        let result = f(self);
        *flag(self) = saved;
        result
    }

    /// Run `f` as a conditional's **consequent**: a parenthesized arrow at this
    /// grouping depth may keep a return-type annotation only when a second `:`
    /// follows it (see [`Parser::arrow_return_type_barred_at`]). Restored
    /// afterward, on success and error alike, so the alternate parses under the
    /// enclosing rule — inheriting an outer consequent's bar, as tsc's alternate
    /// inherits the outer flag.
    pub(super) fn with_arrow_return_type_barred<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved = self
            .arrow_return_type_barred_at
            .replace(self.grouping_depth);
        let result = f(self);
        self.arrow_return_type_barred_at = saved;
        result
    }

    /// Run `f` as a fresh expression frame where a parenthesized arrow's return
    /// type is always allowed — where tsc passes `allowReturnTypeInArrowFunction =
    /// true`: a body ([`Parser::with_body_frame`], which pairs this with `[+In]`),
    /// a `yield` argument ([`Parser::with_yield_argument_return_type`]), and the arrow head
    /// tsc commits to a signature outright (`Parser::parse_arrow_or_rewind`, whose commit
    /// exists FOR this lift — tsc's `true` reaches the arrow's body). Restored afterward, on success and
    /// error alike.
    pub(super) fn with_arrow_return_type_allowed<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved = self.arrow_return_type_barred_at.take();
        let result = f(self);
        self.arrow_return_type_barred_at = saved;
        result
    }

    /// Run `f` as a `case` clause's test. In JS the `:` behind a parenthesized head
    /// there is the clause's own, so an arrow's return type is barred as it is in a
    /// conditional's consequent ([`Parser::with_arrow_return_type_barred`]):
    /// `case (a): b => c`. TypeScript reads the annotation and refuses the text.
    pub(super) fn with_case_test_return_type<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        match self.dialect {
            Dialect::Js => self.with_arrow_return_type_barred(f),
            Dialect::Ts => f(self),
        }
    }

    /// Run `f` as a `yield` argument, where tsc allows an arrow's return type even in a
    /// conditional's consequent ([`Parser::with_arrow_return_type_allowed`]). JS keeps
    /// the consequent's bar: the `:` in `a ? yield (b) : c => d` is the conditional's.
    pub(super) fn with_yield_argument_return_type<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        match self.dialect {
            Dialect::Js => f(self),
            Dialect::Ts => self.with_arrow_return_type_allowed(f),
        }
    }

    /// Whether a parenthesized arrow parsed at the current token must be followed
    /// by `:` to keep a return-type annotation — the current token sits directly in
    /// a conditional's consequent, with no grouping opened since its `?`. The
    /// baseline compare is the `no_in_depth` rule: the consequent may itself sit
    /// at any depth, and only a delimiter opened *inside* it lifts the bar.
    #[inline]
    pub(super) fn arrow_return_type_barred(&self) -> bool {
        self.arrow_return_type_barred_at == Some(self.grouping_depth)
    }

    /// Take the state [`Parser::rewind`] returns to. Each of the grammar's speculative
    /// parses takes it at the token it may have to un-read and hands it back if what
    /// it read turns out not to be there: [`Parser::parse_arrow_or_rewind`] at an
    /// arrow head in a conditional's consequent,
    /// [`Parser::parse_type_arguments_or_rewind`] at the `<` of a type-argument list
    /// the lookahead admitted, and again at a whole list whose follower only tsc
    /// refuses, where [`Parser::type_arguments_follower_settled`] tries the comparison from
    /// a checkpoint of its own; and a parameter at the `@` of its decorators, whose list is
    /// read ahead of the modifiers that may make the parameter a parameter property
    /// (`parse_parameter`).
    #[must_use]
    pub(super) fn checkpoint(&self) -> Checkpoint {
        // An expression head is never between the constrained-infer handoff's set
        // and its take (both sit inside one `parse_type` call), so the handoff is
        // not carried — `rewind` clears it instead.
        debug_assert!(self.pending_conditional_extends.is_none());
        Checkpoint {
            lexer: self.lexer.checkpoint(),
            current: self.current.clone(),
            current_decoded: self.current_decoded,
            peek: self.peek.clone(),
            peek_decoded: self.peek_decoded,
            lex_failed: self.lex_error.is_some(),
            escaped_keyword: self.escaped_keyword,
            had_line_terminator: self.had_line_terminator,
            peek_had_line_terminator: self.peek_had_line_terminator,
            prev_end: self.prev_end,
            marks: self.marks,
            grouping_depth: self.grouping_depth,
            depth: self.depth,
            spine: self.spine,
            lt_regions: self.lt_regions,
            abandoned_type_arguments_error: self.abandoned_type_arguments_error.clone(),
            bare_head_hint: self.bare_head_hint,
            scratch_marks: self.stores.scratch_marks(),
            #[cfg(feature = "_internal_ast_census")]
            ast_census_mark: tsv_lang::ast_census_probe::mark(),
        }
    }

    /// Return to `checkpoint`, abandoning everything parsed since: the token window
    /// and lexer cursor go back, the comments drained since are dropped (the
    /// re-parse drains them again), and the grouping depth is reset — the one
    /// place the hand-balanced `enter_grouping` / `exit_grouping` pairs are
    /// unwound, since the abandoned parse may have failed inside one. Rows and pool
    /// text the abandoned parse wrote are unreachable garbage; every context flag was
    /// restored by its own combinator on the way out.
    pub(super) fn rewind(&mut self, checkpoint: Checkpoint) {
        let Checkpoint {
            lexer,
            current,
            current_decoded,
            peek,
            peek_decoded,
            lex_failed,
            escaped_keyword,
            had_line_terminator,
            peek_had_line_terminator,
            prev_end,
            marks,
            grouping_depth,
            depth,
            spine,
            lt_regions,
            abandoned_type_arguments_error,
            bare_head_hint,
            scratch_marks,
            #[cfg(feature = "_internal_ast_census")]
            ast_census_mark,
        } = checkpoint;
        #[cfg(feature = "_internal_ast_census")]
        tsv_lang::ast_census_probe::rewind(ast_census_mark);
        self.lexer.rewind(lexer);
        self.current = current;
        self.current_decoded = current_decoded;
        self.peek = peek;
        self.peek_decoded = peek_decoded;
        self.escaped_keyword = escaped_keyword;
        if !lex_failed {
            // The field the guard reads exists only under debug, so the whole
            // assertion is compiled out rather than type-checked in release.
            #[cfg(debug_assertions)]
            debug_assert!(
                self.lex_error.is_none() || self.lex_error_settled.get(),
                "a lexer error parked inside a speculation was rewound unsettled"
            );
            self.lex_error = None;
        }
        self.had_line_terminator = had_line_terminator;
        self.peek_had_line_terminator = peek_had_line_terminator;
        self.prev_end = prev_end;
        self.marks = marks;
        self.grouping_depth = grouping_depth;
        self.depth = depth;
        self.spine = spine;
        self.lt_regions = lt_regions;
        self.abandoned_type_arguments_error = abandoned_type_arguments_error;
        self.bare_head_hint = bare_head_hint;
        self.stores.truncate_scratch(&scratch_marks);
        // Whatever the abandoned parse's type grammar was handing to itself is not
        // for the re-parse to receive (`checkpoint` asserts it was empty).
        self.pending_conditional_extends = None;
    }

    /// Whether the `<` at `lt` (an offset in [`Parser::source`]) is one a type-argument
    /// list was tried at and abandoned ([`Parser::abandoned_type_argument_lists`]).
    #[inline]
    pub(super) fn type_arguments_abandoned_at(&self, lt: u32) -> bool {
        // empty for every document that abandons no list, which is nearly all of them
        !self.abandoned_type_argument_lists.is_empty()
            && self
                .abandoned_type_argument_lists
                .binary_search(&(lt, self.type_arguments_context_key()))
                .is_ok()
    }

    /// The context a type-argument list is read in, as one key: every flag that the
    /// expressions inside its types inherit — a type literal's computed key, an import
    /// type's options, a default or a key in a signature's binding pattern — and that
    /// decides whether they parse
    /// ([`Parser::abandoned_type_argument_lists`]). That is the scope the list stands
    /// in: `[Await]`, `[Yield]`, strictness, and whether the code is ambient.
    ///
    /// The flags left out decide nothing for a list. The gates read against
    /// [`Parser::grouping_depth`] — `in` as an operator, `as` as an assertion, an
    /// arrow function's barred return type — are not inherited by anything tsc or
    /// acorn-typescript reads as a type: a computed key opens a grouping of its own,
    /// an import type's options are an object literal in its own braces, and a
    /// default or a key in a signature's binding pattern stands in the pattern's
    /// delimiters. (Options that are no object literal make no import type to either;
    /// a tail that holds them and fails on a gate is read as the comparisons both
    /// read.) The type-context pair is reset at every argument
    /// ([`Parser::with_full_type_context`]), and `record_grouping_parens` and
    /// `in_await_if_module` only record. A context flag added to the parser belongs
    /// here if an expression's parse reads it.
    fn type_arguments_context_key(&self) -> u8 {
        [
            self.in_await,
            self.in_yield,
            self.strict,
            self.in_ambient_context,
        ]
        .iter()
        .fold(0, |key, &flag| (key << 1) | u8::from(flag))
    }

    /// Whether the `<` at `lt` is one whose type-argument list was read whole and kept
    /// past a follower only tsc refuses ([`Parser::type_argument_lists_kept`]).
    #[inline]
    pub(super) fn type_arguments_kept_at(&self, lt: u32) -> bool {
        !self.type_argument_lists_kept.is_empty()
            && self
                .type_argument_lists_kept
                .binary_search(&(lt, self.type_arguments_context_key()))
                .is_ok()
    }

    /// Record the verdict on the type-argument list at `lt` that a follower only tsc
    /// refuses asked for: abandoned to the comparison reading (`abandoned`), or kept.
    /// Called after the rewind, as [`Parser::abandon_type_arguments`] is. No error is
    /// kept for an abandoned list: the list parsed, so the comparison reading that
    /// replaces it is the one the error will be about.
    pub(super) fn settle_type_arguments_follower(&mut self, lt: u32, abandoned: bool) {
        let key = (lt, self.type_arguments_context_key());
        if abandoned {
            insert_sorted(&mut self.abandoned_type_argument_lists, key);
        } else {
            insert_sorted(&mut self.type_argument_lists_kept, key);
        }
    }

    /// Record the type-argument list at `lt` as abandoned, with the error it failed
    /// on. Called AFTER the rewind that abandons it. That rewind restores the error
    /// kept before the list was tried, so the error of a list abandoned inside this one
    /// is dropped with it; it is kept again only where the reading that replaces this
    /// list tries that `<` again, which a remembered answer does not.
    pub(super) fn abandon_type_arguments(&mut self, lt: u32, error: Error) {
        // the rewind has run: every context flag is back to what the list was tried in
        let key = (lt, self.type_arguments_context_key());
        insert_sorted(&mut self.abandoned_type_argument_lists, key);
        // (a positionless error orders below every position, so it never displaces one)
        let reaches_further = match &self.abandoned_type_arguments_error {
            Some(kept) => error.position() > kept.position(),
            None => true,
        };
        if reaches_further {
            self.abandoned_type_arguments_error = Some(error);
        }
    }

    /// The error a failed parse reports: `error`, unless an abandoned type-argument
    /// list's own error reached at least as far into the source
    /// ([`Parser::abandoned_type_arguments_error`]).
    ///
    /// A list that is abandoned was a guess, and the `<` is then read as the operator
    /// it may equally be. Where that reading fails as well, the error that reached
    /// further is the one about the text the author more plausibly wrote — a missing
    /// `)` at the end of two comparisons, rather than a `:` no type takes at their
    /// start — and on a tie the list's, the first reading tried. A **goal gate** is
    /// reported as it stands: the format fallback reads its mark, not its position
    /// ([`Error::is_goal_gated`]).
    pub(crate) fn prefer_abandoned_type_arguments_error(&mut self, error: Error) -> Error {
        match (self.abandoned_type_arguments_error.take(), error.position()) {
            (Some(kept), Some(reached))
                if !error.is_goal_gated() && kept.position().is_some_and(|k| k >= reached) =>
            {
                kept
            }
            _ => error,
        }
    }

    /// Run `f` with the function-like scope's `[Await]` and `[Yield]` contexts
    /// set to `is_async` / `is_generator`, restoring both afterward (on success
    /// and error alike). Wrap a function-like scope's params+body so a nested
    /// scope establishes its own `await`/`yield` context without leaking to (or
    /// inheriting from) the enclosing one: an async generator's body is
    /// `[+Await, +Yield]`, a plain function or an arrow inside a generator is
    /// `[~Yield]`, etc. Both flags reset together because they share the same
    /// boundary — every function-like scope — so threading them as one call makes
    /// it impossible to set one and forget the other. The same boundary clears
    /// `in_class_static_block`: a function-like scope inside a static block takes
    /// `return`, and the static block sets the flag inside its own call.
    pub(super) fn with_fn_context<T>(
        &mut self,
        is_async: bool,
        is_generator: bool,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved_await = std::mem::replace(&mut self.in_await, is_async);
        let saved_await_if_module = std::mem::replace(&mut self.in_await_if_module, is_async);
        let saved_yield = std::mem::replace(&mut self.in_yield, is_generator);
        let saved_static_block = std::mem::replace(&mut self.in_class_static_block, false);
        let result = f(self);
        self.in_await = saved_await;
        self.in_await_if_module = saved_await_if_module;
        self.in_yield = saved_yield;
        self.in_class_static_block = saved_static_block;
        result
    }

    /// Run `f` in a fresh **strictness scope**: `f` may turn strict mode on (a
    /// `"use strict"` directive prologue at its head), and the flag is restored on
    /// the way out, on success and error alike. Wraps the two bodies that carry a
    /// directive prologue — a `Program` ([`Parser::parse`]) and a function body
    /// (`parse_function_body`).
    ///
    /// Strictness is *inherited*, never cleared, so this saves and restores rather
    /// than replacing (the shape `with_fn_context` takes for `[Await]`/`[Yield]`,
    /// which a nested scope does reset). It is a combinator and not a bare
    /// assignment for the reason [`Parser::checkpoint`] states: the checkpoint
    /// carries no context flags, on the promise that every one of them is restored
    /// by its own combinator — a hand-rolled save/restore pair would leak past a
    /// speculative parse.
    pub(super) fn with_strict_scope<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let saved = self.strict;
        let result = f(self);
        self.strict = saved;
        result
    }

    /// Run `f` with strict mode **on**, restoring the flag afterward (on success and
    /// error alike). This is the one region that is strict by construction rather
    /// than by directive: a class's id, heritage clause and body (ecma262
    /// sec-class-definitions: *all parts of a ClassDeclaration or ClassExpression
    /// are strict mode code*), which is why `class C extends (010) {}` is an error
    /// even in a sloppy script. Takes no value because strictness only ever turns
    /// on — see [`Parser::with_strict_scope`] for the directive-driven case.
    pub(super) fn with_strict_class_scope<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.with_context_flag(|p| &mut p.strict, true, f)
    }

    /// Run `f` with the function-type-disallowed context set to `value`,
    /// restoring it afterward (on success and error alike). A single-flag
    /// `with_context_flag` wrapper. Set `true` around union/intersection constituent and
    /// type-operator operand parses; set `false` at full-type entry
    /// (`parse_type`) so nested positions parse function types greedily again.
    pub(super) fn with_fn_type_disallowed<T>(
        &mut self,
        value: bool,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.with_context_flag(|p| &mut p.fn_type_disallowed, value, f)
    }

    /// Run `f` with the conditional-type-disallowed context set to `value`,
    /// restoring it afterward (on success and error alike). Mirrors
    /// `with_fn_type_disallowed`. Set `true` around a conditional's extends
    /// clause and a constrained infer's constraint; set `false` at full-type
    /// entry (`parse_type`) so nested positions parse conditionals greedily
    /// again.
    pub(super) fn with_conditional_type_disallowed<T>(
        &mut self,
        value: bool,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.with_context_flag(|p| &mut p.conditional_type_disallowed, value, f)
    }

    /// Run `f` at a full-type position — both type-context restrictions
    /// (`fn_type_disallowed`, `conditional_type_disallowed`) cleared, each
    /// restored afterward — so nested full-type positions parse function and
    /// conditional types greedily even when reached from a constituent/operand
    /// parse. Wraps the full-type entry (`parse_type`).
    pub(super) fn with_full_type_context<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.with_fn_type_disallowed(false, |p| p.with_conditional_type_disallowed(false, f))
    }
}

/// Insert `key` into the sorted, duplicate-free `set` — the parser's two type-argument verdict
/// sets, a `BTreeSet` stand-in whose empty drop is inline: a parser is built per Svelte island,
/// and nearly every one drops both sets empty.
///
/// Mostly an append: verdicts are recorded as the parse moves forward, so a key lands past
/// every other. The exception is a key whose verdict waits on a reading of the tokens after
/// its `<` — tsc's comparison reading, or a speculation rewound and re-read in another
/// context — which records the lists inside that reading first, so the key is inserted in
/// front of theirs. A key is moved once per such reading around it. A region re-read in
/// another context would move a key once per key it records ahead of it, which is quadratic
/// in the region's lists, but no reading found so far records keys that way.
fn insert_sorted(set: &mut Vec<(u32, u8)>, key: (u32, u8)) {
    if let Err(at) = set.binary_search(&key) {
        set.insert(at, key);
    }
}

#[cfg(test)]
mod tests {
    /// Every speculation that judges a parse by its result, with a lexer error raised
    /// inside it. `advance` parks a lexer error and the parse runs on into a
    /// fabricated `Eof`, so a speculation that rewinds without settling first decides
    /// on that parse; under debug `rewind` asserts the error was settled. The random
    /// fuzzers rarely reach these shapes, so they are listed here, one per
    /// speculation, each written with `{X}` where the error goes.
    const SPECULATIONS: &[&str] = &[
        // an arrow in a conditional's consequent, read with its return type
        "const r = c ? (x): T => {X} : d;",
        "const r = c ? (x: A = {X}): T => y : d;",
        "const r = c ? (a, b = {X}) => y : d;",
        "const r = c ? (x) : {X};",
        "const r = c ? (x): {X} => y : d;",
        "const r = c ? async (x): T => {X} : d;",
        "const r = c ? async <T>(x): T => {X} : d;",
        "const r = c ? async <T>(x) : {X};",
        // a parameter's decorators, re-read once a modifier follows them
        "class A { constructor(@d({X}) public x) {} }",
        "class A { constructor(@d({X}) x) {} }",
        "class A { constructor(@d @e({X}) readonly x: T) {} }",
        "class A { m(@d({X}) private x) {} }",
        "class A { constructor(@d.{X} public x) {} }",
        // type arguments: the list tried past its first separator, and its follower
        "f<A, {X}>(x);",
        "f<A, B>({X});",
        "f<A, B>{X};",
        "f<A>({X});",
        "f<A, B[{X}]>(x);",
        "new f<A, {X}>();",
        "f<A, B> + {X};",
        "f<A, B><C>({X});",
        "a < b, c > ({X});",
        "g(f<T, U><V>({X}));",
        "const a = f<T, U><V>({X});",
        "f<A, B>`${{X}}`;",
        "f?.<A, {X}>(x);",
        "x = f<A, (b: {X}) => C>(y);",
        "f<A, typeof {X}>(x);",
        "f<A, import({X})>(x);",
        "if (a < b && c > {X}) {}",
        "f<string[], {X}>(x);",
        "f<void><U>({X});",
        "for (let i = 0; i < n, j > {X}; i++) {}",
    ];

    /// Source the lexer rejects, each a different lexer error.
    const LEXER_ERRORS: &[&str] = &[
        "\\u{zz}",
        "0b12",
        "1_",
        "\"\\u{110000}\"",
        "0x",
        "09e",
        "\\",
        "#",
        "·",
        "`${",
        "/*",
        "1n2",
        "'a\n",
    ];

    #[test]
    fn a_lexer_error_inside_a_speculation_is_settled_before_its_rewind() {
        for speculation in SPECULATIONS {
            for error in LEXER_ERRORS {
                let statement = speculation.replace("{X}", error);
                for source in [
                    format!("{statement}\n"),
                    format!("function g() {{\n\t{statement}\n}}\n"),
                ] {
                    // the debug guard in `rewind` panics on an unsettled error
                    let parsed = crate::__private::parse(&source);
                    assert!(parsed.is_err(), "{source:?} parsed");
                }
            }
        }
    }
}
