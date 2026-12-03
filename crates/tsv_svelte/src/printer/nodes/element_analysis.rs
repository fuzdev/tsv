// Element analysis and layout classification for doc building
//
// The analyze/classify half of element doc building: predicates that inspect an
// element's children and source boundaries to decide multiline-ness, boundary
// modes, and the overall layout. The shared types (`BoundaryMode`,
// `ElementLayout`, `ElementKind`, `ElementContext`) live in `element_doc.rs`
// alongside the build half that also consumes them.

use crate::ast::FragmentNode;
use crate::printer::Printer;
use crate::whitespace::{trim_end_collapsible_ws, trim_start_collapsible_ws};
use tsv_lang::doc::arena::DocId;
use tsv_ts::ast::AstView;
use tsv_ts::ast::{Expression, ExpressionKind};

use super::element_doc::{
    BoundaryMode, ElementContext, ElementKind, ElementLayout, ElementParts, MultilineCause,
};
use super::helpers::control_flow_sections;

/// Whether each edge of an element's content is newline-authored.
///
/// Two INDEPENDENT facts, both from the one boundary-authoring question
/// ([`Printer::nodes_boundary_newline`]). They are kept apart because the layout
/// rules read them differently — a block expands on the leading edge alone, while
/// components and inline elements are both-or-neither ([`Self::both`]) — and
/// folding them into a single "does it break" flag hides which rule is in play.
#[derive(Clone, Copy)]
struct BoundaryBreaks {
    /// Source has a newline in the run at the opening boundary
    leading: bool,
    /// Source has a newline in the run at the closing boundary
    trailing: bool,
}

impl BoundaryBreaks {
    /// Both edges newline-authored — the both-or-neither expansion signal.
    ///
    /// A lone leading break is not an expansion signal on its own: hardening the
    /// opening tag on it while leaving the children built inline produces
    /// a third stable form. See [`Printer::compute_element_layout`].
    fn both(self) -> bool {
        self.leading && self.trailing
    }
}

/// Inputs to the [`Printer::compute_multiline_cause`] decision.
///
/// Bundles the per-element flags the predicate reads so they pass by name
/// rather than as positional bools that are easy to misorder at the call site.
/// Built from the same `analyze_element` locals that fill [`ElementContext`],
/// which keeps only the subset its own consumers need (`is_empty` is the one
/// field both carry).
#[derive(Clone, Copy)]
struct MultilineInputs {
    /// Element type classification
    kind: ElementKind,
    /// Whether element has no meaningful content
    is_empty: bool,
    /// Whether each content boundary is newline-authored
    boundary: BoundaryBreaks,
    /// Whether block-flow children force this element multiline, and why —
    /// [`Printer::block_flow_cause`] gated on the element having any.
    /// Cached by `analyze_element` rather than asked here: it is a non-trivial
    /// traversal, and the caller holds the `has_block_flow_children` gate that
    /// decides whether to run it at all.
    block_flow: MultilineCause,
    /// Whether all content children are text nodes
    only_text_content: bool,
}

/// Whether every node here is a `Text` — content whose newlines are word separators, so width
/// alone decides its layout. `compute_multiline_cause` skips the authoring-derived trigger for
/// such content (the `only_text_content` gate), which is why a text-only element authored with
/// boundary air collapses back inline where any other content kind stays expanded. (The answer
/// is invariant under [`Printer::boundary_trimmed`]'s trim anyway — the trim removes only
/// whitespace-only `Text` nodes.)
///
/// It has one reader and needs no mirror predicting what a width-broken element's OUTPUT
/// re-parses as: the tail boundary's space spelling is decided per width at every site, and its
/// newline spelling reads the actual render (the flow probe).
fn content_is_text_only(nodes: &[FragmentNode]) -> bool {
    nodes.iter().all(|n| matches!(n, FragmentNode::Text(_)))
}

