//! Rendering algorithm for arena-based document trees.

use crate::config::TAB_WIDTH;
use crate::printing::{next_width_relevant, split_lf, visual_width};
use smallvec::SmallVec;

use super::arena::{
    ArenaCommand, CmdStack, DocArena, DocId, DocNode, GateAdmit, LineSuffixBuf, RenderIndent,
};
use super::arena_fits::arena_fits_with_lookahead;
use super::arena_render_fill::render_fill_iterative;
use super::arena_render_suffix::{
    flush_line_suffix, flush_line_suffix_as_host_run, flush_line_suffix_tail_is_line_comment,
};
use super::render_config::RenderConfig;
#[cfg(feature = "_internal_comment_check")]
use super::render_config::RenderPurpose;
use super::specialize_short_len;
#[cfg(feature = "_internal_swallow_check")]
use super::swallow::{self, SwallowTracker};
use super::types::{CachedWidth, DocContext, DocText, LineKind, Mode, resolve_text};
#[cfg(feature = "_internal_comment_check")]
use crate::comment_ledger;

//
// Shared rendering helpers
//

/// The invariant context of one render pass: everything the render path needs that does not
/// change as the doc tree is walked. Bundled so the mutually-recursive render functions pass one
/// `&RenderCtx` instead of threading three parameters through every call — this is what retires
/// the `clippy::too_many_arguments` allows across this module.
///
/// Deliberately holds **only shared references**. The mutable render state (`output`, `pos`,
/// `should_remeasure`) stays as separate `&mut` parameters: bundling those behind a struct
/// pointer would take their address and sink them out of registers in the hot loop. A `&RenderCtx`
/// has no aliasing writes through it, so its field loads hoist freely — and `render_doc_core`
/// already hoists the arena borrows into locals for the loop body regardless.
pub(super) struct RenderCtx<'a> {
    pub(super) arena: &'a DocArena,
    pub(super) render: &'a RenderConfig,
    pub(super) source: Option<&'a str>,
}

/// The doc a conditional-group state contributes to the fits ladder, or `None`
/// when the state is inadmissible and the ladder must skip it.
///
/// Every state but a [`DocNode::GatedState`] is measured as itself. A gated state
/// carries an admission probe, measured first on the continuation line — one indent
/// level deeper than the group, completed by the same rest commands — and its
/// [`GateAdmit`] reads the answer. A never-fits gate stands for a layout that is
/// correct only because that probe CANNOT be laid flat there, so a probe that *fits*
/// withdraws the state: the fallback layout it would have stolen is the settled form.
/// A when-fits gate is the converse: the state puts its value on that line, past a
/// break no fits walk measures beyond, so the probe is the measurement. An own-line gate
/// ([`GateAdmit::OwnLineOverflows`]) is a never-fits gate whose line sits at the group's own
/// level, where the fallback closes the part it broke out. A
/// [`GateAdmit::Never`] state is never admitted (it is a final, measure-only
/// state — [`fallback_group_state`]).
///
/// The first state (a conditional group's `contents`) is admitted here too, so a gate
/// means the same at every non-final position. A gated state's contents may itself be
/// gated: the state is admitted only while every gate admits, outermost first, and the
/// innermost contents is what the caller measures.
///
/// The probe measurement passes `has_line_suffix: false`, unlike the caller's fits
/// on the returned state. That one measures from the CURRENT column, where a
/// pending deferred run is still pending; the probe measures a line the fallback
/// reaches only past a hardline, which flushes the run first. Passing the live flag
/// here would charge the probe for a suffix that cannot still be pending on the
/// line it stands for.
#[inline]
fn admissible_group_state(
    ctx: &RenderCtx<'_>,
    nodes: &[DocNode],
    state: DocId,
    indent: RenderIndent,
    rest_commands: &[ArenaCommand],
) -> Option<DocId> {
    let mut state = state;
    while let DocNode::GatedState {
        probe,
        contents,
        admit,
    } = &nodes[state.index()]
    {
        let probe_fits = |line: RenderIndent| {
            let fresh_pos = line_start_column(line, ctx.render);
            arena_fits_with_lookahead(
                ctx.arena,
                *probe,
                Mode::Flat,
                rest_commands,
                remaining_width(fresh_pos, ctx.render),
                false,
            )
        };
        let admitted = match admit {
            GateAdmit::ProbeOverflows => !probe_fits(indent.indented()),
            GateAdmit::OwnLineOverflows => !probe_fits(indent),
            GateAdmit::ProbeFits => probe_fits(indent.indented()),
            GateAdmit::Never => false,
        };
        if !admitted {
            return None;
        }
        state = *contents;
    }
    Some(state)
}

/// The state a conditional group renders in break mode when no state fits (or its
/// own `should_break` skips the ladder): the last state — prettier's
/// `expandedStates.at(-1)` — unless that is a measure-only [`GateAdmit::Never`]
/// state, which only an enclosing look-ahead reads; the render then takes the
/// state before it.
fn fallback_group_state(nodes: &[DocNode], contents: DocId, states: &[DocId]) -> DocId {
    let Some((&last, earlier)) = states.split_last() else {
        return contents;
    };
    match &nodes[last.index()] {
        DocNode::GatedState {
            admit: GateAdmit::Never,
            ..
        } => earlier.last().copied().unwrap_or(contents),
        _ => last,
    }
}

/// Render text content and update position.
///
/// The column advance is a cached-width load, never a scan: under the eager
/// width policy (the arena's `pooled_text_width`) every doc text carries a real
/// width or the newline flag from build time, so only the newline case walks
/// the bytes.
///
/// The output write takes two forms, by where the text's bytes live:
///
/// - A **static** (`&'static str` — punctuation, keywords) is copied through
///   `specialize_short_len!`'s length switch. The render loop's writes average
///   under five bytes and most move at most eight, so a fixed-width copy per
///   length beats the `memcpy` call `push_str` makes on a run-time length; nine
///   is where the curve flattens.
/// - A **span** — `SourceSpan` / `VerbatimSpan` over the document, `Pooled`
///   over the arena's text pool — of at most [`TEXT_WINDOW`] bytes is copied as
///   a fixed [`TEXT_WINDOW`]-byte window of its backing string, then truncated
///   to its length: one fixed-width copy and no switch on the length, where the
///   switch above mispredicts on a span's length and sends every span longer
///   than eight bytes to the `memcpy` call. A window that would cross the
///   backing string's end, or end inside a character, is refused by `get` and
///   the span takes the plain copy; the truncation point is the span's own end,
///   a character boundary. Measured on cycles, not instructions (which this
///   leaves flat): the window form is what took the format cells' render
///   mispredicts and copy calls down. Statics stay on the switch — routing them
///   through a window too (by pool-backing them) moved the removed mispredicts
///   onto the node-kind dispatch and cost instructions.
///
/// `inline(always)`: plain `#[inline]` left this outlined (a measured ~4%
/// standalone symbol paying call overhead once per `Text` node — the most
/// common node kind), and there are only two call sites, one per render loop.
/// Forcing it measured instructions −0.8% on both corpora with cycles and
/// branch-misses down alongside — a real win, not an icache artifact.
#[expect(clippy::inline_always)]
#[inline(always)]
#[expect(clippy::expect_used)] // Intentional: SourceSpan without source is a programming error
fn render_text(
    text: &DocText,
    output: &mut String,
    pos: &mut usize,
    source: Option<&str>,
    pool: &str,
) {
    let (backing, start, end) = match text {
        DocText::Static(s, _) => {
            specialize_short_len!(s.len(), [0, 1, 2, 3, 4, 5, 6, 7, 8], output.push_str(s));
            advance_text_pos(text, pos, s);
            return;
        }
        DocText::Pooled(span, _) => (pool, span.start as usize, (span.start + span.len) as usize),
        DocText::SourceSpan(span, _) | DocText::VerbatimSpan(span, _) => (
            source.expect("SourceSpan encountered in Doc but no source provided for resolution"),
            span.start as usize,
            span.end as usize,
        ),
    };
    let len = end - start;
    if len <= TEXT_WINDOW
        && let Some(window) = backing.get(start..start + TEXT_WINDOW)
    {
        let at = output.len();
        output.push_str(window);
        output.truncate(at + len);
        // The text is sliced only for the rare newline walk: a `str` slice checks both
        // ends for character boundaries, which every text would otherwise pay.
        match text.cached_width() {
            CachedWidth::Width(w) => *pos += w as usize,
            CachedWidth::HasNewline { .. } => {
                update_pos_for_text_unicode(pos, &backing[start..end]);
            }
        }
    } else {
        let s = &backing[start..end];
        output.push_str(s);
        advance_text_pos(text, pos, s);
    }
}

/// The width of [`render_text`]'s fixed copy window for a span-backed text.
const TEXT_WINDOW: usize = 16;

/// [`render_text`]'s column advance: the cached width, or a walk of `s` for a
/// text holding a newline.
#[expect(clippy::inline_always)]
#[inline(always)]
fn advance_text_pos(text: &DocText, pos: &mut usize, s: &str) {
    match text.cached_width() {
        CachedWidth::Width(w) => *pos += w as usize, // Common path: no visual_width call
        CachedWidth::HasNewline { .. } => update_pos_for_text_unicode(pos, s),
    }
}

/// Update position after rendering a text string, accounting for tab expansion.
///
/// Reached only from the `MultilineText` render arm, which writes a pool-stored
/// body one line at a time and advances the column per line — the one place a
/// rendered slice has no width slot of its own. The expected input is a single
/// line of mostly-ASCII text with no newline.
///
/// ⭐ **The column after a line of plain one-column ASCII is `pos + len`, so this
/// is a SEARCH and not a sum** — the same reading of the input's shape that
/// [`crate::doc::arena`]'s width measure takes, on the other side of the
/// document. One [`next_width_relevant`] pass asks for the first byte that could
/// make the answer anything else — a `\n` (the column restarts), a `\t` (it is
/// `TAB_WIDTH` columns) or a non-ASCII byte (its width needs the grapheme walk) —
/// and finding none *is* the advance. It answers **91.6%** of calls on a
/// 1,666-file TypeScript corpus (41,273 of 45,082), where the per-byte fold it
/// replaced ran a load, two compares, a width select, an add and two jumps —
/// **12 instructions a byte over 1.87 MB a pass** — to reach a number the caller
/// already held.
///
/// The cold arm keeps that fold, because the three bytes it exists for each do
/// something different: a `\n` resets the column, a `\t` adds `TAB_WIDTH`, and a
/// non-ASCII byte hands the whole slice to `update_pos_for_text_unicode`
/// (itself cold-outlined). Byte-identical to the fold on every input.
#[inline]
fn update_pos_for_text(pos: &mut usize, s: &str) {
    let bytes = s.as_bytes();
    if next_width_relevant(bytes, 0) == bytes.len() {
        *pos += bytes.len();
        return;
    }
    update_pos_for_text_cold(pos, s);
}

/// The arm [`update_pos_for_text`]'s scan hands a line to once it finds a byte the
/// column advance depends on. `#[cold]` is right for the same reason it is right on
/// the width measure's cold arm: the test is a byte CLASS, not a length, and 8.4% of
/// rendered lines hold one.
#[cold]
#[inline(never)]
fn update_pos_for_text_cold(pos: &mut usize, s: &str) {
    let mut col = *pos;
    for &b in s.as_bytes() {
        match b {
            b'\n' => col = 0,
            b'\t' => col += TAB_WIDTH,
            0..=0x7f => col += 1,
            _ => return update_pos_for_text_unicode(pos, s),
        }
    }
    *pos = col;
}

