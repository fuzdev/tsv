// The format entry points, the root driver (lifted-run and tail-respell rewrites), and
// root-fragment printing.

use super::nodes::AttrGaps;
use super::{
    FrozenSections, HoistedComments, HoistedSection, PrintOrder, Printer, RootPart, lifted_runs,
    nodes, push_char_reference, root_sections,
    section_order::{Form, print_in_its_language},
    text,
};
#[cfg(feature = "_internal_comment_check")]
use crate::ast::SvelteView;
use crate::ast::{self, FragmentNode};
use smallvec::SmallVec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::{DocArena, DocId};
use tsv_lang::printing::LineBreaks;
use tsv_lang::{EmbedContext, Span};

/// Format a Svelte AST back to source code
pub(crate) fn format_svelte(parsed: ast::ParsedSvelteRef<'_>, source: &str) -> String {
    let arena = DocArena::for_source(source);
    format_svelte_in(parsed, source, &arena)
}

/// Format a Svelte AST into a caller-provided doc arena (the reuse path).
pub(crate) fn format_svelte_in(
    parsed: ast::ParsedSvelteRef<'_>,
    source: &str,
    arena: &DocArena,
) -> String {
    print_in_its_language(parsed.root, |form| {
        let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
        format_root(
            parsed,
            source,
            line_breaks,
            arena,
            TailRespell::Allow,
            LiftRuns::Allow,
            Known::form(form),
        )
    })
}

/// [`format_svelte_in`] over a document the caller folded ahead of the parse: the line
/// verdict comes from the fold's own pass (`LineBreaks::of_folded`), not a second walk.
pub(crate) fn format_svelte_folded_in(
    parsed: ast::ParsedSvelteRef<'_>,
    folded: &tsv_lang::printing::FoldedSource<'_>,
    arena: &DocArena,
) -> String {
    print_in_its_language(parsed.root, |form| {
        let line_breaks = LineBreaks::of_folded(folded, arena.take_line_breaks_scratch());
        format_root(
            parsed,
            folded.text(),
            line_breaks,
            arena,
            TailRespell::Allow,
            LiftRuns::Allow,
            Known::form(form),
        )
    })
}

/// Whether [`format_root`] may respell the template tail ([`format_respelled_tail`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum TailRespell {
    /// The entry points: respell when `Printer::template_tail_respell` asks for it.
    Allow,
    /// The respelled source: its tail ends in the reference's `;`, so it never asks again.
    Respelled,
    /// The respelled source did not parse, so the original prints unrespelled.
    Declined,
}

/// Whether [`format_root`] may move the component's mid-template lifted runs out of the
/// template ([`format_lifted_runs`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum LiftRuns {
    /// The entry points: rewrite when `Printer::lifted_runs_source` asks for it.
    Allow,
    /// A rewritten source (or a respelling of a source that had nothing to lift): no run sits
    /// between template nodes any more, so it never asks again.
    Lifted,
    /// The rewritten source did not parse, so the original prints with its runs in place.
    Declined,
}

/// What a caller of [`format_root`] already knows about the document it hands over.
struct Known {
    /// The form it prints in.
    form: Form,
    /// Its sections' freeze verdicts, which a rewrite carries over from the original: it moves
    /// sections past the comments a directive is read off.
    frozen: Option<FrozenSections>,
    /// Its comment classification ([`Printer::hoisted_comments`]).
    sections: Option<HoistedComments>,
}

impl Known {
    fn form(form: Form) -> Self {
        Self {
            form,
            frozen: None,
            sections: None,
        }
    }

    fn rewritten(form: Form, frozen: FrozenSections) -> Self {
        Self {
            form,
            frozen: Some(frozen),
            sections: None,
        }
    }
}

