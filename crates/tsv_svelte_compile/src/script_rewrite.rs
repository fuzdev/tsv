//! The per-statement rune rewrites for the server transform.
//!
//! Oracle phase 3, **server**: `$props()` → `$$props`, `$state`/`$derived`
//! unwrap, the class-field `$state` unwrap, and the dropped `$effect`/`$inspect`
//! statements. Every shape here mints server-module syntax, so a client
//! transform would need its own; the rest of the script pipeline lives beside
//! it — four target-independent analyses and three server-specific siblings:
//!
//! - [`crate::script_ts_gate`] — the document TypeScript flag, gate, self-check
//! - [`crate::script_decls`] — the shared "what does this script declare" seam
//! - [`crate::script_bindings`] — the binding table + module-script analysis
//! - [`crate::script_collision`] — the rune/store collision pre-pass
//! - [`crate::script_comments`] — which host comments carry (server printer policy)
//! - [`crate::destructure`] — the destructured `$state`/`$derived` expansions this
//!   dispatches to (server phase 3)
//! - [`crate::script_props`] — the `$props()` pattern rewrite this dispatches to
//!   (server phase 3, like this module)
//!
//! See [`crate::transform_server`] for the orchestration that calls these in
//! sequence.

use tsv_lang::Span;
use tsv_ts::ast::{
    AstView, ClassBody, ClassDeclId, ClassDeclaration, ClassMember, ExprId, Expression,
    ExpressionKind, PropertyDefinition, Statement, StatementKind, StmtId, VariableDeclaration,
    VariableDeclarator,
};

use crate::analyze::{NameSet, RuneInit, classify_rune_init, is_effect_call, is_inspect_call};
use crate::build::{Builder, Item, rebuild_run};
use crate::destructure::{GeneratedNames, expand_destructured_derived, expand_destructured_state};
use crate::rune_guard::{
    WalkCtx, refuse_dollar_binding_name, refuse_dollar_binding_pattern, walk_class_member_guarded,
    walk_expression_guarded, walk_statement_guarded,
};
use crate::script_decls::{identifier_binding_name, plain_identifier_name};
use crate::script_props::{BindableEntry, rewrite_props_pattern};
use crate::template_value::is_bare_derived_read;
use crate::transform_server::unsupported;
use crate::{CompileError, Refusal};

/// The guard context every script-body walk on this path uses.
///
/// Exempt valid `$name` store reads from the guard's `$`-prefixed refusal and
/// `$derived` reads from the derived-read refusal: the store rewrite
/// ([`crate::store_rewrite`]) turns both into `$.store_get(…)` / `d()` after the
/// rewrite loop. Both shadow refusals are deferred — the store's needs the full
/// nested-scope set, so `store_shadowed` is `None`; the derived's is a
/// whole-compile check in `compile_server`.
fn script_walk_ctx<'a>(
    source: &'a str,
    updated: &'a mut NameSet,
    nested_declared: &'a mut NameSet,
    derived_names: &'a NameSet,
    store_names: &'a NameSet,
) -> WalkCtx<'a> {
    WalkCtx::new(source, updated, nested_declared, derived_names)
        .allow_store_reads(store_names, None)
        .allow_derived_reads()
}

/// The oracle's `unthunk` peephole, at the only arity a thunk can have.
///
/// `b.thunk(value)` builds `arrow([], value)` and immediately runs it through
/// `unthunk`, which returns the call's **callee** when the arrow is non-async,
/// its body is a `CallExpression` with an `Identifier` callee, and its
/// parameters match the call's arguments one-for-one by name
/// (`utils/builders.js`). A thunk's parameter list is always empty, so the
/// name-matching clause reduces to "the call takes no arguments":
///
/// - `$derived(get_library())` → `$.derived(get_library)`
/// - `$derived(f(a))` → `$.derived(() => f(a))` (an argument survives)
/// - `$derived(o.m())` → `$.derived(() => o.m())` (the callee is not an identifier)
///
/// An optional call (`f?.()`) is a `ChainExpression` in the oracle's AST, never a
/// bare `CallExpression`, so it never collapses either.
pub(crate) fn unthunk_callee(view: AstView<'_>, expr: &Expression) -> Option<ExprId> {
    let ExpressionKind::CallExpression(call) = &expr.kind else {
        return None;
    };
    if !call.arguments.is_empty() || call.optional {
        return None;
    }
    matches!(view.expr(call.callee).kind, ExpressionKind::Identifier(_)).then_some(call.callee)
}