/// Position update for text that contains a newline or a non-ASCII byte: the
/// column restarts after the last newline (if any), measured grapheme-aware.
/// Re-measures the whole string from scratch (`update_pos_for_text`'s partial
/// `col` is intentionally dropped) so a combining mark attaching to an ASCII
/// base char is never split mid-grapheme. Cold-outlined to keep the ASCII fast
/// path lean and inlinable; `visual_width`'s ASCII-run scanning keeps this
/// affordable even on multibyte-dense corpora, where it is not rare.
#[cold]
#[inline(never)]
fn update_pos_for_text_unicode(pos: &mut usize, s: &str) {
    if let Some(last_newline_pos) = s.rfind('\n') {
        *pos = visual_width(&s[last_newline_pos + 1..], TAB_WIDTH);
    } else {
        *pos += visual_width(s, TAB_WIDTH);
    }
}

/// Width remaining on the current line for a group's fits check: the print
/// width minus the current column, saturating at zero before the `isize` cast.
/// Text a host writes after the doc is not subtracted here: it is text in the doc tree
/// that the fits walk charges when its lookahead reaches it flat, so it counts on the
/// doc's last line alone.
#[inline]
fn remaining_width(pos: usize, render: &RenderConfig) -> isize {
    render.print_width.saturating_sub(pos) as isize
}

/// Trim trailing whitespace (spaces and tabs) from the end of the output buffer.
/// Matches Prettier's `trim()` / `trimIndentation()` — run when a render finishes,
/// as the **final-line** trim, and (through [`trim_line_end`], which shares its
/// scan) before each non-literal newline, to strip trailing indentation/spaces
/// from code lines.
///
/// ⚠️ **Those two are one question, and the final-line trim needs no "find the last
/// line first" step.** This walk steps over `' '` and `'\t'` and nothing
/// else, and `'\n'` is neither — so it halts at the last line's start on its own,
/// whatever precedes it, and a search for that line could only re-derive where it
/// stops anyway. Brute-forced over every string of ≤ 4 symbols drawn from
/// an alphabet spanning both trimmed bytes, `\n`, `\r`, `U+2028` and multi-byte
/// UTF-8: the two spellings agree everywhere. (Interior lines are trimmed at
/// their own break, so reaching one again would be a no-op regardless; the point
/// is that it *cannot* reach one.)
///
/// Its scan, [`trailing_blank_start`], is one of the printer's hottest: every
/// non-literal line break of every document reaches it through [`trim_line_end`]
/// (140,851 a fuz_app pass). So it is spelled as a guarded reverse **byte** scan
/// rather than `str::trim_end_matches([' ', '\t'])`, which pays twice for what is
/// usually a no-op — the array pattern searches backwards over `char_indices`,
/// decoding UTF-8 that the two ASCII bytes it seeks can never be part of, and the
/// `truncate` runs whether or not the length moved. A formatted line ends in
/// content, so the common answer is "nothing to trim", and the guard turns that
/// answer into one load and two compares.
#[inline]
pub(super) fn trim_trailing_whitespace(output: &mut String) {
    if let Some(end) = trailing_blank_start(output.as_bytes()) {
        output.truncate(end);
    }
}

/// Where the trailing run of spaces and tabs in `bytes` starts, or `None` when the
/// last byte is neither (an empty slice included) — the guard that keeps the common
/// "nothing to trim" answer to one load and two compares.
///
/// Only ASCII bytes are ever stepped over, so the index lands exactly where a
/// character ends — the same index `trim_end_matches` would have computed.
#[inline]
fn trailing_blank_start(bytes: &[u8]) -> Option<usize> {
    let &last = bytes.last()?;
    if last != b' ' && last != b'\t' {
        return None;
    }
    let mut end = bytes.len() - 1;
    while end > 0 && matches!(bytes[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    Some(end)
}

/// The trailing-whitespace trim a non-literal line break runs:
/// [`trim_trailing_whitespace`], except that under
/// [`RenderConfig::keeps_escaped_whitespace`] the trimmed run's first byte survives
/// when it is a literal escape's payload — an odd run of `\` right before it
/// ([`crate::printing::ends_with_open_escape`]). Two backslashes are an escaped
/// backslash, so the space after them is padding again.
///
/// The "nothing to trim" guard ([`trailing_blank_start`]) comes first, ahead of the
/// flag, so the common answer stays one load and two compares.
#[inline]
pub(super) fn trim_line_end(output: &mut String, render: &RenderConfig) {
    let bytes = output.as_bytes();
    let Some(mut end) = trailing_blank_start(bytes) else {
        return;
    };
    if render.keeps_escaped_whitespace && crate::printing::ends_with_open_escape(&bytes[..end]) {
        end += 1;
    }
    output.truncate(end);
}

/// Render a line break.
#[inline]
pub(super) fn render_line_break(
    kind: LineKind,
    mode: Mode,
    indent: RenderIndent,
    output: &mut String,
    pos: &mut usize,
    render: &RenderConfig,
) -> bool {
    let is_hard = matches!(kind, LineKind::Hard | LineKind::Literal);
    if mode == Mode::Break || is_hard {
        // The one newline seam in the renderer, so the swallow diagnostic's "the line
        // ended" signal belongs here rather than on a per-render handle — see
        // [`swallow::note_line_end`].
        #[cfg(feature = "_internal_swallow_check")]
        swallow::note_line_end();
        if kind == LineKind::Literal {
            // Literal line (template literals): preserve trailing whitespace
            output.push('\n');
            *pos = 0;
        } else {
            // Non-literal line: trim trailing whitespace before newline
            // (matches Prettier's trim() call before non-literal newlines)
            trim_line_end(output, render);
            output.push('\n');
            write_indentation(output, indent, render);
            *pos = line_start_column(indent, render);
        }
        true
    } else if kind == LineKind::Normal {
        output.push(' ');
        *pos += 1;
        false
    } else {
        false
    }
}

/// Render a `Line` command whole: the remeasure obligation a hard line forced out
/// in flat mode carries, the pending-suffix flush, and the break itself.
///
/// Three arms reach it. `DocNode::Line` is the obvious one, and `DocNode::MultilineText`
/// takes it with [`LineKind::Hard`] for each interior newline of its body.
/// `DocNode::LineSuffixBoundary` is the third, and going through *this* function is
/// what makes it a boundary rather than a bare flush: Prettier renders that node by pushing a
/// `hardlineWithoutBreakParent` command and letting its own `Line` arm handle it
/// (`printer.js` `DOC_TYPE_LINE_SUFFIX_BOUNDARY`), which is exactly this call with
/// [`LineKind::Hard`]. tsv can't push the node — the arena is immutably borrowed for
/// the whole render loop — so it calls the arm instead.
// Remaining args are the mutable render state, deliberately unbundled — see
// `render_doc_core`.
#[expect(clippy::too_many_arguments)]
#[inline]
fn render_line_node(
    ctx: &RenderCtx<'_>,
    kind: LineKind,
    mode: Mode,
    indent: RenderIndent,
    output: &mut String,
    pos: &mut usize,
    tracking_suffix: bool,
    line_suffix: &mut LineSuffixBuf,
    should_remeasure: &mut bool,
) {
    let is_hard = matches!(kind, LineKind::Hard | LineKind::Literal);
    // A hard line forced out in flat mode: the enclosing fits approval measured
    // only up to here (a hard line ends a fits walk early), so positions beyond
    // it are unmeasured — the next group must remeasure no matter what
    // (Prettier's `shouldRemeasure`, printer.js `DOC_TYPE_LINE` flat arm).
    if is_hard && mode == Mode::Flat {
        *should_remeasure = true;
    }
    if tracking_suffix && (mode == Mode::Break || is_hard) {
        flush_line_suffix(ctx, line_suffix, output, pos, should_remeasure);
    }
    // A real newline ends the comment's line → clears the pending swallow, inside
    // `render_line_break` itself.
    render_line_break(kind, mode, indent, output, pos, ctx.render);
}

/// Render one `MultilineText` body: `[text(line0), <break>, text(line1), <break>, …]`
/// from one pool-stored string — the first line at the current column, each subsequent line
/// preceded by the line arm ([`render_line_node`] with `Hard`, or `Literal` when the body is
/// a verbatim one — remeasure arming, break; the kind is mapped here, off the hot arm). Byte- and
/// position-identical to the per-line concat it replaces, with one deliberate exception: a
/// pending suffix flushes AHEAD of the whole text
/// ([`flush_suffix_ahead_of_multiline_text`]), so the interior breaks find nothing to
/// flush. The concat's breaks drained the buffer INSIDE the text — a block comment
/// spanning lines — welding the deferred comment into it (`/* a /* t */⏎b */`,
/// unterminated), the one shape whose output is dead rather than merely moved.
///
/// ⚠️ **`#[cold] #[inline(never)]` is the measured spelling, and pure CSS is what measures
/// it.** This is a rare arm of a very hot switch — a few thousand visits against millions of
/// `Text` / `Concat` ones — so folded into [`render_doc_core`] its locals are priced by the
/// register allocator on every path through that switch, including the ones that never
/// reach it. A CSS document renders no multi-line text at all, which makes it the control
/// that can only be reporting the arm's effect on its neighbours: the same three
/// spellings read `instructions:u` **+0.124%** (inline in the arm) / **+0.046%**
/// (`#[inline(never)]`) / **+0.001%** (this one) there, while the corpus that does take the
/// arm reads -0.493 / -0.773 / -0.758%. Holding the body out is worth more than the work it
/// contains, and `#[cold]` is what makes the arm's neighbours whole.
// Same unbundled render state as `render_line_node` above.
#[expect(clippy::too_many_arguments)]
#[cold]
#[inline(never)]
#[cfg_attr(
    not(feature = "_internal_swallow_check"),
    expect(
        clippy::needless_pass_by_ref_mut,
        reason = "`policy` is mutated only by the `_internal_swallow_check` audit seam; one \
                  signature serves both builds"
    )
)]
fn render_multiline_text<P: RenderPolicy>(
    ctx: &RenderCtx<'_>,
    body: &str,
    literal: bool,
    mode: Mode,
    indent: RenderIndent,
    output: &mut String,
    pos: &mut usize,
    policy: &mut P,
    line_suffix: &mut LineSuffixBuf,
    should_remeasure: &mut bool,
) {
    if policy.tracking_suffix() && !line_suffix.is_empty() {
        flush_suffix_ahead_of_multiline_text(
            ctx,
            mode,
            indent,
            output,
            pos,
            line_suffix,
            should_remeasure,
        );
    }
    let interior = if literal {
        LineKind::Literal
    } else {
        LineKind::Hard
    };
    let mut lines = split_lf(body);
    if let Some(first) = lines.next() {
        #[cfg(feature = "_internal_swallow_check")]
        if policy.swallow_enabled() {
            // Block-comment text is never a `//` line comment.
            policy.swallow_on_text(false, first, output);
        }
        output.push_str(first);
        update_pos_for_text(pos, first);
    }
    for line in lines {
        render_line_node(
            ctx,
            interior,
            mode,
            indent,
            output,
            pos,
            policy.tracking_suffix(),
            line_suffix,
            should_remeasure,
        );
        #[cfg(feature = "_internal_swallow_check")]
        if policy.swallow_enabled() {
            policy.swallow_on_text(false, line, output);
        }
        output.push_str(line);
        update_pos_for_text(pos, line);
    }
}