/// The shared body of the two: build the printer on its line table, register the
/// document's comments, print the root, and write a BOM ahead of a leading content U+FEFF
/// (`tsv_lang::printing::encode_leading_zwnbsp`) — or, for a document with a hoisted section
/// written between template nodes, format the rewritten source that joins the neighbours
/// ([`format_lifted_runs`]); or, for a document whose template tail the reorder would expose
/// to the parse's end-of-document trim, the respelled source ([`format_respelled_tail`]).
fn format_root<'a>(
    parsed: ast::ParsedSvelteRef<'a>,
    source: &'a str,
    line_breaks: LineBreaks<'a>,
    arena: &'a DocArena,
    tail: TailRespell,
    lift: LiftRuns,
    known: Known,
) -> String {
    debug_assert!(
        !source.contains('\r'),
        "a format entry point takes CR-folded text (`tsv_lang::printing::normalize_carriage_returns`)"
    );
    // The printer's comment VIEW (`tsv_lang::merge_nestled_block_comments`). Two facts are
    // this array's own: it serves both this printer and every TEMPLATE island it constructs
    // (`ts_inputs` hands it over), so one merge here reaches every `{expr}` — a `<script>`
    // body is the exception, building its own island-local environment (`build_program_doc`);
    // and it also holds Svelte's in-tag comments, which the merge declines, since prettier's
    // rule is a JS-parse postprocess and its own Svelte printer drops those outright, so
    // there is no oracle for them either way.
    let root = parsed.root;
    let comments =
        tsv_lang::merge_nestled_block_comments(source, parsed.view.ts().comments(root.comments));

    // The template printer deliberately leaves `EmbedContext::printer_owns_line` at its
    // default: after an island's closing `}` the rest of the line is this printer's markup,
    // so a `//` an island defers past its own doc would come out as page text. What carries
    // that to every island is the FIELD's default polarity, not a spread convention — the
    // recipes rebase on two different bases (`..self.embed` for the heads, a fresh
    // `EmbedContext::default()` in `build_unprefixed_value_doc`), and only both being false
    // makes them agree. `<script>` claims ownership by name instead (`script_style.rs`).
    let mut printer = Printer::with_line_breaks(
        arena,
        source,
        &comments,
        parsed.view,
        root.dialect,
        EmbedContext::default(),
        line_breaks,
    );
    let Form {
        order,
        keeps_spelling,
    } = known.form;
    printer.keeps_language_spelling = keeps_spelling;
    printer
        .nested_raw_text_nesting
        .set(root.nested_raw_text_nesting);
    // Which fragment content edges are line-box edges — asked by the nested `<script>` /
    // `<style>` glue, and indexed before anything reads it.
    printer.index_fragment_edges(root);

    // Which fragment comments travel with which section: asked once per document and shared by
    // the lifted-run rewrite, the tail respell and the print — a caller that already classified
    // this document hands its answer in.
    let sections = known
        .sections
        .unwrap_or_else(|| printer.hoisted_comments(root));
    // Which sections a directive freezes — a caller that rewrote the document hands in the
    // original's answer, since the rewrite moves sections past comments (`frozen_sections`).
    let frozen = known
        .frozen
        .unwrap_or_else(|| printer.frozen_sections(root));

    // Asked ahead of everything the print does, the ledger included — and ahead of the tail
    // respell, since moving a run can change which text ends the template: a document with a
    // lifted run between template nodes is formatted from the rewritten source instead.
    match lift {
        LiftRuns::Allow => {
            if let Some(lifted) = printer.lifted_runs_source(root, &sections, order) {
                drop(printer.into_string()); // parks the line-break scratch
                let known = Known {
                    form: known.form,
                    frozen: Some(frozen),
                    sections: Some(sections),
                };
                return format_lifted_runs(parsed, source, &lifted, arena, tail, known);
            }
        }
        LiftRuns::Lifted => debug_assert!(
            printer.lifted_runs_source(root, &sections, order).is_none(),
            "a lifted source must not ask to be lifted again"
        ),
        LiftRuns::Declined => {}
    }

    // A document whose template tail must be respelled is formatted from the respelled source
    // instead.
    match tail {
        TailRespell::Allow => {
            if let Some((at, ch)) = printer.template_tail_respell(root, &sections, order) {
                drop(printer.into_string()); // parks the line-break scratch
                let lift = match lift {
                    LiftRuns::Declined => LiftRuns::Declined,
                    LiftRuns::Allow | LiftRuns::Lifted => LiftRuns::Lifted,
                };
                let known = Known::rewritten(known.form, frozen);
                return format_respelled_tail(parsed, source, at, ch, arena, lift, known);
            }
        }
        TailRespell::Respelled => debug_assert!(
            printer
                .template_tail_respell(root, &sections, order)
                .is_none(),
            "a respelled template tail must not ask to be respelled again"
        ),
        TailRespell::Declined => {}
    }

    // The print-once comment ledger's expectation for this document (diagnostic; see
    // `tsv_lang::comment_ledger`). `Root.comments` is the `<script>` + template-expression
    // JS comments (a run of the TypeScript half), registered as MERGED — the list the printers
    // emit; the `<style>` island registers its own through `tsv_css`. The template's
    // `<!-- -->` (`FragmentNode::Comment`) comments are AST nodes rather than detached, so
    // they register by span through a recursive fragment walk — hoisted section comments
    // included, since they still live in `Root.fragment.nodes` (see `print_root`).
    #[cfg(feature = "_internal_comment_check")]
    {
        tsv_lang::comment_ledger::register_parsed(source, &comments);
        let mut html_comment_spans = Vec::new();
        collect_html_comment_spans(parsed.view, root.fragment, &mut html_comment_spans);
        tsv_lang::comment_ledger::register_parsed_spans(source, html_comment_spans);
    }

    printer.print_root(root, &sections, frozen, order);
    // A content U+FEFF at output byte 0 needs a BOM ahead of it, or the next read strips it.
    tsv_lang::printing::encode_leading_zwnbsp(printer.into_string())
}