/// Refuse a `$derived(…)` whose WHOLE argument is a bare `$derived` read
/// (`$derived(d)` where `d` is another derived). The oracle unthunk-collapses it
/// to `$.derived(d)` (the derived function passed straight through, not read), a
/// form the script rewrite can't reproduce — the store rewrite would turn the
/// argument into `d()`, giving `$.derived(() => d())`. A safe over-refusal (the
/// read refused before this slice too). NOT applied to `$derived.by(d)`, whose
/// oracle output IS `$.derived(d())` — reproduced by the rewrite (`.by` runs no
/// `unthunk`), so it compiles.
fn refuse_bare_derived_arg(
    expr: &Expression,
    source: &str,
    derived_names: &NameSet,
) -> Result<(), CompileError> {
    if let ExpressionKind::Identifier(id) = &expr.kind
        && is_bare_derived_read(source, derived_names, expr)
        && let Some(name) = plain_identifier_name(id, source)
    {
        return Err(unsupported(Refusal::DerivedBindingRead { name }));
    }
    Ok(())
}

/// Rewrite one instance-script statement for the server module:
///
/// - a top-level `$props()` declarator init becomes `$$props` (and the
///   component gains the `$$props` param); a `$bindable(fallback?)` default in
///   the destructure pattern is rewritten to its fallback (`void 0` when
///   argument-less) and the prop is collected into `bindable` so the transform
///   appends the trailing `$.bind_props($$props, { … })`;
/// - `$state(v)` / `$state.raw(v)` inits drop the wrapper (`void 0` when
///   argument-less);
/// - `$derived(e)` → `$.derived(() => e)`; `$derived.by(f)` → `$.derived(f)`;
/// - statement-position `$effect(…)` / `$effect.pre(…)` are dropped
///   (returning `None`) and force the component wrapper;
/// - everything else passes through borrowed after the guard walk (which also
///   collects mutations and shadow names for the evaluator).
///
/// Passthrough is the statement's own id: an unchanged statement is never copied
/// out and pushed again. A rebuild is a *shallow* re-slot — the new declaration's
/// declarators keep their children's host ids, and the original statement never
/// enters the printed tree (no duplicate spans in what the printer walks).
#[expect(clippy::too_many_arguments)]
pub(crate) fn rewrite_script_statement(
    b: &mut Builder<'_>,
    stmt: StmtId,
    source: &str,
    derived_names: &NameSet,
    store_names: &NameSet,
    updated: &mut NameSet,
    nested_declared: &mut NameSet,
    uses_props: &mut bool,
    has_effects: &mut bool,
    has_comments: bool,
    uses_slots: bool,
    dropped_regions: &mut Vec<Span>,
    bindable: &mut Vec<BindableEntry>,
    props_id: &mut Option<String>,
    names: &mut GeneratedNames<'_>,
) -> Result<Option<StmtId>, CompileError> {
    let row = *b.view().stmt(stmt);
    // A top-level `$:` label is a legacy reactive statement — invalid in
    // runes mode (the oracle rejects it with legacy_reactive_statement_invalid),
    // so cloning it through would emit a dead label with no reactivity, a
    // silent mis-compile. Only the top level refuses: the oracle accepts a
    // `$` label inside a function (an ordinary JS label) and clones it
    // through; the fallback below passes it through too. An escaped label name can't be
    // classified from its raw span, so it refuses conservatively.
    if let StatementKind::LabeledStatement(labeled) = row.kind {
        let label = &b.view().labeled_stmt(labeled).label;
        let is_dollar = label.escaped_name.is_some() || {
            let start = label.span.start as usize;
            &source[start..start + label.name_len as usize] == "$"
        };
        if is_dollar {
            return Err(unsupported(Refusal::LegacyReactiveStatement));
        }
    }

    // Statement-position effects are dropped (and force the wrapper); their
    // callback is still guard-walked so stray runes inside refuse. A comment inside
    // is NOT a dropped region: the oracle keeps it (its printer writes it in the gap
    // the statement leaves), and so does the positional carry.
    let view = b.view();
    if let StatementKind::ExpressionStatement(expr_stmt) = row.kind
        && let Some(callback) = is_effect_call(view, view.expr(expr_stmt.expression), source)
    {
        *has_effects = true;
        let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);
        walk_expression_guarded(view, view.expr(callback), &mut ctx)?;
        return Ok(None);
    }

    // Statement-position `$inspect(…)` (bare or `.with(cb)`) is dropped on the
    // server, like `$effect` — but it does NOT force the wrapper on its own.
    // The `.with` / prop-rooted-argument cases that DO wrap are already covered
    // by `needs_context` (which walks the raw instance body — `$inspect`
    // statements included — before this drop). The arguments and `.with`
    // callback are still guard-walked so a stray rune (`$inspect($state(x))`,
    // which the oracle rejects) or a derived read refuses; the `$inspect` callee
    // itself is exempt at this recognized position. A comment inside is kept, as
    // for `$effect`.
    if let StatementKind::ExpressionStatement(expr_stmt) = row.kind
        && let Some(guarded) = is_inspect_call(view, view.expr(expr_stmt.expression), source)
    {
        let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);
        for expr in guarded {
            walk_expression_guarded(view, view.expr(expr), &mut ctx)?;
        }
        return Ok(None);
    }

    // A top-level class declaration may carry `$state`/`$state.raw` fields, which
    // the server unwraps exactly like a top-level `$state` declarator. Every other
    // member — a `$derived` field, a static/computed rune field, a method body, a
    // nested class — takes the normal refusing guard walk, so the guard-exempt set
    // equals the unwrap set: reach-matched by construction (see
    // `rewrite_class_state_fields`).
    if let StatementKind::ClassDeclaration(class) = row.kind {
        return rewrite_class_state_fields(
            b,
            stmt,
            class,
            source,
            derived_names,
            store_names,
            updated,
            nested_declared,
            dropped_regions,
        )
        .map(Some);
    }

    let StatementKind::VariableDeclaration(decl) = row.kind else {
        let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);
        walk_statement_guarded(view, &row, &mut ctx, 0)?;
        return Ok(Some(stmt));
    };

    let has_rune_init = view.declarators(decl.declarations).iter().any(|d| {
        d.init
            .is_some_and(|i| classify_rune_init(view, view.expr(i), source).is_some())
    });
    if !has_rune_init {
        let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);
        walk_statement_guarded(view, &row, &mut ctx, 0)?;
        return Ok(Some(stmt));
    }

    // The declarators, copied out: the rewrites below push as they walk them.
    let source_declarators = view.declarators(decl.declarations).to_vec();
    let mut declarations: Vec<VariableDeclarator> = Vec::with_capacity(source_declarators.len());
    for declarator in source_declarators {
        let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);
        // The `$`-prefixed BINDING rule, at the one point every declarator on
        // this path passes — before the rune dispatch below, mirroring the
        // oracle's own `VariableDeclarator` visitor, which runs
        // `validate_identifier_name` over every `extract_paths` leaf ahead of
        // its rune branch (`2-analyze/visitors/VariableDeclarator.js`).
        // It cannot ride the guard walk: none of the three arms below reaches
        // the binding leaves with the rule applied — a rune declarator's id is
        // not walked at all, and the two that are walked go through
        // `walk_expression_guarded`, which sees a pattern as an expression and
        // takes the store-read exemption this `WalkCtx` enables.
        let view = b.view();
        refuse_dollar_binding_pattern(view, view.expr(declarator.id), source)?;
        let rune = declarator
            .init
            .and_then(|init| classify_rune_init(view, view.expr(init), source));

        // `$props.id()` — skip the declarator entirely: the transform hoists
        // `const <name> = $.props_id($$renderer)` to the top of the component body
        // (the oracle's `component_block.body.unshift`, for hydration). At most one
        // per component (`props_duplicate`), and a plain-identifier target only
        // (`props_id_invalid_placement` rejects a destructure). The whole declarator
        // is a dropped region, so a comment inside refuses.
        if matches!(rune, Some(RuneInit::PropsId)) {
            if props_id.is_some() {
                return Err(unsupported(Refusal::DuplicatePropsId));
            }
            let name = identifier_binding_name(view.expr(declarator.id), source)
                .ok_or_else(|| unsupported(Refusal::PropsIdBindingPattern))?;
            *props_id = Some(name);
            dropped_regions.push(declarator.span);
            continue;
        }

        // A DESTRUCTURED `$derived` / `$derived.by` — the 1→N lowering
        // (`destructure::expand_destructured_derived`), unlike an identifier
        // target's single rewrite.
        if matches!(rune, Some(RuneInit::Derived(_) | RuneInit::DerivedBy(_)))
            && identifier_binding_name(view.expr(declarator.id), source).is_none()
        {
            // A destructured `$derived` in a MULTI-declarator source (`let x = 1,
            // {a, b} = $derived(o)`) expands 1→N, but the oracle keeps only THAT
            // declarator's leaves joined while splitting the siblings off — a
            // per-source-declarator grouping the flat accumulator + downstream
            // split has lost. Refuse rather than over-split (a safe over-refusal
            // on a shape absent from the gating Svelte corpus; the oracle
            // compiles it).
            if decl.declarations.len() > 1 {
                return Err(unsupported(match rune {
                    Some(RuneInit::DerivedBy(_)) => Refusal::DestructuringDerivedBy,
                    _ => Refusal::DestructuringDerived,
                }));
            }
            // The split scatters the pattern leaves and mints `$$d`/
            // `$$derived_array` intermediates whose leading-comment windows would
            // sweep a carried script comment. Refuse rather than reproduce the
            // oracle's emergent placement — a safe over-refusal.
            if has_comments {
                return Err(unsupported(Refusal::CommentsWithDestructuredDerived));
            }
            // `rune` is `Some(Derived | DerivedBy)` by the `matches!` guard above;
            // extract it to move into the expander.
            #[expect(clippy::unreachable)] // the guard above proved the variant
            let Some(rune) = rune else {
                unreachable!("guarded to a derived rune above")
            };
            expand_destructured_derived(
                b,
                &mut ctx,
                &mut declarations,
                declarator,
                rune,
                source,
                names,
            )?;
            continue;
        }

        // A DESTRUCTURED `$state` / `$state.raw` / `$state.snapshot` — the 1→N
        // lowering (`create_state_declarators`, `expand_destructured_state`),
        // unlike an identifier target's single unwrap. `$state.snapshot` lowers
        // identically to `$state` (the wrapper dropped); the two diverge only in the
        // leaf `initial` the binding table already assigned (snapshot never folds).
        if matches!(rune, Some(RuneInit::State(_) | RuneInit::StateSnapshot(_)))
            && identifier_binding_name(view.expr(declarator.id), source).is_none()
        {
            // A multi-declarator source (`let x = 1, {a, b} = $state(o)`) expands
            // 1→N, but the oracle keeps only THAT declarator's leaves joined while
            // splitting the siblings off — a per-source grouping the flat
            // accumulator has lost. Refuse rather than over-split (a safe
            // over-refusal on a shape absent from the gating Svelte corpus; the
            // oracle compiles it), exactly like the derived arm above.
            if decl.declarations.len() > 1 {
                return Err(unsupported(match rune {
                    Some(RuneInit::StateSnapshot(_)) => Refusal::DestructuringStateSnapshot,
                    _ => Refusal::DestructuringState,
                }));
            }
            // The split scatters the pattern leaves and mints `tmp`/`$$array`
            // intermediates whose leading-comment windows would sweep a carried
            // script comment. Refuse rather than reproduce the oracle's emergent
            // placement — a safe over-refusal, like the derived arm.
            if has_comments {
                return Err(unsupported(Refusal::CommentsWithDestructuredState));
            }
            // `rune` is `Some(State | StateSnapshot)` by the `matches!` guard above;
            // extract it to move into the expander.
            #[expect(clippy::unreachable)] // the guard above proved the variant
            let Some(rune) = rune else {
                unreachable!("guarded to a state rune above")
            };
            expand_destructured_state(
                b,
                &mut ctx,
                &mut declarations,
                declarator,
                rune,
                source,
                names,
            )?;
            continue;
        }

        // Guard the binding pattern (a rune or derived read can hide in a
        // pattern default) — except for state/derived declarators, whose id is
        // an enforced plain identifier and is a *declaration* of the (possibly
        // derived) name, not a read. A `$props()` pattern is guard-walked AFTER
        // its bindable rewrite (in the arm below), so an exempt `$bindable(...)`
        // default — rewritten to its fallback — isn't seen as a stray rune, while
        // a `$bindable` left in any UNrecognized position survives the rewrite and
        // still refuses.
        if rune.is_none() {
            walk_expression_guarded(view, view.expr(declarator.id), &mut ctx)?;
        }
        // The regions of a rewritten rune call a carried comment cannot survive —
        // recorded so a comment inside refuses. Not the call syntax the rewrite drops:
        // the oracle keeps every comment there (esrap writes it by position, beside
        // the kept argument), and so does the positional carry.
        // A rune is recognized from the init, so with one `init_span` is the call's span.
        let init_span = declarator
            .init
            .map_or(declarator.span, |init| view.expr(init).span);
        if let Some(rune) = &rune {
            match *rune {
                // `$state(v)` / `$state.snapshot(x)` unwrap to the bare argument, and
                // `$derived.by(f)` / `$derived(e)` become a `$.derived(…)` call that steals
                // the init's span around `f` or a body-anchored thunk of `e`
                // (`Builder::thunk_on_body`) — the host argument keeps its span, so a
                // comment before, inside or after it carries once. Except past a
                // trailing comma, which the carry drops.
                RuneInit::State(Some(arg))
                | RuneInit::StateSnapshot(arg)
                | RuneInit::Derived(arg)
                | RuneInit::DerivedBy(arg) => {
                    if let Some(region) =
                        trailing_comma_region(source, view.expr(arg).span, init_span)
                    {
                        dropped_regions.push(region);
                    }
                }
                // An argument-less `$state()` becomes a zero-width `void 0` at the
                // call's end, so a comment inside the empty call carries.
                RuneInit::State(None) => {}
                // An empty `$props()` becomes `$$props`, stealing the call's span, so
                // a comment inside it has no window.
                RuneInit::Props => dropped_regions.push(init_span),
                // Skipped by the `continue` above; its declarator is dropped whole and
                // hoisted as a zero-width declaration, so there is no region to record.
                RuneInit::PropsId => {}
            }
        }

        let mut new_id = declarator.id;
        // `RuneInit::PropsId` is skipped via `continue` above, so the arm below is
        // genuinely dead — it documents that invariant rather than a live branch.
        #[expect(clippy::unreachable)]
        let new_init = match rune {
            Some(RuneInit::Props) => {
                *uses_props = true;
                let (rewritten, entries) =
                    rewrite_props_pattern(b, declarator.id, source, uses_slots)?;
                if let Some(rewritten) = rewritten {
                    new_id = rewritten;
                }
                bindable.extend(entries);
                // Guard-walk the REWRITTEN pattern: the recognized top-level
                // `$bindable(...)` defaults are now their fallback expressions, so
                // a stray rune / derived read inside a fallback still refuses,
                // while a `$bindable` in any unrecognized position (nested, wrong
                // arity, non-identifier key/local) survived the rewrite and
                // refuses here.
                let view = b.view();
                walk_expression_guarded(view, view.expr(new_id), &mut ctx)?;
                // Span-steal: the synthetic `$$props` takes the replaced
                // `$props()` call's host span, so the declarator's `=`-gap
                // comment windows stay exactly the authored ones.
                Some(b.ident_expr_at("$$props", init_span))
            }
            // Handled above by `continue` — the declarator is skipped, never
            // rebuilt, so this arm is unreachable. Kept for match exhaustiveness.
            Some(RuneInit::PropsId) => unreachable!("$props.id() is skipped above"),
            Some(RuneInit::State(arg)) => match arg {
                Some(arg) => {
                    walk_expression_guarded(view, view.expr(arg), &mut ctx)?;
                    Some(arg)
                }
                // A zero-width `void 0` at the call's end: the declarator's `=`
                // window then holds the authored gap and the empty call, and no
                // later comment (`Builder::void_zero_at`).
                None => {
                    let void_zero = b.void_zero_at(init_span.end);
                    Some(b.push(void_zero))
                }
            },
            // `$state.snapshot(x)` unwraps to `x` (like `$state`), guarding `x`.
            Some(RuneInit::StateSnapshot(arg)) => {
                walk_expression_guarded(view, view.expr(arg), &mut ctx)?;
                Some(arg)
            }
            Some(RuneInit::Derived(expr)) => {
                // `$derived(d)` whose WHOLE body is a bare `$derived` read: the
                // oracle rewrites the read to `d()`, then `unthunk` collapses
                // `() => d()` to `d`, emitting `$.derived(d)` — the derived
                // function passed directly, never read. The script rewrite can't
                // reproduce that collapse (its store-rewrite pass would turn the
                // argument into `d()`, giving `$.derived(() => d())`), so refuse —
                // a safe over-refusal (the read refused before this slice too).
                refuse_bare_derived_arg(view.expr(expr), source, derived_names)?;
                walk_expression_guarded(view, view.expr(expr), &mut ctx)?;
                // The oracle wraps the value with `b.thunk`, which is
                // `unthunk(arrow([], value))` — and `unthunk` COLLAPSES the arrow
                // when its body is a plain call whose callee is a bare identifier
                // and whose arguments match the parameter list one-for-one by
                // name (`utils/builders.js`; call site
                // `3-transform/server/visitors/VariableDeclaration.js`). With the
                // empty parameter list a thunk always has, that reduces to an
                // argument-less, non-optional call on an identifier — so
                // `$derived(get_library())` emits `$.derived(get_library)`, not
                // `$.derived(() => get_library())`.
                //
                // The synthetic `$.derived(...)` and its arrow steal the replaced
                // `$derived(...)` init's host span so a carried script comment's
                // declarator/call windows stay empty (`Builder::member_call_at`), the
                // call-structure analog of the `$$props` span-steal above.
                let argument = match unthunk_callee(view, view.expr(expr)) {
                    Some(callee) => callee,
                    None => {
                        let thunk = b.thunk_on_body(expr);
                        b.push(thunk)
                    }
                };
                let call = b.member_call_at("$", "derived", &[argument], init_span);
                Some(b.push(call))
            }
            Some(RuneInit::DerivedBy(f)) => {
                // `$derived.by(d)` passes `d` straight through as the compute
                // function → `$.derived(d)` (`.by` runs no `unthunk`), and the
                // store-rewrite pass then lowers the bare `d` read to `d()` →
                // `$.derived(d())`, exactly the oracle's output — so no refusal is
                // needed (unlike the `$derived(d)` arm, whose `() => d()` the oracle
                // collapses to `$.derived(d)`, a form the rewrite can't reproduce).
                walk_expression_guarded(view, view.expr(f), &mut ctx)?;
                let call = b.member_call_at("$", "derived", &[f], init_span);
                Some(b.push(call))
            }
            None => {
                if let Some(init) = declarator.init {
                    walk_expression_guarded(view, view.expr(init), &mut ctx)?;
                }
                declarator.init
            }
        };
        declarations.push(VariableDeclarator {
            id: new_id,
            init: new_init,
            definite: declarator.definite,
            span: declarator.span,
        });
    }
    // Every declarator was a skipped `$props.id()` — drop the whole statement
    // (its `id` binding lives on as the hoisted `const id = $.props_id($$renderer)`).
    if declarations.is_empty() {
        return Ok(None);
    }
    let declarations = b.push_list(&declarations);
    let rebuilt = Statement::from_variable_declaration(VariableDeclaration {
        kind: decl.kind,
        declarations,
        declare: decl.declare,
        span: decl.span,
    });
    Ok(Some(b.push(rebuilt)))
}