/// Drain a pending suffix AHEAD of a multi-line text — behind the text's own separator,
/// and never inside the text (the weld [`render_multiline_text`] names).
///
/// The separator is the problem this has to solve: a builder puts the text's spacing
/// BEFORE it (`text(" ")`, the trailing block's `build_trailing_comment_doc`), so by the
/// time the text arm runs that space is already out, and a suffix appended here would land
/// behind it — `;  /* t *//* a⏎b */`, a doubled space and a glued pair. The trailing spaces
/// step aside, the run flushes where the line's content actually ends, and they return
/// behind it, so the suffix's own leading space and the text's separator each keep their
/// job: `; /* t */ /* a⏎b */`, prettier's fixed point at the cast seam.
///
/// A run ending in a `//` cannot be followed on its line — the text would become the
/// comment's text — so it takes the break [`render_line_node`] owes a hard line instead,
/// at the text's own indent; the separator is then the break, and the spaces stay dropped
/// (a break trims behind itself anyway).
// The same unbundled render state as `render_line_node`, minus the policy.
#[cold]
#[inline(never)]
fn flush_suffix_ahead_of_multiline_text(
    ctx: &RenderCtx<'_>,
    mode: Mode,
    indent: RenderIndent,
    output: &mut String,
    pos: &mut usize,
    line_suffix: &mut LineSuffixBuf,
    should_remeasure: &mut bool,
) {
    let separator = output
        .as_bytes()
        .iter()
        .rev()
        .take_while(|&&b| b == b' ')
        .count();
    output.truncate(output.len() - separator);
    *pos = pos.saturating_sub(separator);
    if flush_line_suffix_tail_is_line_comment(ctx, line_suffix, output, pos, should_remeasure) {
        render_line_node(
            ctx,
            LineKind::Hard,
            mode,
            indent,
            output,
            pos,
            true,
            line_suffix,
            should_remeasure,
        );
    } else {
        output.extend(std::iter::repeat_n(' ', separator));
        *pos += separator;
    }
}

//
// Public API
//

/// Convert an arena doc tree to a formatted string (starting at column 0). Test-only: no
/// `SourceSpan` leaf resolves without a source, so production renders through the
/// `*_resolved_into` forms.
#[cfg(test)]
pub fn arena_print_doc(arena: &DocArena, doc: DocId) -> String {
    arena_print_doc_with_indent_and_render(arena, doc, 0, 0, &RenderConfig::default())
}

/// **Measure** a doc's flat-layout width: render at effectively infinite print width, so
/// every group flattens. The renderer still uses [`crate::TAB_WIDTH`] / [`crate::INDENT`].
///
/// ⚠️ The result is for measuring, **never** for output — it renders with
/// `RenderPurpose::Measure`, so a comment reached in `doc` is deliberately *not* recorded
/// as emitted. Writing this string into the document would make every comment it covers read
/// as DROPPED to the ledger (and, if the real render also runs, DOUBLE-PRINTED). Use a
/// `arena_print_doc_*` entry to produce output.
pub fn arena_measure_doc_flat_resolved(arena: &DocArena, doc: DocId, source: &str) -> String {
    let render = RenderConfig {
        print_width: usize::MAX / 2,
        // Measured and discarded, never written to the document — so reaching a comment's
        // node here is not that comment being emitted. See `RenderPurpose`.
        #[cfg(feature = "_internal_comment_check")]
        purpose: RenderPurpose::Measure,
        ..RenderConfig::default()
    };
    let mut output = String::with_capacity(arena.estimated_output_capacity());
    let mut pos: usize = 0;

    render_doc_iterative(
        &RenderCtx {
            arena,
            render: &render,
            source: Some(source),
        },
        doc,
        &mut output,
        &mut pos,
        0,
    );

    trim_trailing_whitespace(&mut output);
    output
}

/// Render an arena doc tree (with column, indent, and source-span resolution)
/// into a caller-provided (empty) buffer — the seam behind the printers' pooled
/// render scratch ([`DocArena::take_render_scratch`]), so the per-statement
/// output `String` reuses one warm allocation instead of alloc/free per call.
/// Reserves [`DocArena::estimated_output_capacity`] itself (a no-op once the
/// pooled buffer is warm).
///
/// ⚠️ **Empty is a requirement, not a convention.** [`trim_trailing_whitespace`]
/// — run before every non-literal line break, and once more below as the
/// final-line trim — walks backwards from the end with no floor, so it will strip
/// text sitting in front of the doc's first byte. Every other `output.len()` the
/// render loop takes is a marker captured mid-render and is already relative, so an empty
/// base is the whole of the invariant — which is what lets a printer whose
/// buffer *is* empty pass that buffer directly and skip the copy back
/// (`OutputBuffer::as_empty_render_target`).
pub fn arena_print_doc_with_indent_resolved_into(
    arena: &DocArena,
    doc: DocId,
    start_column: usize,
    start_indent_level: usize,
    source: &str,
    output: &mut String,
) {
    #[cfg(feature = "_internal_phase_timing")]
    let _span = crate::phase_timing::render_span();
    let render = RenderConfig::default();
    let mut pos: usize = start_column;

    output.reserve(arena.estimated_output_capacity());
    render_doc_iterative(
        &RenderCtx {
            arena,
            render: &render,
            source: Some(source),
        },
        doc,
        output,
        &mut pos,
        start_indent_level,
    );

    trim_trailing_whitespace(output);
}

/// Render an arena doc tree into a caller-provided (empty) buffer, preserving
/// trailing whitespace on the last line (for HTML `<pre>`, `<textarea>`, etc.).
/// Interior non-literal lines are still trimmed inline by `render_line_break`;
/// only the final-line trim is skipped. The pooled-scratch seam (see
/// [`arena_print_doc_with_indent_resolved_into`]); reserves
/// [`DocArena::estimated_output_capacity`] itself.
pub fn arena_print_doc_with_indent_resolved_preserve_whitespace_into(
    arena: &DocArena,
    doc: DocId,
    start_column: usize,
    start_indent_level: usize,
    source: &str,
    output: &mut String,
) {
    #[cfg(feature = "_internal_phase_timing")]
    let _span = crate::phase_timing::render_span();
    render_untrimmed_into(
        &RenderConfig::default(),
        arena,
        doc,
        start_column,
        start_indent_level,
        source,
        output,
    );
}

/// The CSS printer's render entry: [`arena_print_doc_with_indent_resolved_preserve_whitespace_into`]
/// with every line break's trim made escape-aware
/// ([`RenderConfig::keeps_escaped_whitespace`]). A CSS token can end in a literal
/// escape of a space or tab (`.a\ `, a class named `a `; `f(b\ )`), and when a break
/// lands right after it, the escape's payload is content, not padding — trimming it
/// leaves `\` before the newline, which is not a valid escape, and the output no
/// longer parses. The final-line trim is skipped for the same reason (the caller
/// appends the `;`, `,` or ` {` after the piece).
///
/// `opens_on_indentation` is the host's answer to whether its current line, ahead of
/// `start_column`, holds only indentation ([`RenderConfig::opens_on_indentation`]).
pub fn arena_print_css_doc_into(
    arena: &DocArena,
    doc: DocId,
    start_column: usize,
    start_indent_level: usize,
    source: &str,
    output: &mut String,
    opens_on_indentation: bool,
) {
    #[cfg(feature = "_internal_phase_timing")]
    let _span = crate::phase_timing::render_span();
    render_untrimmed_into(
        &RenderConfig {
            keeps_escaped_whitespace: true,
            opens_on_indentation,
            ..RenderConfig::default()
        },
        arena,
        doc,
        start_column,
        start_indent_level,
        source,
        output,
    );
}

/// The body the two final-line-preserving entries share
/// ([`arena_print_doc_with_indent_resolved_preserve_whitespace_into`],
/// [`arena_print_css_doc_into`]): a source-resolved render under `render`, with no
/// final-line trim.
#[inline]
fn render_untrimmed_into(
    render: &RenderConfig,
    arena: &DocArena,
    doc: DocId,
    start_column: usize,
    start_indent_level: usize,
    source: &str,
    output: &mut String,
) {
    let mut pos: usize = start_column;

    output.reserve(arena.estimated_output_capacity());
    render_doc_iterative(
        &RenderCtx {
            arena,
            render,
            source: Some(source),
        },
        doc,
        output,
        &mut pos,
        start_indent_level,
    );
}

/// Test-only entry point: render with explicit width/indent overrides.
///
/// Production callers render through the `*_resolved_into` forms
/// ([`arena_print_doc_with_indent_resolved_into`] and its siblings), which use
/// [`crate::PRINT_WIDTH`] / [`crate::TAB_WIDTH`] / [`crate::INDENT`].
#[cfg(test)]
pub(crate) fn arena_print_doc_with_indent_and_render(
    arena: &DocArena,
    doc: DocId,
    start_column: usize,
    start_indent_level: usize,
    render: &RenderConfig,
) -> String {
    let mut output = String::with_capacity(arena.estimated_output_capacity());
    let mut pos: usize = start_column;

    render_doc_iterative(
        &RenderCtx {
            arena,
            render,
            source: None,
        },
        doc,
        &mut output,
        &mut pos,
        start_indent_level,
    );

    trim_trailing_whitespace(&mut output);
    output
}

//
// Core rendering
//

/// Renderer-specific behavior threaded through [`render_doc_core`].
///
/// The top-level renderer and the single-doc sub-renderer share one loop; the
/// divergences between them are enumerable and small, so each lives behind a
/// policy method (or const) that folds away after monomorphization — two
/// instantiations, the same codegen shape as the hand-duplicated loops this
/// replaces.
trait RenderPolicy {
    /// Whether a conditional group's own `should_break` short-circuits straight
    /// to its most-expanded state in break mode (Prettier's `if (doc.break)`).
    /// The single-doc sub-renderer predates that upgrade and runs the fits
    /// ladder regardless — preserved drift, kept exactly as it was (a
    /// conditional group with `should_break` inside a fill segment or line
    /// suffix has not been observed on fixtures/corpora; unify fixtures-first
    /// if one ever appears).
    const CONDITIONAL_GROUP_HONORS_SHOULD_BREAK: bool;

    /// Whether `line_suffix` content is deferred to the buffer and flushed at
    /// line breaks. When `false` (the suffix-flush sub-render), suffix content
    /// renders inline where it appears, groups pass through in the current
    /// mode without fits checks, and `WithContext` descends without its fill
    /// special case (the suffix was already measured where it was queued).
    fn tracking_suffix(&self) -> bool;

    // Opt-in swallow diagnostic hooks (`_internal_swallow_check` feature). Both policies carry
    // them: a swallow is a property of the physical output line, and the sub-renders
    // append to the same line as the main loop, so every renderer drives the one
    // shared state machine. See `crate::doc::swallow`.
    #[cfg(feature = "_internal_swallow_check")]
    fn swallow_enabled(&self) -> bool;
    #[cfg(feature = "_internal_swallow_check")]
    fn swallow_on_text(&mut self, is_line_comment: bool, text: &str, output: &str);
}

