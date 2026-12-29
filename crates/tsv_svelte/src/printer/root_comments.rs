// Format-ignore directive tests, section freeze verdicts, the ignore-range pairing, and
// hoisted-comment classification and printing.

use super::node_slice::NodeSliceAddr;
use super::{
    CommentScan, FrozenSections, HoistedComments, HoistedSection, IgnoreRanges, PrintOrder,
    Printer, range_marker, root_sections, text,
};
use crate::ast::{self, FragmentNode, SvelteView};
use smallvec::SmallVec;
use tsv_lang::{
    Comment, Span, is_format_ignore_directive, is_honored_format_ignore, is_region_end_marker,
};

impl<'a> Printer<'a> {
    /// Whether the gap `[start, end)` holds a directive that honors — the one freeze
    /// question the Svelte printer asks, in both of the shapes it has:
    ///
    /// - the **value head**: the `{`→value gap of a braced expression (a directive value,
    ///   an expression tag), the Svelte instance of the delimiter-owned head that `tsv_ts`
    ///   spells `Printer::value_head_frozen_span`. Freezes the whole value; the `}` that
    ///   closes it stays parent-owned.
    /// - **Rule A**: a function-binding sequence's inter-operand gap. Freezes the
    ///   FOLLOWING operand; the `,` stays parent-owned. The same rule `tsv_ts`'s sequence
    ///   printer applies — the bind value has its own operand loop only because Svelte
    ///   prints the pair bare.
    ///
    /// Both callers slice their own span from the `bool`, so unlike `tsv_ts` there is
    /// nothing for a per-rule name to carry; each call site names its rule in a comment
    /// instead of behind a hollow wrapper.
    ///
    /// It also decides the gap's **layout**, which is not a second question: an honored
    /// directive takes the broken block form, so the emitter never pulls it flush against
    /// the `{`, where it would be inert and the freeze would be lost on the second pass
    /// (the `{…}` instance of the declaration-header rule; see
    /// docs/conformance_prettier_ignore.md §Format-ignore directive).
    ///
    /// **In-source axis** — an honored directive is never owned, so the axes coincide, but
    /// naming the physical one keeps directive recognition a single deliberate question (as
    /// `tsv_ts`'s `member_gap_frozen` does). Opens on the document-level flag: every braced
    /// value in every component asks it.
    pub(in crate::printer) fn honored_directive_in_gap(&self, start: u32, end: u32) -> bool {
        self.has_format_ignore
            && self
                .comments_in_source_between(start, end)
                .any(|c| self.is_honored_directive(c))
    }

    /// Whether comment `c` is a format-ignore directive that HONORS — `tsv_ts`'s
    /// `Printer::is_honored_directive` against this document. The freeze tests ask it
    /// through [`Self::honored_directive_in_gap`]; an emitter asks it directly when a
    /// comment's own layout depends on the answer, because an honored directive must keep
    /// the line the author gave it — gluing the following construct onto that line makes the
    /// placement inert, and the freeze would be lost on the next pass.
    ///
    /// Carries the document-level `has_format_ignore` gate, so a directive-free component
    /// (≈ every component) pays one predicted branch instead of the content compare.
    pub(in crate::printer) fn is_honored_directive(&self, c: &Comment) -> bool {
        // The document start is 0, the component's own: every JS comment this printer asks
        // about sits in a template island — an expression tag, an attribute or directive
        // value, a block head, `{@const}` — which always has markup or its own `{` ahead of
        // it on its line, so no floor past the host's start could change an answer. (A
        // `<script>` body's directives are its program's, asked by `tsv_ts` from the
        // program's own start.)
        self.has_format_ignore && is_honored_format_ignore(self.source, c, 0)
    }