/// The gap after a rune call's kept argument when the call carries a trailing comma
/// (`$state(v, /* c */)`), `None` otherwise. The oracle keeps a comment there, but the
/// carry drops it: the rewrite leaves no node whose comment window reaches past the
/// comma. Any `,` in the gap counts, even one inside a comment — over-refusing that is
/// safe.
fn trailing_comma_region(source: &str, arg_span: Span, init_span: Span) -> Option<Span> {
    let gap = Span::new(arg_span.end, init_span.end);
    gap.text(source).contains(',').then_some(gap)
}

/// Rewrite a top-level class declaration for the server module: unwrap each
/// **direct** `$state(v)` / `$state.raw(v)` class field to its argument (exactly
/// like a top-level `$state` declarator init), and guard-walk every other member
/// through the normal refusing path.
///
/// The unwrap set is deliberately narrow — a non-static, non-computed field whose
/// init [`classify_rune_init`] recognizes as [`RuneInit::State`] — and it EXACTLY
/// equals the set the guard exempts, because every member that is not that shape
/// (a `$derived` field, a `static`/computed rune field, a method body, a nested
/// class or class expression inside one) flows through
/// [`walk_class_member_guarded`], the same refusing walk a class in any other
/// position takes. So a member is exempted from refusal iff it is unwrapped here:
/// there is no reach gap where the guard would pass a `$state` field the transform
/// leaves referencing an undefined `$state` (a MISMATCH). The reach is structural
/// — only a top-level `StatementKind::ClassDeclaration` reaches this function.
///
/// Oracle shape: `field = $state(v)` → `field = v`; a no-arg `field = $state()` →
/// a BARE field `field;` (the value dropped, NOT `void 0` — the divergence from the
/// top-level no-arg declarator, which mints `void 0`); a `static`/computed field is
/// oracle-rejected placement and refuses here. Non-rune members pass through in
/// source order (the class member order is preserved). A comment in the dropped call
/// syntax carries like the top-level declarator's; only a trailing-comma gap is
/// recorded in `dropped_regions`, so a comment there refuses.
///
/// The member list is rebuilt **lazily** ([`rebuild_run`], the
/// `erase.rs::class_body` structural-sharing idiom): nothing is written until the
/// first `$state` field is unwrapped, at which point the untouched prefix is copied
/// once; a rune-free top-level class (the common case) returns the statement's own
/// id having pushed nothing. The per-member side effects — the guard walk, the
/// refusal checks, the `dropped_regions` pushes — run for every member regardless
/// of whether the rebuild ever opens.
#[expect(clippy::too_many_arguments)]
fn rewrite_class_state_fields(
    b: &mut Builder<'_>,
    stmt: StmtId,
    class: ClassDeclId,
    source: &str,
    derived_names: &NameSet,
    store_names: &NameSet,
    updated: &mut NameSet,
    nested_declared: &mut NameSet,
    dropped_regions: &mut Vec<Span>,
) -> Result<StmtId, CompileError> {
    let class_row = *b.view().class_decl(class);
    // This path intercepts the statement before the guard walk's
    // `ClassDeclaration` arm, so it owns the class id's binding check.
    if let Some(id) = &class_row.id {
        refuse_dollar_binding_name(b.view(), id, source)?;
    }
    // Same exemptions as the surrounding script guard: a `$name` store read / a
    // `$derived` read inside a method body is rewritten later, not refused here.
    let mut ctx = script_walk_ctx(source, updated, nested_declared, derived_names, store_names);

    let members = rebuild_run(
        b,
        class_row.body.body,
        |view, run| view.class_members(run),
        |b, member| {
            let view = b.view();
            // The per-member step produces `Replace` for an unwrapped `$state` field
            // and `Keep` for an unchanged member — AFTER running the member's side
            // effects. The lazy rebuild then decides what is written only.
            if let ClassMember::PropertyDefinition(p) = member
                // The one exempt shape — a DIRECT top-level `$state`/`$state.raw`
                // field. `!is_static && !computed` keeps static/computed rune fields
                // (which the oracle rejects as `state_invalid_placement`) on the
                // refusing path.
                && !p.is_static
                && !p.computed
                && let Some(value) = p.value
                && let Some(RuneInit::State(arg)) =
                    classify_rune_init(view, view.expr(value), source)
            {
                let init_span = view.expr(value).span;
                let new_value = match arg {
                    // `field = $state(v)` → `field = v`: guard-walk the host
                    // argument, drop the call syntax around it.
                    Some(arg) => {
                        // A LONE reactive-binding argument (`$state($count)` /
                        // `$state(d)`) refuses: the oracle keeps such a lone store /
                        // `$derived` read BARE in the unwrapped field, but tsv's store
                        // rewrite descends into class bodies and would rewrite the kept
                        // argument to `$.store_get(…)` / `d()` — a MISMATCH. A compound
                        // (`$state($count + 1)`) or a plain-variable argument is fine —
                        // the inner read there IS rewritten at parity.
                        if is_lone_reactive_binding(
                            view,
                            view.expr(arg),
                            source,
                            derived_names,
                            store_names,
                        ) {
                            return Err(unsupported(Refusal::ClassFieldStateReactiveArg));
                        }
                        walk_expression_guarded(view, view.expr(arg), &mut ctx)?;
                        if let Some(region) =
                            trailing_comma_region(source, view.expr(arg).span, init_span)
                        {
                            dropped_regions.push(region);
                        }
                        Some(arg)
                    }
                    // `field = $state()` → a bare field `field;` (value dropped, no
                    // `void 0`). Nothing is minted, so a comment inside the empty call
                    // carries (the oracle trails it after the field).
                    None => None,
                };
                Ok(Item::Replace(ClassMember::PropertyDefinition(
                    PropertyDefinition {
                        value: new_value,
                        ..p
                    },
                )))
            } else {
                // Every other member — the normal refusing guard walk.
                walk_class_member_guarded(view, &member, &mut ctx)?;
                Ok(Item::Keep)
            }
        },
    )?;

    match members {
        // No `$state` field — nothing pushed; the class statement passes through.
        None => Ok(stmt),
        Some(members) => {
            let rebuilt = b.push(ClassDeclaration {
                body: ClassBody {
                    body: members,
                    span: class_row.body.span,
                },
                ..class_row
            });
            let rebuilt = Statement::from_class_declaration(class_row.span, rebuilt);
            Ok(b.push(rebuilt))
        }
    }
}