/// Policy for [`render_doc_iterative`]: always defers line suffixes, honors
/// conditional-group `should_break`, and (under the `_internal_swallow_check` feature) hosts
/// the line-comment swallow diagnostic.
struct TopLevelPolicy {
    #[cfg(feature = "_internal_swallow_check")]
    swallow: SwallowTracker,
}

impl RenderPolicy for TopLevelPolicy {
    const CONDITIONAL_GROUP_HONORS_SHOULD_BREAK: bool = true;

    #[inline]
    fn tracking_suffix(&self) -> bool {
        true
    }

    #[cfg(feature = "_internal_swallow_check")]
    #[inline]
    fn swallow_enabled(&self) -> bool {
        self.swallow.enabled()
    }

    #[cfg(feature = "_internal_swallow_check")]
    #[inline]
    fn swallow_on_text(&mut self, is_line_comment: bool, text: &str, output: &str) {
        self.swallow.on_text(is_line_comment, text, output);
    }
}

/// Policy for [`render_single_doc_inner`] (fill segments and line-suffix
/// flush): suffix tracking only when the caller supplied a buffer, and no
/// conditional-group `should_break` shortcut (preserved drift — see
/// [`RenderPolicy::CONDITIONAL_GROUP_HONORS_SHOULD_BREAK`]).
///
/// Everything else is the top-level render's. A keyed group resolved inside a
/// fill item is recorded in, and a keyed conditional read from, the one map the
/// top-level render owns (`DocArena::keyed_group_modes`), and a fill nested in
/// the item sees the sub-render's own pending commands as its lookahead — the rest
/// of the item, which is as far as any fits question inside a fill item can see.
struct SingleDocPolicy {
    tracking_suffix: bool,
    /// Joins the enclosing render's swallow state machine — see
    /// [`SwallowTracker::join_render`].
    #[cfg(feature = "_internal_swallow_check")]
    swallow: SwallowTracker,
}

impl RenderPolicy for SingleDocPolicy {
    const CONDITIONAL_GROUP_HONORS_SHOULD_BREAK: bool = false;

    #[inline]
    fn tracking_suffix(&self) -> bool {
        self.tracking_suffix
    }

    // A sub-render appends to the same physical output line as the main loop, so it
    // drives the same state machine rather than opting out. Without this the
    // line-suffix flush was a blind spot: two trailing `//` comments flushed at one
    // line break land back-to-back (`x; // c1 // c2`) and the first swallows the
    // second.
    #[cfg(feature = "_internal_swallow_check")]
    #[inline]
    fn swallow_enabled(&self) -> bool {
        self.swallow.enabled()
    }

    #[cfg(feature = "_internal_swallow_check")]
    #[inline]
    fn swallow_on_text(&mut self, is_line_comment: bool, text: &str, output: &str) {
        self.swallow.on_text(is_line_comment, text, output);
    }
}

/// Command-stack-based rendering with look-ahead — the top-level renderer
/// behind every `arena_print_doc*` entry point. Owns the render's keyed-group map,
/// defers `line_suffix` content (flushed at line breaks and once at the end), and
/// (under the `_internal_swallow_check` feature) hosts the line-comment swallow
/// diagnostic. The loop itself is [`render_doc_core`].
///
/// The keyed-group map (`DocArena::keyed_group_modes`) is cleared here on entry, and
/// everything this render then runs — the loop, every fill-item and line-suffix
/// sub-render nested in it, the final flush — shares the one map, as prettier's
/// `printDocToString` shares one `groupModeMap`. The clear is the whole lifecycle
/// because nothing else can interleave: a second top-level render on this arena while
/// this one runs would panic taking the top-level command stack this render holds
/// borrowed (`DocArena::borrow_top_render_stack`), the loop never calls back into a
/// printer, and `arena_fits` neither reads nor writes the map.
pub(super) fn render_doc_iterative(
    ctx: &RenderCtx<'_>,
    doc: DocId,
    output: &mut String,
    pos: &mut usize,
    start_indent_level: usize,
) {
    let arena = ctx.arena;
    // The swallow tracker (opt-in diagnostic) snapshots the process-global
    // enabled flag once per render and is inert when disabled. Compiled out
    // entirely without the feature. See `crate::doc::swallow`.
    let mut policy = TopLevelPolicy {
        #[cfg(feature = "_internal_swallow_check")]
        swallow: SwallowTracker::begin_render(),
    };
    // Borrow the arena-parked work buffers for the duration of this top-level
    // render: their capacity warms once per arena instead of re-allocating per
    // rendered piece. Nested renders (fill segments, line-suffix flushes) take
    // their own parked stack, never these — see `DocArena::sub_render_stack`.
    let mut commands = arena.borrow_top_render_stack();
    let mut line_suffix = arena.borrow_line_suffix_scratch();
    let mut should_remeasure = false;
    arena.clear_keyed_groups();

    render_doc_core(
        ctx,
        doc,
        output,
        pos,
        RenderIndent::level(start_indent_level),
        Mode::Break,
        &mut policy,
        &mut commands,
        &mut line_suffix,
        &mut should_remeasure,
    );

    flush_line_suffix(ctx, &mut line_suffix, output, pos, &mut should_remeasure);
}

/// A [`DocNode::EmbedEnd`]: record under its id whether a run is pending, and with one
/// pending flush it as the host's own run — when the run ends in a `//`, ending the line at
/// the closer's level (`dedent_closer` puts it one out from `cmd`'s indent) and shedding the
/// host's next separator ([`shed_host_separator`]). Off the hot loop: the node exists only
/// in a comment-bearing island.
#[cold]
#[inline(never)]
#[expect(clippy::too_many_arguments)]
fn render_embed_end<P: RenderPolicy>(
    ctx: &RenderCtx<'_>,
    nodes: &[DocNode],
    children_vec: &[DocId],
    pool: &str,
    commands: &mut CmdStack,
    output: &mut String,
    pos: &mut usize,
    line_suffix: &mut LineSuffixBuf,
    should_remeasure: &mut bool,
    cmd: ArenaCommand,
    dedent_closer: bool,
    policy: &mut P,
    #[cfg(feature = "_internal_comment_check")] ledger_on: bool,
) {
    let flushes = !line_suffix.is_empty();
    ctx.arena
        .record_keyed_group(cmd.doc, if flushes { Mode::Break } else { Mode::Flat });
    let mode = cmd.mode();
    if !flushes
        || !flush_line_suffix_as_host_run(
            ctx,
            line_suffix,
            output,
            pos,
            should_remeasure,
            cmd.indent(),
            mode,
        )
    {
        return;
    }
    let closer = if dedent_closer {
        cmd.indent().dedented()
    } else {
        cmd.indent()
    };
    // The hard line [`render_line_node`] renders, with the buffer already drained.
    if mode == Mode::Flat {
        *should_remeasure = true;
    }
    render_line_break(LineKind::Hard, mode, closer, output, pos, ctx.render);
    shed_host_separator(
        ctx,
        nodes,
        children_vec,
        pool,
        commands,
        output,
        pos,
        policy,
        #[cfg(feature = "_internal_comment_check")]
        ledger_on,
    );
}

/// Shed the ONE separator the host placed between an island's value and what follows it,
/// once a fired [`DocNode::EmbedEnd`] has already ended the line there.
///
/// The host lays out its closer for a value that ends inline: a space before a head's
/// ` as` / ` then` / a trailing comment, or a break of its own before a closer it drops
/// (a block head's dangle, a prefixed head's `}`). Behind the embed end's break that
/// separator has nothing left to separate — a space would lead the new line, a break would
/// open a blank one — so the next thing the loop would emit is inspected here and its
/// separator consumed: a line (whatever its kind or mode), or the leading space of a text
/// (the rest of the text renders). The walk steps into concats, keyed and unkeyed
/// `if_break`s (resolved as the loop resolves them), indents and the render-inert markers;
/// anything else goes back on the stack untouched.
#[cold]
#[inline(never)]
#[expect(clippy::too_many_arguments)]
#[cfg_attr(
    not(feature = "_internal_swallow_check"),
    expect(
        clippy::needless_pass_by_ref_mut,
        reason = "`policy` is mutated only by the `_internal_swallow_check` audit seam; one signature \
                  serves both builds"
    )
)]
fn shed_host_separator<P: RenderPolicy>(
    ctx: &RenderCtx<'_>,
    nodes: &[DocNode],
    children_vec: &[DocId],
    pool: &str,
    commands: &mut CmdStack,
    output: &mut String,
    pos: &mut usize,
    policy: &mut P,
    #[cfg(feature = "_internal_comment_check")] ledger_on: bool,
) {
    #[cfg(not(feature = "_internal_swallow_check"))]
    let _ = &policy;
    let arena = ctx.arena;
    let Some(mut next) = commands.pop() else {
        return;
    };
    loop {
        #[cfg(feature = "_internal_comment_check")]
        let record = |id: DocId| {
            if ledger_on && let Some((span, key)) = arena.comment_doc_tag(id) {
                comment_ledger::record_emitted_keyed(key, span);
            }
        };
        match &nodes[next.doc.index()] {
            DocNode::Concat(range) => {
                #[cfg(feature = "_internal_comment_check")]
                record(next.doc);
                let kids = range.resolve(children_vec);
                let Some((&first, rest)) = kids.split_first() else {
                    match commands.pop() {
                        Some(n) => {
                            next = n;
                            continue;
                        }
                        None => return,
                    }
                };
                for &child in rest.iter().rev() {
                    commands.push(next.with_doc(child));
                }
                next = next.with_doc(first);
            }
            DocNode::IfBreak {
                break_doc,
                flat_doc,
                group_id,
            } => {
                let broke = match group_id {
                    Some(gid) => arena.keyed_group_broke(*gid),
                    None => next.mode() == Mode::Break,
                };
                next = next.with_doc(if broke { *break_doc } else { *flat_doc });
            }
            DocNode::Indent(inner) => next = next.indented(*inner),
            DocNode::Dedent(inner) => next = next.dedented(*inner),
            DocNode::BreakParent | DocNode::FlushBreak | DocNode::EmbedEnd { .. } => {
                match commands.pop() {
                    Some(n) => next = n,
                    None => return,
                }
            }
            // The end of the head expression a closer-line probe watches: its answer is due
            // before the conditional behind it is resolved.
            DocNode::FlowProbeEnd if arena.flow_probe_is_keyed() => {
                close_flow_probe(arena, output, next.indent(), ctx.render);
                match commands.pop() {
                    Some(n) => next = n,
                    None => return,
                }
            }
            // The host's own break: the embed end already made it.
            DocNode::Line(_) => return,
            DocNode::Text(t) => {
                let (CachedWidth::Width(w), Some(rest)) = (
                    t.cached_width(),
                    resolve_text(t, ctx.source, pool).strip_prefix(' '),
                ) else {
                    commands.push(next);
                    return;
                };
                #[cfg(feature = "_internal_comment_check")]
                record(next.doc);
                #[cfg(feature = "_internal_swallow_check")]
                if policy.swallow_enabled() {
                    policy.swallow_on_text(arena.is_line_comment(next.doc), rest, output);
                }
                output.push_str(rest);
                *pos += (w as usize).saturating_sub(1);
                return;
            }
            _ => {
                commands.push(next);
                return;
            }
        }
    }
}