    /// Whether a section is frozen: the fragment node nearest above it (whitespace aside) is a
    /// `<!-- format-ignore -->` (or `prettier-ignore`) directive, with no other hoisted
    /// section (`hoisted`) between the two.
    ///
    /// The "no other section between" is the point: a section is not a fragment node, so the
    /// node nearest above a section can sit above ANOTHER section too, and a directive there
    /// belongs to that one (`<!-- prettier-ignore -->⏎<script module>…</script>⏎<script>…`
    /// freezes the module script alone). The nearest NODE rather than the section's travelling
    /// run, because a directive inside a `format-ignore` range never travels (the range prints
    /// it where it stands) and still freezes the section below it.
    fn section_is_frozen(&self, fragment: ast::Fragment, section: Span, hoisted: &[Span]) -> bool {
        let nodes = self.svelte.nodes(fragment.nodes);
        let above = nodes.partition_point(|n| n.span().end <= section.start);
        let Some(FragmentNode::Comment(comment)) = nodes[..above]
            .iter()
            .rev()
            .find(|n| !n.is_whitespace_only_text())
        else {
            return false;
        };
        is_format_ignore_directive(comment.content(self.source))
            && !hoisted
                .iter()
                .any(|h| comment.span.end <= h.start && h.end <= section.start)
    }

    /// Every section's freeze verdict ([`Self::section_is_frozen`]) — `<svelte:options>`
    /// takes none, since it always prints normalized.
    pub(super) fn frozen_sections(&self, root: &ast::Root) -> FrozenSections {
        // Only a root fragment comment freezes a section: with none, none is frozen.
        if !self.root_has_comment(root) {
            return [false; 4];
        }
        let hoisted: SmallVec<[Span; 4]> = root_sections(root)
            .into_iter()
            .filter_map(|(span, _)| span)
            .collect();
        root_sections(root).map(|(span, section)| {
            section != HoistedSection::Options
                && span.is_some_and(|span| self.section_is_frozen(root.fragment, span, &hoisted))
        })
    }

    /// Whether the root fragment holds a comment node — the one thing that can travel with a
    /// hoisted section ([`Self::hoisted_comments`]) or freeze one ([`Self::frozen_sections`]).
    fn root_has_comment(&self, root: &ast::Root) -> bool {
        self.svelte
            .nodes(root.fragment.nodes)
            .iter()
            .any(|n| matches!(n, FragmentNode::Comment(_)))
    }

    /// The root fragment's [`IgnoreRanges`], paired on first ask and kept for the document —
    /// every reader asks of the one root this printer formats.
    pub(super) fn ignore_ranges(&self, root_fragment: ast::Fragment) -> &IgnoreRanges {
        let ranges = self.ignore_ranges.get_or_init(|| {
            IgnoreRanges::new(
                self.svelte,
                self.svelte.nodes(root_fragment.nodes),
                self.source,
            )
        });
        debug_assert_eq!(
            ranges.nodes_addr,
            NodeSliceAddr::of(self.svelte, self.svelte.nodes(root_fragment.nodes)),
            "the ignore ranges pair one root fragment per printer"
        );
        ranges
    }