/// Format `source` with its character at byte `at` (`ch`, the template's last content
/// character — see `Printer::template_tail_respell`) spelled as an uppercase-hex character
/// reference (`&#xA0;`).
///
/// The respell is made in the SOURCE, ahead of the parse, so the layout measures the text the
/// output holds: the reference is wider than the character, and a line filled around the raw
/// character and substituted afterwards could overrun the print width and re-wrap on the next
/// pass. The respelled source renders the same (Svelte decodes the reference back to `ch`, and
/// at `at` the character was not yet at the end of the document), and the respelled text ends in
/// `;`, so the second format never asks again.
///
/// The respelled source differs from a source that parsed only by a character reference in
/// template text, so its parse is expected to fail only on the size limit (`Error`'s
/// `SourceTooLarge`), which the few added bytes can cross — nothing proves that. Whatever the
/// failure, the original is then printed unrespelled.
fn format_respelled_tail(
    parsed: ast::ParsedSvelteRef<'_>,
    source: &str,
    at: usize,
    ch: char,
    arena: &DocArena,
    lift: LiftRuns,
    known: Known,
) -> String {
    let mut respelled = String::with_capacity(source.len() + 10);
    respelled.push_str(&source[..at]);
    push_char_reference(&mut respelled, ch);
    respelled.push_str(&source[at + ch.len_utf8()..]);

    match crate::__private::parse_in_dialect(&respelled, parsed.root.dialect) {
        Ok(respelled_root) => {
            let line_breaks = LineBreaks::new(&respelled, arena.take_line_breaks_scratch());
            format_root(
                (&respelled_root).into(),
                &respelled,
                line_breaks,
                arena,
                TailRespell::Respelled,
                lift,
                known,
            )
        }
        Err(_) => {
            let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
            format_root(
                parsed,
                source,
                line_breaks,
                arena,
                TailRespell::Declined,
                lift,
                known,
            )
        }
    }
}

/// Format `lifted` — `source` rewritten in the output's layout (`Printer::lifted_runs_source`)
/// — in its place.
///
/// The rewrite writes every section run where the output prints it, so it holds its comments in
/// the output's order and classifies them as the output's own next pass does; there is nothing
/// left to check it against. The one thing it cannot carry is a section's freeze: a directive
/// is read off what stands above the section, which the rewrite changes, so the original's
/// verdict goes along with it, beside the form whose order the rewrite wrote the runs in. The
/// rewrite only moves source text and respells whitespace between two template nodes, so its
/// parse is expected to fail only on the size limit (`Error`'s `SourceTooLarge`), which the few
/// added line breaks can cross — nothing proves that. Whatever the failure, the original is then
/// printed with its runs where they stand, by the classification of its comments in `known`.
fn format_lifted_runs(
    parsed: ast::ParsedSvelteRef<'_>,
    source: &str,
    lifted: &str,
    arena: &DocArena,
    tail: TailRespell,
    known: Known,
) -> String {
    match crate::__private::parse_in_dialect(lifted, parsed.root.dialect) {
        Ok(lifted_root) => {
            let line_breaks = LineBreaks::new(lifted, arena.take_line_breaks_scratch());
            format_root(
                (&lifted_root).into(),
                lifted,
                line_breaks,
                arena,
                tail,
                LiftRuns::Lifted,
                Known {
                    sections: None,
                    ..known
                },
            )
        }
        Err(_) => {
            let line_breaks = LineBreaks::new(source, arena.take_line_breaks_scratch());
            format_root(
                parsed,
                source,
                line_breaks,
                arena,
                tail,
                LiftRuns::Declined,
                known,
            )
        }
    }
}

/// Collect the spans of every `<!-- -->` (`FragmentNode::Comment`) in a fragment, recursing
/// into every nested fragment (elements, special elements, and the `{#if}` / `{#each}` /
/// `{#await}` / `{#key}` / `{#snippet}` block bodies). The print-once comment ledger reads
/// only the span, so no `HtmlComment` need be manufactured into a `Comment`.
#[cfg(feature = "_internal_comment_check")]
fn collect_html_comment_spans(view: SvelteView<'_>, fragment: ast::Fragment, out: &mut Vec<Span>) {
    for node in view.nodes(fragment.nodes) {
        match node {
            FragmentNode::Comment(comment) => out.push(comment.span),
            FragmentNode::Element(el) => collect_html_comment_spans(view, el.fragment, out),
            FragmentNode::SpecialElement(el) => collect_html_comment_spans(view, el.fragment, out),
            FragmentNode::IfBlock(block) => {
                collect_html_comment_spans(view, block.consequent, out);
                if let Some(alternate) = block.alternate {
                    collect_html_comment_spans(view, alternate, out);
                }
            }
            FragmentNode::EachBlock(block) => {
                collect_html_comment_spans(view, block.body, out);
                if let Some(fallback) = block.fallback {
                    collect_html_comment_spans(view, fallback, out);
                }
            }
            FragmentNode::AwaitBlock(block) => {
                if let Some(pending) = block.pending {
                    collect_html_comment_spans(view, pending, out);
                }
                if let Some(then) = block.then {
                    collect_html_comment_spans(view, then, out);
                }
                if let Some(catch) = block.catch {
                    collect_html_comment_spans(view, catch, out);
                }
            }
            FragmentNode::KeyBlock(block) => collect_html_comment_spans(view, block.fragment, out),
            FragmentNode::SnippetBlock(block) => collect_html_comment_spans(view, block.body, out),
            _ => {}
        }
    }
}

