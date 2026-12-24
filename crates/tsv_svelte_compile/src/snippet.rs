//! `{#snippet}` hoist analysis — a name-based port of Svelte's
//! `can_hoist_snippet` (`2-analyze/visitors/SnippetBlock.js`).
//!
//! A **top-level** snippet (a direct child of the component's root fragment)
//! whose references all resolve to module scope hoists to true module scope: the
//! oracle emits its `function` declaration between the imports and the exported
//! component function. Any free reference to an instance binding (a prop,
//! `$state`/`$derived`, or a plain top-level `const`/`let`/`function`/`class` —
//! **imports do not disqualify**) keeps the function inside the component body.
//! A snippet that references another top-level snippet hoists only if that
//! snippet also hoists (the oracle's recursion), so hoistability is a fixpoint.
//!
//! The oracle decides this with a scope-sensitive walk; this port is name-based,
//! so it computes each snippet's free references by collecting every referenced
//! identifier and subtracting the names bound within the snippet (parameters and
//! body-local declarations). Parameters shadow the whole body unconditionally
//! and are trusted; a *nested* (non-parameter) local that collides with an
//! instance-binding name is genuinely ambiguous under the flat name model
//! (free-in-one-place vs bound-in-another can't be told apart), so that snippet
//! **refuses**. An identifier this port can't name (a `\u`-escaped reference)
//! also makes the decision undecidable and refuses.

use std::collections::{HashMap, HashSet};

use tsv_lang::store::Run;
use tsv_svelte::ast::{
    AttributeNode, AwaitBlock, ConstTag, DebugTag, DeclarationTag, EachBlock, Element, Fragment,
    FragmentNode, HtmlTag, IfBlock, KeyBlock, RenderTag, Root, SnippetBlock, SpecialElement,
    SpecialElementKind, SvelteView,
};
use tsv_ts::ast::{
    ArrowFunctionBody, AstView, ClassBody, ClassMember, ExprId, Expression, ExpressionKind,
    ForInOfLeft, ForInit, ForLeftId, FunctionExpression, Identifier, ObjectPatternProperty,
    ObjectProperty, StatementKind, StmtId, VariableDeclaration,
};

use crate::analyze::{NameSet, pattern_binding_names};
use crate::attr_refs::{
    each_attribute_expression, each_child_fragment, each_emitted_directive_name,
    each_reference_bearing_attribute_expression, each_reference_bearing_directive_name,
    special_element_reference_expression,
};
use crate::script_decls::plain_identifier_str;
use crate::{CompileError, Refusal};

/// The snippet analysis product consumed by the server transform.
pub(crate) struct SnippetAnalysis {
    /// Spans (`SnippetBlock::span.start`) of the top-level snippets that hoist to
    /// module scope — keyed by snippet IDENTITY, not name. Only top-level snippets
    /// are ever inserted, so a nested snippet's span is absent by construction and
    /// `is_hoisted` returns false for it even when it shares a top-level snippet's
    /// name.
    hoistable: HashSet<u32>,
    /// The NAMES of those hoistable top-level snippets — the module-export scope
    /// query. A top-level snippet name is unique (duplicates refused upstream), so
    /// this is unambiguous even though it is name-based.
    hoisted_names: NameSet,
    /// Every snippet name declared anywhere in the component (top-level and
    /// nested) — the render-callee classification and generated-name collision
    /// both consult this.
    pub names: NameSet,
}

impl SnippetAnalysis {
    /// Whether the snippet at this identity hoists to module scope. Keyed by
    /// `SnippetBlock::span.start`, so a body-local snippet and a nested snippet
    /// (neither of which is ever inserted) both return `false` — a nested snippet
    /// sharing a top-level snippet's name is never mistaken for it.
    pub(crate) fn is_hoisted(&self, snippet: &SnippetBlock) -> bool {
        self.hoistable.contains(&snippet.span.start)
    }

    /// Whether a top-level snippet of this NAME hoists to module scope — the
    /// export-scope query (`validate_module_exports`), which asks whether module
    /// scope holds a binding of a given export name. Name-based and unambiguous:
    /// a top-level snippet name is unique.
    pub(crate) fn has_hoisted_snippet_named(&self, name: &str) -> bool {
        self.hoisted_names.contains(name)
    }
}