/// The shared command-stack render loop with look-ahead — the single
/// implementation behind [`render_doc_iterative`] and
/// [`render_single_doc_inner`], parameterized by [`RenderPolicy`]. Pending
/// `line_suffix` content the loop didn't flush stays in the caller's buffer
/// (the top-level wrapper flushes it; the single-doc wrapper hands it back).
///
/// Tail-continuation dispatch: `cmd` is the command being processed; arms
/// that forward to exactly one child (Indent, Group, Concat's first child,
/// …) assign `cmd` and `continue` instead of pushing it — the pushed-last
/// command would be popped right back on the next iteration (LIFO), so this
/// skips that stack round trip (a store and a load, plus the reload feeding the
/// dispatch load chain). Traversal order is identical, and `commands` holds the
/// same pending set at every fits/fill lookahead
/// (those run before the continuation would have been pushed). Only
/// terminal arms (Text, Line, Fill, …) fall through to the pop at the
/// bottom of the loop.
// Remaining args are the MUTABLE render state (`output`/`pos`/`should_remeasure`, plus the
// work buffers). Deliberately not bundled: a struct would take their address and sink them out
// of registers in the hot loop — see `RenderCtx`, which carries only the shared context.
#[expect(clippy::too_many_arguments)]
fn render_doc_core<P: RenderPolicy>(
    ctx: &RenderCtx<'_>,
    doc: DocId,
    output: &mut String,
    pos: &mut usize,
    indent: RenderIndent,
    mode: Mode,
    policy: &mut P,
    commands: &mut CmdStack,
    line_suffix: &mut LineSuffixBuf,
    should_remeasure: &mut bool,
) {
    let &RenderCtx {
        arena,
        render,
        source,
        ..
    } = ctx;
    // The loop's termination condition is `commands` draining back to empty,
    // so the caller-provided (pooled or local) stack must start empty.
    debug_assert!(commands.is_empty());
    let mut cmd = ArenaCommand::new(indent, mode, doc);

    // Hoist arena borrows out of the loop: the arena is read-only during
    // rendering, so a single immutable borrow held for the whole render
    // avoids the per-iteration dynamic borrow-check cost.
    let nodes_outer = arena.borrow_nodes();
    let children_outer = arena.borrow_children();
    let pool_outer = arena.borrow_text_pool();
    let nodes: &[DocNode] = &nodes_outer;
    let children_vec: &[DocId] = &children_outer;
    let pool: &str = &pool_outer;

    // The print-once comment ledger's render-side hook (`_internal_comment_check` feature). Every
    // command popped here is a node the renderer *emits* — a conditional-group candidate
    // that loses, or a `fits()` lookahead, never reaches this loop — so recording the tag
    // here is the emit itself. Gated on the arena actually carrying tags, so a
    // comment-free document pays nothing. See `crate::comment_ledger`.
    #[cfg(feature = "_internal_comment_check")]
    let ledger_on = comment_ledger::comment_check_enabled()
        && arena.has_comment_docs()
        && render.purpose.records_comment_emits();

    loop {
        #[cfg(feature = "_internal_comment_check")]
        if ledger_on && let Some((span, key)) = arena.comment_doc_tag(cmd.doc) {
            comment_ledger::record_emitted_keyed(key, span);
        }

        let node = &nodes[cmd.doc.index()];

        // The two probes below are peeled off the kind dispatch, and that is a
        // codegen decision rather than a taste one. A [`DocText`]'s four
        // sub-tags are niche-packed into `DocNode`'s discriminant space — the
        // packing that holds a `DocNode` at 24 B — so a single switch over the
        // node kind cannot index its jump table until it has folded tags 0..=3
        // back together, and LLVM spends four ALU ops per visit doing that.
        // Answering the two commonest kinds first replaces the fold with the
        // branches they already owed and leaves the residual switch dense over
        // the non-`Text` tags. Measured alone on fuz_app, the largest corpus to
        // hand: `cycles` **−1.65%** and wall **−1.66%** against a second-draw
        // layout null of −0.18% / −0.14% (twelve binaries, eight execs each,
        // three pooled replicates), at `instructions:u` −0.042%. The
        // instruction channel barely moves on any corpus (−0.04 to −0.13% on
        // the four real ones, +0.02% on pure CSS) because this is a
        // dependency-chain lever, not an instruction-count one: what comes off
        // the critical path is a jump-table load feeding an indirect jump. (The
        // same peel in `arena_fits_with_lookahead` is a separate, additive
        // lever; the two together measure cycles −2.09% / wall −1.82% /
        // `instructions:u` −0.291% against a −0.04% / +0.06% null.)
        //
        // ⚠️ The same peel measured **+0.19% instructions / +0.95% cycles** in a
        // layout walk and was reverted: the kind it wants to answer first there is
        // the container, whose tag sits *above* the fold,
        // so LLVM computes the fold anyway and tests the folded index. The win
        // is available only where the peeled kind is `Text` itself — the peel
        // has to BE the fold, not precede it.
        //
        // `Concat` goes first because it is the most common node kind by a
        // factor of two (50.4% of a real corpus's nodes), so it is the one
        // worth answering in two comparisons rather than four. Measured, not
        // assumed: swapping the two probes costs `instructions:u` **+0.040%**
        // on fuz_app and **+0.032%** on zzz, at a per-side spread of 0.002%.
        if let DocNode::Concat(range) = node {
            let kids = range.resolve(children_vec);
            if let Some((&first, rest)) = kids.split_first() {
                for &child in rest.iter().rev() {
                    commands.push(cmd.with_doc(child));
                }
                cmd = cmd.with_doc(first);
            } else {
                match commands.pop() {
                    Some(next) => cmd = next,
                    None => break,
                }
            }
            continue;
        }

        // `Text` second, and it is the probe that removes the fold: its test is
        // exactly the `tag < 4` the switch would have had to compute.
        if let DocNode::Text(t) = node {
            #[cfg(feature = "_internal_swallow_check")]
            if policy.swallow_enabled() {
                let s = resolve_text(t, source, pool);
                policy.swallow_on_text(arena.is_line_comment(cmd.doc), s, output);
            }
            render_text(t, output, pos, source, pool);
            match commands.pop() {
                Some(next) => cmd = next,
                None => break,
            }
            continue;
        }

        match node {
            // Answered by the probes above, both of which are total (each ends
            // in a `continue` or a `break`), so control never reaches these two
            // arms. Stated rather than omitted so the match stays exhaustive,
            // and asserted so a future edit that narrows a probe fails the
            // debug test run instead of silently mislaying a node kind.
            DocNode::Concat(_) => {
                debug_assert!(false, "concat is answered by the probe above");
            }
            DocNode::Text(_) => {
                debug_assert!(false, "text is answered by the probe above");
            }

            DocNode::MultilineText { span, literal, .. } => {
                render_multiline_text(
                    ctx,
                    span.slice(pool),
                    *literal,
                    cmd.mode(),
                    cmd.indent(),
                    output,
                    pos,
                    policy,
                    line_suffix,
                    should_remeasure,
                );
            }

            DocNode::Line(kind) => {
                let kind = *kind;
                render_line_node(
                    ctx,
                    kind,
                    cmd.mode(),
                    cmd.indent(),
                    output,
                    pos,
                    policy.tracking_suffix(),
                    line_suffix,
                    should_remeasure,
                );
            }

            DocNode::Indent(inner) => {
                let inner = *inner;
                cmd = cmd.indented(inner);
                continue;
            }

            DocNode::Dedent(inner) => {
                let inner = *inner;
                cmd = cmd.dedented(inner);
                continue;
            }

            DocNode::AlignRoot { n, contents } => {
                let n = *n;
                let contents = *contents;
                cmd = cmd.reset_to_level(n, contents);
                continue;
            }

            DocNode::Align { n, contents } => {
                let n = *n;
                let contents = *contents;
                cmd = cmd.aligned(n, contents);
                continue;
            }

            DocNode::Group {
                contents,
                expanded_states,
                keyed,
                should_break,
            } => {
                let group = cmd.doc;
                let contents = *contents;
                let expanded_states = *expanded_states;
                let keyed = *keyed;
                let should_break = *should_break;

                if !policy.tracking_suffix() {
                    // Suffix-flush render: pass through in the current mode,
                    // no fits checks.
                    cmd = cmd.with_doc(contents);
                    continue;
                }

                let (chosen_mode, chosen_doc) = if !expanded_states.is_empty() {
                    // conditionalGroup: try each state until one fits.
                    // Prettier: only use most expanded when group's OWN should_break is true.
                    // Parent mode being Break does NOT skip the fits check — conditional
                    // groups always try flat first, even inside a MODE_BREAK parent.
                    // (Deliberately outside the flat-mode fits-skip below: Prettier's
                    // pass-through would render `contents` — the least-expanded state —
                    // where tsv's measured ladder can pick a later state; conditional
                    // groups are rare enough that skipping their re-measure isn't worth
                    // that divergence risk.)
                    if P::CONDITIONAL_GROUP_HONORS_SHOULD_BREAK && should_break {
                        // Prettier: if (doc.break) → use most expanded in break mode
                        let states = expanded_states.resolve(children_vec);
                        (Mode::Break, fallback_group_state(nodes, contents, states))
                    } else {
                        // Fits check regardless of parent mode — matches Prettier
                        let remaining = remaining_width(*pos, render);

                        // The first state passes its gates like every later state
                        // (`admissible_group_state`); an ungated one is measured as
                        // itself, tested here so the common ungated case skips the
                        // admission walk. Rendered, the chosen gated node is
                        // transparent.
                        let contents_fit =
                            if matches!(nodes[contents.index()], DocNode::GatedState { .. }) {
                                admissible_group_state(ctx, nodes, contents, cmd.indent(), commands)
                                    .is_some_and(|contents| {
                                        arena_fits_with_lookahead(
                                            arena,
                                            contents,
                                            Mode::Flat,
                                            commands,
                                            remaining,
                                            !line_suffix.is_empty(),
                                        )
                                    })
                            } else {
                                arena_fits_with_lookahead(
                                    arena,
                                    contents,
                                    Mode::Flat,
                                    commands,
                                    remaining,
                                    !line_suffix.is_empty(),
                                )
                            };

                        if contents_fit {
                            *should_remeasure = false;
                            (Mode::Flat, contents)
                        } else {
                            // Try each earlier state flat, in order; the final
                            // state is the Break fallback (`states` is non-empty
                            // — the `!expanded_states.is_empty()` guard above).
                            // The fallback is a pure read of `nodes`, `contents` and
                            // `states`, which the loop leaves alone, so it is resolved
                            // only when no state fits.
                            let states = expanded_states.resolve(children_vec);
                            let last = states.len() - 1;
                            let mut chosen = None;
                            for &state in &states[..last] {
                                // A gated state its gate refuses is inadmissible —
                                // see `admissible_group_state`.
                                let Some(state) = admissible_group_state(
                                    ctx,
                                    nodes,
                                    state,
                                    cmd.indent(),
                                    commands,
                                ) else {
                                    continue;
                                };
                                let state_fits = arena_fits_with_lookahead(
                                    arena,
                                    state,
                                    Mode::Flat,
                                    commands,
                                    remaining,
                                    !line_suffix.is_empty(),
                                );
                                if state_fits {
                                    *should_remeasure = false;
                                    chosen = Some((Mode::Flat, state));
                                    break;
                                }
                            }
                            chosen.unwrap_or_else(|| {
                                (Mode::Break, fallback_group_state(nodes, contents, states))
                            })
                        }
                    }
                } else if should_break || arena.will_break(contents) {
                    (Mode::Break, contents)
                } else if cmd.mode() == Mode::Flat && !*should_remeasure {
                    // Prettier's printGroup flat pass-through (printer.js
                    // `mode === MODE_FLAT && !shouldRemeasure`): a group reached in
                    // flat mode sits inside a subtree some enclosing fits approval
                    // already measured flat — with look-ahead through the same
                    // pending commands — so re-measuring here returns true by
                    // construction and the fits walk is skipped. The approval's
                    // accounting holds until a hard line is forced out in flat mode
                    // (a fits walk ends at a hard line, leaving everything beyond
                    // it unmeasured): that arms `should_remeasure` (the `Line` /
                    // `MultilineText` arms, plus the fill renderer's unmeasured
                    // flat entries), and the next measured fits-true clears it.
                    (Mode::Flat, contents)
                } else {
                    let fits = arena_fits_with_lookahead(
                        arena,
                        contents,
                        Mode::Flat,
                        commands,
                        remaining_width(*pos, render),
                        !line_suffix.is_empty(),
                    );
                    if fits {
                        *should_remeasure = false;
                    }
                    (Mode::from_fits(fits), contents)
                };

                if keyed {
                    arena.record_keyed_group(group, chosen_mode);
                }
                cmd = cmd.with_mode(chosen_mode, chosen_doc);
                continue;
            }

            DocNode::IfBreak {
                break_doc,
                flat_doc,
                group_id,
            } => {
                // A keyed if_break reads the render's one keyed-group map, in the
                // top-level loop and in every sub-render alike; an unresolved group
                // reads as flat.
                let broke = match group_id {
                    Some(gid) => arena.keyed_group_broke(*gid),
                    None => cmd.mode() == Mode::Break,
                };
                let chosen = if broke { *break_doc } else { *flat_doc };
                cmd = cmd.with_doc(chosen);
                continue;
            }

            DocNode::IndentIfBreak { contents, group_id } => {
                let contents = *contents;
                cmd = if arena.keyed_group_broke(*group_id) {
                    cmd.indented(contents)
                } else {
                    cmd.with_doc(contents)
                };
                continue;
            }

            DocNode::Fill(range) => {
                let parts = range.resolve(children_vec);
                render_fill_iterative(
                    ctx,
                    parts,
                    output,
                    pos,
                    cmd.indent(),
                    &DocContext::default(),
                    commands,
                    !line_suffix.is_empty(),
                    should_remeasure,
                );
            }

            DocNode::WithContext { doc, context } => {
                let inner_doc = *doc;

                let keyed_probe = context.closer_line_probe();
                if (keyed_probe || context.flow_break_probe()) && policy.tracking_suffix() {
                    // Open a flow probe around this subtree: the sentinel pushed BELOW the
                    // inner doc pops after the whole subtree has rendered and records
                    // whether it emitted a newline — the answer the immediately following
                    // `hold_line_after_broken_flow` fill reads. Suffix-flush renders skip
                    // probes entirely (no flagged doc renders there, and state written
                    // out of order would go stale). A closer-line probe records its answer
                    // under the node it wraps: reading `cmd.doc` here would keep it live
                    // through the loop.
                    commands.push(cmd.with_doc(arena.flow_probe_end_node()));
                    arena.flow_probe_begin(output.len(), keyed_probe.then_some(inner_doc));
                }

                // A hold-flagged LINE — the leading boundary of the held inline-sibling wrap
                // (`DocArena::inline_sibling_line_group_held`) — consumes the immediately
                // preceding flow probe and renders as a forced break when the probed
                // predecessor broke; otherwise it descends as the ordinary collapsible line.
                // The group-shaped twin of the fill hook in `render_fill_iterative`: same
                // probe, same positional pairing (the wrap's command follows the sentinel
                // directly), and measurement never sees the flag — `arena_fits` descends
                // through `WithContext` — so the wrap's own fit decision is untouched.
                if context.hold_line_after_broken_flow()
                    && policy.tracking_suffix()
                    && let DocNode::Line(kind @ (LineKind::Normal | LineKind::Soft)) =
                        &nodes[inner_doc.index()]
                {
                    if arena.flow_probe_consume() {
                        render_line_node(
                            ctx,
                            *kind,
                            Mode::Break,
                            cmd.indent(),
                            output,
                            pos,
                            policy.tracking_suffix(),
                            line_suffix,
                            should_remeasure,
                        );
                    } else {
                        cmd = cmd.with_doc(inner_doc);
                        continue;
                    }
                } else if policy.tracking_suffix() {
                    if let DocNode::Fill(fill_range) = &nodes[inner_doc.index()] {
                        let context = context.clone();
                        let parts = fill_range.resolve(children_vec);
                        render_fill_iterative(
                            ctx,
                            parts,
                            output,
                            pos,
                            cmd.indent(),
                            &context,
                            commands,
                            !line_suffix.is_empty(),
                            should_remeasure,
                        );
                    } else {
                        cmd = cmd.with_doc(inner_doc);
                        continue;
                    }
                } else {
                    // Suffix-flush render: descend without the fill special case.
                    cmd = cmd.with_doc(inner_doc);
                    continue;
                }
            }

            DocNode::LineSuffix(inner) => {
                let inner = *inner;
                if policy.tracking_suffix() {
                    line_suffix.push(cmd.with_doc(inner));
                } else {
                    // Suffix-flush render: render suffix content inline.
                    cmd = cmd.with_doc(inner);
                    continue;
                }
            }

            DocNode::LineSuffixBoundary => {
                // A boundary with nothing pending is a no-op; with a suffix pending it
                // is a HARD LINE — the flush must end the line, or the deferred `//`
                // runs to end of line and swallows the code the boundary exists to
                // protect (`const x: T[K] = // c` + `y;`, the initializer inside the
                // comment). See `render_line_node` for why it is that node exactly.
                if policy.tracking_suffix() && !line_suffix.is_empty() {
                    render_line_node(
                        ctx,
                        LineKind::Hard,
                        cmd.mode(),
                        cmd.indent(),
                        output,
                        pos,
                        policy.tracking_suffix(),
                        line_suffix,
                        should_remeasure,
                    );
                }
            }

            DocNode::EmbedEnd { dedent_closer, .. } => {
                // Inert with nothing pending. With a run pending, this is the last line
                // end the embedded document owns: flush it here as the host's own run, and
                // when it ends in a `//` end the line too — at the closer's level — and shed
                // the one separator the host put before what follows (a space, or its own
                // break), which the break has made redundant. Whether it flushed is
                // recorded under the node's own id, which a host's `if_break_with_id`
                // reads ([`DocArena::embed_end`]): the value then ENDS on a comment.
                if policy.tracking_suffix() {
                    render_embed_end(
                        ctx,
                        nodes,
                        children_vec,
                        pool,
                        commands,
                        output,
                        pos,
                        line_suffix,
                        should_remeasure,
                        cmd,
                        *dedent_closer,
                        policy,
                        #[cfg(feature = "_internal_comment_check")]
                        ledger_on,
                    );
                }
            }

            DocNode::BreakParent | DocNode::FlushBreak => {
                // No-op during rendering (both act only on fits decisions)
            }

            DocNode::FlowProbeEnd => {
                // Close the innermost flow probe: record whether the probed subtree —
                // whose commands all popped before this sentinel — emitted a newline.
                close_flow_probe(arena, output, cmd.indent(), ctx.render);
            }

            DocNode::GatedState { contents, .. } => {
                // Transparent outside conditional-group state selection: the
                // later-states loop pushes an admitted state's contents, but a
                // chosen first state or a fallback state that is gated is pushed
                // as itself and passes through here. The probe is measure-only.
                let contents = *contents;
                cmd = cmd.with_doc(contents);
                continue;
            }
        }

        // Terminal arm: take the next pending command off the stack.
        match commands.pop() {
            Some(next) => cmd = next,
            None => break,
        }
    }
}