impl<'a> Printer<'a> {
    /// The character to respell as a reference so the template's last text survives the
    /// reorder, as `(byte offset in the source, character)` — or `None`, the common case.
    ///
    /// Svelte's `parse` trims the END of the document with JavaScript's `trimEnd()`, whose class
    /// holds characters its compiler renders everywhere else
    /// ([`crate::whitespace::is_end_trimmed_content`]) — U+00A0, U+FEFF, U+2028, the form feed.
    /// At the end of the source they are already gone (the parse dropped them), so a text node
    /// ending in one was followed by something. When that something is a hoisted section (or a
    /// comment travelling with one) and no section prints below the template, the reorder
    /// makes the text the document's end, and the next read would delete its last
    /// character — a render change. Spelled as a character reference it decodes to the same text,
    /// and its `;` is what the trim stops at.
    ///
    /// Read off the parsed text node (its own `raw`, trailing collapsible whitespace aside),
    /// never off source bytes past it. A `prettier-ignore`-frozen node answers the same: the
    /// move is tsv's, so the respell completes it.
    fn template_tail_respell(
        &self,
        root: &ast::Root,
        sections: &HoistedComments,
        order: PrintOrder,
    ) -> Option<(usize, char)> {
        if order.below_template(root).is_some() {
            return None;
        }
        let nodes = self.svelte.nodes(root.fragment.nodes);
        let mut tail = None;
        for (i, node) in nodes.iter().enumerate().rev() {
            match node {
                FragmentNode::Text(t) if t.is_collapsible_ws_only => {}
                FragmentNode::Comment(_) => {}
                FragmentNode::Text(t) => {
                    tail = Some((i, t));
                    break;
                }
                _ => return None,
            }
        }
        let (idx, text) = tail?;
        let content = crate::whitespace::trim_end_collapsible_ws(text.raw(self.source));
        let ch = content.chars().next_back()?;
        if !crate::whitespace::is_end_trimmed_content(ch) {
            return None;
        }
        // A comment after the text either travels with a hoisted section (and prints above the
        // template) or stays in the template, where it ends the document instead of the text.
        let is_comment = |i: usize| matches!(nodes[i], FragmentNode::Comment(_));
        if (idx + 1..nodes.len()).any(is_comment) {
            let travels = sections.travelling(nodes.len());
            if (idx + 1..nodes.len()).any(|i| is_comment(i) && !travels[i]) {
                return None;
            }
        }
        Some((
            text.raw_span.start as usize + content.len() - ch.len_utf8(),
            ch,
        ))
    }

    /// Format a Svelte Root node
    ///
    /// Orchestrates formatting of the four main sections of a .svelte file:
    /// 1. Module script: `<script context="module">`
    /// 2. Instance script: `<script>`
    /// 3. Template: The HTML/Svelte template
    /// 4. Style: `<style>`
    ///
    /// Sections are separated by blank lines, in the canonical order above but where that would
    /// change the language Svelte reads the component in ([`super::section_order`]).
    /// Comments travel with the section they immediately precede in source order — and a
    /// `#endregion` marker directly after a section travels below it
    /// ([`Self::region_end_trails`]).
    fn print_root(
        &mut self,
        root: &ast::Root,
        sections: &HoistedComments,
        frozen: FrozenSections,
        order: PrintOrder,
    ) {
        // Sections are lifted off the fragment and printed at canonical positions, but a
        // `format-ignore` range's verbatim slice is raw source and would re-emit any that sits
        // inside it — see `build_ignore_range_doc`.
        let hoisted: SmallVec<[Span; 4]> = root_sections(root)
            .into_iter()
            .filter_map(|(span, _)| span)
            .collect();

        // Non-template comments are skipped during fragment printing
        let mut printed_comment_indices: Vec<usize> = Vec::new();
        for section in &sections.0 {
            printed_comment_indices.extend(&section.leading);
            printed_comment_indices.extend(section.trail);
        }

        // The comment run that ends the fragment prints as the leading run of the section
        // below the template (`Self::template_trailing_comments`).
        let template_trailing = self.template_trailing_comments(root, sections, order);
        printed_comment_indices.extend(&template_trailing);
        let below_template = order.below_template(root);

        let mut has_previous_part = false;
        for part in order.0 {
            match part {
                RootPart::Section(section) => {
                    let Some(span) = section.span_in(root) else {
                        continue;
                    };
                    if has_previous_part {
                        self.write("\n"); // Blank line between sections
                    }
                    if below_template == Some(section)
                        && self
                            .print_comment_run(&template_trailing, root.fragment)
                            .is_some()
                    {
                        // The run stands off the section's own leading run (or the tag) by a
                        // blank line — the section blank it earned as template content, which is
                        // also where the second pass would put it.
                        self.write("\n");
                    }
                    let comments = &sections[section];
                    self.print_section_comments(&comments.leading, root.fragment, span.start);
                    if frozen[section.slot()] {
                        self.write_verbatim_span(span);
                        self.write("\n");
                    } else {
                        self.print_section(root, section);
                    }
                    self.print_region_end_trail(comments.trail, root.fragment, span.end);
                }
                RootPart::Template => {
                    if !self.has_template_content(root.fragment, &printed_comment_indices) {
                        continue;
                    }
                    if has_previous_part {
                        self.write("\n"); // Blank line between sections
                    }
                    self.print_root_fragment(root.fragment, &printed_comment_indices, &hoisted);
                    self.write("\n"); // Template needs explicit newline
                }
            }
            has_previous_part = true;
        }
    }