impl<'a> Printer<'a> {
    /// Check if an expression has internal break points (ternary, &&, ||, +, etc.)
    ///
    /// Sole consumer: the whitespace-sensitive element builder's simple-content
    /// check (`element_ws_sensitive_doc.rs`) — a `<pre>`/`<textarea>` whose only
    /// child is a single expression tag WITHOUT break points takes the
    /// `>`-dangle hug, while break-capable content uses normal flow so the
    /// expression breaks internally first.
    pub(super) fn expression_has_break_points(view: AstView<'_>, expr: &Expression) -> bool {
        match &expr.kind {
            // Ternary always has break points
            ExpressionKind::ConditionalExpression(_) => true,
            // Binary expressions (includes &&, ||, +, -, etc.) have break points
            ExpressionKind::BinaryExpression(_) => true,
            // Sequence expressions (comma-separated) have break points
            ExpressionKind::SequenceExpression(_) => true,
            // Call expressions with multiple arguments can break
            ExpressionKind::CallExpression(call) => call.arguments.len() > 1,
            // New expressions with multiple arguments can break
            ExpressionKind::NewExpression(new) => new.arguments.len() > 1,
            // Template literals with expressions can break
            ExpressionKind::TemplateLiteral(tpl) => !tpl.expressions.is_empty(),
            // Array/object literals with multiple elements can break
            ExpressionKind::ArrayExpression(arr) => arr.elements.len() > 1,
            ExpressionKind::ObjectExpression(obj) => obj.properties.len() > 1,
            // Assignment expressions have break points
            ExpressionKind::AssignmentExpression(_) => true,
            // Wrapping expressions: check inner
            &ExpressionKind::CommentBoundPair(cast) => {
                Self::expression_has_break_points(view, view.expr(view.comment_pair(cast).inner))
            }
            ExpressionKind::ParenthesizedExpression(paren) => {
                Self::expression_has_break_points(view, view.expr(paren.expression))
            }
            ExpressionKind::TSAsExpression(e) => {
                Self::expression_has_break_points(view, view.expr(e.expression))
            }
            ExpressionKind::TSSatisfiesExpression(e) => {
                Self::expression_has_break_points(view, view.expr(e.expression))
            }
            ExpressionKind::TSNonNullExpression(e) => {
                Self::expression_has_break_points(view, view.expr(e.expression))
            }
            ExpressionKind::TSTypeAssertion(e) => {
                Self::expression_has_break_points(view, view.expr(e.expression))
            }
            ExpressionKind::AwaitExpression(e) => {
                Self::expression_has_break_points(view, view.expr(e.argument))
            }
            ExpressionKind::YieldExpression(e) => e
                .argument
                .as_ref()
                .is_some_and(|a| Self::expression_has_break_points(view, view.expr(*a))),
            // Simple expressions without break points
            ExpressionKind::Literal(_)
            | ExpressionKind::Identifier(_)
            | ExpressionKind::MemberExpression(_)
            | ExpressionKind::PrivateIdentifier(_)
            | ExpressionKind::UnaryExpression(_)
            | ExpressionKind::UpdateExpression(_)
            | ExpressionKind::ArrowFunctionExpression(_)
            | ExpressionKind::FunctionExpression(_)
            | ExpressionKind::ClassExpression(_)
            | ExpressionKind::SpreadElement(_)
            | ExpressionKind::TaggedTemplateExpression(_)
            | ExpressionKind::RegexLiteral(_)
            | ExpressionKind::ThisExpression(_)
            | ExpressionKind::Super(_)
            | ExpressionKind::ObjectPattern(_)
            | ExpressionKind::ArrayPattern(_)
            | ExpressionKind::AssignmentPattern(_)
            | ExpressionKind::RestElement(_)
            | ExpressionKind::TSInstantiationExpression(_)
            | ExpressionKind::TSParameterProperty(_)
            | ExpressionKind::ImportExpression(_)
            | ExpressionKind::MetaProperty(_) => false,
        }
    }

    /// Whether the node at `i` is an HTML block element child (not a component, a `svelte:*`
    /// element or a control-flow block) that owns a block line there — the positional
    /// [`Self::is_block_element_at`] narrowed to regular elements.
    ///
    /// Used to detect when parent elements need multiline formatting due to
    /// block-level children. Components, `svelte:*` elements and control flow blocks don't
    /// trigger this - only actual HTML block elements like `<div>`, `<p>`, etc.
    fn is_block_element_child_at(&self, nodes: &[FragmentNode], i: usize) -> bool {
        matches!(nodes[i], FragmentNode::Element(_)) && self.is_block_element_at(nodes, i)
    }