/// Render a single doc with specified mode (helper for Fill).
///
/// ⚠️ **`#[inline]` is load-bearing.** LTO folded this wrapper into
/// `render_fill_iterative` on its own until the sub-render's command stack
/// became a parked one — the two extra calls grew the body past the threshold
/// and it was emitted out of line, one call per fill segment. The signature of
/// that failure is `.text` moving the wrong way for the source change.
#[inline]
pub(super) fn render_single_doc(
    ctx: &RenderCtx<'_>,
    doc: DocId,
    output: &mut String,
    pos: &mut usize,
    indent: RenderIndent,
    mode: Mode,
    should_remeasure: &mut bool,
) {
    let mut line_suffix: LineSuffixBuf = SmallVec::new();
    render_single_doc_inner(
        ctx,
        doc,
        output,
        pos,
        indent,
        mode,
        Some(&mut line_suffix),
        should_remeasure,
    );
    flush_line_suffix(ctx, &mut line_suffix, output, pos, should_remeasure);
}

/// Unified single-doc renderer with optional suffix handling — the
/// sub-renderer behind fill segments ([`render_single_doc`]) and line-suffix
/// flushing (`suffix_buffer: None`, which renders suffix content inline). The
/// loop itself is [`render_doc_core`]; see [`SingleDocPolicy`] for what this
/// render does and doesn't do.
///
/// This wrapper looks dissolvable (its two callers could construct their own
/// policy and call [`render_doc_core`] directly), but that shape measured as
/// an instruction regression on every corpus — giving `render_doc_core`'s
/// single-doc instantiation two call sites flips its inlining and puts a call
/// on the hot per-line-break suffix-flush path. Keep the wrapper; re-attempt
/// only with an instruction-count gate.
// Remaining args are the MUTABLE render state (`output`/`pos`/`should_remeasure`, plus the
// work buffers). Deliberately not bundled: a struct would take their address and sink them out
// of registers in the hot loop — see `RenderCtx`, which carries only the shared context.
#[expect(clippy::too_many_arguments)]
pub(super) fn render_single_doc_inner(
    ctx: &RenderCtx<'_>,
    doc: DocId,
    output: &mut String,
    pos: &mut usize,
    indent: RenderIndent,
    mode: Mode,
    suffix_buffer: Option<&mut LineSuffixBuf>,
    should_remeasure: &mut bool,
) {
    let mut policy = SingleDocPolicy {
        tracking_suffix: suffix_buffer.is_some(),
        #[cfg(feature = "_internal_swallow_check")]
        swallow: SwallowTracker::join_render(),
    };
    let mut dummy_suffix: LineSuffixBuf = SmallVec::new();
    let line_suffix = suffix_buffer.unwrap_or(&mut dummy_suffix);

    // Sub-renders take their own parked stack rather than borrowing the
    // top-level one, which the enclosing render already holds — see
    // `DocArena::take_sub_render_stack`.
    let mut commands = ctx.arena.take_sub_render_stack();
    render_doc_core(
        ctx,
        doc,
        output,
        pos,
        indent,
        mode,
        &mut policy,
        &mut commands,
        line_suffix,
        should_remeasure,
    );
    ctx.arena.return_sub_render_stack(commands);
}

//
// Utilities
//

/// A run of the production indent, long enough that every indent a real document
/// reaches is one slice of it (the deepest over four app corpora is 14 levels).
/// Deeper runs chunk through it rather than falling back to a per-level push.
const INDENT_RUN: &str = "\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t\t";