    /// Print one hoisted section's own element, the comments around it aside.
    fn print_section(&mut self, root: &ast::Root, section: HoistedSection) {
        match section {
            HoistedSection::Options => {
                if let Some(options) = &root.options {
                    self.print_svelte_options(options);
                }
            }
            HoistedSection::ModuleScript => {
                if let Some(script) = &root.module {
                    self.print_script(script);
                }
            }
            HoistedSection::InstanceScript => {
                if let Some(script) = &root.instance {
                    self.print_script(script);
                }
            }
            HoistedSection::Style => {
                if let Some(style) = &root.css {
                    self.print_style(style);
                }
            }
        }
    }

    /// Whether the fragment holds anything to print once the comments printed with a section
    /// (`printed_comment_indices`) are taken out of it.
    fn has_template_content(
        &self,
        fragment: ast::Fragment,
        printed_comment_indices: &[usize],
    ) -> bool {
        self.svelte
            .nodes(fragment.nodes)
            .iter()
            .enumerate()
            .any(|(i, node)| {
                !printed_comment_indices.contains(&i)
                    && !matches!(node, FragmentNode::Text(text) if text.is_collapsible_ws_only)
            })
    }

    /// Format the `<svelte:options ... />` tag, always in the self-closing form.
    ///
    /// Hoisted out of the fragment and printed here at its canonical position, so it is the
    /// one tag head outside the element pipeline — but its attribute list is read by the
    /// ordinary `read_attribute` like any other, comments included, so it goes through the
    /// same [`Printer::push_attrs_with_comments`] the pipeline uses. Doc-based from there on,
    /// for width-aware wrapping.
    fn print_svelte_options(&mut self, options: &ast::SvelteOptions) {
        let d = self.d();
        // Built before the empty check, not after: the attribute list can be empty and still
        // carry comments (`<svelte:options /* c */ />`), and an early return keyed on
        // `attributes.is_empty()` deletes them — the comment-blind alternate arm, at the one
        // tag whose head is printed from here rather than from the element pipeline.
        let attributes = self.svelte.attributes(options.attributes);
        let mut parts: DocBuf = DocBuf::with_capacity(attributes.len() * 2);
        self.push_attrs_with_comments(
            &mut parts,
            attributes,
            d.line(),
            AttrGaps {
                first_range_start: options.name_end,
                open_tag_end: options.open_tag_end,
                // Nothing here is synthesized: `<svelte:options>` has no `this` binding, so
                // every attribute in the window is in `attributes`.
                claimed: None,
            },
            false,
        );
        if parts.is_empty() {
            self.write("<svelte:options />\n");
            return;
        }

        let attrs = d.concat(&parts);
        // A comment's own break counts the same as an attribute value's — both are reasons
        // the head cannot stay on one line — so the question is asked of the assembled list.
        let has_multiline = d.will_break(attrs);
        let attr_indent = d.indent(attrs);
        let line = d.line();
        let inner = d.concat(&[d.text("<svelte:options"), attr_indent, line, d.text("/>")]);

        let group = if has_multiline {
            d.group_break(inner)
        } else {
            d.group(inner)
        };

        self.render_doc_immediate(group);
        self.write("\n");
    }