/// The plain (non-escaped) name of a snippet's `expression` identifier.
pub(crate) fn snippet_name<'s>(
    view: AstView<'_>,
    snippet: &SnippetBlock,
    source: &'s str,
) -> Option<&'s str> {
    match &view.expr(snippet.expression).kind {
        ExpressionKind::Identifier(id) => plain_name(id, source),
        _ => None,
    }
}

/// The plain (non-escaped) name of an identifier, `None` for an escaped one.
fn plain_name<'s>(id: &Identifier, source: &'s str) -> Option<&'s str> {
    plain_identifier_str(id, source)
}

/// Analyze the component's snippets: collect every snippet name, and decide
/// which top-level snippets hoist to module scope.
///
/// `instance_bindings` is the set of top-level instance binding names (the
/// evaluator's table); `import_names` is the subset that are imports (which do
/// **not** disqualify hoisting). A snippet whose free-vs-shadowed classification
/// is ambiguous, or a duplicate top-level snippet name, returns `Err`.
pub(crate) fn analyze_snippets(
    root: &Root,
    sv: SvelteView<'_>,
    view: AstView<'_>,
    source: &str,
    instance_bindings: &NameSet,
    import_names: &NameSet,
) -> Result<SnippetAnalysis, CompileError> {
    let mut names = NameSet::default();
    let mut name_collector = Collector::new(sv, view, source);
    name_collector.collect_names(root.fragment, &mut names);

    let top_level: Vec<&SnippetBlock> = sv
        .nodes(root.fragment.nodes)
        .iter()
        .filter_map(|node| match node {
            FragmentNode::SnippetBlock(s) => Some(s),
            _ => None,
        })
        .collect();

    // A duplicate snippet name in one fragment (root-level included) is refused
    // upstream by `validate.rs`'s `refuse_duplicate_snippet_names`, which ports the
    // oracle's per-fragment scope rule rather than a root-only slice — so two `function` declarations can never be emitted here.
    let top_level_names: NameSet = top_level
        .iter()
        .filter_map(|s| snippet_name(view, s, source).map(str::to_string))
        .collect();

    // Per snippet: is it *directly* non-hoistable (a free ref to an instance
    // binding), and which top-level snippets does it depend on?
    let mut direct_ok: HashMap<String, bool> = HashMap::new();
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for snippet in &top_level {
        let Some(name) = snippet_name(view, snippet, source) else {
            continue;
        };

        let mut c = Collector::new(sv, view, source);
        c.collect_snippet_scope(snippet);
        if c.opaque {
            return Err(unsupported(Refusal::SnippetHoistAmbiguous {
                name: name.to_string(),
            }));
        }

        let mut ok = true;
        let mut snippet_deps = Vec::new();
        for r in &c.refs {
            if c.params.contains(r) {
                continue; // a parameter shadows the whole body — safe
            }
            // A store read (`$name` whose base is a top-level binding) reads the
            // component-local `$$store_subs` accumulator, so it can never hoist to
            // module scope — even when the base is an import (the subscription state
            // is still component-local). Blocks hoisting.
            if crate::analyze::store_read_base(r)
                .is_some_and(|base| instance_bindings.contains(base))
            {
                ok = false;
                continue;
            }
            let is_instance = instance_bindings.contains(r) && !import_names.contains(r);
            if c.locals.contains(r) {
                if is_instance {
                    return Err(unsupported(Refusal::SnippetHoistAmbiguous {
                        name: name.to_string(),
                    }));
                }
                continue; // an ordinary local — not a free reference
            }
            if is_instance {
                ok = false; // a free reference to an instance binding
            } else if top_level_names.contains(r) {
                snippet_deps.push(r.clone()); // depends on another snippet
            }
            // else: a global or an import — does not disqualify
        }
        direct_ok.insert(name.to_string(), ok);
        deps.insert(name.to_string(), snippet_deps);
    }

    // Fixpoint: a snippet hoists only if it is directly ok AND every snippet it
    // depends on hoists. Non-hoistability only spreads, so iterate to stable.
    let mut hoistable: HashMap<String, bool> = direct_ok.clone();
    loop {
        let mut changed = false;
        for (name, ok) in &direct_ok {
            if !ok || !hoistable[name] {
                continue;
            }
            let all_deps_ok = deps[name]
                .iter()
                .all(|d| hoistable.get(d).copied() == Some(true));
            if !all_deps_ok {
                hoistable.insert(name.clone(), false);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    // `hoistable` above is a name→bool fixpoint over the top-level snippets, whose
    // names are unique (a duplicate is refused upstream by `validate.rs`). The
    // analysis PRODUCT, however, is keyed by snippet IDENTITY (`span.start`), not
    // name, because `is_hoisted` is asked per EMITTED snippet: a NESTED snippet
    // sharing a top-level snippet's name is a distinct declaration the oracle
    // places independently (a fragment is a fresh scope), and identity-keying
    // places each correctly. Only a top-level snippet's span is inserted, so a
    // nested snippet's span is absent by construction — it lands in its enclosing
    // block body, exactly where the oracle puts it, whether or not its top-level
    // twin hoists. Both sub-cases (the twin hoists → the nested one does not
    // follow it to module scope; the twin does not → both bodies, emitted in
    // source order by `collect_hoisted_snippets`) compile at parity.
    //
    // `hoisted_names` carries the same fixpoint result by NAME, for the export
    // check (`validate_module_exports`) — an inherently name-based query,
    // unambiguous because a top-level snippet name is unique.
    let mut hoistable_spans: HashSet<u32> = HashSet::new();
    let mut hoisted_names = NameSet::default();
    for snippet in &top_level {
        if let Some(name) = snippet_name(view, snippet, source)
            && hoistable.get(name).copied() == Some(true)
        {
            hoistable_spans.insert(snippet.span.start);
            hoisted_names.insert(name.to_string());
        }
    }

    Ok(SnippetAnalysis {
        hoistable: hoistable_spans,
        hoisted_names,
        names,
    })
}

fn unsupported(reason: Refusal) -> CompileError {
    CompileError::Unsupported(reason)
}

/// A flat free-variable collector over a snippet's body.
///
/// `refs` accumulates every referenced identifier (member/call roots and bare
/// references, never property names or keys); `locals` accumulates every name
/// bound within the snippet (parameters and nested declarations); `params` is
/// the snippet's own parameters (a trusted subset of `locals`). `opaque` is set
/// by any identifier the port can't name (an escaped identifier), which makes
/// the hoist decision undecidable.
struct Collector<'s> {
    sv: SvelteView<'s>,
    view: AstView<'s>,
    source: &'s str,
    refs: NameSet,
    locals: NameSet,
    params: NameSet,
    opaque: bool,
    /// Whether the walk is inside a **dropped** `{:catch}` subtree, where the
    /// emitter never walks the fragment so the emission refusals that
    /// `each_attribute_expression` relies on never fire. There every attribute
    /// reference must be counted to match the oracle, a legacy `on:` and a component's
    /// directives and `{@attach}` included. Sticky for the whole catch subtree.
    in_dropped_catch: bool,
}

impl<'s> Collector<'s> {
    fn new(sv: SvelteView<'s>, view: AstView<'s>, source: &'s str) -> Self {
        Self {
            sv,
            view,
            source,
            refs: NameSet::default(),
            locals: NameSet::default(),
            params: NameSet::default(),
            opaque: false,
            in_dropped_catch: false,
        }
    }

    /// Collect the snippet's parameter names (into `params`+`locals`) and its
    /// body references and locals.
    fn collect_snippet_scope(&mut self, snippet: &SnippetBlock) {
        for param in self.view.exprs(snippet.parameters) {
            self.bind_pattern_into_params(param);
            self.param_defaults(param);
        }
        self.fragment(snippet.body);
    }

    fn ident_ref(&mut self, id: &Identifier) {
        match plain_name(id, self.source) {
            Some(name) => {
                self.refs.insert(name.to_string());
            }
            None => self.opaque = true,
        }
    }

    fn ident_local(&mut self, id: &Identifier) {
        match plain_name(id, self.source) {
            Some(name) => {
                self.locals.insert(name.to_string());
            }
            None => self.opaque = true,
        }
    }

    /// Bind a parameter pattern into `params` and `locals`.
    fn bind_pattern_into_params(&mut self, pattern: &Expression) {
        let mut names = Vec::new();
        if pattern_binding_names(self.view, pattern, self.source, &mut names).is_err() {
            self.opaque = true;
            return;
        }
        for name in names {
            self.params.insert(name.clone());
            self.locals.insert(name);
        }
    }

    /// Bind a pattern's names into `locals` (nested declarations, each items,
    /// `{@const}`/`{:then}` bindings, catch params).
    fn bind_pattern(&mut self, pattern: &Expression) {
        let mut names = Vec::new();
        if pattern_binding_names(self.view, pattern, self.source, &mut names).is_err() {
            self.opaque = true;
            return;
        }
        for name in names {
            self.locals.insert(name);
        }
    }

    /// Walk a parameter pattern for its reference-bearing default expressions
    /// (`{a = expr}`).
    fn param_defaults(&mut self, pattern: &Expression) {
        let view = self.view;
        match &pattern.kind {
            ExpressionKind::AssignmentPattern(p) => self.expr(p.right),
            ExpressionKind::ObjectPattern(p) => {
                for prop in view.pat_props(p.properties) {
                    if let ObjectPatternProperty::Property(prop) = prop {
                        self.param_defaults(view.expr(prop.value));
                    }
                }
            }
            ExpressionKind::ArrayPattern(p) => {
                for &element in view.expr_opt_list(p.elements).iter().flatten() {
                    self.param_defaults(view.expr(element));
                }
            }
            _ => {}
        }
    }

    // ── Snippet-name collection (a separate, lighter pass) ──────────────────

    fn collect_names(&mut self, fragment: Fragment, out: &mut NameSet) {
        for node in self.sv.nodes(fragment.nodes) {
            // Only a snippet contributes a name; the recursion into every child
            // fragment rides the shared seam, so a new template shape can't drop
            // out of this pass silently (the former `_ => {}` arm).
            if let FragmentNode::SnippetBlock(s) = node
                && let Some(name) = snippet_name(self.view, s, self.source)
            {
                out.insert(name.to_string());
            }
            each_child_fragment(node, &mut |child| self.collect_names(*child, out));
        }
    }

    // ── Fragment walk ───────────────────────────────────────────────────────

    fn fragment(&mut self, fragment: Fragment) {
        for node in self.sv.nodes(fragment.nodes) {
            self.fragment_node(node);
        }
    }

    fn fragment_node(&mut self, node: &FragmentNode) {
        match node {
            FragmentNode::Text(_) | FragmentNode::Comment(_) => {}
            FragmentNode::Element(e) => self.element(e),
            FragmentNode::SpecialElement(se) => self.special_element(se),
            FragmentNode::ExpressionTag(t) => self.expr(t.expression),
            FragmentNode::HtmlTag(t) => self.html_tag(t),
            FragmentNode::IfBlock(b) => self.if_block(b),
            FragmentNode::EachBlock(b) => self.each_block(b),
            FragmentNode::AwaitBlock(b) => self.await_block(b),
            FragmentNode::KeyBlock(b) => self.key_block(b),
            FragmentNode::ConstTag(t) => self.const_tag(t),
            FragmentNode::RenderTag(t) => self.render_tag(t),
            FragmentNode::SnippetBlock(s) => self.nested_snippet(s),
            FragmentNode::DeclarationTag(t) => self.declaration_tag(t),
            FragmentNode::DebugTag(t) => self.debug_tag(t),
        }
    }

    fn element(&mut self, element: &Element) {
        // The shared traversal (`attr_refs`) defines which attribute expressions
        // are reference-bearing — including component `{...spread}` expressions and
        // the no-op drop family (`use:`/`transition:`/`animate:`/`{@attach}`) on a
        // regular element, whose free references must disqualify hoisting exactly
        // like a plain attribute value's (a module-hoisted snippet referencing an
        // instance binding is a runtime ReferenceError). The drop-family directive
        // *names* (a use/transition/animate action reference) ride the companion
        // name walk. Inside a dropped `{:catch}` the emitter never walks the
        // fragment, so the emission refusals that let the default traversal skip
        // legacy `on:` and a component's directives never fire — there every
        // attribute reference must be counted, `style:` shorthand names included.
        let sv = self.sv;
        if self.in_dropped_catch {
            self.dropped_attribute_refs(sv.attributes(element.attributes));
        } else {
            each_attribute_expression(sv, element, &mut |expr| self.expr(expr));
            let source = self.source;
            each_emitted_directive_name(sv, element, source, &mut |name| {
                self.directive_name_ref(name);
            });
        }
        self.fragment(element.fragment);
    }

    fn special_element(&mut self, se: &SpecialElement) {
        // A `<svelte:element>` COMPILES: its `this={…}` expression, attribute
        // expressions and directive names all emit, so its free references are
        // collected here on the emitted path (a `this={local}` / `class:x={local}`
        // inside a snippet body is a free reference to an instance binding that
        // blocks module-hoist). For an html-shaped element the reference-bearing
        // view equals the emitted view (the only extra it visits is a legacy `on:`
        // expression, and a `<svelte:element>` carrying one refuses at emission).
        // `<svelte:head>`/`<title>` also compile, but carry no reference-bearing
        // `this`/attributes (a head/title attribute refuses at emission), so
        // including them here is consistency, not behavior — their child fragment,
        // walked unconditionally below, is where their references live. The fenced
        // kinds refuse at emission and the SSR-inert window/body/document are
        // top-level-only, never inside a snippet body, so their references are
        // reachable only through a dropped `{:catch}`. `<svelte:boundary>` compiles
        // too, but its attributes (a dropped `onerror={…}`) are not counted here on
        // the emitted path, so a snippet whose only instance reference sits there
        // hoists where the oracle keeps it in place.
        let emitted = matches!(
            se.kind,
            SpecialElementKind::SvelteElement { .. }
                | SpecialElementKind::SvelteHead
                | SpecialElementKind::TitleElement
        );
        if self.in_dropped_catch || emitted {
            if let Some(expr) = special_element_reference_expression(se) {
                self.expr(expr);
            }
            self.dropped_attribute_refs(self.sv.attributes(se.attributes));
        }
        self.fragment(se.fragment);
    }

    /// Count every reference in an attribute list on the dropped-`{:catch}` path:
    /// each reference-bearing attribute expression, plus each value-binding
    /// directive name.
    fn dropped_attribute_refs(&mut self, attributes: &[AttributeNode]) {
        each_reference_bearing_attribute_expression(self.sv, attributes, &mut |expr| {
            self.expr(expr);
        });
        let source = self.source;
        each_reference_bearing_directive_name(attributes, source, &mut |name| {
            self.directive_name_ref(name);
        });
    }

    /// Record a value-binding directive name (`use:`/`transition:`/`animate:`) as a
    /// free reference. The name may be a member path (`use:a.b`); the referenced
    /// binding is the root identifier, matching the oracle.
    fn directive_name_ref(&mut self, name: &str) {
        let root = name.split(['.', '[']).next().unwrap_or(name);
        if !root.is_empty() {
            self.refs.insert(root.to_string());
        }
    }

    fn html_tag(&mut self, tag: &HtmlTag) {
        self.expr(tag.expression);
    }

    fn if_block(&mut self, block: &IfBlock) {
        self.expr(block.test);
        self.fragment(block.consequent);
        if let Some(alt) = &block.alternate {
            self.fragment(*alt);
        }
    }

    fn each_block(&mut self, block: &EachBlock) {
        self.expr(block.expression);
        if let Some(key) = &block.key {
            self.expr(key.expression);
        }
        if let Some(context) = block.context {
            self.bind_pattern(self.view.expr(context));
        }
        if let Some(index) = block.index {
            self.locals.insert(index.text(self.source).to_string());
        }
        self.fragment(block.body);
        if let Some(fallback) = &block.fallback {
            self.fragment(*fallback);
        }
    }

    fn await_block(&mut self, block: &AwaitBlock) {
        self.expr(block.expression);
        if let Some(value) = block.value {
            self.bind_pattern(self.view.expr(value));
        }
        if let Some(error) = block.error {
            self.bind_pattern(self.view.expr(error));
        }
        // Pending/then are emitted (so their skipped attribute positions refuse at
        // emission); the `{:catch}` branch is dropped, so it is walked with the
        // inclusive attribute traversal. The flag is scoped to the catch subtree.
        for frag in [&block.pending, &block.then].into_iter().flatten() {
            self.fragment(*frag);
        }
        if let Some(catch) = &block.catch {
            let prev = self.in_dropped_catch;
            self.in_dropped_catch = true;
            self.fragment(*catch);
            self.in_dropped_catch = prev;
        }
    }

    fn key_block(&mut self, block: &KeyBlock) {
        self.expr(block.expression);
        self.fragment(block.fragment);
    }

    fn const_tag(&mut self, tag: &ConstTag) {
        self.bind_pattern(self.view.expr(tag.id));
        self.expr(tag.init);
    }

    fn render_tag(&mut self, tag: &RenderTag) {
        self.expr(tag.expression);
    }

    fn nested_snippet(&mut self, snippet: &SnippetBlock) {
        // The nested snippet's name and parameters are locals of the enclosing
        // snippet's subtree; its body references count toward the enclosing scope.
        if let Some(name) = snippet_name(self.view, snippet, self.source) {
            self.locals.insert(name.to_string());
        }
        for param in self.view.exprs(snippet.parameters) {
            self.bind_pattern(param);
            self.param_defaults(param);
        }
        self.fragment(snippet.body);
    }

    fn declaration_tag(&mut self, tag: &DeclarationTag) {
        self.var_decl(&tag.declaration);
    }

    fn debug_tag(&mut self, tag: &DebugTag) {
        self.exprs(tag.identifiers);
    }

    fn var_decl(&mut self, decl: &VariableDeclaration) {
        let view = self.view;
        for declarator in view.declarators(decl.declarations) {
            self.bind_pattern(view.expr(declarator.id));
            if let Some(init) = declarator.init {
                self.expr(init);
            }
        }
    }

    /// A function's parameters, a run of rows held by value: each binds into the
    /// function's scope, and its defaults are references.
    fn params(&mut self, params: Run<Expression>) {
        for param in self.view.exprs(params) {
            self.bind_pattern(param);
            self.param_defaults(param);
        }
    }

    // ── Expression walk ──────────────────────────────────────────────────────

    fn exprs(&mut self, exprs: Run<ExprId>) {
        for &expr in self.view.expr_list(exprs) {
            self.expr(expr);
        }
    }

    /// [`Self::expr_row`] over the expression `id` names.
    fn expr(&mut self, id: ExprId) {
        self.expr_row(self.view.expr(id));
    }

    fn expr_row(&mut self, expr: &Expression) {
        let view = self.view;
        match &expr.kind {
            ExpressionKind::Identifier(id) => self.ident_ref(id),
            ExpressionKind::MemberExpression(m) => {
                self.expr(m.object);
                if m.computed {
                    self.expr(m.property);
                }
            }
            ExpressionKind::CallExpression(c) => {
                self.expr(c.callee);
                self.exprs(c.arguments);
            }
            ExpressionKind::NewExpression(n) => {
                self.expr(n.callee);
                self.exprs(n.arguments);
            }
            ExpressionKind::ArrowFunctionExpression(a) => {
                let a = view.arrow_fn(*a);
                self.params(a.params);
                match &a.body {
                    ArrowFunctionBody::Expression(e) => self.expr(*e),
                    ArrowFunctionBody::BlockStatement(b) => self.stmts(b.body),
                }
            }
            ExpressionKind::FunctionExpression(f) => self.function_expr(view.fn_expr(*f)),
            ExpressionKind::ClassExpression(c) => self.class_body(&view.class_expr(*c).body),
            ExpressionKind::ObjectExpression(obj) => {
                for prop in view.obj_props(obj.properties) {
                    match prop {
                        ObjectProperty::Property(p) => {
                            if p.computed {
                                self.expr(p.key);
                            }
                            self.expr(p.value);
                        }
                        ObjectProperty::SpreadElement(s) => self.expr(s.argument),
                    }
                }
            }
            ExpressionKind::ArrayExpression(arr) => {
                for &element in view.expr_opt_list(arr.elements).iter().flatten() {
                    self.expr(element);
                }
            }
            ExpressionKind::UnaryExpression(u) => self.expr(u.argument),
            ExpressionKind::UpdateExpression(u) => self.expr(u.argument),
            ExpressionKind::BinaryExpression(b) => {
                self.expr(b.left);
                self.expr(b.right);
            }
            ExpressionKind::ConditionalExpression(c) => {
                self.expr(c.test);
                self.expr(c.consequent);
                self.expr(c.alternate);
            }
            ExpressionKind::SpreadElement(s) => self.expr(s.argument),
            ExpressionKind::TemplateLiteral(t) => self.exprs(t.expressions),
            ExpressionKind::TaggedTemplateExpression(t) => {
                let t = view.tagged_tpl(*t);
                self.expr(t.tag);
                self.exprs(t.quasi.expressions);
            }
            ExpressionKind::AwaitExpression(a) => self.expr(a.argument),
            ExpressionKind::YieldExpression(y) => {
                if let Some(arg) = y.argument {
                    self.expr(arg);
                }
            }
            ExpressionKind::SequenceExpression(s) => self.exprs(s.expressions),
            ExpressionKind::AssignmentExpression(a) => {
                self.expr(a.left);
                self.expr(a.right);
            }
            ExpressionKind::ObjectPattern(p) => {
                for prop in view.pat_props(p.properties) {
                    match prop {
                        ObjectPatternProperty::Property(prop) => {
                            if prop.computed {
                                self.expr(prop.key);
                            }
                            self.expr(prop.value);
                        }
                        ObjectPatternProperty::RestElement(rest) => self.expr(rest.argument),
                    }
                }
            }
            ExpressionKind::ArrayPattern(p) => {
                for &element in view.expr_opt_list(p.elements).iter().flatten() {
                    self.expr(element);
                }
            }
            ExpressionKind::AssignmentPattern(p) => {
                self.expr(p.left);
                self.expr(p.right);
            }
            ExpressionKind::RestElement(r) => self.expr(r.argument),
            ExpressionKind::TSTypeAssertion(t) => self.expr(t.expression),
            ExpressionKind::TSAsExpression(t) => self.expr(t.expression),
            ExpressionKind::TSSatisfiesExpression(t) => self.expr(t.expression),
            ExpressionKind::TSInstantiationExpression(t) => self.expr(t.expression),
            ExpressionKind::TSNonNullExpression(t) => self.expr(t.expression),
            ExpressionKind::TSParameterProperty(t) => self.expr(t.parameter),
            ExpressionKind::ImportExpression(i) => {
                self.expr(i.source);
                if let Some(options) = i.options {
                    self.expr(options);
                }
            }
            ExpressionKind::CommentBoundPair(j) => self.expr(view.comment_pair(*j).inner),
            ExpressionKind::ParenthesizedExpression(p) => {
                self.expr_row(p.unreachable_contents(view));
            }
            ExpressionKind::Literal(_)
            | ExpressionKind::PrivateIdentifier(_)
            | ExpressionKind::RegexLiteral(_)
            | ExpressionKind::ThisExpression(_)
            | ExpressionKind::Super(_)
            | ExpressionKind::MetaProperty(_) => {}
        }
    }

    fn function_expr(&mut self, f: &FunctionExpression) {
        if let Some(id) = &f.id {
            self.ident_local(id);
        }
        self.params(f.params);
        self.stmts(f.body.body);
    }

    fn class_body(&mut self, body: &ClassBody) {
        for member in self.view.class_members(body.body) {
            match member {
                ClassMember::MethodDefinition(m) => {
                    if m.computed {
                        self.expr(m.key);
                    }
                    self.function_expr(&m.value);
                }
                ClassMember::PropertyDefinition(p) => {
                    if p.computed {
                        self.expr(p.key);
                    }
                    if let Some(value) = p.value {
                        self.expr(value);
                    }
                }
                ClassMember::StaticBlock(b) => self.stmts(b.body),
                ClassMember::IndexSignature(_) => {}
            }
        }
    }

    // ── Statement walk ───────────────────────────────────────────────────────

    fn stmts(&mut self, stmts: Run<StmtId>) {
        for &stmt in self.view.stmt_list(stmts) {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: StmtId) {
        let view = self.view;
        match &view.stmt(stmt).kind {
            StatementKind::VariableDeclaration(d) => self.var_decl(d),
            StatementKind::FunctionDeclaration(f) => {
                let f = view.fn_decl(*f);
                if let Some(id) = &f.id {
                    self.ident_local(id);
                }
                self.params(f.params);
                self.stmts(f.body.body);
            }
            StatementKind::ClassDeclaration(c) => {
                let c = view.class_decl(*c);
                if let Some(id) = &c.id {
                    self.ident_local(id);
                }
                self.class_body(&c.body);
            }
            StatementKind::ExpressionStatement(s) => self.expr(s.expression),
            StatementKind::ReturnStatement(s) => {
                if let Some(arg) = s.argument {
                    self.expr(arg);
                }
            }
            StatementKind::BlockStatement(s) => self.stmts(s.body),
            StatementKind::IfStatement(s) => {
                self.expr(s.test);
                self.stmt(s.consequent);
                if let Some(alt) = s.alternate {
                    self.stmt(alt);
                }
            }
            StatementKind::ForStatement(s) => {
                match view.opt_for_head(s.init) {
                    Some(ForInit::VariableDeclaration(d)) => self.var_decl(d),
                    Some(ForInit::Expression(e)) => self.expr(*e),
                    None => {}
                }
                if let Some(test) = s.test {
                    self.expr(test);
                }
                if let Some(update) = s.update {
                    self.expr(update);
                }
                self.stmt(s.body);
            }
            StatementKind::ForInStatement(s) => {
                self.for_left(s.left);
                self.expr(s.right);
                self.stmt(s.body);
            }
            StatementKind::ForOfStatement(s) => {
                self.for_left(s.left);
                self.expr(s.right);
                self.stmt(s.body);
            }
            StatementKind::WhileStatement(s) => {
                self.expr(s.test);
                self.stmt(s.body);
            }
            StatementKind::DoWhileStatement(s) => {
                self.stmt(s.body);
                self.expr(s.test);
            }
            // Unreachable in practice: a Svelte `<script>` is Module code, so it is
            // strict and the parser refuses `with` there.
            StatementKind::WithStatement(s) => {
                self.expr(s.object);
                self.stmt(s.body);
            }
            StatementKind::SwitchStatement(s) => {
                self.expr(s.discriminant);
                for case in view.cases(s.cases) {
                    if let Some(test) = case.test {
                        self.expr(test);
                    }
                    self.stmts(case.consequent);
                }
            }
            StatementKind::TryStatement(s) => {
                let s = view.try_stmt(*s);
                self.stmts(s.block.body);
                if let Some(handler) = view.opt_catch(s.handler) {
                    if let Some(param) = &handler.param {
                        self.bind_pattern(param);
                    }
                    self.stmts(handler.body.body);
                }
                if let Some(finalizer) = &s.finalizer {
                    self.stmts(finalizer.body);
                }
            }
            StatementKind::ThrowStatement(s) => self.expr(s.argument),
            StatementKind::LabeledStatement(s) => self.stmt(view.labeled_stmt(*s).body),
            // No reference-bearing children, or refused before emission.
            StatementKind::BreakStatement(_)
            | StatementKind::ContinueStatement(_)
            | StatementKind::EmptyStatement(_)
            | StatementKind::DebuggerStatement(_)
            | StatementKind::ImportDeclaration(_)
            | StatementKind::ExportNamedDeclaration(_)
            | StatementKind::ExportDefaultDeclaration(_)
            | StatementKind::ExportAllDeclaration(_)
            | StatementKind::TSNamespaceExportDeclaration(_)
            | StatementKind::TSImportEqualsDeclaration(_)
            | StatementKind::TSExportAssignment(_)
            | StatementKind::TSTypeAliasDeclaration(_)
            | StatementKind::TSInterfaceDeclaration(_)
            | StatementKind::TSDeclareFunction(_)
            | StatementKind::TSEnumDeclaration(_)
            | StatementKind::TSModuleDeclaration(_) => {}
        }
    }

    fn for_left(&mut self, left: ForLeftId) {
        match self.view.for_left(left) {
            ForInOfLeft::VariableDeclaration(decl) => self.var_decl(decl),
            ForInOfLeft::Pattern(pattern) => self.expr(*pattern),
        }
    }
}