    /// Classify which section a fragment comment should travel with during
    /// canonical reordering. Each comment attaches to the nearest section
    /// that follows it in source order.
    ///
    /// Two things pin a comment to the template: a real node between it and every section (it
    /// leads that node, not a section), and a **format-ignore range marker** — see
    /// [`range_marker`]'s role in the scan below.
    fn classify_fragment_comment(
        comment: &ast::HtmlComment,
        comment_idx: usize,
        root: &ast::Root,
        scan: &CommentScan<'_>,
    ) -> Option<HoistedSection> {
        // format-ignore-start/end mark ranges within the template —
        // they must stay in the fragment so the range preservation logic sees them
        if scan.ranges.markers[comment_idx].is_some() {
            return None;
        }

        // A comment INSIDE a frozen range is already emitted by the range's verbatim slice, so
        // hoisting it prints it twice. The barrier below cannot see this on its own: when the
        // *section* is inside the range too, its start precedes the closing marker and wins the
        // nearest-start contest.
        if scan.ranges.contains(comment_idx) {
            return None;
        }

        let comment_end = comment.span.end;

        // The first thing after the comment that pins it to the template: a real node (the
        // comment leads *it*), or a range marker.
        //
        // A marker is a BARRIER, not a skippable comment. Hoisting across one moves the comment
        // into or out of a frozen region — a reorder prettier does not make — and when the
        // comment sits INSIDE the range it is printed twice, since the fragment emits the whole
        // range verbatim while the section emits the comment again. Ordinary comments are still
        // skipped: a run of them all lead the same section.
        let mut nearest: Option<(u32, Option<HoistedSection>)> =
            scan.next_barrier[comment_idx].map(|barrier| (barrier, None));

        // Every root section competes on the same rule — the nearest start after the comment
        // wins. One loop over the shared [`root_sections`] table rather than four copies of
        // the comparison: the copies differ only in which field and which variant, which is
        // exactly the pair a copy-paste edit gets wrong silently.
        for (span, section) in root_sections(root) {
            let Some(start) = span.map(|s| s.start) else {
                continue;
            };
            if start >= comment_end && nearest.as_ref().is_none_or(|(p, _)| start < *p) {
                nearest = Some((start, Some(section)));
            }
        }

        nearest.and_then(|(_, section)| section)
    }

    /// Each hoisted section's region-end trail CANDIDATE ([`HoistedSection::ALL`] order):
    /// the fragment index of the first comment after the section's end, with nothing but
    /// whitespace between, spelled as a region end ([`is_region_end_marker`]) — or `None`.
    ///
    /// Comments travel with the section they precede ([`Self::classify_fragment_comment`]),
    /// so a comment after the last hoisted section — or one followed by template content —
    /// normally stays in the template, and after the canonical reorder it prints on the far
    /// side of whatever moved. A `#endregion` is the one comment whose meaning is BOUND to the
    /// block above it (an editor folds `#region` … `#endregion` as a pair), so it travels
    /// below the section it closes instead. prettier-plugin-svelte's rule (its
    /// `extractRegionEndTrailAfterHoistedEnd`), asked the plugin's way — of each hoisted END,
    /// not of each comment, so a document's template comments pay nothing for it. The one
    /// byte the two readings differ on is the form feed: the plugin's whitespace gate is
    /// `[\t\n\f\r ]`, [`crate::whitespace::is_collapsible_ws`] deliberately lacks `\f`.
    ///
    /// A candidate only: the plugin's precedence is its evaluation order, and `print_root`
    /// applies it against the classification. A `#endregion` that a FOLLOWING `<script>` or
    /// `<style>` claims as its leading comment (`</script>⏎<!-- #endregion -->⏎<style>`)
    /// leads that section, since the plugin's embed pass takes those comments before the
    /// trail is extracted; a following `<svelte:options>` claims its comment AFTER the
    /// extraction, so there the trail wins (`</style>⏎<!-- #endregion -->⏎<svelte:options />`
    /// keeps the marker below the style). So a candidate is confirmed only when it classifies
    /// to the template (`None`) or to [`HoistedSection::Options`]. Range markers and comments
    /// inside a frozen range are excluded for the same reasons the leading classification
    /// excludes them.
    fn region_end_trails(&self, root: &ast::Root) -> [Option<usize>; 4] {
        let nodes = self.svelte.nodes(root.fragment.nodes);
        let bytes = self.source.as_bytes();
        root_sections(root).map(|(span, _)| {
            let end = span?.end as usize;
            // The fragment holds no node of the section itself, so the first node at or past
            // its end is its successor; step over the whitespace text between them.
            let first = nodes.partition_point(|n| (n.span().start as usize) < end);
            let (idx, node) = nodes[first..]
                .iter()
                .enumerate()
                .find(|(_, n)| !n.is_whitespace_only_text())
                .map(|(k, n)| (first + k, n))?;
            let FragmentNode::Comment(comment) = node else {
                return None;
            };
            let start = comment.span.start as usize;
            (bytes[end..start]
                .iter()
                .all(|&b| crate::whitespace::is_collapsible_ws(b))
                && is_region_end_marker(comment.content(self.source))
                && range_marker(comment, self.source).is_none()
                && !self.ignore_ranges(root.fragment).contains(idx))
            .then_some(idx)
        })
    }