    /// Render the whole template fragment through the same doc-based content path the
    /// elements use — the root is **not special**.
    ///
    /// Prettier prints the root markup with the same `printChildren` as element children,
    /// just inside a force-broken `group([…, hardline])`. [`Printer::build_nodes_doc_multiline`]
    /// *is* that force-broken layout, so the root's sibling separation, blank-line handling,
    /// block hugging, and the inline-element `>`-fold all come from the shared builder. Three
    /// root-only concerns are handled around that call:
    ///
    /// - **Boundary trim (B1):** the template content is the span of `fragment.nodes` from the
    ///   first to the last node that isn't a section comment printed with its section
    ///   (`skip_indices`) and isn't leading/trailing Unicode-whitespace-only text. Prettier trims
    ///   the fragment boundary with a Unicode `trim()`, so a leading nbsp-only node (content
    ///   mid-template) is dropped here. Section comments are *usually* boundary-contiguous, but a
    ///   section sitting mid-template leaves one interior; those are dropped by the segmentation
    ///   loop below (they are already printed with their hoisted section).
    /// - **Single-line inline runs (B4):** a `{x}{#if c}…{/if}` run with no newline must
    ///   *inner-break* a long body, not drop it — the load-bearing discriminator the element
    ///   path does not apply. [`Self::mark_root_inline_run_blocks`] marks those blocks so the
    ///   shared builder builds them in inline context (see `root_inline_run_block_starts`).
    /// - **`format-ignore` ranges (B6):** `<!-- format-ignore-start -->` … `-end` is a
    ///   *root-only* directive (it does not activate inside an element), so the content is
    ///   split at top-level ranges: each range emits its source verbatim up to its end marker,
    ///   and the surrounding segments go through the shared builder — the end marker heading the
    ///   segment after it, glued to the slice ([`Printer::build_range_tail_doc`]). (Single-node
    ///   `format-ignore` is handled by the shared builder itself.)
    fn print_root_fragment(
        &mut self,
        fragment: ast::Fragment,
        skip_indices: &[usize],
        hoisted: &[Span],
    ) {
        // Effective template range: drop section comments (`skip_indices`) and collapsible-ws-only
        // boundary text. Both kinds only occur at the boundaries, so the kept content is a
        // contiguous slice.
        //
        // ⚠️ The class is `is_collapsible_ws` (the parser's precomputed `is_collapsible_ws_only`
        // flag, keyed on `raw`), NOT `str::trim` (the Unicode `White_Space` property, which is
        // wider). The root fragment is a fragment like any other, so it owes the same rule every
        // element boundary follows: the trim stops at content. `str::trim`
        // deleted a root-boundary NBSP — content the compiler keeps (`regex_not_whitespace` =
        // `/[^ \t\r\n]/` matches U+00A0, so the node is not whitespace-only and survives:
        // `\u{a0}<div>block</div>` compiles to `<!---->\u{a0}<div>…`). prettier deletes it too,
        // so only the compiler oracle sees it — `svelte/elements/root_leading_nbsp_prettier_divergence`.
        let skippable = |i: usize, n: &FragmentNode| {
            skip_indices.contains(&i)
                || matches!(n, FragmentNode::Text(t) if t.is_collapsible_ws_only)
        };
        let all_nodes = self.svelte.nodes(fragment.nodes);
        let Some(start) = all_nodes
            .iter()
            .enumerate()
            .position(|(i, n)| !skippable(i, n))
        else {
            return;
        };
        // `rposition` finds at least `start`, so the fallback never triggers (panic-free).
        let end = all_nodes
            .iter()
            .enumerate()
            .rposition(|(i, n)| !skippable(i, n))
            .unwrap_or(start);
        let nodes = &all_nodes[start..=end];

        // Mark single-line-run control-flow blocks so the shared builder inner-breaks them (B4).
        self.mark_root_inline_run_blocks(nodes);

        // The ranges are paired over the whole fragment; the slice drops only whitespace text and
        // section comments, and a range marker is never a section comment (it pins itself to the
        // template), so every marker is in the slice and the pairing is the slice's own.
        let ranges = self.ignore_ranges(fragment);
        debug_assert!(
            skip_indices.iter().all(|&k| ranges.markers[k].is_none()),
            "a range marker never travels with a section"
        );

        // Split at `format-ignore` ranges and at interior section comments (both rare); most
        // templates are one segment.
        let mut out: DocBuf = DocBuf::new();
        let mut seg_start = 0;
        // Whether the segment starting at `seg_start` is a range's tail — headed by its end
        // marker, and so glued to the frozen slice before it (`build_range_tail_doc`).
        let mut seg_is_range_tail = false;
        let mut i = 0;
        while i < nodes.len() {
            // A comment printed with its (hoisted) section — `skip_indices` indexes the full
            // `fragment.nodes`, so offset by `start`. These are *usually* boundary-contiguous
            // (trimmed away by `start`/`end`), but a `<script>`/`<style>`/`<svelte:options>`
            // sitting **mid-template** (template content on both sides) leaves its comment
            // interior to the slice. Drop it here so the shared builder doesn't re-emit it as
            // template content (it is already printed with its section). The gap is re-bridged
            // with `hoisted_comment_separator`.
            if skip_indices.contains(&(start + i)) {
                if nodes[seg_start..i]
                    .iter()
                    .any(|n| !n.is_whitespace_only_text())
                {
                    out.push(self.build_segment_doc(&nodes[seg_start..i], seg_is_range_tail));
                    // TODO: this bridge still reads the hoisted comment's follower through
                    // `hoisted_comment_separator`, which answers adjacency with a hardline — a
                    // rendered space between two glued neighbours. It is reachable only when the
                    // lifted-runs rewrite declines (`LiftRuns::Declined`: the rewritten source
                    // fails to parse, in practice only past the size limit), since the rewrite
                    // otherwise takes every mid-template section and its comments out of the
                    // template. The range tail answers the same question by letting the shared
                    // builder lay out the gap (`build_range_tail_doc`); this one needs its own
                    // fixture cycle.
                    if let Some(sep) = self.hoisted_comment_separator(nodes, i) {
                        out.push(sep);
                    }
                }
                seg_is_range_tail = false;
                seg_start = i + 1;
                i += 1;
                continue;
            }
            if let Some(range_end) = ranges.end_of(start + i).map(|end| end - start) {
                // Segment up to and including the start comment (it prints normally).
                out.push(self.build_segment_doc(&nodes[seg_start..=i], seg_is_range_tail));
                // Verbatim source from just after the start comment up to the end comment —
                // emit the slice as a span, no allocation.
                let raw_start = nodes[i].span().end;
                let raw_end = nodes[range_end].span().start;
                out.push(self.build_ignore_range_doc(Span::new(raw_start, raw_end), hoisted));
                // The end comment heads the next segment rather than ending the slice, so the
                // shared builder lays out the whitespace after it — the only bytes of the range's
                // boundary that are the printer's — exactly as it does after any comment.
                seg_start = range_end;
                seg_is_range_tail = true;
                i = range_end + 1;
                continue;
            }
            i += 1;
        }
        if seg_start < nodes.len() {
            out.push(self.build_segment_doc(&nodes[seg_start..], seg_is_range_tail));
        }

        if !out.is_empty() {
            let doc = self.d().concat(&out);
            self.render_doc_immediate(doc);
        }
    }

