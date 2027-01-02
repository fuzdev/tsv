// Class declaration parsing

use crate::ast::{
    Accessibility, BlockStatement, ClassBody, ClassDeclaration, ClassExpression, ClassMember,
    Decorator, ExportDefaultDeclaration, ExportDefaultValue, ExportKind, ExportNamedDeclaration,
    ExprId, Expression, ExpressionKind, FunctionExpression, Identifier, Literal, LiteralValue,
    MethodDefinition, MethodKind, PropertyDefinition, PropertyModifier, Run, Statement,
    StatementKind, StaticBlock, TSIndexSignature, TSInterfaceHeritage, TSTypeParameterDeclaration,
    TSTypeParameterInstantiation,
};
use crate::lexer::{KeywordKind, TokenKind};
use crate::printer::{ParenContext, printer_adds_operand_pair, super_class_opens_on_empty_object};
use tsv_lang::store::{flush_run, push_row, push_spanned};
use tsv_lang::{Error, Span};

use super::super::{ExprRet, Parser};
use super::ModuleItemContext;

/// Whose `DecoratorList` is being parsed — the axis that decides whether the run
/// opens a class's strict scope. Named at every call site rather than inferred,
/// because the two lists reach one parser from opposite sides: `parse_decorators`
/// is called both from the class parsers and from the **generic** parameter-list
/// parser, which plain functions and object-literal methods share with class
/// methods. See [`Parser::parse_decorators`] for the rule and its oracle.
#[derive(Clone, Copy)]
pub(in crate::parser) enum DecoratorListKind {
    /// A class's own list (`@dec class C {}`) or one of its members' — strict code,
    /// so the run opens the class's strictness scope. On a member the scope is
    /// already open and the wrap is a no-op; naming it `Class` still states the fact.
    Class,
    /// A parameter's list (`f(@dec x)`) — part of the enclosing function's parameter
    /// list, which parses under the outer mode, so the run opens nothing.
    Parameter,
}

/// Everything parsed off the front of a class member before its body — the
/// modifier set, the (possibly computed) key, and the optional/type-param
/// markers. `parse_class_member` builds this, then dispatches to
/// `finish_method_member` / `finish_property_member`.
#[expect(clippy::struct_excessive_bools)] // independent modifier flags, not a state machine
struct ClassMemberHeader {
    start: usize,
    decorators: Run<Decorator>,
    accessibility: Option<Accessibility>,
    is_static: bool,
    is_declare: bool,
    is_override: bool,
    is_abstract: bool,
    readonly: bool,
    accessor: bool,
    is_generator: bool,
    is_async: bool,
    accessor_kind: Option<MethodKind>,
    computed: bool,
    key: ExprId,
    /// Whether the (plain identifier or string-literal) key spells `constructor`
    /// — the one bit `finish_method_member` derives from the member name to pick
    /// `MethodKind::Constructor`. Computed/private/numeric keys are never the
    /// constructor, so they record `false`. The name itself isn't carried: it is
    /// recoverable from `key`, and nothing else consumes it.
    name_is_constructor: bool,
    modifier: PropertyModifier,
    type_parameters: Option<TSTypeParameterDeclaration>,
}

/// Where an `export` keyword sits relative to a decorated class's decorator run.
///
/// The axis acorn's shapes for an **ambient** decorated class turn on: whether the
/// decorators or the class's own modifier chain act as the declaration head, and
/// whether `declare` is a legal modifier at all. A concrete (non-`declare`) class is
/// shaped identically in all three positions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::parser) enum DecoratedClassExport {
    /// No `export` (`@dec class C {}`), or one *preceding* the decorators
    /// (`export @dec class C {}`): the decorator run is the declaration head.
    BeforeOrAbsent,
    /// `export` between the decorators and the class (`@dec export class C {}`).
    Between,
    /// `@dec export default class {}` — the class name is optional, and `declare`
    /// is not a legal modifier here (tsc raises TS1005; acorn rejects).
    BetweenDefault,
}

/// A class's head and body — everything between `class` and its closing brace —
/// as `Parser::parse_class_head_and_body` hands it back, for the declaration and
/// expression nodes to wrap. The fields are the two nodes' shared ones, by name.
struct ClassHead {
    id: Option<Identifier>,
    type_parameters: Option<TSTypeParameterDeclaration>,
    super_class: Option<ExprId>,
    super_type_parameters: Option<TSTypeParameterInstantiation>,
    implements: Run<TSInterfaceHeritage>,
    body: ClassBody,
}

impl<'a, const V: bool> Parser<'a, V> {
    pub(super) fn parse_class_declaration(&mut self) -> Result<Statement, Error> {
        let class = self.parse_class_declaration_inner(true, false)?;
        let (span, class) = push_spanned(&mut self.stores.payloads.class_decls, class, |x| x.span);
        Ok(Statement::from_class_declaration(span, class))
    }

    /// Parse an abstract class declaration: `abstract class Foo { ... }`
    pub(super) fn parse_abstract_class(&mut self) -> Result<Statement, Error> {
        // Capture position of 'abstract' before consuming it
        let abstract_start = self.current_pos().0;
        debug_assert_eq!(self.current_value(), "abstract");
        self.advance();

        if self.had_line_terminator {
            // `abstract [no LineTerminator here] class`. The statement path decides this
            // one token earlier — a break there DEMOTES `abstract` to an identifier
            // statement, so this arm is unreachable from it — but the `export` path
            // dispatches straight here, where a break has no valid reading at all: tsc
            // rejects `export abstract⏎class B {}` (TS1128, `export` left with nothing to
            // attach to) and so do acorn and prettier. Without this it welded into ONE
            // exported abstract class, a reading no oracle grants.
            return Err(self.error_msg("'class' must be on the same line as 'abstract'"));
        }

        let class =
            self.parse_class_declaration_inner_with_start(true, true, abstract_start, false)?;
        let (span, class) = push_spanned(&mut self.stores.payloads.class_decls, class, |x| x.span);
        Ok(Statement::from_class_declaration(span, class))
    }

    /// Parse a decorated class: `@decorator class Foo { }`
    ///
    /// Decorators can be stacked: `@dec1 @dec2 class Foo { }`
    /// Decorator can be followed by `abstract class` or `export class`
    ///
    /// `module_item` is the `ModuleItem` list the statement sits in, `None` at a nested
    /// statement position. The decorators do not make an `export` after them anything
    /// but an export declaration, so it takes the undecorated form's two refusals: the
    /// top-level rule where there is no module item, and the goal gate where there is.
    pub(super) fn parse_decorated_class(
        &mut self,
        module_item: Option<ModuleItemContext>,
    ) -> Result<Statement, Error> {
        let start = self.current_pos().0;

        // Parse one or more decorators
        let decorators = self.parse_decorators(DecoratorListKind::Class)?;

        // Check for `export` before class
        let is_export = *self.current_kind() == TokenKind::Keyword(KeywordKind::Export);
        if is_export {
            let Some(context) = module_item else {
                return Err(self.error_module_item_position());
            };
            self.check_module_item_goal(context, "export", self.current_pos().0)?;
        }
        let is_default = if is_export {
            self.advance(); // consume 'export'
            if *self.current_kind() == TokenKind::Keyword(KeywordKind::Default) {
                self.advance(); // consume 'default'
                true
            } else {
                false
            }
        } else {
            false
        };

        // Optional `declare`/`abstract`, then the `class` declaration with the
        // decorators attached (name optional for `export default`).
        let export_position = match (is_export, is_default) {
            (false, _) => DecoratedClassExport::BeforeOrAbsent,
            (true, false) => DecoratedClassExport::Between,
            (true, true) => DecoratedClassExport::BetweenDefault,
        };
        let class = self.finish_decorated_class(start, decorators, export_position)?;

        // Wrap in export if needed
        if is_export {
            if is_default {
                let end = class.span.end;
                Ok(Statement {
                    span: Span::new(start as u32, end),
                    kind: StatementKind::ExportDefaultDeclaration(push_row(
                        &mut self.stores.payloads.export_defaults,
                        ExportDefaultDeclaration {
                            declaration: ExportDefaultValue::ClassDeclaration(class),
                        },
                    )),
                })
            } else {
                let end = class.span.end;
                // An exported *ambient* declaration is a type export to acorn, exactly
                // as in the undecorated `export declare class C {}` shape.
                let export_kind = if class.declare {
                    ExportKind::Type
                } else {
                    ExportKind::Value
                };
                let (span, class) =
                    push_spanned(&mut self.stores.payloads.class_decls, class, |x| x.span);
                let class_decl = Statement::from_class_declaration(span, class);
                let class_decl = self.push_stmt(class_decl);
                Ok(Statement {
                    span: Span::new(start as u32, end),
                    kind: StatementKind::ExportNamedDeclaration(push_row(
                        &mut self.stores.payloads.export_nameds,
                        ExportNamedDeclaration {
                            declaration: Some(class_decl),
                            specifiers: Run::EMPTY,
                            source: None,
                            attributes: None,
                            export_kind,
                        },
                    )),
                })
            }
        } else {
            let (span, class) =
                push_spanned(&mut self.stores.payloads.class_decls, class, |x| x.span);
            Ok(Statement::from_class_declaration(span, class))
        }
    }