    /// Whether the element's content is a **`fill` to reflow into** — the thing whose presence
    /// makes the render-free content boundary stop selecting the layout.
    ///
    /// [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
    /// states the rule as "the presence of a `fill` to reflow into, **not the shape of the
    /// separator node**". A fill needs two things, and both are load-bearing:
    ///
    /// - **prose to pack** — a phrase, not a word: the run's [`Printer::prose_words`] maximum
    ///   graded by [`Printer::run_is_prose`], the flow rule's own count, so the two rules cannot
    ///   drift (an NBSP-only node is a separator wearing content's clothing and counts nothing;
    ///   a one-word run is a label whose lines are structure);
    /// - **a whitespace seam to reflow at** — glued content (`<a>{expr}text</a>`) is a single
    ///   unbreakable unit. With nothing to reflow, the boundary is the only signal the author
    ///   has, so it keeps its authored lines — `elements/inline_multiline_nontext`, where
    ///   prettier agrees.
    ///
    /// ⚠️ **A prose-free run reaches no fill answer here, and there is deliberately no third path
    /// for one.** A `{a} {b}` disjunct granting one — a one-line whitespace separator between
    /// two non-text siblings, in a run the author left on one line, on the reading that the author
    /// had put the siblings on one line themselves — cannot change an answer with the readers
    /// unified: this predicate is consulted only by the two
    /// interior-newline arms of [`Self::has_source_breaks_in_content`], and both ask it *of a text
    /// node that carries a newline*. A run that disjunct accepts has none — every newline-bearing
    /// node in it would have had to be prose, and a run with prose already reaches `true` through
    /// the prose path below (a one-line separator is itself a seam, so the seam conjunct is
    /// satisfied whenever the pair test is). So its whole distinct contribution was prose-free runs
    /// in which the arms were false regardless. The rule it stood for is unchanged and still
    /// enforced — a separator's *spelling* may not pick a layout, so space, tab and an
    /// entity-encoded tab are one document
    /// (`elements/inline_separator_tab_prettier_divergence`,
    /// `elements/inline_separator_entity_collapse_prettier_divergence`) — but that equality is
    /// carried by the boundary and separator paths, not by a fill answer for content that has no
    /// fill.
    ///
    /// Both are reached only once the content is ONE run, which is the flow rule's own run
    /// boundary ([`Printer::breaks_inline_run`], reused so the two cannot drift): a **comment**
    /// (its line is authorship — §Comment Position Philosophy), a **control-flow block**, a
    /// **block element**, or an authored **blank line** each end the run, and content holding one
    /// is structured rather than flowed. Skipping that check flattened a `<!-- … -->` and the
    /// text below it onto one line, and deleted an authored blank line — two content-preservation
    /// breaks, not layout choices. The blank-line arm is asked of content texts too, since
    /// `breaks_inline_run` sees a blank only in a whitespace-ONLY node while `modern⏎⏎<Checkbox/>`
    /// carries it in a content text's trailing run — so it asks that text's two EDGES
    /// ([`Printer::text_edge_has_blank`]), the same question the flow rule's own scan
    /// (`Printer::scan_inline_run`) asks, and the two readers of this one answer therefore agree
    /// at every blank.
    ///
    /// ⚠️ **A blank INTERIOR to a text node (`text1⏎⏎text2`) is deliberately not one of them.**
    /// A run is a partition of nodes and cannot be split inside one, so such a blank bounds
    /// nothing — and the fill collapses it, under both formatters. Reading the whole text here
    /// instead (`has_authored_blank_line`) made this arm answer "no fill" for a blank the output
    /// would not contain, so the element went block-style on bytes its own emission erased — a
    /// gate conditioned on what its output destroys, invisible because the expanded form is its
    /// own fixed point through the `boundary.both()` arm above. Pinned by
    /// `elements/content_interior_blank_collapse`, and the same answer
    /// `elements/text_internal_blank_collapse` and
    /// `elements/inline_sibling_newline_interior_blank_prettier_divergence` already gave.
    ///
    /// Because both conjuncts are about the *run*, the answer is independent of the separator's
    /// spelling and of how many siblings the run holds. That is the point: without it a prose
    /// separator (`<Comp /> text1 <Comp />`) and a space one (`<Comp /> <Comp />`) — one document
    /// under Svelte 5's whitespace collapse — reached two different layouts.
    ///
    /// ⚠️ **Every reader of "did the author break this content?" must consult this one answer.**
    /// The predicate *suppresses* a multiline signal: where it holds, an authored newline in the
    /// run belongs to the fill, which reflows it per width. A reader keying on the raw newline
    /// instead re-reads a wrap point as authoring and reports
    /// [`MultilineCause::SourceBreaks`] — and since block-style output emits boundary newlines
    /// the boundary arms honor, the wrong expansion is its own fixed point (where the interior
    /// would instead re-freeze the newline, it is an F1 2-cycle — a live break on real prose
    /// tables before the readers were unified). There are exactly two readers, both in
    /// [`Self::has_source_breaks_in_content`]'s interior scan: the content-text arm and the
    /// whitespace-ONLY-text arm.
    /// The whitespace-only arm covers the shape the other cannot reach: a run whose prose and whose newline live in DIFFERENT nodes
    /// (`<code>a</code>⏎<code>b</code> text1`), where the separator carrying the break holds
    /// nothing but whitespace. Its space twin collapses, so without this arm the two spellings of
    /// one document reach two layouts — `elements/inline_content_flow_collapse_prettier_divergence`
    /// carries the case.
    ///
    /// Takes the already-trimmed content run (the caller shares
    /// [`Printer::boundary_trimmed`]'s trim), so the boundary-trim scan is not repeated per
    /// reader.
    fn content_is_reflowable_fill(&self, run: &[FragmentNode]) -> bool {
        let source = self.source;

        // One run, or nothing to reflow as one — see the doc comment. The two terms partition the
        // question rather than overlap it: `breaks_inline_run` owns the whitespace-only spelling
        // of a blank (and every non-text node that ends a run), `text_edge_blank` the spelling
        // folded into a content text's edge, which is the half the first cannot see.
        if (0..run.len()).any(|i| self.breaks_inline_run(run, i) || self.text_edge_blank(&run[i])) {
            return false;
        }

        // A pair is reflowable when the boundary between them is NOT glued — the whitespace lives on
        // one of the two texts' facing edges, so there is a break point to reflow at. Same predicate
        // the fragment path's glue decisions ask, negated (`Printer::text_glued_before` / `_after`).
        // The glue test leads: it short-circuits on the first unglued pair, where the word count
        // has to reach the run's widest text before it can stop.
        run.windows(2).any(|w| {
            matches!(&w[0], FragmentNode::Text(t) if !Self::text_glued_after(t.raw(source)))
                || matches!(&w[1], FragmentNode::Text(t) if !Self::text_glued_before(t.raw(source)))
        }) && Printer::run_is_prose(self.run_prose_words(run))
    }