    /// One root segment's doc: a range's tail ([`Printer::build_range_tail_doc`]) when its end
    /// marker heads it, else the shared multiline builder.
    fn build_segment_doc(&self, nodes: &[FragmentNode], range_tail: bool) -> DocId {
        if range_tail {
            self.build_range_tail_doc(nodes)
        } else {
            self.build_nodes_doc_multiline(nodes)
        }
    }

    /// The verbatim doc for a `format-ignore` range slice, with every **hoisted section** cut out.
    ///
    /// A `<script>` / `<style>` / `<svelte:options>` written inside the range is not a fragment
    /// node — it is lifted onto [`ast::Root`] and printed at its canonical position — but
    /// this slice is *raw source* between the two markers, which still holds its bytes. Emitting
    /// them verbatim prints the section **twice**, and the result is not a valid component:
    /// tsv's own parser rejects it (`Duplicate instance script found` / `Duplicate style tag
    /// found` / ``A component can only have one `<svelte:options>` element``). So the slice
    /// is emitted as the pieces *between* the hoisted spans. Prettier drops the section from
    /// its own ignored range the same way; the range freezes template formatting, it does not
    /// pin a section's position.
    ///
    /// The cuts are [`lifted_runs::range_cuts`]'s — the source rewrite that joins the neighbours
    /// of a section lifted out from between template nodes makes the same ones — and each takes
    /// the sections with the whitespace around them, leaving the one run of the author's that
    /// best separates the neighbours: source `</div>⏎⏎<script>…</script>⏎⏎<p>` ends at
    /// `</div>⏎⏎<p>`, and `{a} <script>…</script>{b}` at `{a} {b}`, since the section renders
    /// nothing where it was written and the space is all that separates the two. A glued cut
    /// whose two texts would join into a character reference neither spelled writes the first
    /// character after it as a reference instead (`x&amp` + `;y` → `x&amp&#x3B;y`,
    /// [`lifted_runs::RangeCut::respell`]) — the one byte of the slice's text the cut changes.
    fn build_ignore_range_doc(&self, span: Span, hoisted: &[Span]) -> DocId {
        let mut sections: SmallVec<[Span; 4]> = hoisted
            .iter()
            .copied()
            .filter(|h| span.contains(*h))
            .collect();
        if sections.is_empty() {
            return self.source_span_covering_comments_doc(span);
        }
        // `hoisted` is in canonical print order (options, module, instance, style), which is not
        // source order — the pieces must be emitted in source order.
        sections.sort_unstable_by_key(|s| s.start);

        let mut parts: DocBuf = DocBuf::new();
        let mut cursor = span.start;
        for cut in lifted_runs::range_cuts(self.source, span.start, &sections) {
            if cut.removed.start > cursor {
                parts.push(
                    self.source_span_covering_comments_doc(Span::new(cursor, cut.removed.start)),
                );
            }
            match cut.seam {
                lifted_runs::RangeSeam::Kept(seam) => {
                    parts.push(self.source_span_covering_comments_doc(seam));
                }
                lifted_runs::RangeSeam::Space => parts.push(self.d().text(" ")),
                lifted_runs::RangeSeam::Glued => {}
            }
            // The text after the cut would complete a reference with the text before it.
            if let Some(ch) = cut.respell {
                let mut reference = String::new();
                push_char_reference(&mut reference, ch);
                parts.push(self.d().text_pooled(&reference));
            }
            cursor = cut.resume();
        }
        if cursor < span.end {
            parts.push(self.source_span_covering_comments_doc(Span::new(cursor, span.end)));
        }
        self.d().concat(&parts)
    }

    /// Mark control-flow blocks in **single-line** root inline runs (`{x}{#if c}…{/if}` with no
    /// newline) so [`Printer::build_nodes_doc_multiline`] builds them in inline context — see
    /// [`Printer::root_inline_run_block_starts`]. A *multi-line* run (its content text spans
    /// source lines) keeps the multiline layout, so its blocks are left unmarked. Span-keyed,
    /// so only root-level run blocks are affected.
    fn mark_root_inline_run_blocks(&self, nodes: &[FragmentNode]) {
        let mut marks = self.root_inline_run_block_starts.borrow_mut();
        marks.clear();
        let mut i = 0;
        while i < nodes.len() {
            let (run_end, qualifies) = self.detect_root_inline_run(nodes, i);
            if qualifies {
                let run = &nodes[i..=run_end];
                let multiline = run
                    .iter()
                    .any(|n| matches!(n, FragmentNode::Text(t) if t.has_newline()));
                if !multiline {
                    for n in run {
                        if nodes::is_control_flow_block(n) {
                            marks.insert(n.span().start);
                        }
                    }
                }
            }
            // A refused walk refuses every later start inside it too (see
            // `detect_root_inline_run`), so the next search starts past it.
            i = run_end + 1;
        }
    }