    /// The comment at fragment index `idx` — the one resolution of a classified comment index.
    /// Only comment indices are classified to a section, so `None` is an invariant violation:
    /// asserted under the fixture suite, skipped (never a panic — this is the shipped printer)
    /// in a release build.
    pub(super) fn fragment_comment<'f>(
        view: SvelteView<'f>,
        fragment: ast::Fragment,
        idx: usize,
    ) -> Option<&'f ast::HtmlComment> {
        let comment = match &view.nodes(fragment.nodes)[idx] {
            FragmentNode::Comment(comment) => Some(comment),
            _ => None,
        };
        debug_assert!(comment.is_some(), "only comment indices are classified");
        comment
    }

    /// Print one hoisted-section comment on its own line: the author's blank line between
    /// `prev_end` (the previous comment, or the section's closing tag for a region-end trail)
    /// and the comment survives, then the comment, then the line break. The one emitter behind
    /// every comment a section prints around itself.
    fn print_comment_line(&mut self, comment: &ast::HtmlComment, prev_end: Option<u32>) {
        if let Some(end) = prev_end
            && text::has_authored_blank_line(
                &self.source[end as usize..comment.span.start as usize],
            )
        {
            self.write("\n");
        }
        self.print_comment(comment);
        self.write("\n");
    }

    /// Print a run of hoisted-section comments, each through [`Self::print_comment_line`].
    /// Returns the last comment's end, `None` when the run is empty.
    pub(super) fn print_comment_run(
        &mut self,
        comment_indices: &[usize],
        fragment: ast::Fragment,
    ) -> Option<u32> {
        let mut prev_end: Option<u32> = None;
        for &i in comment_indices {
            let Some(comment) = Self::fragment_comment(self.svelte, fragment, i) else {
                continue;
            };
            self.print_comment_line(comment, prev_end);
            prev_end = Some(comment.span.end);
        }
        prev_end
    }

    /// Print a section's region-end trail ([`Self::region_end_trails`]) below the section:
    /// the author's blank line between the closing tag and the marker survives (prettier
    /// keeps it too), then the comment on its own line.
    pub(super) fn print_region_end_trail(
        &mut self,
        trail: Option<usize>,
        fragment: ast::Fragment,
        section_end: u32,
    ) {
        if let Some(idx) = trail
            && let Some(comment) = Self::fragment_comment(self.svelte, fragment, idx)
        {
            self.print_comment_line(comment, Some(section_end));
        }
    }

    /// Print section-attached comments and preserve authorial blank lines.
    /// Returns true if any comments were printed.
    ///
    /// Both blank questions ask [`text::has_authored_blank_line`], the RUN scan, because neither
    /// gap is guaranteed whitespace-only: a `format-ignore` range marker classifies
    /// to the template while [`Self::classify_fragment_comment`] skips *every*
    /// comment when it looks for the nearest real node, so a marker can sit between two section
    /// comments — or between the last one and its section. A newline *total* would read that
    /// marker's two bracketing newlines as an authored blank and invent one.
    ///
    /// TODO: the marker only lands in those gaps because a section comment is hoisted **past**
    /// the range boundary in the first place — a reorder prettier does not make, and one that
    /// double-prints a comment written INSIDE the range (the fragment emits the range verbatim
    /// while the section emits the comment again). Classifying a comment separated from its
    /// section by a range marker as `Template` would fix the reorder, the double-print, and
    /// make these gaps whitespace-only again; it needs its own fixture cycle.
    pub(super) fn print_section_comments(
        &mut self,
        comment_indices: &[usize],
        fragment: ast::Fragment,
        section_start: u32,
    ) -> bool {
        let Some(last_end) = self.print_comment_run(comment_indices, fragment) else {
            return false;
        };
        // Preserve authorial blank line between last comment and section
        let between = &self.source[last_end as usize..section_start as usize];
        if text::has_authored_blank_line(between) {
            self.write("\n");
        }
        true
    }

    /// The fragment comments each hoisted section carries with it through the reorder: the
    /// run written directly above it, and its region-end trail. A region-end trail candidate is
    /// confirmed against the classification (the plugin's precedence — see
    /// [`Self::region_end_trails`]); each candidate names one section and each section at most
    /// one candidate, so a confirmed trail is written exactly once.
    pub(super) fn hoisted_comments(&self, root: &ast::Root) -> HoistedComments {
        // Only a root fragment comment travels: with none, no section carries one.
        if !self.root_has_comment(root) {
            return HoistedComments::default();
        }
        let trails = self.region_end_trails(root);
        let mut sections = HoistedComments::default();
        let scan = CommentScan::new(
            self.svelte,
            root.fragment,
            self.ignore_ranges(root.fragment),
        );

        for (i, node) in self.svelte.nodes(root.fragment.nodes).iter().enumerate() {
            if let FragmentNode::Comment(comment) = node {
                let section = Self::classify_fragment_comment(comment, i, root, &scan);
                if matches!(section, None | Some(HoistedSection::Options))
                    && let Some(k) = trails.iter().position(|&trail| trail == Some(i))
                {
                    debug_assert!(sections.0[k].trail.is_none());
                    sections.0[k].trail = Some(i);
                    continue;
                }
                if let Some(section) = section {
                    sections[section].leading.push(i);
                }
            }
        }
        sections
    }

    /// The comment run that ENDS the fragment — comments after the last real template node,
    /// with nothing but whitespace between them and the end — when a section prints below
    /// the template (the `<style>`, or a script in a [`PrintOrder`] led by the template), as
    /// fragment indices in source order. Printed as that section's leading run
    /// rather than as template content, for one fixed point: printed at the template's end,
    /// that run sits directly above the section in the OUTPUT, so the next pass reads it as
    /// the section's leading comments (that is what a comment above a section is) and inserts the
    /// section blank above it — a second pass that differs from the first.
    /// prettier-plugin-svelte converges on that second form too, so it is the one pass prints.
    /// A region-end trail is stepped over (it is the section's own, already placed); a range
    /// marker or a comment inside a frozen range ends the run, since moving either would move
    /// the freeze.
    pub(super) fn template_trailing_comments(
        &self,
        root: &ast::Root,
        sections: &HoistedComments,
        order: PrintOrder,
    ) -> Vec<usize> {
        let mut run: Vec<usize> = Vec::new();
        if order.below_template(root).is_none() {
            return run;
        }
        let nodes = self.svelte.nodes(root.fragment.nodes);
        let travels = sections.travelling(nodes.len());
        for (i, node) in nodes.iter().enumerate().rev() {
            match node {
                FragmentNode::Text(t) if t.is_collapsible_ws_only => {}
                FragmentNode::Comment(_) if sections.0.iter().any(|s| s.trail == Some(i)) => {}
                FragmentNode::Comment(_) if !travels[i] => {
                    let ranges = self.ignore_ranges(root.fragment);
                    if ranges.markers[i].is_some() || ranges.contains(i) {
                        break;
                    }
                    run.push(i);
                }
                _ => break,
            }
        }
        run.reverse();
        run
    }

    /// Format an HTML comment: <!-- content -->
    fn print_comment(&mut self, comment: &ast::HtmlComment) {
        // The hoisted-section (direct-write) emit path for a `<!-- -->` comment, recorded at
        // the write like `tsv_css`'s `print_css_comment`; the template path is the doc-tagged
        // `build_html_comment_doc`. Registered by span in `format_svelte_in`. See
        // `tsv_lang::comment_ledger`.
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_emitted(self.source, comment.span);

        // Verbatim whole span (`<!--…-->`), not re-assembled delimiters — see
        // `build_html_comment_doc`, the doc-path twin.
        self.write(comment.span.text(self.source));
    }
}