    /// Check if element content has source breaks (newlines) that should trigger multiline.
    ///
    /// Only reached for content with a non-text child — the caller
    /// (`compute_multiline_cause`) skips it for text-only content, where newlines are word
    /// separators and width alone decides layout (`<p>\ntext\n</p>` glues when it fits).
    ///
    /// The per-kind logic is the BOUNDARY rule alone:
    /// - **Blocks**: the leading boundary break alone triggers multiline (preserves `<div>\n<span>x</span>\n</div>`)
    /// - **Components / Inline**: require BOTH boundary breaks (both-or-neither)
    ///
    /// The interior scan is kind-independent: an authored newline inside the trimmed content
    /// run counts only where the run has no fill to reflow into — inside a fill it is the
    /// fill's own wrap point, whatever container holds it (the same reason the caller skips
    /// text-only content entirely). Which NODE a one-boundary newline lands in (a
    /// whitespace-only separator in front of an element vs the edge run inside a content text)
    /// is likewise not part of the question: the boundary arms read the fragment edge via
    /// `nodes_boundary_newline` and the interior scan trims a content text's edge runs, so a
    /// one-sided authoring answers by the boundary rule alone
    /// (`elements/boundary_air_one_sided_prettier_divergence`).
    ///
    /// There is deliberately no mirror predicate asking what a width-broken element's OUTPUT
    /// re-parses as (so the tail boundary after such an element could answer in advance what
    /// the next pass would) — a tail boundary's space spelling is
    /// decided per width from the closing tag's own column, and its newline spelling is
    /// layout-keyed at render (the flow probe — [`tsv_lang::doc::DocContext::flow_break_probe`]
    /// / `hold_line_after_broken_flow` — holds the tail's line exactly when the unit actually
    /// rendered multiline) — so no caller has to predict the re-parse and there is no second
    /// copy of these rules to keep in step.
    fn has_source_breaks_in_content(
        &self,
        nodes: &[FragmentNode],
        kind: ElementKind,
        boundary: BoundaryBreaks,
    ) -> bool {
        // Blocks: the leading break alone triggers multiline. A component's both() case is the
        // shared both-or-neither arm below — spelling it here too would be a second copy of one
        // rule.
        if kind.is_block() && boundary.leading {
            return true;
        }

        let source = self.source;

        let Some(run) = Printer::boundary_trimmed(nodes) else {
            return false;
        };

        // Components and inline elements: preserve multiline only when BOTH boundaries are
        // newline-authored (both-or-neither; a block's both() case was consumed by its leading
        // early return above, and every kind continues into the shared interior scan) and
        // there are non-text children.
        // `<a>\n\t{expr}\n</a>` preserves (leading newline + trailing newline).
        // `<a>\n\t{expr} </a>` collapses (trailing space is render-free — not a second break).
        // `<a>\n\t{expr}</a>` collapses (leading newline but no trailing break).
        // `<a>\n  text<span>text</span></a>` collapses (no trailing break).
        // `<span>  \n  {expr}</span>` collapses — but because it has no TRAILING break, not
        // because of the leading spaces: both boundaries route through the same run predicate.
        // A fill ([`Self::content_is_reflowable_fill`]) no longer changes that answer: the
        // boundary is the author's air whatever the content is made of, so `{a} {b}` and
        // `<Comp /> text1 <Comp />` preserve it exactly as glued content does. The fill answer
        // still governs the two INTERIOR arms below — a newline the fill itself wrapped in must
        // not be re-read as authoring — which is the distinction the old boundary conjunct
        // conflated.
        //
        // Both edges come from `nodes_boundary_newline` — the single boundary-authoring
        // question. It is a RUN predicate (does the edge whitespace run contain a newline?),
        // so horizontal whitespace before the newline is not authoring:
        // `<span>␣␣\n␣␣{x}\n</span>` and its mirror `<span>\n{x}␣␣\n␣␣</span>` are the same
        // document and must reach one form. A strict `starts_with('\n')` on the leading edge
        // alone made them settle on two, which is also what prettier's own run-based
        // `startsWithLinebreak`/`endsWithLinebreak` (`^([\t\f\r ]*\n)` / `(\n[\t\f\r ]*)$`)
        // rules out. Pinned by `elements/boundary_newline_padded`.
        //
        // The run is known to hold a non-text child, so the old `has_nontext_content` conjunct
        // here was dead: `compute_multiline_cause` reaches this function only past its `is_empty`
        // return and only when `!only_text_content`, i.e. only when some node is not a `Text` —
        // and the trim above drops whitespace-only *text* alone, so that node is inside `run`.
        // Both boundaries authored — the air is the author's, whatever the content is made of.
        // This is the SAME question the block arm above answers with `boundary.leading`, so
        // asking it identically for the other two kinds is what makes one
        // rule out of three: folding air at an inline element that a component in the identical
        // shape keeps would be a split keyed on the container's classification rather than on anything the
        // rule is about (`<span>` / `<a>` / `<td>` / `<label>` vs `<Comp>` / `<p>`).
        //
        // The conjunct removed here was `!is_fill`, on the reasoning that a run with a whitespace
        // seam has a fill to reflow into and therefore does not need its boundary preserved. That
        // is true of the run's INTERIOR — which is why `is_fill` still suppresses the two
        // interior-newline arms below — but not of the element's own boundary, where a newline is
        // the only air the author can express and prettier preserves it in every shape probed.
        if boundary.both() {
            return true;
        }

        if run.len() <= 1 {
            return false;
        }

        // The one fill answer, computed on the shared trim — consulted only by the two interior
        // arms, and computed only once one can be reached (every boundary-air case above returns
        // before the scan).
        let is_fill = self.content_is_reflowable_fill(run);
        // The run's own content edges — where the ELEMENT's boundary air lives. Not `0` and
        // `run.len() - 1`: `Printer::boundary_trimmed` drops only whitespace-only text, so a
        // HOISTED node (`{@debug}`, `<title>`, `{@const}`, `{#snippet}`) sits at a real index
        // and the text beside it is the effective edge — exactly
        // `blocks/hoisted_boundary_convergence`.
        // The `None` arm (every node hoisted) is inert rather than load-bearing: no hoisted kind
        // is a `Text`, so the scan below never reaches a node to compare these against.
        let content_edges =
            FragmentNode::content_bounds(run).unwrap_or_else(|| (0, run.len().saturating_sub(1)));

        // Check for newlines in content between first and last non-whitespace nodes
        run.iter().enumerate().any(|(idx, n)| {
            let FragmentNode::Text(t) = n else {
                return false;
            };

            let raw = t.raw(source);
            if t.is_collapsible_ws_only {
                // Whitespace-only: the node IS a separator, so its newline is an
                // expansion signal only where there is no fill for the run to reflow into.
                // Inside a fill it is the same newline the fill itself would wrap in, and
                // reading it back as authored is the two-mechanisms-one-newline bug the
                // content-text arm below documents — here with the prose and the break simply
                // living in different nodes. See [`Self::content_is_reflowable_fill`].
                //
                // ⚠️ And never when the separator is a HOISTED EDGE run: the printer deletes it
                // outright ([`Self::is_hoisted_edge_separator`], the same predicate), so reading
                // its newline here expands the element on bytes its own output no longer
                // contains — and the block-style form then injects the boundary air that makes
                // the wrong answer a fixed point. This is the (b) argument below, reaching the
                // separator's own node instead of a content text's edge: the compiler's edge
                // trim, not the fill's.
                !is_fill
                    && t.has_newline()
                    && !self.is_hoisted_edge_separator(run, idx, content_edges)
            } else {
                // Text with content. An NBSP or form feed is content, so every trim below
                // keeps it attached.
                //
                // ⚠️ **Two different reasons trim a text's edge run, and only ONE of them is the
                // fill's** — keeping them apart is the whole of this arm.
                //
                // (a) **The element's own boundary air**, at `content_edges`. A newline there is
                // the boundary question, answered by `boundary.both()` above; letting it reach
                // this interior scan makes a ONE-SIDED boundary expand the element, which
                // `elements/boundary_air_one_sided` pins as collapsing. Unconditional — it has
                // nothing to do with what the content is made of.
                //
                // (b) **An edge facing a SIBLING**, which is the fill's separator: the fill owns
                // it either way, reflowing it to a space when the run fits and to a break when it
                // does not, so its spelling is not the element-expansion signal. Trimming just
                // the fragment-edge sides (the old `is_first_content`/`is_last_content` match)
                // left a middle text's separator run counted, which made `<span><code>a</code>
                // b,⏎<code>c</code></span>` report SourceBreaks: the element went block-style on
                // pass 1, the fill then reflowed that very newline away, and pass 2 — seeing no
                // newline left — collapsed it inline. Two mechanisms reading one newline and
                // answering differently, the same class [`MultilineCause`] closed at the
                // separator-flow site (conformance_prettier_svelte.md §Svelte: Inline content
                // block-style).
                //
                // But (b)'s argument is the FILL's, so it is gated on `is_fill` like every other
                // reader of that answer. Hoisting it out of the guard was invisible while any
                // content text made its run a fill; once a ONE-WORD run became a label with no
                // fill ([`Self::content_is_reflowable_fill`]), the hoist started answering the
                // same physical newline two ways — held in a whitespace-only node, collapsed at
                // a content text's edge — keyed on nothing but which node the parser folded it
                // into. That is the accident the run scan's own blank-line boundary rules out
                // one layer up (`Printer::scan_inline_run`), and prettier holds the newline at
                // both spellings. Pinned by
                // `elements/inline_interior_newline_label_hold_prettier_divergence`.
                //
                // The same argument reaches one step further inside a FILL, where the fill owns
                // the text's interior too: a newline there is one the fill itself wrapped in on a
                // previous pass, so reading it back as an expansion signal is the same
                // two-mechanisms-one-newline bug, merely relocated from the edge run to the
                // middle of a sentence. That is the F1 break the suppression exists to stop —
                // see [`Self::content_is_reflowable_fill`].
                let mut scan = raw;
                if idx == content_edges.0 || is_fill {
                    scan = trim_start_collapsible_ws(scan);
                }
                if idx == content_edges.1 || is_fill {
                    scan = trim_end_collapsible_ws(scan);
                }
                !is_fill && scan.contains('\n')
            }
        })
    }