    /// The separator bridging a mid-template hoisted-section comment the root segmentation
    /// dropped, before the next segment: the whitespace immediately following the comment (which
    /// the next segment's boundary trim would otherwise drop). A blank line → `literalline` (the
    /// un-indented blank) + `hardline`; a single newline / adjacency → `hardline`. `None` when
    /// nothing follows.
    ///
    /// "Immediately following" is the whole rule, so the blank is read off the next node's
    /// **leading** whitespace run ([`text::has_leading_blank_line`]) rather than its text as a
    /// whole. A total newline count answers a different question and fabricates: trailing text
    /// that merely spans two lines (`-->⏎text1⏎text2`) reaches 2 newlines without the author
    /// writing a blank, and a blank *inside* that text (`-->⏎text1⏎⏎text2`) belongs to the text —
    /// relaying it here would relocate the author's blank onto the seam.
    fn hoisted_comment_separator(
        &self,
        nodes: &[FragmentNode],
        comment_idx: usize,
    ) -> Option<DocId> {
        if comment_idx + 1 >= nodes.len() {
            return None;
        }
        let d = self.d();
        let blank = matches!(
            &nodes[comment_idx + 1],
            FragmentNode::Text(t) if text::has_leading_blank_line(t.raw(self.source))
        );
        Some(if blank {
            d.concat(&[d.literalline(), d.hardline()])
        } else {
            d.hardline()
        })
    }

    /// Detect a "root inline run" starting at `start_idx` in the root fragment.
    ///
    /// A run is a maximal span-adjacent (no whitespace gap in source) sequence that
    /// contains at least one control-flow block **and** at least one content-text or
    /// inline node — e.g. `text{#if}…{/if}text`, `{#each}…{/each}text`, `{x}{#if}…`,
    /// or several chained together. The run renders through the element-content path
    /// (`build_nodes_doc_multiline`) so a directly-adjacent block hugs its text/inline
    /// neighbors (matching prettier and the inside-an-element layout) instead of the
    /// per-node root printer forcing a newline around the block (which would inject
    /// render-significant whitespace — a no-whitespace boundary must never gain a space).
    ///
    /// The walk starts at content text, an inline node, or a control-flow block, and
    /// breaks on whitespace-only text, a non-adjacent node, or any other node (block
    /// element, comment, `{@const}`/`{@debug}`, `{const}`/`{let}`). A content-text node
    /// bridges across the boundary (its content hugs, its own internal/edge newlines
    /// become line breaks in the multiline layout). Lone blocks and pure-inline (no control-flow)
    /// sequences are refused, keeping the per-node path's behavior for them.
    ///
    /// Returns the walk's last participating index (inclusive) and whether `start_idx..=end`
    /// is a qualifying run. A refusal holds for every later start up to that end: each walks
    /// to the same break (the break is a fact about a node and its predecessor, not the
    /// start) over a subset of the nodes, so it lacks whatever this walk lacked — the caller
    /// resumes past it rather than re-walking a long adjacent run once per node (quadratic
    /// in a root-level `{a}{b}{c}…` line).
    fn detect_root_inline_run(&self, nodes: &[FragmentNode], start_idx: usize) -> (usize, bool) {
        let is_content_text =
            |n: &FragmentNode| matches!(n, FragmentNode::Text(t) if !t.is_collapsible_ws_only);

        // The start must be a node that can participate in a run.
        let start = &nodes[start_idx];
        if !(is_content_text(start)
            || self.is_inline_run_node(start)
            || nodes::is_control_flow_block(start))
        {
            return (start_idx, false);
        }

        let mut last_idx = start_idx;
        let mut has_control_flow = nodes::is_control_flow_block(start);
        let mut has_content_or_inline = is_content_text(start) || self.is_inline_run_node(start);

        for j in (start_idx + 1)..nodes.len() {
            tsv_lang::fanout_probe::predicate();
            // Must be directly adjacent (no whitespace gap in source).
            if nodes[j - 1].span().end != nodes[j].span().start {
                break;
            }

            let node = &nodes[j];
            if let FragmentNode::Text(text) = node {
                // Whitespace-only text separates runs (intentional separation).
                if text.is_collapsible_ws_only {
                    break;
                }
                last_idx = j;
                has_content_or_inline = true;
            } else if nodes::is_control_flow_block(node) {
                last_idx = j;
                has_control_flow = true;
            } else if self.is_inline_run_node(node) {
                last_idx = j;
                has_content_or_inline = true;
            } else {
                // Block element, comment, `{@const}`/`{@debug}`, etc. end the run.
                break;
            }
        }

        // Only route runs that genuinely need hugging: a control-flow block plus an
        // adjacent content-text/inline node. A lone block (`last_idx == start_idx`) or a
        // pure-inline / pure-block sequence keeps the per-node path's existing behavior.
        (
            last_idx,
            has_control_flow && has_content_or_inline && last_idx > start_idx,
        )
    }

    /// Check if a fragment node can participate in an inline run (as start or intermediate node).
    fn is_inline_run_node(&self, node: &FragmentNode) -> bool {
        match node {
            FragmentNode::ExpressionTag(_)
            | FragmentNode::HtmlTag(_)
            | FragmentNode::RenderTag(_) => true,
            FragmentNode::Element(el) => !self.is_block_element(el),
            FragmentNode::SpecialElement(el) => !el.kind.is_block(),
            _ => false,
        }
    }
}