/// Close the innermost flow probe at the end of its subtree, whose command had `indent`.
///
/// ⚠️ **Outlined for the render loop, which calls it once per probe.** Inlined there, the closer
/// check's string work costs every document instructions, the ones with no probe included. That
/// win shows only while the loop also keeps no `cmd.doc` live to open a probe
/// ([`DocArena::closer_line_probe`]'s key): either one alone measures as no change.
#[cold]
#[inline(never)]
fn close_flow_probe(arena: &DocArena, output: &str, indent: RenderIndent, render: &RenderConfig) {
    arena.flow_probe_finish(output, || {
        last_line_opens_with_closer(output, indent, render)
    });
}

/// Whether `output`'s last line is indented to exactly `indent` and opens with a closing
/// delimiter there — a [`DocArena::closer_line_probe`]'s question.
fn last_line_opens_with_closer(output: &str, indent: RenderIndent, render: &RenderConfig) -> bool {
    let line = output.rsplit('\n').next().unwrap_or(output);
    let mut lead = String::new();
    write_indentation(&mut lead, indent, render);
    line.strip_prefix(lead.as_str())
        .is_some_and(|rest| rest.starts_with([')', ']', '}']))
}

pub(super) fn write_indentation(output: &mut String, indent: RenderIndent, render: &RenderConfig) {
    let levels = indent.tabs();
    // One append per line, not one per level. `String::push_str` lowers a
    // runtime-length copy to an indirect `memcpy@plt`, so pushing the one-byte
    // indent once per level paid a call per byte — 246 K calls to move 246 KB
    // over a fuz_app pass, where 95% of lines indent four levels or fewer. A run
    // of the production indent is one slice of [`INDENT_RUN`], and the short arms
    // hand LLVM a constant length so those lines store the tabs inline with no
    // call at all (the `specialize_short_len!` mechanism, at a site whose source
    // is a constant too). The general arm stays for the `RenderConfig` seam's
    // other indent strings, which only the doc-builder unit tests spell.
    if render.indent.as_bytes() == b"\t" {
        match levels {
            0 => {}
            1 => output.push('\t'),
            2 => output.push_str("\t\t"),
            3 => output.push_str("\t\t\t"),
            4 => output.push_str("\t\t\t\t"),
            5 => output.push_str("\t\t\t\t\t"),
            6 => output.push_str("\t\t\t\t\t\t"),
            7 => output.push_str("\t\t\t\t\t\t\t"),
            8 => output.push_str("\t\t\t\t\t\t\t\t"),
            mut left => {
                while left > INDENT_RUN.len() {
                    output.push_str(INDENT_RUN);
                    left -= INDENT_RUN.len();
                }
                output.push_str(&INDENT_RUN[..left]);
            }
        }
    } else {
        for _ in 0..levels {
            output.push_str(render.indent);
        }
    }
    // Sub-tab alignment is literal spaces, so a closing delimiter stays under
    // its opener at any tab width (Prettier's `align` under `useTabs`).
    for _ in 0..indent.trailing_align_spaces() {
        output.push(' ');
    }
}

fn indent_width(level: usize, render: &RenderConfig) -> usize {
    level * indent_str_width(render.indent)
}

pub(super) fn line_start_column(indent: RenderIndent, render: &RenderConfig) -> usize {
    indent_width(indent.tabs(), render) + indent.trailing_align_spaces()
}

fn indent_str_width(indent: &str) -> usize {
    indent
        .chars()
        .map(|ch| if ch == '\t' { TAB_WIDTH } else { 1 })
        .sum()
}

#[cfg(test)]
mod column_arithmetic_tests {
    //! Equivalence/contract tests for this module's corpus-blind numeric facts —
    //! the column-advance and indent-width helpers that feed every `fits` verdict.
    //!
    //! **No corpus can grade these.** A column error only changes the *output*
    //! once a fits verdict lands exactly on the print width, so an arithmetic slip
    //! on a rare byte (a tab, a control char) or a rare position leaves every
    //! formatted file byte-identical — it sails through the fixtures and any size
    //! of format/wire diff (verified for the sibling `pooled_text_width`: a
    //! one-column tab error was invisible to an 11,696-file diff and caught only by
    //! its equivalence test). These are the only gates with power over their facts.
    //! Mutation testing (`cargo mutants -p tsv_lang --file '**/arena_render.rs'`)
    //! flagged each arm below as an unasserted survivor; corruption-verify any
    //! change here by breaking the arm and watching exactly one assertion fail.
    use super::RenderConfig;
    #[cfg(feature = "_internal_comment_check")]
    use super::RenderPurpose;
    use super::{
        INDENT_RUN, RenderIndent, indent_str_width, indent_width, line_start_column, trim_line_end,
        update_pos_for_text, write_indentation,
    };
    use crate::config::TAB_WIDTH;
    use crate::printing::visual_width;

    // --- update_pos_for_text / update_pos_for_text_unicode column advance ---

    /// Run `update_pos_for_text` (the ASCII fast path, which delegates the whole
    /// slice to `update_pos_for_text_unicode` on the first non-ASCII byte) and
    /// return the resulting column.
    fn advanced(pos: usize, s: &str) -> usize {
        let mut p = pos;
        update_pos_for_text(&mut p, s);
        p
    }

    /// The column after rendering `s` starting at column `pos`, spelled out
    /// independently of the fast path: a newline restarts the column at the width
    /// of the text after the last one; otherwise the width simply adds. This is
    /// the shape `update_pos_for_text_unicode` implements, kept as a *separate*
    /// copy here so a mutation to the source arithmetic desyncs the two and fires.
    fn reference(pos: usize, s: &str) -> usize {
        match s.rfind('\n') {
            Some(nl) => visual_width(&s[nl + 1..], TAB_WIDTH),
            None => pos + visual_width(s, TAB_WIDTH),
        }
    }

    fn assert_advance_agrees(pos: usize, s: &str) {
        assert_eq!(
            advanced(pos, s),
            reference(pos, s),
            "update_pos_for_text disagrees with the reference at pos {pos} on {s:?}"
        );
    }

    #[test]
    fn advance_agrees_on_exhaustive_short_strings() {
        // Every string of length 0-2 over an alphabet spanning each arm of the
        // byte walk (newline reset, tab expansion, plain ASCII, control/DEL — all
        // 0x00..=0x7f) and the non-ASCII hand-off (2-/3-/4-byte, combining mark,
        // ZWJ), at several starting columns so the `pos + w` accumulation and the
        // newline-reset-to-0 are both graded.
        let alphabet = [
            "a", "Z", "0", " ", "\t", "\n", "\x01", "\x7f", "é", "中", "🎉", "\u{0301}", "\u{200d}",
        ];
        for pos in [0usize, 1, 7, 42] {
            assert_advance_agrees(pos, "");
            for a in alphabet {
                assert_advance_agrees(pos, a);
                for b in alphabet {
                    assert_advance_agrees(pos, &format!("{a}{b}"));
                }
            }
        }
    }

    #[test]
    fn advance_agrees_on_realistic_and_boundary_inputs() {
        // Cases that pin specific arms: tab expansion, the newline reset (both
        // pure-ASCII, handled by the fast path, and non-ASCII, routed whole to
        // `_unicode` so its `rfind('\n') + 1` slice + tail measure are graded),
        // and a combining cluster crossing an ASCII boundary.
        for pos in [0usize, 5] {
            for s in [
                "identifier",
                "a\tb\tc",
                "line one\ntail",
                "\tindented\ttail",
                // Non-ASCII → the whole slice goes through `_unicode`; a newline
                // after the multibyte char grades its restart slice.
                "é\ntail",
                "中\tafter",
                "prefix\n中tail",
                "e\u{0301}x",
                "1\u{fe0f}\u{20e3}",
            ] {
                assert_advance_agrees(pos, s);
            }
        }
    }

    /// Every class byte at every alignment of a scan whose stride is **eight**.
    ///
    /// The exhaustive test above tops out at two characters, so it never enters
    /// `next_width_relevant`'s word loop at all — and the fast path is gated on that
    /// scan, whose failure modes are positional: a `\n` in the last lane (the column
    /// must restart, not accumulate), a `\t` only the scalar tail sees, a non-ASCII byte
    /// one past the final whole word. The lengths run past four whole words and the
    /// special visits **every** index in each, plus a plain run at every length so the
    /// `pos + len` answer is graded on its own. A wrong verdict here moves a column and
    /// therefore a fits verdict, and nothing else — which no corpus can see.
    #[test]
    fn advance_agrees_with_a_class_byte_at_every_alignment() {
        // One representative per arm, plus the bytes adjacent to the needles in value
        // order (`0x0b` and `0x7f` must NOT fire, `0x80` must).
        let specials = [
            "\t", "\n", "\x0b", "\x00", "\x7f", "\u{80}", "é", "中", "🎉",
        ];
        for pos in [0usize, 5, 42] {
            for len in 0..=40usize {
                assert_advance_agrees(pos, &"x".repeat(len));
                for special in specials {
                    for at in 0..=len {
                        let s = format!("{}{}{}", "x".repeat(at), special, "y".repeat(len - at));
                        assert_advance_agrees(pos, &s);
                    }
                }
            }
        }
    }

    // --- indent column math: indent_str_width / indent_width / line_start_column ---

    fn cfg(indent: &'static str) -> RenderConfig {
        RenderConfig {
            print_width: 100,
            indent,
            keeps_escaped_whitespace: false,
            opens_on_indentation: false,
            #[cfg(feature = "_internal_comment_check")]
            purpose: RenderPurpose::Output,
        }
    }

    // --- the line-break trim: plain, and CSS's escape-aware rule ---

    fn trimmed(text: &str, keeps_escaped_whitespace: bool) -> String {
        let render = RenderConfig {
            keeps_escaped_whitespace,
            ..cfg("\t")
        };
        let mut output = text.to_string();
        trim_line_end(&mut output, &render);
        output
    }

    #[test]
    fn trim_line_end_spares_an_escaped_whitespace_payload_only_when_asked() {
        // plain: every trailing space and tab goes, escape or not
        assert_eq!(trimmed("a\\ ", false), "a\\");
        assert_eq!(trimmed("a\\\t \t", false), "a\\");
        // escape-aware: the one byte an odd run of `\` escapes stays, the padding after it goes
        assert_eq!(trimmed("a\\ ", true), "a\\ ");
        assert_eq!(trimmed("a\\  \t", true), "a\\ ");
        assert_eq!(trimmed("a\\\t ", true), "a\\\t");
        assert_eq!(trimmed("a\\\\\\ ", true), "a\\\\\\ ");
        // an even run is an escaped backslash: the space after it is padding again
        assert_eq!(trimmed("a\\\\ ", true), "a\\\\");
        // nothing to trim, or nothing but whitespace
        assert_eq!(trimmed("a\\", true), "a\\");
        assert_eq!(trimmed("  ", true), "");
        assert_eq!(trimmed("\\ ", true), "\\ ");
    }

    #[test]
    fn indent_str_width_counts_tabs_as_tab_width() {
        // Each '\t' is TAB_WIDTH columns, every other char is 1.
        assert_eq!(indent_str_width(""), 0);
        assert_eq!(indent_str_width("\t"), TAB_WIDTH);
        assert_eq!(indent_str_width("\t\t"), 2 * TAB_WIDTH);
        assert_eq!(indent_str_width("  "), 2);
        assert_eq!(indent_str_width("    "), 4);
        // Mixed: the tab/non-tab split must not collapse to a constant.
        assert_eq!(indent_str_width(" \t "), 1 + TAB_WIDTH + 1);
    }