    /// Analyze an element to compute all formatting-relevant properties.
    ///
    /// Shared by regular and `svelte:*` elements — both project onto [`ElementParts`].
    pub(super) fn analyze_element(
        &self,
        parts: &ElementParts<'_>,
        attr_docs: &[DocId],
    ) -> ElementContext {
        let ElementParts {
            kind,
            can_self_close,
            collapses_child_ws,
            nodes,
            span,
            ..
        } = *parts;

        // Check if self-closing
        let is_self_closing =
            can_self_close && nodes.is_empty() && self.span_was_self_closing(span);

        // Check if empty
        let is_empty = nodes.is_empty() || nodes.iter().all(FragmentNode::is_whitespace_only_text);

        // Source boundary breaks — the same run predicate every other boundary question uses
        // (`nodes_boundary_newline`), not the stricter whitespace-only-node test. The two agree
        // wherever it matters (verified byte-identical over the fixture suite and 1200 real
        // components), and one question wants one predicate. Each edge is asked on its own;
        // the both-or-neither rules combine them via `BoundaryBreaks::both`.
        let boundary = BoundaryBreaks {
            leading: self.nodes_boundary_newline(nodes, true),
            trailing: self.nodes_boundary_newline(nodes, false),
        };

        // Block flow children → whether they force multiline. Computed once here (a non-trivial
        // traversal) and passed in, so the `any()` gate deciding whether to run it at all sits
        // beside it rather than inside `compute_multiline_cause`.
        let has_block_flow_children = nodes.iter().any(super::helpers::is_control_flow_block);
        let block_flow = if has_block_flow_children {
            self.block_flow_cause(nodes)
        } else {
            MultilineCause::None
        };

        // Any attribute doc that will_break (forces attr group break)
        let has_multiline_attr = attr_docs.iter().any(|&doc| self.d().will_break(doc));

        // Check if all content children are text nodes (no elements, expressions, blocks)
        let only_text_content = !is_empty && content_is_text_only(nodes);

        // The multiline decision. A whitespace-collapsing container (`<table>`, `<select>`, …)
        // with content always lays out block-style: its inter-sibling whitespace is render-free
        // (the compiler removes it), so the children sit one-per-line with the space trimmed, the
        // same block-style stance every other render-free boundary takes. `build_content_element_doc`
        // reads `collapses_child_ws` off the same `parts` to build that trimmed one-per-line content.
        // That is a property of the tag, not of the authoring, so it is `Structural`.
        let multiline = if collapses_child_ws && !is_empty {
            MultilineCause::Structural
        } else {
            self.compute_multiline_cause(
                nodes,
                MultilineInputs {
                    kind,
                    is_empty,
                    boundary,
                    block_flow,
                    only_text_content,
                },
            )
        };

        ElementContext {
            is_self_closing,
            is_empty,
            multiline,
            has_multiline_attr,
        }
    }