    /// With leading `decorators` (starting at `deco_start`) already parsed, consume the
    /// optional `declare` and `abstract` modifiers, expect and parse the `class`
    /// declaration, attach the decorators, and extend the class span back over them.
    /// Shared by `parse_decorated_class` (decorator-first `@dec [export] class`) and the
    /// `export @dec class` arm of `parse_export_declaration` (decorator-after-`export`).
    ///
    /// An **ambient** class is a decorator target like its concrete counterpart — tsc
    /// accepts `@dec declare class C {}` and `@dec declare abstract class C {}` outright
    /// (parser *and* checker), and so does acorn-typescript. Two limits on that:
    /// decorating any other ambient declaration (`declare namespace`, `declare
    /// function`) is TS1206, a checker-raised early error the diagnostics layer owns —
    /// so only the class forms are consumed here, and anything else after `declare`
    /// still fails the `class` check below; and `export default` takes no `declare`
    /// (tsc TS1005, acorn rejects), so the modifier is left unconsumed there and the
    /// same check rejects.
    pub(super) fn finish_decorated_class(
        &mut self,
        deco_start: usize,
        decorators: Run<Decorator>,
        export: DecoratedClassExport,
    ) -> Result<ClassDeclaration, Error> {
        // `export default class {}` is the one name-optional decorated form.
        let name_required = export != DecoratedClassExport::BetweenDefault;

        // `declare` is contextual, so it only reads as the ambient modifier when a
        // class head actually follows it *on the same line* — `class`, or the
        // `abstract` before one. The `[no LineTerminator here]` gate is the same one
        // the undecorated path applies (`peek_starts_ambient_declaration`); without it
        // `@dec⏎declare⏎class A {}` would parse as one ambient class, where tsc raises
        // TS1146 and acorn builds a `declare` expression statement *overlapped* by a
        // class node spanning back to the decorator. tsv rejects, per tsc.
        let head_start = self.current_pos().0;
        let is_declare = name_required
            && matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is("declare")
            && !self.peek_preceded_by_line_terminator()
            && (self.peek_kind() == TokenKind::Keyword(KeywordKind::Class)
                || (matches!(self.peek_kind(), TokenKind::Identifier)
                    && self.peek_value() == "abstract"));
        if is_declare {
            self.advance(); // consume 'declare'
        }

        // `abstract` takes the same `[no LineTerminator here]` gate, for the same
        // reason: `@dec abstract⏎class B {}` is TS1146 to tsc, and acorn's accept is
        // the same overlapping-node shape.
        let is_abstract = matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is("abstract")
            && !self.peek_preceded_by_line_terminator()
            && self.peek_kind() == TokenKind::Keyword(KeywordKind::Class);
        if is_abstract {
            self.advance(); // consume 'abstract'
        }

        if !matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Class)) {
            return Err(self.error_expected_after("'class'", "decorator"));
        }

        let class_start = self.current_pos().0;
        // Everything under `declare` parses in ambient context, exactly as the
        // undecorated path does (`parse_declare_statement`). Only set the flag when
        // this class introduces it — an unconditional `with_context_flag` would clear
        // an ambient context the enclosing `declare module` already established.
        let mut class = if is_declare {
            self.with_context_flag(
                |p| &mut p.in_ambient_context,
                true,
                |p| {
                    p.parse_class_declaration_inner_with_start(
                        name_required,
                        is_abstract,
                        class_start,
                        true,
                    )
                },
            )?
        } else {
            self.parse_class_declaration_inner_with_start(
                name_required,
                is_abstract,
                class_start,
                false,
            )?
        };
        // Always a `Some`: both callers dispatch on `TokenKind::At`, so the run is
        // non-empty. `None` and `Some(Run::EMPTY)` are different wire shapes — the field
        // is omitted for the first and emitted as `[]` for the second — so folding an
        // empty run to `None` here would be a claim about a case that cannot arrive; see
        // `parse_class_expression_from`, which states the same rule for its own entry.
        debug_assert!(
            !decorators.is_empty(),
            "a decorated class is only reached at a `@`"
        );
        class.decorators = Some(decorators);
        // The class span covers its decorators — except for an ambient class behind an
        // intervening `export`, where acorn anchors the declaration at its own
        // `declare` and leaves the decorators outside the span (`@dec export declare
        // class C {}` → class starts at `declare`, decorator at `@`).
        let span_start = if is_declare && export == DecoratedClassExport::Between {
            head_start
        } else {
            deco_start
        };
        class.span = Span::new(span_start as u32, class.span.end);
        Ok(class)
    }

    /// Parse a decorated class expression: `@dec class {}`.
    ///
    /// The expression-position counterpart of `parse_decorated_class` (which
    /// builds a class *declaration*): parse the decorator list, then a class
    /// expression, attaching the decorators to it. `export` and `abstract` never appear
    /// here: the `export default` value, a decorated class tsc reads as a class declaration
    /// (so the statement ends at the class) and the one position that admits `abstract`
    /// (`export default @dec abstract class {}`), reads the list itself and finishes it
    /// through [`Parser::finish_decorated_class_expression`].
    pub(in crate::parser) fn parse_decorated_class_expression(&mut self) -> Result<ExprRet, Error> {
        let start = self.current_pos().0;
        // one wire level: the `ClassExpression` over its decorators, heritage and body
        self.nested(1, |p| {
            let decorators = p.parse_decorators(DecoratorListKind::Class)?;
            p.finish_decorated_class_expression(start, decorators, false)
        })
    }

    /// Whether the current token is an `abstract` modifier heading a class: `abstract`
    /// then `class` under the `[no LineTerminator here]` gate `finish_decorated_class`
    /// applies (`export default @dec abstract⏎class C {}` is TS1146 to tsc).
    pub(super) fn at_abstract_class_modifier(&mut self) -> bool {
        matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is("abstract")
            && !self.peek_preceded_by_line_terminator()
            && self.peek_kind() == TokenKind::Keyword(KeywordKind::Class)
    }

    /// Finish a decorated class expression whose decorator list, begun at `start`, is
    /// parsed: the `abstract` modifier the caller has already sighted
    /// ([`Parser::at_abstract_class_modifier`]) when `r#abstract` is set, then the class.
    /// Nowhere but the `export default` value does a decorated class take a modifier
    /// (`x = @dec abstract class {}`, which prettier rejects), so only that caller sets it.
    pub(super) fn finish_decorated_class_expression(
        &mut self,
        start: usize,
        decorators: Run<Decorator>,
        r#abstract: bool,
    ) -> Result<ExprRet, Error> {
        if r#abstract {
            self.advance(); // consume 'abstract'
        }

        if *self.current_kind() != TokenKind::Keyword(KeywordKind::Class) {
            return Err(self.error_expected_after("'class'", "decorator"));
        }

        // The run is non-empty — this is only reached at a `@` — so it is always a
        // `Some`. `start` is that first `@`, so the class node's span covers it.
        self.parse_class_expression_from(start, Some(decorators), r#abstract)
    }

    /// Parse a list of decorators: `@dec1 @dec2 ...`
    ///
    /// Whose list it is decides its **strictness**, which is why every caller names it
    /// ([`DecoratorListKind`]). A *class's* `DecoratorList` is part of the class — the
    /// decorators proposal puts it inside `ClassDeclaration` / `ClassExpression`, and
    /// every part of a class is strict mode code (ecma262 sec-strict-mode-code) — so
    /// the class's strictness scope opens here, at the first `@`, and not only at the
    /// `class` keyword: `@dec(010) class C {}` is an error in a sloppy script, as
    /// `class C extends (010) {}` is. (acorn-typescript grades the list under the
    /// enclosing mode — a cataloged divergence.)
    ///
    /// A *parameter's* list is not part of a class. It belongs to the parameter list of
    /// whatever function encloses it, and a parameter list parses under the outer mode
    /// — the same rule a parameter *default* follows — so `function f(@dec(010) x) {}`
    /// is legal in a sloppy script and `class C { m(@dec(010) x) {} }` is not, the
    /// strictness coming from the class either way and never from the `@`. acorn agrees
    /// on both. Pinned by
    /// `tests/fixtures/typescript/script_goal/param_decorator_outer_mode_prettier_divergence`.
    pub(in crate::parser) fn parse_decorators(
        &mut self,
        kind: DecoratorListKind,
    ) -> Result<Run<Decorator>, Error> {
        match kind {
            DecoratorListKind::Class => self.with_strict_class_scope(Self::parse_decorator_run),
            DecoratorListKind::Parameter => self.parse_decorator_run(),
        }
    }

    /// The run itself: `@dec` until the `@`s stop. Split out so
    /// [`parse_decorators`](Self::parse_decorators) can hand it to the strict-scope
    /// combinator or call it bare, one spelling either way.
    fn parse_decorator_run(&mut self) -> Result<Run<Decorator>, Error> {
        let mark = self.stores.runs.decorator_scratch.mark();

        while *self.current_kind() == TokenKind::At {
            let decorator = self.parse_decorator()?;
            self.stores.runs.decorator_scratch.push(decorator);
        }

        Ok(flush_run(
            &mut self.stores.runs.decorator_scratch,
            &mut self.stores.runs.decorators,
            mark,
        ))
    }

    /// Parse a single decorator: `@expression`, where the expression follows the
    /// restricted ES decorators grammar — see `parse_decorator_expression`.
    fn parse_decorator(&mut self) -> Result<Decorator, Error> {
        let start = self.current_pos().0;

        // Consume '@'
        debug_assert_eq!(*self.current_kind(), TokenKind::At);
        self.advance();

        // Parse the decorator expression under the restricted ES decorators
        // grammar (identifier / `.`-member chain / single call, or a
        // parenthesized full expression) — NOT a full `AssignmentExpression`, so
        // a trailing `*` or binary operator is left for the following construct
        // (e.g. a decorated generator method `@fn *a() {}`).
        // one wire level: the `Decorator` over its expression (the depth limit's count) —
        // the holder's own level is its caller's (`Parser::parse_decorated_class_expression`,
        // a member's and a parameter's list position)
        let expression = self.nested(1, Self::parse_decorator_expression)?.id();

        // The decorator span covers a parenthesized expression's closing `)`
        // (`@(expr)`), which the paren-stripped expression span excludes
        let end = self.prev_token_end();

        // the pair the printer writes around an expression the bare decorator grammar
        // cannot spell (`@a!(…)` prints `@(a!(…))`), a level of the output's nesting —
        // unless the author's own pair wraps the whole expression (`@(a + b)`), which
        // ends before the decorator does; a pair around a callee alone (`@(a!)(…)`) holds
        // less than the printer's would
        // (a wire-only parse keeps that pair as a node, `parse_preserve_parens`)
        let view = self.stores.view();
        let expression_node = view.expr(expression);
        if crate::printer::decorator_takes_pair(view, expression_node)
            && expression_node.span().end as usize == end
            && !matches!(
                expression_node.kind,
                ExpressionKind::ParenthesizedExpression(_)
            )
        {
            self.printer_pair()?;
        }

        Ok(Decorator {
            expression,
            span: Span::new(start as u32, end as u32),
        })
    }

    /// Parse an optional `extends <super_class>` heritage clause, shared by the
    /// class-declaration and class-expression parsers. The superclass is any
    /// `LeftHandSideExpression` (`parse_heritage_expression`); `extends Base<T>`
    /// splits into `Base` plus separate `super_type_parameters`. Returns
    /// `(None, None)` when there is no `extends`.
    fn parse_optional_extends_clause(
        &mut self,
    ) -> Result<(Option<ExprId>, Option<TSTypeParameterInstantiation>), Error> {
        if !matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Extends)
        ) {
            return Ok((None, None));
        }
        self.advance(); // consume 'extends'
        let heritage_start = self.current_pos().0;
        // no level of its own: the superclass is a node of its own wherever it holds one
        // (`class extends class extends …` counts each class, `class extends f(…)` the
        // call's arguments), under a class whose level is counted already
        let expr = self.parse_heritage_expression()?.id();
        // the pair the printer adds around a bare heritage it parenthesizes for clarity
        // (`extends (new B())`), a level of the output's nesting
        if self.expr(expr).span().start as usize == heritage_start
            && self.expr(expr).span().end as usize == self.prev_token_end()
        {
            // one pair whichever rule asks for it (`super_class_needs_parens`)
            let view = self.stores.view();
            let superclass = view.expr(expr);
            if printer_adds_operand_pair(
                view,
                superclass,
                ParenContext::SuperClass,
                self.in_for_header,
            ) || super_class_opens_on_empty_object(view, superclass, self.dialect)
            {
                self.printer_pair()?;
            }
        }
        let type_args = self.parse_optional_type_arguments()?;
        Ok((Some(expr), type_args))
    }

    /// Take an optional class name — a `BindingIdentifier`, so contextual type keywords
    /// (`class any {}`) are valid names and `await` is one only at Script `[~Await]` (both
    /// handled by `take_binding_identifier`).
    ///
    /// `implements` is genuinely ambiguous directly after `class`: it may be the NAME
    /// (`class implements {}` — a strict-mode-reserved word, but that bar is a deferred
    /// early error like `package` or `static`) or the keyword opening the extends-less
    /// heritage clause of an anonymous class (`export default class implements Foo {}`).
    /// One token of lookahead separates them, and the rule is tsc's own
    /// (`isImplementsClause`: `token() === ImplementsKeyword && lookAhead(nextTokenIsIdentifierOrKeyword)`):
    /// **a following identifier-or-keyword makes it the clause, anything else makes it the
    /// name.** So `class implements {}` / `class implements<T> {}` / `var v = class
    /// implements {};` name the class, while `class implements Foo {}` opens a heritage
    /// list. acorn rejects `implements` in both roles; tsc and prettier accept both.
    ///
    /// ⚠️ The lookahead deliberately does NOT try to be cleverer than tsc here. `class
    /// implements extends B {}` puts a keyword next, so `implements` reads as the clause and
    /// the declaration ends up nameless — a rejection. tsc "accepts" it only by *recovering*
    /// with an empty heritage list, and prettier rejects it outright, so matching tsc's
    /// recovery would buy a shape no formatter can print.
    ///
    /// Returns `Ok(None)` for the heritage reading and for a non-binding token; the caller
    /// decides whether a missing name is an error (declaration) or fine (expression /
    /// `export default`). Shared by both class paths.
    fn take_class_name(&mut self) -> Result<Option<Identifier>, Error> {
        if self.current_is("implements") && self.peek_is_identifier_or_keyword() {
            return Ok(None);
        }
        self.take_binding_identifier()
    }

    /// Parse a class expression: `class { }` or `class Foo<T> extends Bar { }`
    ///
    /// Class expressions are similar to class declarations but:
    /// - The name is always optional
    /// - They appear in expression position
    /// - No `declare` field
    pub(in crate::parser) fn parse_class_expression(&mut self) -> Result<ExprRet, Error> {
        let (start, _) = self.current_pos();
        // one wire level: the `ClassExpression` over its heritage and body — a declaration's
        // is its statement's
        self.nested(1, |p| p.parse_class_expression_from(start, None, false))
    }

    /// Parse a class expression whose span starts at `start` and which carries
    /// `decorators`, the two things a decorated class expression (`@dec class {}`)
    /// changes about the plain one.
    ///
    /// The decorators are a parameter rather than a post-hoc patch so the node is
    /// built once, in place: a builder that hands a bare `Expression` back for its
    /// caller to fix up makes that caller hold the `Expression` across the push.
    ///
    /// `None` and `Some(Run::EMPTY)` are **different wire shapes** — the field is
    /// omitted for the first and emitted as `[]` for the second (`write_decorators_field`)
    /// — so this takes the caller's answer as given rather than folding an empty run
    /// back to `None`. It can: the undecorated entry point passes `None`, and the
    /// decorated one is only reached at a `@`, so its run is never empty.
    fn parse_class_expression_from(
        &mut self,
        start: usize,
        decorators: Option<Run<Decorator>>,
        r#abstract: bool,
    ) -> Result<ExprRet, Error> {
        // Consume 'class' keyword
        debug_assert!(matches!(
            self.current_kind(),
            TokenKind::Keyword(KeywordKind::Class)
        ));
        self.advance();

        // The name is always optional on an expression (`implements` excluded — it
        // begins the heritage clause of an anonymous class; see `take_class_name`).
        let ClassHead {
            id,
            type_parameters,
            super_class,
            super_type_parameters,
            implements,
            body,
        } = self.parse_class_head_and_body(false)?;
        let end = body.span.end;

        let class = push_row(
            &mut self.stores.payloads.class_exprs,
            ClassExpression {
                decorators,
                id,
                super_class,
                super_type_parameters,
                implements,
                body,
                r#abstract,
                type_parameters,
            },
        );
        Ok(self.push_ret(Expression {
            span: Span::new(start as u32, end),
            kind: ExpressionKind::ClassExpression(class),
        }))
    }

    /// Everything a class carries between its `class` keyword and its closing
    /// brace: the head (name, type parameters, heritage) and the body. What the
    /// declaration and expression builders share; each wraps it in its own node.
    fn parse_class_head_and_body(&mut self, name_required: bool) -> Result<ClassHead, Error> {
        // Every part of a class is strict code (ecma262 sec-strict-mode-code), and
        // the scope opens at the `class` keyword (or earlier, at a decorator list —
        // `parse_decorators`) — ahead of the heritage clause, so
        // `class C extends (010) {}` is an error even in a sloppy script. Static
        // blocks and field initializers are inside the body, so they inherit it.
        self.with_strict_class_scope(|p| {
            let id = p.take_class_name()?;
            if name_required && id.is_none() {
                return Err(p.error_expected_after("class name", "class"));
            }

            // Parse type parameters (TypeScript generics): class Foo<T>
            let type_parameters = p.parse_optional_type_parameters()?;

            // Parse optional `extends` clause
            let (super_class, super_type_parameters) =
                p.indented(1, Self::parse_optional_extends_clause)?;

            // Parse optional `implements` clause
            let implements: Run<TSInterfaceHeritage> = if p.eat_contextual_keyword("implements")? {
                p.parse_interface_heritage_list()?
            } else {
                Run::EMPTY
            };

            // Parse class body (ambient members share the concrete grammar; see
            // `parse_class_body`)
            // one wire level: the `ClassBody` (the depth limit's count)
            let body = p.nested(1, Self::parse_class_body)?;
            Ok(ClassHead {
                id,
                type_parameters,
                super_class,
                super_type_parameters,
                implements,
                body,
            })
        })
    }

    /// Inner function that returns the ClassDeclaration directly
    /// Used by both parse_class_declaration and export default
    ///
    /// `name_required`: If true, class name is required. If false, name is optional
    /// (for `export default class {}`)
    /// `is_abstract`: If true, this is an abstract class
    pub(super) fn parse_class_declaration_inner(
        &mut self,
        name_required: bool,
        is_abstract: bool,
    ) -> Result<ClassDeclaration, Error> {
        let start = self.current_pos().0;
        self.parse_class_declaration_inner_with_start(name_required, is_abstract, start, false)
    }

    /// Parse a class declaration from the `class` keyword. `declare` marks an
    /// ambient (`declare class`) declaration: it sets the `declare` field. Members
    /// (bodies, decorators, static blocks) are parsed exactly like a concrete class
    /// (see `finish_method_member`); their ambient-context early-errors (a body's
    /// TS1183, a decorator's TS1206) are deferred to the diagnostics layer — the same
    /// permissive posture tsv takes on ambient field initializers (TS1039).
    pub(super) fn parse_class_declaration_inner_with_start(
        &mut self,
        name_required: bool,
        is_abstract: bool,
        start: usize,
        declare: bool,
    ) -> Result<ClassDeclaration, Error> {
        // The `class` keyword must be here. Most callers confirm it first, but the
        // modifier-prefix paths (`export default abstract`, `declare`) reach here
        // after consuming their modifier, so a missing `class` on malformed input
        // must be a clean parse error — never a panic (debug) or a mis-consumed
        // token (release, where a bare `debug_assert!` is elided). `fuzz` gate.
        if !matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Class)) {
            return Err(self.error_expected("'class'"));
        }
        self.advance();

        // Class name required for declarations, optional for export default (see
        // `take_class_name`). `export default class implements Foo {}` (spec-valid, name
        // optional) parses where acorn-typescript rejects it (`implements` reserved); a
        // `name_required` declaration (`class implements Foo {}` / no name) still errors.
        let ClassHead {
            id,
            type_parameters,
            super_class,
            super_type_parameters,
            implements,
            body,
        } = self.parse_class_head_and_body(name_required)?;
        let end = body.span.end;

        Ok(ClassDeclaration {
            decorators: None,
            id,
            super_class,
            super_type_parameters,
            implements,
            body,
            declare,
            r#abstract: is_abstract,
            type_parameters,
            span: Span::new(start as u32, end),
        })
    }

    /// Parse a class body. Concrete and ambient (`declare class`) bodies share one
    /// grammar — keys, modifiers, decorators, type parameters, return types, method
    /// bodies, index/accessor signatures, static blocks. An ambient member's
    /// forbidden constructs (a method body, a decorator, an initializer) parse
    /// structurally; their early-errors are deferred to diagnostics (see
    /// `parse_class_declaration_inner_with_start`).
    pub(super) fn parse_class_body(&mut self) -> Result<ClassBody, Error> {
        let (start, _) = self.current_pos();
        self.expect(&TokenKind::BraceOpen)?;

        // A class body is a fresh `[+In]` context: computed member names
        // (`[+In]`), field initializers (`[+In]`), method/getter/setter bodies,
        // and static blocks all permit `in` even when the class expression sits
        // in a for-header init. A nested for-header inside re-disables it.
        let body = self.with_body_frame(|p| {
            let mark = p.stores.runs.class_member_scratch.mark();
            // the members are siblings (`ListFrame`)
            let mut frame = p.list_frame();
            let heads = p.open_items();
            while !matches!(p.current_kind(), TokenKind::BraceClose | TokenKind::Eof) {
                // Stray semicolons are empty class members — acorn skips them,
                // producing no node (prettier strips them on format).
                if p.eat(TokenKind::Semicolon)? {
                    continue;
                }
                let len = p.stores.runs.class_member_scratch.len_since(mark);
                frame.element(p, len);
                p.open_item();
                // one wire level: the member (the depth limit's count)
                let member = p.nested(1, Self::parse_class_member)?;
                p.stores.runs.class_member_scratch.push(member);
            }
            p.close_items(heads);
            frame.close(p);
            Ok(flush_run(
                &mut p.stores.runs.class_member_scratch,
                &mut p.stores.runs.class_members,
                mark,
            ))
        })?;

        let (_, end) = self.current_pos();
        self.expect(&TokenKind::BraceClose)?;

        Ok(ClassBody {
            body,
            span: Span::new(start as u32, end as u32),
        })
    }

    /// Parse the optional (`?`) / definite (`!`) marker that follows a class
    /// member key, before any type parameters: `m?<T>()`, `prop?: T`, `prop!: T`.
    /// The two are mutually exclusive (same syntactic slot). Shared by the method
    /// and property branches of `parse_class_member` (concrete and ambient alike).
    ///
    /// ⚠️ The two markers differ on line breaks, and deliberately so. `!` carries a
    /// same-line requirement — tsc's `parsePropertyDeclaration` takes it under
    /// `!scanner.hasPrecedingLineBreak()` — so `a⏎!: T` is the bodiless field `a` (ASI)
    /// followed by a `!` that can head no member (TS1068; prettier rejects with it).
    /// tsv declines the marker there, which is the guard its **variable** sibling
    /// already spells (`let x⏎!: T`, `statement/variable.rs`). `?` carries no such rule
    /// in tsc, so `a⏎?: T` stays valid in every parser and is left alone. acorn welds
    /// both; on `!` that discards a line terminator tsc treats as fatal, so tsv follows
    /// tsc over the shape target. Per ecma262 §sec-comments a block comment holding a
    /// line terminator IS one, so `a /*⏎*/ !: T` declines on the same rule.
    pub(in crate::parser) fn parse_property_modifier(&mut self) -> Result<PropertyModifier, Error> {
        Ok(if self.eat(TokenKind::Question)? {
            PropertyModifier::Optional
        } else if !self.had_line_terminator && self.eat(TokenKind::Bang)? {
            PropertyModifier::Definite
        } else {
            PropertyModifier::None
        })
    }

    /// [`Self::eat_modifier_keyword`] over the three accessibility keywords, returning the
    /// one consumed.
    fn eat_accessibility_modifier(&mut self) -> Option<Accessibility> {
        let accessibility = match self.current_kind() {
            TokenKind::Identifier => match self.current_value() {
                "public" => Accessibility::Public,
                "private" => Accessibility::Private,
                "protected" => Accessibility::Protected,
                _ => return None,
            },
            _ => return None,
        };
        self.eat_modifier_keyword(accessibility.as_str())
            .then_some(accessibility)
    }

    /// Consume the contextual keyword `kw` as a class-member modifier iff the
    /// current token is the identifier `kw` and the next token begins a member
    /// name or a generator `*` **on the same line** — otherwise `kw` is itself
    /// the member's name (`readonly = 1`, or `readonly⏎x = 1` where the line
    /// break makes `readonly` a bodiless field via ASI and `x` the next member).
    /// The same-line requirement mirrors acorn's `tsTokenCanFollowModifier`
    /// (`!hasPrecedingLineBreak()`). Returns whether it was consumed. Shared by
    /// the `declare`/accessibility/`override`/`abstract`/`readonly` arms of
    /// `parse_class_member`'s modifier loop.
    #[inline]
    fn eat_modifier_keyword(&mut self, kw: &str) -> bool {
        if matches!(self.current_kind(), TokenKind::Identifier)
            && self.current_is(kw)
            && (self.peek_is_class_member_name() || self.peek_is(&TokenKind::Star))
            && !self.peek_preceded_by_line_terminator()
        {
            self.advance();
            true
        } else {
            false
        }
    }

    /// Parse a single class member. Concrete and ambient (`declare class`) members
    /// share this one parser: decorators, method bodies, and static blocks all parse
    /// structurally in either context, deferring their ambient-context early-errors
    /// (a decorator's TS1206, a body's TS1183) to diagnostics — see
    /// `parse_class_declaration_inner_with_start` and `finish_method_member`.
    fn parse_class_member(&mut self) -> Result<ClassMember, Error> {
        // A member boundary ends a `<` region as a statement's does.
        self.reset_lt_region_for_statement();
        let (start, _) = self.current_pos();

        // Parse any decorators on this member. Ambient (`declare class`) members parse
        // decorators too — acorn accepts them and prettier formats the body form; the
        // TS1206 ("Decorators are not valid here") ambient early-error is deferred to
        // the diagnostics layer.
        let decorators = self.parse_decorators(DecoratorListKind::Class)?;

        // The modifier run, in ANY order and with repeats, as tsc's `parseModifiers` reads
        // it: one loop over every class-member modifier, each a flag on the member. tsc
        // leaves both the ordering rule (TS1029 `'static' modifier must precede 'readonly'
        // modifier`) and the repeat rule (TS1028 `Accessibility modifier already seen`,
        // TS1030 `'readonly' modifier already seen`) to its grammar checker, so tsv defers
        // both (`docs/conformance_tsc.md` §The reject-vs-defer line): a repeat folds into
        // its flag and the printer prints each modifier once, in the canonical order, as
        // prettier does. acorn-typescript rejects every repeat and several orders.
        //
        // Each keyword is a modifier only when what follows can still start the member —
        // its own follow test below, or the keyword IS the member's name (`readonly = 1;`,
        // `readonly readonly;`), as tsc's `nextTokenCanFollowModifier` decides.
        let mut is_declare = false;
        let mut accessibility = None;
        let mut is_static = false;
        let mut is_override = false;
        let mut is_abstract = false;
        let mut readonly = false;
        let mut accessor = false;
        let mut is_async = false;
        loop {
            let at = self.current_pos().0;
            if self.eat_modifier_keyword("declare") {
                is_declare = true;
            } else if let Some(this) = self.eat_accessibility_modifier() {
                // Two DIFFERENT accessibility modifiers reject: the wire holds one
                // `accessibility` and the printer could reprint only one of them (the
                // representability floor), though tsc's parser accepts them (TS1028 is its
                // checker's). acorn and prettier reject them too, with this message.
                if accessibility.is_some_and(|seen| seen != this) {
                    return Err(self.error_msg_at("Accessibility modifier already seen", at));
                }
                accessibility = Some(this);
            } else if !is_static
                && matches!(self.current_kind(), TokenKind::Identifier)
                && self.current_is("static")
                && (self.peek_is_class_member_name()
                    || self.peek_is(&TokenKind::BraceOpen)
                    || self.peek_is(&TokenKind::Star))
            {
                // `static` is consumed once: a second `static` is not a modifier in tsc's
                // parser (`tryParseModifier`'s `hasSeenStaticModifier`) but the member's
                // NAME, so `static static x` rejects at `x`, as tsc's parser does (TS1434).
                // It is deliberately NOT line-break-guarded (unlike the contextual TS
                // modifiers and `async`): ECMAScript's `ClassElement: static
                // FieldDefinition` has no `[no LineTerminator here]`, so `static⏎x = 1` is
                // the static field `x` — matching the spec, tsc, and prettier's parser
                // (acorn's parser quirkily ASI-splits it into two fields; here tsv follows
                // the spec/tsc over that acorn shape quirk). A `{` after it opens a static
                // block, which ends the run.
                self.advance();
                is_static = true;
                if matches!(self.current_kind(), TokenKind::BraceOpen) {
                    break;
                }
            } else if self.eat_modifier_keyword("override") {
                is_override = true;
            } else if self.eat_modifier_keyword("abstract") {
                is_abstract = true;
            } else if self.eat_modifier_keyword("readonly") {
                readonly = true;
            } else if matches!(self.current_kind(), TokenKind::Identifier)
                && self.current_is("accessor")
                && self.peek_is_class_member_name()
                && !self.peek_preceded_by_line_terminator()
            {
                // `accessor` (the decorators proposal) may not prefix a generator, so it
                // omits the `*` follow. A line break makes `accessor` a bodiless field via
                // ASI (acorn parses it as a class-accessor modifier, subject to the same
                // `!hasPrecedingLineBreak()` rule).
                self.advance();
                accessor = true;
            } else if matches!(self.current_kind(), TokenKind::Keyword(KeywordKind::Async))
                && (self.peek_is_class_member_name() || self.peek_is(&TokenKind::Star))
                && !self.peek_preceded_by_line_terminator()
            {
                // ECMAScript `async [no LineTerminator here] MethodDefinition` — a line
                // break makes `async` a bodiless field via ASI (`async⏎x = 1` → two
                // members). `async` is a reserved Keyword token, not an Identifier.
                self.advance();
                is_async = true;
            } else {
                break;
            }
        }

        // Check for static initialization block: `static { ... }` (ES2022).
        // Parsed in ambient (`declare class`) context too, as a `StaticBlock` — the
        // same defer-the-early-error posture as a `declare class` method body below
        // (tsc rejects an ambient implementation with TS1183; tsv defers it to
        // diagnostics rather than failing to parse/format).
        if is_static && matches!(self.current_kind(), TokenKind::BraceOpen) {
            // A static block takes no modifier (ecma262 `ClassStaticBlock` is bare
            // `static { … }`). tsc reports `public static {}` / `declare static {}`
            // from its checker (TS1184), but the drop-in wire has no field for the
            // modifier, so it cannot be reprinted (the representability floor) and tsv
            // rejects it, wherever in the run the modifier stands; acorn rejects it too.
            // A decorator list is a different call: acorn keeps it on the block and tsc
            // reports TS1206 from its checker, so tsv keeps it too, deferring the error.
            if accessibility.is_some()
                || is_declare
                || is_override
                || is_abstract
                || readonly
                || accessor
                || is_async
            {
                return Err(self.error_msg("Static class blocks cannot have any modifier"));
            }
            // Parse the block body. A class static initialization block is a
            // `[+Await]` context (`await` is allowed inside it) but `[~Yield]`
            // (`yield` is not the enclosing generator's yield here) and `[~Return]`.
            // (the member is a level of the depth count and no indent)
            let block = self.indented(-1, |p| {
                p.with_fn_context(true, false, |p| {
                    p.with_context_flag(
                        |p| &mut p.in_class_static_block,
                        true,
                        Self::parse_block_statement,
                    )
                })
            })?;
            let end = block.span.end;

            return Ok(ClassMember::StaticBlock(StaticBlock {
                decorators: if decorators.is_empty() {
                    None
                } else {
                    Some(decorators)
                },
                body: block.body,
                span: Span::new(start as u32, end),
            }));
        }

        // Handle '*' for generator methods
        let is_generator = self.eat(TokenKind::Star)?;

        // Handle 'get' and 'set' contextual keywords for getters/setters
        let accessor_kind = if matches!(self.current_kind(), TokenKind::Identifier) {
            let kind = match self.current_value() {
                "get" => Some(MethodKind::Get),
                "set" => Some(MethodKind::Set),
                _ => None,
            };
            // Peek ahead to see if next token is a class member name (identifier, bracket, or #)
            // vs `(` or `=` (property named 'get'/'set')
            if kind.is_some() && self.peek_is_class_member_name() {
                self.advance();
                kind
            } else {
                None
            }
        } else {
            None
        };

        // Check for index signature: [key: Type]: ValueType
        // Index signatures look like `[ident: Type]` followed by `: ValueType`. After a
        // `*` or a `get` / `set` the bracket is a computed method key, as tsc reads it, so
        // `*[k: string]: T` fails inside the key (acorn and prettier reject it too) rather
        // than parse as an index signature that drops the word.
        if !is_generator && accessor_kind.is_none() && self.is_index_signature_start() {
            // `readonly` and `static` are the ONLY modifiers an index signature
            // accepts. An accessibility modifier (public/private/protected — tsc
            // TS1071) or a `declare`/`abstract`/`override` modifier (tsc TS1031 /
            // TS1244-position / TS4113-position family) on an index signature is a
            // known gap against the reject-vs-defer line (tsc's checker raises it) —
            // acorn and prettier both reject it at parse, regardless of class context
            // (`abstract` is rejected even in an abstract class, `override` even with a
            // base class), and tsv rejects inline too. (These are distinct from the
            // *member*-position `abstract` / `override` early-errors, which ARE
            // context-dependent and stay deferred.)
            if accessibility.is_some() {
                return Err(
                    self.error_msg("Index signatures cannot have an accessibility modifier")
                );
            }
            if is_declare {
                return Err(self.error_msg("Index signatures cannot have the 'declare' modifier"));
            }
            if is_abstract {
                return Err(self.error_msg("Index signatures cannot have the 'abstract' modifier"));
            }
            if is_override {
                return Err(
                    self.error_msg("'override' modifier cannot appear on an index signature")
                );
            }
            // `async` (acorn and prettier reject) and `accessor` (acorn keeps it as
            // `accessor: true`, a key tsv's wire has no slot for; tsc's checker and prettier
            // refuse it, so tsv rejects rather than widen the wire) — either would otherwise
            // be dropped, the signature having no field for it.
            if is_async {
                return Err(self.error_msg("'async' modifier cannot appear on an index signature"));
            }
            if accessor {
                return Err(
                    self.error_msg("'accessor' modifier cannot appear on an index signature")
                );
            }
            return self.parse_class_index_signature(start, decorators, is_static, readonly);
        }

        // Parse member name (key)
        let (computed, key, name_is_constructor) =
            if matches!(self.current_kind(), TokenKind::BracketOpen) {
                // Computed key: [expr] — never the constructor (`['constructor']` is a
                // normal computed method, unlike the bare/string `constructor`).
                self.advance();
                (true, self.parse_computed_member_key()?.id(), false)
            } else if matches!(self.current_kind(), TokenKind::Hash) {
                // Private identifier key: #name
                let (private_id, private_span) = self.parse_private_identifier()?;
                // A class element named `#constructor` is illegal in every context
                // (ecma262 Static Semantics: Early Errors for ClassElementName) —
                // acorn rejects at parse, so tsv matches for drop-in parity. This
                // shared private-key branch covers every member kind (method /
                // field / get / set / static / accessor).
                if self.private_name_is(&private_id, private_span, "constructor") {
                    return Err(
                        self.error_msg("Classes can't have an element named '#constructor'")
                    );
                }
                (
                    false,
                    self.push_expr(Expression {
                        span: private_span,
                        kind: ExpressionKind::PrivateIdentifier(private_id),
                    }),
                    false,
                )
            } else if self.current_is_identifier_or_keyword() {
                // Identifier or keyword as key - keywords are valid as class member names.
                // The constructor is matched by decoded StringValue, so an escaped
                // `constructor` is the constructor too (ecma262 ClassElementName) — acorn parity.
                let name_is_constructor = self
                    .current_decoded()
                    .unwrap_or_else(|| self.current_property_name())
                    == "constructor";
                let key = self.parse_identifier_name_node()?;
                (
                    false,
                    self.push_expr(Expression::from_identifier(key)),
                    name_is_constructor,
                )
            } else if matches!(self.current_kind(), TokenKind::String) {
                // String literal key: `'a-b'() {}`, `'a' = 1;`. A string-keyed
                // `'constructor'` IS the constructor (kind detection reads the name),
                // unlike a computed `['constructor']`. The check goes through the
                // decoded value, so `'constructor'` is recognized too — which is why
                // this one site reads `extract_string_cooked` directly instead of
                // `Parser::parse_string_literal` like the other string-key positions:
                // it needs the cooked value in hand, and the reader's `Literal` would
                // only have to be destructured back apart to get it.
                let (key_start, key_end) = self.current_pos();
                let span = Span::new(key_start as u32, key_end as u32);
                let cooked = self.extract_string_cooked()?;
                self.advance();
                let name_is_constructor = self.resolve_cooked(&cooked, span) == "constructor";
                (
                    false,
                    self.push_expr(Expression::from_literal(Literal {
                        value: LiteralValue::String(cooked),
                        span,
                    })),
                    name_is_constructor,
                )
            } else if matches!(self.current_kind(), TokenKind::Number) {
                // Numeric key: `0() {}`, `0xb_b = 1;`, `1n;` — shares the full
                // numeric decode (radix, separators, bigint)
                let literal = self.parse_number_or_bigint_literal()?;
                self.advance();
                (
                    false,
                    self.push_expr(Expression::from_literal(literal)),
                    false,
                )
            } else {
                return Err(self.error_expected("class member name"));
            };

        // Optional (`?`) / definite (`!`) marker, between the key and any type
        // parameters — methods read `?` as `optional`, properties keep the full modifier.
        let modifier = self.parse_property_modifier()?;

        // Parse type parameters (TypeScript generics): method<T>()
        let type_parameters = self.parse_optional_type_parameters()?;

        let header = ClassMemberHeader {
            start,
            decorators,
            accessibility,
            is_static,
            is_declare,
            is_override,
            is_abstract,
            readonly,
            accessor,
            is_generator,
            is_async,
            accessor_kind,
            computed,
            key,
            name_is_constructor,
            modifier,
            type_parameters,
        };

        // Detect if this is a method (has `(`) or property (has `=` or `;` or end of class)
        if matches!(self.current_kind(), TokenKind::ParenOpen) {
            self.finish_method_member(header)
        } else if header.accessor_kind.is_some() || header.is_async || header.is_generator {
            // A method-only modifier — `get`/`set` (accessor), `async`, or `*` (generator) —
            // was committed, but no `(params)` list follows. ecma262 gives these only a
            // `MethodDefinition`/`GeneratorMethod`/`AsyncMethod` form (always `( … )`), never a
            // `FieldDefinition`, so `get x = 1` / `async x = 1` / `*x = 1` have no valid parse.
            // acorn + prettier + tsc (TS1005 "'(' expected") all reject; there is no such
            // production — a grammar violation (invalid in every mode/goal), so tsv rejects
            // inline rather than falling into `finish_property_member`, which would silently drop
            // the modifier keyword and emit a bare field (a content-loss bug).
            Err(self.error_expected_found("'('"))
        } else {
            self.finish_property_member(header)
        }
    }

    /// Finish a method member (the `(`-led branch of `parse_class_member`):
    /// parameter list, optional return type, and body — or a bodiless signature
    /// for abstract methods and overload signatures (`;`/ASI-terminated, including
    /// ambient signatures).
    ///
    /// `inline(always)`, into its one caller: a frame of its own sits on the recursion
    /// path of every class nested in a member body, eating the depth limits' margin (the
    /// same holds for `finish_property_member`).
    #[expect(clippy::inline_always)]
    #[inline(always)]
    fn finish_method_member(&mut self, header: ClassMemberHeader) -> Result<ClassMember, Error> {
        let ClassMemberHeader {
            start,
            decorators,
            accessibility,
            is_static,
            is_declare,
            is_override,
            is_abstract,
            readonly,
            accessor,
            is_generator,
            is_async,
            accessor_kind,
            computed,
            key,
            name_is_constructor,
            modifier,
            type_parameters,
            ..
        } = header;

        // `readonly` and `declare` are field-only modifiers: a method / getter /
        // setter / constructor may not carry either (tsc TS1024 / TS1031; acorn and
        // prettier both reject at parse). A known gap against the reject-vs-defer line
        // (tsc's checker raises it): tsv rejects inline. (These sit on a class
        // *method*; the same keywords stay valid on a field — `readonly a = 1`,
        // `declare b: number` — which never reaches this method path. `abstract` /
        // `override` are deliberately NOT rejected here: on a member they are
        // context-dependent early-errors — legal in an abstract class / with a base
        // class — so tsv defers them.)
        if readonly {
            return Err(self.error_msg("Class methods cannot have the 'readonly' modifier"));
        }
        if is_declare {
            return Err(
                self.error_msg("'declare' modifier cannot appear on class elements of this kind")
            );
        }
        // `accessor` makes a FIELD an auto-accessor; on a method tsc's checker reports
        // TS1275 and prettier rejects. acorn-typescript accepts, keeping `accessor: true` on
        // the `MethodDefinition` — a key tsv's wire and AST have no slot for, and which only
        // input tsc and prettier both refuse would reach, so tsv rejects rather than widen
        // them (a cataloged over-rejection; accepting without the slot dropped the keyword).
        if accessor {
            return Err(
                self.error_msg("'accessor' modifier can only appear on a property declaration")
            );
        }

        // A `get`/`set` accessor is neither a GeneratorMethod nor an AsyncMethod:
        // ecma262's MethodDefinition productions are disjoint, so the method-only
        // `async`/`*` modifiers cannot combine with `get`/`set`. `*get x() {}`,
        // `async get x() {}` (and the `set` forms) have no valid parse — acorn,
        // prettier, and tsc ("'async' modifier cannot be used here" / "'(' expected")
        // all reject. No such production — a grammar violation (invalid in every
        // mode/goal) → reject inline rather than emit an accessor carrying a spurious
        // generator/async flag. (`async`/`*` methods *named* `get`/`set` — `async
        // get() {}`, `*set() {}` — keep `accessor_kind = None` and stay valid.)
        if accessor_kind.is_some() && (is_generator || is_async) {
            return Err(self.error_msg("A getter or setter cannot be async or a generator"));
        }

        // A non-static, non-computed `get`/`set` accessor keyed `constructor`
        // (bare identifier or the `'constructor'` string) is rejected — acorn rejects
        // it at parse ("Constructor can't have get/set modifier"). `name_is_constructor`
        // is already false for computed/private/numeric keys, and `!is_static` excludes
        // the static forms, so this matches acorn's boundary exactly (static and computed
        // accessors named `constructor` stay valid). tsc's parser accepts it and its
        // checker reports TS1341, so rejecting here is a known gap against the
        // reject-vs-defer line (`docs/conformance_tsc.md` §The reject-vs-defer line).
        if accessor_kind.is_some() && name_is_constructor && !is_static {
            return Err(self.error_msg("Constructor can't have get/set modifier"));
        }

        // Method definition - use accessor_kind if set, otherwise check for
        // constructor. A `static` method named `constructor` is NOT the class
        // constructor (that name is only reserved on instance methods), so it
        // stays `MethodKind::Method` — matching acorn.
        let kind = accessor_kind.unwrap_or(if name_is_constructor && !is_static {
            MethodKind::Constructor
        } else {
            MethodKind::Method
        });

        // A constructor is a plain method: it may not carry type parameters (tsc
        // TS1092) and — per ecma262's `SpecialMethod` rule (§15.7.1) — may not be a
        // generator or async method (the `get`/`set` accessor forms are rejected just
        // above). acorn rejects all three at parse; prettier/tsc reject them too
        // (`constructor<T>()` is TS1092, `async constructor` is "'async' modifier
        // cannot be used here", `*constructor` is TS1089-family). A known gap against
        // the reject-vs-defer line (tsc's checker raises them): tsv rejects inline. A
        // *static* method named `constructor` is an ordinary method (`kind == Method`),
        // so its type params / async / `*` stay valid.
        if matches!(kind, MethodKind::Constructor) {
            if type_parameters.is_some() {
                return Err(
                    self.error_msg("Type parameters cannot appear on a constructor declaration")
                );
            }
            if is_generator {
                return Err(self.error_msg("Constructor cannot be a generator"));
            }
            if is_async {
                return Err(self.error_msg("Constructor cannot be an async method"));
            }
        }

        // Capture paren position before parsing params (for comment detection)
        let (params_start, _) = self.current_pos();

        // Parse parameter list and block body (like a function), in the method's
        // own `[Await]`/`[Yield]` context (async/generator method → `[+Await]`/`[+Yield]`).
        let params = self.with_fn_context(is_async, is_generator, Self::parse_parameter_list)?;

        // A `get`/`set` accessor must obey the accessor arity grammar (getter: no
        // params; setter: exactly one non-rest param). acorn rejects a violation
        // at parse, so tsv does too (drop-in parity) — see
        // `check_accessor_param_arity`.
        // A class-member accessor counts a `this` param toward arity (acorn's
        // class path has no `this` exclusion), so `allow_this_param = false`.
        if let Some(k) = accessor_kind {
            self.check_accessor_param_arity(matches!(k, MethodKind::Get), params, false)?;
        }

        // Check for return type annotation: (): type or type predicate
        let return_type = self.parse_optional_return_type()?;

        // Abstract methods and overload signatures have no body - just a semicolon
        // Method overloads: `parse(x: string): object;` followed by implementation
        // Note: ASI can insert semicolon on line terminator, but NOT if next token is `{`
        // (a method with body on next line: `fn()\n{` is valid)
        // Ambient (`declare class`) members are NOT forced bodiless: a `{` body parses
        // like a concrete method. tsc rejects an ambient implementation with the
        // grammar-level TS1183 ("An implementation cannot be declared in ambient
        // contexts"), but tsv *defers* that early-error to the future diagnostics layer
        // — the same posture it takes on ambient field initializers (TS1039) — so the
        // formatter stays complete on inputs prettier also formats. Only a `;`/ASI
        // member stays a bodiless signature, exactly as in a concrete class.
        let is_overload_or_abstract = is_abstract
            || self.check(&TokenKind::Semicolon)
            || (self.can_insert_semicolon() && !self.check(&TokenKind::BraceOpen));
        // A decorator on a constructor IMPLEMENTATION: acorn rejects at parse
        // ("Decorators can't be used with a constructor"), reporting at the first
        // decorator, so tsv does too — the class itself is the decorated element. A
        // bodiless constructor signature (an overload, an ambient or `abstract` one)
        // keeps its decorators in acorn's tree, so it parses here as well, its TS1206
        // deferred like any signature's.
        if matches!(kind, MethodKind::Constructor)
            && !is_overload_or_abstract
            && !decorators.is_empty()
        {
            return Err(self.error_msg_at("Decorators can't be used with a constructor", start));
        }
        let (body_block, end) = if is_overload_or_abstract {
            // Without a return type the signature ends at the params' `)` —
            // the next token's start would overshoot past trailing comments
            // or onto the next line under ASI
            let body_end = return_type
                .as_ref()
                .map_or_else(|| self.prev_token_end() as u32, |rt| rt.span.end);
            let end = if self.eat(TokenKind::Semicolon)? {
                self.prev_token_end() as u32
            } else {
                body_end
            };
            // Create empty body for abstract methods and overload signatures
            (
                BlockStatement {
                    body: Run::EMPTY,
                    span: Span::new(body_end, body_end),
                },
                end,
            )
        } else {
            // one wire level beyond the body's own: the method's `FunctionExpression`
            // (that and the member's print no indent)
            let body_block = self.indented(-2, |p| {
                p.nested(1, |p| {
                    p.with_fn_context(is_async, is_generator, Self::parse_function_body)
                })
            })?;
            let end = body_block.span.end;
            (body_block, end)
        };

        // Create FunctionExpression for the method value
        // span starts at params_start (the `(`) to match acorn's FunctionExpression positioning
        let value = FunctionExpression {
            id: None,
            type_parameters,
            params,
            return_type,
            body: body_block,
            generator: is_generator,
            r#async: is_async,
            params_start: params_start as u32,
            span: Span::new(params_start as u32, end),
        };

        Ok(ClassMember::MethodDefinition(MethodDefinition {
            decorators: if decorators.is_empty() {
                None
            } else {
                Some(decorators)
            },
            key,
            value,
            kind,
            accessibility,
            is_static,
            r#override: is_override,
            r#abstract: is_abstract,
            computed,
            optional: matches!(modifier, PropertyModifier::Optional),
            span: Span::new(start as u32, end),
        }))
    }

    /// Finish a property member (the non-`(` branch of `parse_class_member`):
    /// optional type annotation, optional initializer, and trailing semicolon.
    ///
    /// `inline(always)`, into its one caller: a frame of its own sits on the recursion
    /// path of every class nested in a member body, eating the depth limits' margin (the
    /// same holds for `finish_method_member`).
    #[expect(clippy::inline_always)]
    #[inline(always)]
    fn finish_property_member(&mut self, header: ClassMemberHeader) -> Result<ClassMember, Error> {
        let ClassMemberHeader {
            start,
            decorators,
            accessibility,
            is_static,
            is_declare,
            is_override,
            is_abstract,
            readonly,
            accessor,
            computed,
            key,
            name_is_constructor,
            modifier,
            ..
        } = header;

        // A class FIELD (or auto-accessor) named `constructor` is illegal — ecma262
        // reserves the name for the constructor METHOD only (an instance
        // `constructor(){}` is the constructor, a static one an ordinary method;
        // both are `(`-led and reach `finish_method_member`, never here). acorn
        // rejects the field form at parse ("Classes can't have a field named
        // 'constructor'"), so tsv matches. `name_is_constructor` is already false
        // for computed / private / numeric keys, so this only fires on a bare or
        // string `constructor` key.
        if name_is_constructor {
            return Err(self.error_msg("Classes can't have a field named 'constructor'"));
        }

        // Property definition: `name: type = value;` or `name: type;` or `name = value;` or `name;`
        // The optional/definite marker was already parsed above (shared with methods).

        // Check for type annotation: `name: type`
        let type_annotation = self.parse_optional_type_annotation()?;

        // Check for value: `= value`. A class field `Initializer` is `[~Await]`
        // (it does not inherit a `[+Await]` enclosing — `await` is not an
        // await-expression there, only an identifier under Script goal), unlike
        // a computed key, which inherits.
        let value: Option<ExprId> = if self.eat(TokenKind::Equals)? {
            Some(
                self.with_fn_context(false, false, Self::parse_assignment_expression)?
                    .id(),
            )
        } else {
            None
        };

        let end = value.as_ref().map_or_else(
            || {
                type_annotation
                    .as_ref()
                    // No type annotation/value: the last consumed token is the key
                    // (its closing `]` for a computed key) or the `?`/`!` modifier.
                    // `key.span().end` would stop inside a computed key's brackets,
                    // so read the previous token's end instead.
                    .map_or_else(|| self.prev_token_end() as u32, |ta| ta.span.end)
            },
            // prev_token_end covers a parenthesized value's closing `)`,
            // which the paren-stripped value span excludes
            |_| self.prev_token_end() as u32,
        );

        // Consume the field terminator. A class field must end with `;`, a line
        // terminator (ASI), or the class body's `}`/EOF — acorn's `semicolon()`.
        // `class C { a b }` / `class C { a foo(){} }` reject (same-line, no `;`);
        // a method with a body self-terminates and never reaches this branch. A
        // consumed `;` extends the span.
        let mut end = end;
        if self.eat(TokenKind::Semicolon)? {
            end = self.prev_token_end() as u32;
        } else if !self.can_insert_semicolon() {
            return Err(self.error_expected("';'"));
        }

        Ok(ClassMember::PropertyDefinition(PropertyDefinition {
            decorators: if decorators.is_empty() {
                None
            } else {
                Some(decorators)
            },
            key,
            type_annotation,
            value,
            accessibility,
            is_static,
            declare: is_declare,
            r#abstract: is_abstract,
            r#override: is_override,
            readonly,
            computed,
            accessor,
            modifier,
            span: Span::new(start as u32, end),
        }))
    }

    /// Parse an index signature: `[key: KeyType]: ValueType` or `readonly [key: KeyType]: ValueType`
    pub(in crate::parser) fn parse_class_index_signature(
        &mut self,
        start: usize,
        decorators: Run<Decorator>,
        is_static: bool,
        readonly: bool,
    ) -> Result<ClassMember, Error> {
        // Consume `[`
        self.expect(&TokenKind::BracketOpen)?;

        // Parse parameter: `key: KeyType`
        let (id_start, id_end) = self.current_pos();
        if !matches!(self.current_kind(), TokenKind::Identifier) {
            return Err(self.error_expected("index signature parameter name"));
        }
        let param_name = self.current_ident_name();
        self.advance();

        // Parse type annotation on parameter: `: KeyType`
        // one wire level: the parameter's `Identifier`, above the annotation's own (the
        // depth limit's count, `Parser::nested`)
        let param_type = if self.check(&TokenKind::Colon) {
            Some(self.nested(1, Self::parse_type_annotation)?)
        } else {
            return Err(self.error_expected("type annotation for index signature parameter"));
        };

        let param_end = param_type.as_ref().map_or(id_end, |t| t.span.end as usize);
        let extra = param_type.map(|ta| self.typed_extra(ta));
        let parameter = Identifier {
            escaped_name: param_name.escaped,
            name_len: param_name.identifier_len(),
            name_plain_ascii: param_name.plain_ascii,
            optional: false,
            extra,
            span: Span::new(id_start as u32, param_end as u32),
        };

        // Consume `]`
        self.expect(&TokenKind::BracketClose)?;
        let bracket_end = self.prev_token_end() as u32;

        // The value type annotation is optional — a typeless index signature
        // (`[key: string]`) is valid grammar (see `parse_index_signature_body`);
        // the missing type is a deferred tsc checker error (TS1021), not a parse error.
        let value_type = if self.check(&TokenKind::Colon) {
            Some(self.parse_type_annotation()?)
        } else {
            None
        };

        // Consume semicolon, including it in the span. Like a class field (and a
        // type-member signature), an index signature must be terminated before the
        // next member: an explicit `;`, or ASI at `}` / EOF / a line break. A member
        // glued on the same line with no separator (`[a: string]: number v: number`)
        // is rejected (acorn "Unexpected token" / tsc TS1005) — the class-body analog
        // of the type-member ASI rule.
        let mut end = value_type.as_ref().map_or(bracket_end, |t| t.span.end);
        if self.eat(TokenKind::Semicolon)? {
            end = self.prev_token_end() as u32;
        } else if !self.can_insert_semicolon() {
            return Err(self.error_expected("';'"));
        }

        let mark = self.stores.runs.index_param_scratch.mark();
        self.stores.runs.index_param_scratch.push(parameter);
        let parameters = flush_run(
            &mut self.stores.runs.index_param_scratch,
            &mut self.stores.runs.index_params,
            mark,
        );
        Ok(ClassMember::IndexSignature(TSIndexSignature {
            parameters,
            type_annotation: value_type,
            // A decorated index signature is kept: acorn keeps the list on the
            // `TSIndexSignature` and tsc reports TS1206 from its checker, which tsv defers.
            decorators: if decorators.is_empty() {
                None
            } else {
                Some(decorators)
            },
            is_static,
            readonly,
            span: Span::new(start as u32, end),
        }))
    }
}