    #[test]
    fn indent_width_is_level_times_indent_str_width() {
        let tab = cfg("\t");
        let spaces = cfg("  ");
        assert_eq!(indent_width(0, &tab), 0);
        assert_eq!(indent_width(3, &tab), 3 * TAB_WIDTH);
        assert_eq!(indent_width(4, &spaces), 4 * 2);
    }

    #[test]
    fn line_start_column_adds_indent_and_alignment() {
        let tab = cfg("\t");
        assert_eq!(line_start_column(RenderIndent::level(0), &tab), 0);
        assert_eq!(
            line_start_column(RenderIndent::level(2), &tab),
            2 * TAB_WIDTH
        );
        // A sub-tab align adds literal spaces on top of the whole-tab column,
        // independent of TAB_WIDTH (the tab-width-agnostic alignment property).
        // Level 0 isolates the additive term (a `+`→`*` flip reads 0 here).
        assert_eq!(
            line_start_column(RenderIndent::level(0).aligned(3), &tab),
            3
        );
        assert_eq!(
            line_start_column(RenderIndent::level(2).aligned(2), &tab),
            2 * TAB_WIDTH + 2
        );
    }

    // --- write_indentation: the emitted whitespace itself ---

    /// The indentation a line starts with, spelled out independently of
    /// [`write_indentation`]'s specialized arms: the indent string once per
    /// level, then the sub-tab alignment as literal spaces.
    fn indent_reference(indent: RenderIndent, render: &RenderConfig) -> String {
        let mut s = render.indent.repeat(indent.tabs());
        for _ in 0..indent.trailing_align_spaces() {
            s.push(' ');
        }
        s
    }

    fn assert_indent_agrees(indent: RenderIndent, render: &RenderConfig) {
        let mut out = String::new();
        write_indentation(&mut out, indent, render);
        assert_eq!(
            out,
            indent_reference(indent, render),
            "write_indentation disagrees with the reference at {} levels (indent {:?}, align {})",
            indent.tabs(),
            render.indent,
            indent.trailing_align_spaces()
        );
    }

    #[test]
    fn write_indentation_agrees_with_the_reference_at_every_depth() {
        // The emitter takes a run of the production indent from one static
        // string, with the first few depths specialized to constant-length
        // stores — so the arms, the slice past them, and the chunking loop that
        // covers a depth deeper than the run are three separate code paths that
        // no corpus reaches past ~14 levels (the deepest real indent measured),
        // while the parser accepts nests thousands deep. Every depth up to two
        // full runs is graded here, which is the only place either boundary is.
        for render in [cfg("\t"), cfg("  "), cfg("")] {
            for level in 0..=(2 * INDENT_RUN.len() + 3) {
                assert_indent_agrees(RenderIndent::level(level), &render);
            }
        }
    }

    #[test]
    fn write_indentation_covers_alignment() {
        let tab = cfg("\t");
        // Sub-tab alignment follows the whole tabs, at every specialization arm
        // and past them.
        for level in [0usize, 1, 4, 8, 9, INDENT_RUN.len(), INDENT_RUN.len() + 1] {
            for align in [0u32, 1, 3] {
                assert_indent_agrees(RenderIndent::level(level).aligned(align), &tab);
            }
        }
    }
}

#[cfg(test)]
mod closer_line_probe_tests {
    use super::arena_print_doc;
    use crate::doc::arena::{DocArena, DocId};

    /// `{value as x}`, the clause on the value's last line where the probe says it opens with
    /// a closer, else on a line of its own once the value broke.
    fn head(d: &DocArena, value: DocId) -> DocId {
        let (probed, probe) = d.closer_line_probe(value);
        let group = d.group_with_id(probed);
        let hug = d.text(" as x");
        let own_line = d.concat(&[d.hardline(), d.text("as x")]);
        let broken = d.if_break_with_id(hug, own_line, probe);
        d.concat(&[
            d.text("{"),
            group.doc(),
            d.if_break_with_id(broken, hug, group),
            d.text("}"),
        ])
    }

    /// `open⏎\tx⏎close`.
    fn broken_list(d: &DocArena, open: &'static str, close: &'static str) -> DocId {
        d.concat(&[
            d.text(open),
            d.indent(d.concat(&[d.hardline(), d.text("x")])),
            d.hardline(),
            d.text(close),
        ])
    }

    #[test]
    fn a_last_line_opening_with_a_closer_at_the_nodes_indent_is_continued() {
        let d = DocArena::new();
        assert_eq!(
            arena_print_doc(&d, head(&d, broken_list(&d, "a(", ")"))),
            "{a(\n\tx\n) as x}"
        );
        assert_eq!(
            arena_print_doc(&d, head(&d, broken_list(&d, "a([", "], 1)"))),
            "{a([\n\tx\n], 1) as x}"
        );
        let nested = d.concat(&[
            d.text("b"),
            d.indent(d.concat(&[d.hardline(), head(&d, broken_list(&d, "a(", ")"))])),
        ]);
        assert_eq!(arena_print_doc(&d, nested), "b\n\t{a(\n\t\tx\n\t) as x}");
    }

    #[test]
    fn any_other_last_line_is_not() {
        let d = DocArena::new();
        // A closer one indent in, as a chain broken one call per line leaves it.
        let chain = d.concat(&[
            d.text("a"),
            d.indent(d.concat(&[d.hardline(), broken_list(&d, ".b(", ")")])),
        ]);
        assert_eq!(
            arena_print_doc(&d, head(&d, chain)),
            "{a\n\t.b(\n\t\tx\n\t)\nas x}"
        );
        // Content at the node's indent.
        let content = d.concat(&[d.text("a"), d.hardline(), d.text("b)")]);
        assert_eq!(arena_print_doc(&d, head(&d, content)), "{a\nb)\nas x}");
        // A closer that opens its line, in content that broke no line of its own.
        let (probed, probe) = d.closer_line_probe(d.text(")"));
        let answer = d.if_break_with_id(d.text(" yes"), d.text(" no"), probe);
        let unbroken = d.concat(&[d.text("a"), d.hardline(), probed, answer]);
        assert_eq!(arena_print_doc(&d, unbroken), "a\n) no");
        // No break at all: the group's flat arm answers.
        assert_eq!(arena_print_doc(&d, head(&d, d.text(")"))), "{) as x}");
    }

    #[test]
    fn a_probed_groups_own_mode_is_kept_apart() {
        let d = DocArena::new();
        // The group breaks, and its last line opens with content: the group reads as broken
        // and the probe answers no.
        let content = d.concat(&[d.text("a"), d.hardline(), d.text("b")]);
        let group = d.group_with_id(content);
        let (probed, probe) = d.closer_line_probe(group.doc());
        let of_group = d.if_break_with_id(d.text(" broke"), d.text(" flat"), group);
        let of_probe = d.if_break_with_id(d.text(" yes"), d.text(" no"), probe);
        let doc = d.concat(&[probed, of_group, of_probe]);
        assert_eq!(arena_print_doc(&d, doc), "a\nb broke no");
    }

    #[test]
    fn each_probe_answers_for_its_own_node() {
        let d = DocArena::new();
        let first = head(&d, broken_list(&d, "a(", ")"));
        let content = d.concat(&[d.text("a"), d.hardline(), d.text("b")]);
        let both = d.concat(&[first, head(&d, content)]);
        assert_eq!(arena_print_doc(&d, both), "{a(\n\tx\n) as x}{a\nb\nas x}");
    }
}

#[cfg(test)]
mod render_base_contract_tests {
    //! The `*_into` entry points' "(empty) buffer" is a **requirement**, and this
    //! is the executable form of it — the reason
    //! [`crate::OutputBuffer::as_empty_render_target`] hands back `None` rather
    //! than trusting its caller.
    //!
    //! **No corpus can grade this**, in either direction. Today's only in-place
    //! caller (`tsv_ts`'s whole-program render) always arrives on a fresh printer,
    //! so removing the refusal changes no output at all and every fixture, format
    //! diff and wire diff stays green; the bug it prevents arrives with the *next*
    //! caller, and arrives as text silently eaten from in front of the doc.
    use super::{
        arena_print_doc_with_indent_resolved_into,
        arena_print_doc_with_indent_resolved_preserve_whitespace_into,
    };
    use crate::doc::arena::DocArena;

    /// A doc whose first command is a hard line break — the shape that reaches the
    /// trim before it has written anything of its own.
    fn break_first_doc(d: &DocArena) -> crate::doc::arena::DocId {
        let parts = [d.hardline(), d.text("b")];
        d.concat(&parts)
    }

    #[test]
    fn a_non_empty_base_lets_the_line_break_trim_reach_backwards() {
        let d = DocArena::new();
        let doc = break_first_doc(&d);

        // The contract-honouring shape: render into an empty buffer, then append.
        let mut scratch = String::new();
        arena_print_doc_with_indent_resolved_into(&d, doc, 0, 0, "", &mut scratch);
        let mut appended = String::from("x\t");
        appended.push_str(&scratch);

        // The same doc rendered into a buffer that already holds `"x\t"`.
        let mut in_place = String::from("x\t");
        arena_print_doc_with_indent_resolved_into(&d, doc, 0, 0, "", &mut in_place);

        assert_eq!(appended, "x\t\nb");
        assert_eq!(
            in_place, "x\nb",
            "`trim_line_end` runs before the doc's first newline and \
             has no floor, so it eats the tab the doc never wrote"
        );
        assert_ne!(
            appended, in_place,
            "if these ever agree, the trims have grown a floor and \
             `as_empty_render_target`'s refusal can be widened"
        );
    }

    #[test]
    fn a_non_empty_base_also_loses_bytes_through_the_final_line_trim() {
        // The preserve-whitespace entry point skips only the FINAL-line trim, so
        // the interior trim above still bites there; the default entry point adds
        // the final-line trim, which reaches back over an empty render outright.
        let d = DocArena::new();
        let empty_doc = d.text("");

        let mut in_place = String::from("x\t");
        arena_print_doc_with_indent_resolved_into(&d, empty_doc, 0, 0, "", &mut in_place);
        assert_eq!(
            in_place, "x",
            "a doc that writes nothing still truncates a non-empty base"
        );

        let mut preserved = String::from("x\t");
        arena_print_doc_with_indent_resolved_preserve_whitespace_into(
            &d,
            empty_doc,
            0,
            0,
            "",
            &mut preserved,
        );
        assert_eq!(
            preserved, "x\t",
            "the preserve-whitespace entry point skips the final-line trim, so this \
             one base survives — the interior trim is what the other test pins"
        );
    }

    #[test]
    fn an_empty_base_is_what_makes_rendering_in_place_byte_identical() {
        // The positive half: with nothing in front of the doc's first byte, both
        // shapes agree, which is the whole licence `write_arena_doc` takes.
        let d = DocArena::new();
        for doc in [break_first_doc(&d), d.text(""), d.text("b")] {
            let mut scratch = String::new();
            arena_print_doc_with_indent_resolved_into(&d, doc, 0, 0, "", &mut scratch);
            let mut in_place = String::new();
            arena_print_doc_with_indent_resolved_into(&d, doc, 0, 0, "", &mut in_place);
            assert_eq!(scratch, in_place);
        }
    }
}