    /// Compute whether children need multiline formatting, and why.
    ///
    /// Every **structural** trigger is tested before the authoring-derived one, so an element
    /// that would go multiline regardless of its source newlines reports
    /// [`MultilineCause::Structural`] even when it also happens to be authored across lines. That
    /// ordering is what makes the cause meaningful to read — see [`MultilineCause`]. It is
    /// otherwise inert: every arm answers the same "multiline", so the *fact* is order-independent.
    fn compute_multiline_cause(
        &self,
        nodes: &[FragmentNode],
        inputs: MultilineInputs,
    ) -> MultilineCause {
        let MultilineInputs {
            kind,
            is_empty,
            boundary,
            block_flow,
            only_text_content,
        } = inputs;

        if is_empty {
            return MultilineCause::None;
        }

        // A block element child beside any other non-whitespace child — a second block element,
        // or mixed content — is prettier's `forceBreakContent`, the element-side twin of
        // `fragment_should_force_break_content` with a block-ELEMENT trigger only (a
        // control-flow block alone does not break an element). Every node that is not a block
        // element or whitespace is the non-block half — a tag, a comment, a declaration, and EVERY
        // control-flow block, the `{#await}` and a glued `{#snippet}` included, not only the three
        // whose own expansion already makes the element multiline (`has_any_expanding_blocks`).
        // The layout must not read a signal its own output rewrites: an element this rule let
        // through is multiline only by its authored line breaks (`SourceBreaks`), and those are
        // what its output writes. With the `{#await}` left out, a `<b>` too wide for its line
        // holding `<div …>{y}</div>{#await p}x{/await}` built collapsible on pass 1 and printed
        // the `{#await}` hugging `</div>` on the content line; pass 2 read that output's boundary
        // newlines as authored, built the multiline layout and gave the block element its own
        // line, splitting the two (and the same for the `{#await}`-first order, in a block
        // parent too, whose sibling rule below reads only a block AFTER a breakable sibling).
        // Asked by position: a nested `<script>` / `<style>` that keeps its glue lays out as a
        // glued inline element (`Printer::is_glued_raw_text_element`), so it forces the element
        // open only through its own body's breaks, never as a block child.
        if (0..nodes.len()).any(|i| self.is_block_element_child_at(nodes, i))
            && nodes
                .iter()
                .filter(|n| !n.is_whitespace_only_text())
                .nth(1)
                .is_some()
        {
            return MultilineCause::Structural;
        }

        // A declaration that owns its own line is the same kind of child as a block element
        // here — its line is a break the content must have room for, so the element lays out
        // block-style rather than collapsing the declaration onto its neighbour. A LONE
        // declaration counts too (`Printer::has_own_line_declaration`): its boundaries are not
        // content, so it is not glued and the element still goes block-style.
        if self.has_own_line_declaration(nodes) {
            return MultilineCause::Structural;
        }

        // Elements with expanding blocks (if/each/key, or those inside await) always expand to
        // block-style multiline — inline elements too, not just block. The expanding block forces
        // block-style layout in `build_collapsible_element_doc` regardless; matching the multiline
        // decision here so the children are *built* multiline (one node per line) keeps the
        // expanding block from overshooting printWidth when authored compactly (it would otherwise
        // flow inline). Note: await blocks alone do NOT force expansion.
        if super::helpers::has_any_expanding_blocks(self.svelte, nodes) {
            return MultilineCause::Structural;
        }

        // await/snippet (which don't force-expand on their own) still go multiline when they
        // follow a sibling, so their body-drop matches if/each (via the multiline path) and
        // the sibling-`>` dangle / block-on-own-line separation resolves in one pass.
        if kind.is_block() && super::helpers::has_control_flow_after_sibling(nodes) {
            return MultilineCause::Structural;
        }

        // Block flow forces multiline — by structure (the last structural trigger), or by the
        // sections' authored line breaks (the first authoring-derived one). One traversal yields
        // either answer, so it sits at the seam between the two groups.
        if block_flow.is_multiline() {
            return block_flow;
        }

        // The authoring-derived trigger, skipped for text-only content — whitespace newlines
        // between text words collapse to spaces, so the group mechanism decides layout on
        // whether the joined text fits inline. Every newline reading inside it shares one
        // [`Self::content_is_reflowable_fill`] answer: see the predicate's warning.
        if !only_text_content && self.has_source_breaks_in_content(nodes, kind, boundary) {
            return MultilineCause::SourceBreaks;
        }

        MultilineCause::None
    }