/// Whether `arg` — the WHOLE argument of a class-field `$state(…)` /
/// `$state.raw(…)` — is a lone reactive-binding identifier the store rewrite
/// would otherwise rewrite: a **store read** (a `$name` whose `$`-stripped base is
/// a store binding and not a rune) or a **`$derived` binding** read.
///
/// The discriminant is exactly "would a rewrite touch this lone identifier?", so
/// it mirrors the two rewrites' escaped handling, which DIFFER: `store_rewrite`'s
/// `store_base` DECODES an escaped `$`-identifier (so this decodes too, or an
/// escaped lone store argument would slip the refusal and the store rewrite would
/// subscribe it — `$.store_get(…)` — where the oracle keeps the field bare, a
/// MISMATCH), while `store_rewrite`'s `derived_read` stays span-identity (an
/// escaped derived read is refused by the guard, never rewritten) — so the derived
/// branch is a PLAIN name only. The refusal thus covers precisely the shapes the
/// oracle keeps bare and nothing wider — a compound argument
/// (`$state($count + 1)` → `$.store_get(…) + 1`) or a plain-variable argument stays
/// compiling.
fn is_lone_reactive_binding(
    view: AstView<'_>,
    arg: &Expression,
    source: &str,
    derived_names: &NameSet,
    store_names: &NameSet,
) -> bool {
    let ExpressionKind::Identifier(id) = &arg.kind else {
        return false;
    };
    if id.escaped_name.is_some() {
        // Escaped: the store rewrite decodes it, the derived rewrite does not — so
        // decode and test the STORE branch alone.
        let name = id.name(source, view);
        return crate::analyze::store_read_base(name)
            .is_some_and(|base| store_names.contains(base));
    }
    let start = id.span.start as usize;
    let name = &source[start..start + id.name_len as usize];
    if derived_names.contains(name) {
        return true;
    }
    crate::analyze::store_read_base(name).is_some_and(|base| store_names.contains(base))
}