    /// Whether the element's control-flow children make it multiline, and why — the block-flow
    /// half of [`MultilineCause`], answered the way each block reads its own sections.
    ///
    /// - [`MultilineCause::Structural`] — some section is forced open by its **content**
    ///   ([`Self::block_sections_force_break`]): the block breaks its body however that body is
    ///   authored, so reformatting cannot change the answer.
    /// - [`MultilineCause::SourceBreaks`] — otherwise, some section's boundary is
    ///   newline-authored ([`Self::is_inline_fragment`]). That is the block's own authoring, and
    ///   the block-style output of every other cause prints exactly those section breaks — an
    ///   `{#await}` glued to its section whose content breaks for width, or inside a child
    ///   element, prints them on the first pass — so it is the authoring-derived cause.
    ///
    /// ⚠️ The split is what the sibling-`>` dangle reads ([`PreparedElement::gt_dangle_boundary`]):
    /// a Structural element keeps its `>`, a SourceBreaks one sheds it like its width-broken
    /// twin. Answering Structural from the section breaks would key the role on a signal the
    /// dangle's own output writes: a one-line `<b>{#await p}…{/await}</b>{#if c}…` would shed its
    /// `>` on the first pass, and the second pass would read the printed section breaks and take
    /// it back. Whether the element is multiline at all is the same either way.
    /// See conformance_prettier_svelte.md §Svelte: Blocks (Sibling `>` dangle).
    ///
    /// [`PreparedElement::gt_dangle_boundary`]: super::element_doc::PreparedElement::gt_dangle_boundary
    fn block_flow_cause(&self, nodes: &[FragmentNode]) -> MultilineCause {
        if self.block_sections_force_break(nodes) {
            return MultilineCause::Structural;
        }
        let authored_section_break = nodes.iter().any(|n| {
            control_flow_sections(n)
                .into_iter()
                .flatten()
                .any(|f| !self.is_inline_fragment(*f))
        });
        if authored_section_break {
            MultilineCause::SourceBreaks
        } else {
            MultilineCause::None
        }
    }

    /// Whether a section of a control-flow block in `nodes` is forced open by its own content —
    /// the block builder's content test ([`Self::fragment_should_force_break_content`], which its
    /// `fragment_inline_authored` asks beside the boundary spelling), so the element and the
    /// block read one section the same way.
    ///
    /// The block is transparent all the way down its own sections: a section holding a block is
    /// read through to that block's sections, recursively, since a forced body there forces the
    /// section around it open too. The walk stops at an element — [`control_flow_sections`] is
    /// empty for one — whose content is that element's own structure, answered by its own
    /// analysis.
    fn block_sections_force_break(&self, nodes: &[FragmentNode]) -> bool {
        nodes.iter().any(|n| {
            control_flow_sections(n).into_iter().flatten().any(|f| {
                let nodes = self.svelte.nodes(f.nodes);
                self.fragment_should_force_break_content(nodes)
                    || self.block_sections_force_break(nodes)
            })
        })
    }

    /// Compute element layout from analyzed context
    pub(super) fn compute_element_layout(
        &self,
        parts: &ElementParts<'_>,
        ctx: &ElementContext,
    ) -> ElementLayout {
        if parts.is_void || ctx.is_self_closing {
            return if parts.is_void {
                ElementLayout::Void
            } else {
                ElementLayout::SelfClosing
            };
        }

        if ctx.is_empty {
            return ElementLayout::Empty;
        }

        // Determine the boundary mode.
        //
        // Content that goes multiline lays out block-style — both tags intact, content on its own
        // indented lines — never with a dangled delimiter. Content-boundary whitespace is
        // render-free under Svelte 5 (start/end-of-tag whitespace is removed at compile), so its
        // spelling must not decide the tags' layout; if it did, the render-identical authorings
        // of one document would each settle on a different stable form. (Whether the element is
        // multiline AT ALL is a different question, which a both-boundary newline does decide —
        // the Tier-2 air request `has_source_breaks_in_content` honors.)
        //
        // So the boundary run does not enter this decision at all: multiline-ness is the whole
        // question. `Hard` is exactly the multiline case; every inline case is `Soft`, whose
        // softlines reproduce the glued form flat and break block-style when the content doesn't
        // fit. A glued authoring and a spaced one therefore build the identical doc — which is why
        // there is no separate hug mode (the boundary run is trimmed either way), and why a source
        // break at just ONE boundary is not an expansion signal on its own: the rule is
        // both-or-neither (`has_source_breaks_in_content`). A lone leading break hardening the
        // opening while the children stay built inline would produce a third stable form (broken
        // tags, children still flowing on one line).
        //
        // `<pre>`/`<textarea>` are dispatched to `build_whitespace_sensitive_element_doc` before
        // any of this — there boundary whitespace IS render-significant and the dangle is
        // mandatory. See conformance_prettier_svelte.md §Svelte: Inline content block-style.
        let mode = if ctx.multiline.is_multiline() {
            BoundaryMode::Hard
        } else {
            BoundaryMode::Soft
        };

        ElementLayout::WithContent(mode)
    }
}
