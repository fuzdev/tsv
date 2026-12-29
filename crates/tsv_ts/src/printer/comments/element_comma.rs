// Trailing comments around a list element's separator comma.
//
// The single source of the `trailingComma: 'none'` comment-position contract for
// element lists: block comments before the comma stay before it, a block comment
// after the comma is preserved after it — on the last element (whose comma isn't
// emitted), ahead of a line comment in the same trailing run, and where the block ends
// the comma's own line (`after_comma`, below) — and line comments go after the comma via
// `line_suffix` (zero width). Prettier relocates every one of those blocks before the
// comma; see conformance_prettier_ts_comments.md §Comment relocation. Shared by the
// object-literal, object/array destructuring-pattern, import/export specifier and
// enum-member loops so the ordering can't drift between them. (The array literal answers
// the same rule through its own paired trailing/leading predicate — holes and the fill path don't
// fit this collector's shape. Its comma arm is [`block_is_before_comma`], shared with
// this collector's classifier, and a run behind a stripped-paren interior renders
// through the same [`Printer::push_element_share_and_run`]; the block's ORDER past the
// comma is still its own, so a change to THAT has to be mirrored there.)
//
// This side is half of a partition: what it does NOT claim leads the next element,
// and every caller resumes its own leading scan at `end_pos`. See
// docs/comments.md §The element-comma seam for the two rules that keeps honest.
//
// The comma is located with `find_comma_in_range` (comment/string-skipping,
// bounded by the element's upper boundary), so a comma inside an earlier comment
// (`a /* , */ /* x */, b`) is never mistaken for the separator and the following
// comment is not relocated across it.

use super::{CommentVec, Printer, ShareSite};
use crate::ast::AstView;
use crate::lexer::{is_es_line_terminator, is_es_whitespace};
use smallvec::SmallVec;
use tsv_lang::Comment;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// Does a block comment at `start` in the element's trailing run sit on the trailing
/// side of its separator? The element-comma partition's **comma arm**, stated once and shared by
/// [`Printer::collect_trailing_comments`] and the array literal's paired predicate
/// (`block_comment_trails_prev_element`) so the two can't drift: before the comma the
/// block trails the element, and on the LAST element the comma is never emitted
/// (`trailingComma: 'none'`), so "before" and "after" it are one position and the whole
/// run trails. A block past a non-last element's comma is NOT covered here — that is
/// the callers' own second arm (the deferred-line-comment order rule).
pub(in crate::printer) fn block_is_before_comma(
    is_last: bool,
    comma_pos: Option<u32>,
    start: u32,
) -> bool {
    is_last || comma_pos.is_none_or(|comma| start < comma)
}

/// Does this trailing run end in a DEFERRING line comment — one that will ride out on a
/// `line_suffix`, so every block ahead of it must be claimed with it or come back
/// reordered behind it?
///
/// A boolean rather than a position, and that is a fact about the run, not a shortcut: a
/// `//` can only be its LAST member ([`Printer::trailing_comment_run`] stops there), so
/// every block in the run provably precedes it. Both readers of that fact — this module's
/// classifier and the array literal's `element_gap_split` — ask it here.
pub(in crate::printer) fn run_defers_line(run: &[&Comment]) -> bool {
    run.last().is_some_and(|c| !c.is_block)
}

/// Where the gap after the real element in slot `idx` ENDS — at the next REAL element,
/// however many elisions lie in between. `None` when only holes follow, which each
/// container answers with its own trailing position (`array_gap_end`,
/// `array_pattern_gap_end`, the two one-line namers that supply that fallback).
///
/// [`Printer::element_gap_split`] divides this gap between its two emitters; this is the
/// gap itself, and only a container with holes has to compute it. **An elision opens no
/// gap of its own**: it prints nothing and its comma is re-emitted structure outside every
/// element span, so however many holes intervene the region between two real elements is
/// ONE gap that both emitters must measure the same way. A one-slot lookup that gives up
/// at a hole hands the whole rest of the container to the earlier element, which then
/// claims a comment the later one claims too — `[a, , b // c] = x` printed the `//` on
/// BOTH (`docs/comments.md` §The element-comma seam: unclaimed is a DROP, doubly-claimed a
/// DOUBLE-PRINT).
///
/// ⚠️ **The BLANK-line scan does not end here** — it stops earlier, at
/// [`Printer::hole_slot_comma`]. Two questions, two far ends, and answering either with
/// the other's is a bug pointing the opposite way.
///
/// The array literal and the array pattern share it, each holding a list of optional ids.
pub(in crate::printer) fn next_real_element_start(
    view: AstView<'_>,
    elements: &[Option<crate::ast::ExprId>],
    idx: usize,
) -> Option<u32> {
    elements[idx + 1..]
        .iter()
        .find_map(|e| e.map(|e| view.expr(e).span().start))
}

/// Trailing comments collected for a list element (property or array element)
pub(in crate::printer) struct TrailingComments<'a> {
    /// Block comments emitted in source order, before the emitted comma. A last
    /// element's after-comma block is included here too — its comma is `None`
    /// (trailingComma: 'none'), so "before the comma" and "after the comma" are the same
    /// position and the whole run trails the element together (prettier relocates an
    /// after-comma block before the comma; see conformance_prettier_ts_comments.md).
    before_comma: SmallVec<[&'a Comment; 2]>,
    /// Block comments the author wrote **after** the comma that stay on its line rather than
    /// leading the next element. Two kinds do: a run whose last block ends the comma's line
    /// (`a, /* c */⏎b`, [`Printer::comma_line_run_end`]), and the blocks the run's line
    /// comment follows (`a, /* c1 */ // c2`). In the second, the line comment defers
    /// through `line_suffix`, so a block left to lead the next element would render *after*
    /// it — the pair comes out reordered, and in the pattern builders (which resume their leading scan past this
    /// run) it was skipped by both emitters and DROPPED outright. Emitted between the
    /// comma and the line suffix, which is exactly where it was written. Same rule, same
    /// reason as `Printer::push_trailing_comments_in_range`'s deferred-run block.
    after_comma: SmallVec<[&'a Comment; 2]>,
    /// The one line comment that goes after the comma (in `line_suffix`), if the run had
    /// one. At most one **by construction**: a `//` runs to end of line, so it can only be
    /// the run's last member ([`Printer::trailing_comment_run`]) — and a second deferred
    /// one would weld onto the first's output line rather than render.
    line: Option<&'a Comment>,
    /// The element's stripped-paren interior when it stands between the element's text and
    /// this run ([`Printer::paren_interior_separates_run`]) — a spread's or rest's own-line
    /// share, or a same-line `//` its own doc defers. The run then follows the interior
    /// ([`Printer::push_element_share_and_run`]) and the comma moves up against the
    /// element, so every block of the run is past the comma: `before_comma` stays empty on
    /// an element the list continues past. A run that leads the next element
    /// ([`Printer::run_leads_next_item`]) is handed to it instead
    /// ([`TrailingComments::leads_next`]). `None` for every other element.
    behind_interior: Option<Span>,
    /// The run displaced past the comma that LEADS the next element
    /// ([`Printer::run_leads_next_item`]): claimed here (`end_pos` covers it) and handed to
    /// the caller, which prints it ahead of the next element's own leading run
    /// ([`Printer::push_run_leading_next_item`]). Empty for every other element.
    pub(in crate::printer) leads_next: SmallVec<[&'a Comment; 2]>,
    /// Position after all trailing comments (for updating prev_end)
    pub(in crate::printer) end_pos: u32,
    /// Whether the author left a blank line between the element and a comma whose line run
    /// this element claimed (`a⏎⏎, /* c */⏎b`). `end_pos` is past that blank, so a list on
    /// prettier's `isNextLineEmpty` rule, which sees a blank ahead of the comma, hands this to
    /// [`Printer::push_item_blank_separator`] and keeps the blank below the comment. The
    /// array family measures past the comma and does not.
    pub(in crate::printer) blank_ahead_of_comma: bool,
}

impl TrailingComments<'_> {
    /// Whether this run was collected behind the element's stripped-paren interior
    /// ([`TrailingComments::behind_interior`]) — the comma then sits against the element,
    /// so the separator to the next element measures an author blank from the run's end,
    /// not across the comma's own line ([`Printer::blank_before_next_item`]).
    pub(in crate::printer) fn is_behind_interior(&self) -> bool {
        self.behind_interior.is_some()
    }
}

impl<'a> Printer<'a> {
    /// Where a list element's trailing-comment scan starts: its PRINTED end
    /// ([`crate::ast::Expression::printed_end`], which carries the argument),
    /// except under a format-ignore FREEZE, where it is the end of the frozen slice.
    ///
    /// The freeze arm is the whole reason this is a named question rather than a field
    /// read. A frozen element prints its source **verbatim**, stripped-paren shell and
    /// interior comment included, so the anchor must be the end of what that slice PRINTED;
    /// an inner anchor hands the seam a comment already on the page and prints it TWICE —
    /// and once more on every later pass, since the emitted form still carries the
    /// directive and re-freezes.
    ///
    /// ⚠️ **The slice, not a `bool` plus the node's span end.** The two agree at every
    /// freeze site today, but "did something freeze?" and "how far did we print?" are one
    /// question here, and asking the first is how the second gets answered by the wrong
    /// arm: a parameter has TWO freeze positions — the list gap
    /// ([`Self::param_frozen_span`]) and the decorators→binding gap
    /// ([`Self::param_binding_frozen_span`]) — and the outer one alone reports "not
    /// frozen" for a binding the inner one printed raw. Each family resolves its own
    /// `Option<Span>` and hands it here.
    #[inline]
    pub(in crate::printer) fn element_claim_anchor(frozen: Option<Span>, printed_end: u32) -> u32 {
        frozen.map_or(printed_end, |slice| slice.end)
    }

    /// `elem_end` advanced past the closers of a stripped paren shell — source the
    /// element's doc CONSUMED but did not print, and which no span covers.
    ///
    /// For the callers that measure a *distance* across this gap rather than claim a
    /// comment in it: a blank-line scan. Where the element node's span ends INSIDE its
    /// shell (an array pattern's element is the bare `Identifier`), a scan anchored on the
    /// span counts the shell's own line breaks as an author blank and FABRICATES one —
    /// `[a, (⏎b⏎)⏎/* c */] = x` grew a blank line above `/* c */` that the bare authoring
    /// (`[a, b⏎/* c */] = x`) does not. The fabricated form is stable once printed, so no
    /// ratchet sees it: `fabrication:audit` grades pristine seeds only.
    ///
    /// ⚠️ **Not the seam's anchor**, which must stay at the element's own end so a comment
    /// in the shell's INTERIOR still has a claimant (`docs/comments.md` §The element-comma
    /// seam). The two coexist because this scan **stops at the first comment** (a `/`) and
    /// steps over nothing but `)` and whitespace, so it can never advance past comment
    /// text. It also returns the position just *after* the last closer, never past the
    /// whitespace behind it — a blank line the author wrote below the `)` is authorship and
    /// must still be measured. `bound` is the caller's region end (the closing delimiter,
    /// or an annotation's start).
    pub(in crate::printer) fn element_shell_end(&self, elem_end: u32, bound: u32) -> u32 {
        let bytes = self.source.as_bytes();
        let end = (bound as usize).min(bytes.len());
        let mut i = elem_end as usize;
        let mut shell_end = elem_end;
        while i < end {
            match bytes[i] {
                b')' => {
                    i += 1;
                    shell_end = i as u32;
                }
                b' ' | b'\t' | b'\n' | b'\r' => i += 1,
                _ => break,
            }
        }
        shell_end
    }

    /// Where a blank-line scan STOPS when the next slot is a HOLE: at the hole's own
    /// comma — the SECOND comma past this element, the first being the element's own
    /// separator (`next_real`, the far end of the gap, when either is missing).
    ///
    /// A hole prints nothing, so the next slot's "printed content" is that comma alone and
    /// none of the three spellings a real element's bound has applies. Everything a caller
    /// emits in this gap prints *past* it, and a scan run that far reads the hole's own line
    /// break as an author blank line. The complement is prettier's `node &&`: the blank
    /// **after** a hole is structure, so nothing measures one — only the blank ahead of it,
    /// which the author wrote against this element, survives.
    ///
    /// Stated once because both array containers ask it: one that skips the gap entirely
    /// when a hole follows DROPS the author's blank (`[a,⏎⏎,⏎b // c] = x`).
    pub(in crate::printer) fn hole_slot_comma(&self, elem_end: u32, next_real: u32) -> u32 {
        self.find_comma_in_range(elem_end, next_real)
            .and_then(|comma| self.find_comma_in_range(comma + 1, next_real))
            .unwrap_or(next_real)
    }

    /// Where a list item's INLINE trailing run ends, for the width-layout emitters that
    /// claim `[item_end, comma_pos)` wholesale and then resume the next item's leading scan
    /// past the comma.
    ///
    /// [`Self::trailing_comment_run`] bounded at the separator, and the same partition:
    /// the prefix of comments that FOLLOW CONTENT on their line trails this item; the first
    /// one starting a line of its own LEADS the next item, and everything behind it goes
    /// with it. Claiming the whole range instead trails a comment the author wrote on its
    /// own line (`{ a⏎/* c */, b }` → `{ a /* c */, b }`), sliding it BACKWARD across the
    /// item's own comma — the one direction `docs/comments.md` §The element-comma seam says
    /// tsv refuses, and a rebinding every other list family (and prettier) declines to make.
    ///
    /// ⚠️ **The caller must resume its leading scan HERE, not past the comma.** The two
    /// answers partition one gap: a comment this run leaves unclaimed has no other emitter
    /// before the separator, so a `prev_end = comma_pos + 1` resume DROPS it.
    pub(in crate::printer) fn inline_trailing_run_end(&self, item_end: u32, comma_pos: u32) -> u32 {
        self.trailing_comment_run(item_end, comma_pos)
            .last()
            .map_or(item_end, |c| c.span.end)
    }

    /// Emit a non-last item's inline trailing run and return the caller's new `prev_end` —
    /// the whole width-layout spelling of the seam in one call, so the emit range and the
    /// resume anchor cannot be given different ends.
    ///
    /// The two halves are one decision ([`Self::inline_trailing_run_end`]): claiming
    /// `[item_end, comma_pos)` wholesale drags an own-line comment BACKWARD across the
    /// item's comma, and resuming past the comma DROPS whatever the run left behind. Every
    /// caller that wrote them as separate statements had to restate that coupling in a
    /// comment; here it is the signature. Shared by the specifier list, the tuple type and
    /// the function-type parameter list — the width-laid-out (`d.line()`) families whose
    /// trailing emitter is [`Self::append_trailing_inline_block_comments`]. The
    /// type-parameter/argument lists emit the same run through
    /// `build_comments_between_filtered` and so take the bare end.
    pub(in crate::printer) fn push_item_trailing_run(
        &self,
        parts: &mut DocBuf,
        item_end: u32,
        next_start: u32,
    ) -> u32 {
        let comma_pos = self.find_list_comma(item_end, next_start);
        let run_end = self.inline_trailing_run_end(item_end, comma_pos);
        self.append_trailing_inline_block_comments(parts, item_end, run_end);
        run_end
    }

    /// Where the block run the author left on a separator comma's line ends — `None` when the
    /// gap holds none, and what follows the comma leads the next item.
    ///
    /// **One rule for every comma list**: a block after the comma with its line ending there
    /// (`x, /* c */⏎y`) stays on the comma's line, and the next item goes below it when the
    /// list breaks. A list that fits prints on one line, where the comment stands between the
    /// two either way. Prettier moves the comment before the comma
    /// (conformance_prettier_ts_comments.md §Comment relocation).
    ///
    /// The run is a prefix of what follows the comma, and ends at the first block with a
    /// newline after it; a newline inside a multi-line block does not end it
    /// (`x, /* a⏎a */ /* b */⏎y`). What it declines:
    ///
    /// - a run whose last block is glued to the next item (`x, /* a */ /* b */ y`), which
    ///   leads that item whole;
    /// - a run ending in a `//` (`x, /* a */ // b`), whose blocks follow the line comment's
    ///   own rule in each list;
    /// - any run behind a comment that leads the next item — one on a line of its own before
    ///   the comma (`x⏎/* a */, /* b */⏎y`), since the run would jump ahead of it;
    /// - a gap holding an elision (`[x, /* a */⏎, y]`), where a comment slides forward past
    ///   the hole to the next real element;
    /// - any run behind an item whose doc may still hold a comment back when it ends — one from
    ///   a pair the output drops (`x + (a // c⏎), /* d */⏎y`) waits for the line's end, and the
    ///   run would print ahead of it.
    ///
    /// `item` is the previous item's doc, which alone knows what it may hold back
    /// (`DocArena::may_hold_run_at_end`). The answer is static, so it declines wherever some
    /// layout could hold the comment, and that takes in an item that prints it on a line of its
    /// own (`f(x + (a // c⏎)), /* d */⏎y`, where the call breaks around `// c`): the run leads
    /// the next item there too. Written without the dropped pair
    /// (`f(⏎x + a // c⏎), /* d */⏎y`), the same comment is not held and the run stays. A pair the
    /// output keeps prints its own `//` inside and closes on a `DocArena::line_suffix_boundary`,
    /// which this reads as flushed (`(A | B // c⏎)[], /* d */⏎C`). Nor is anything held past a
    /// multi-line block ahead of the comma ([`Self::multiline_block_ends_at_comma`]).
    /// `None` only where the item can hold no comment or the answer cannot change what the
    /// caller reads.
    ///
    /// `item_end` is the previous item's end, or anywhere up to the end of the trailing run
    /// already claimed for it. A list that prints every block ahead of the comma on the
    /// item's line, own-line ones included, has claimed the whole of that side and passes the
    /// comma: nothing before it leads the next item there. Not where a `//` is ahead of the
    /// comma, which would comment out the comma and the run.
    pub(in crate::printer) fn comma_line_run_end(
        &self,
        item: Option<DocId>,
        item_end: u32,
        comma_pos: u32,
        next_start: u32,
    ) -> Option<u32> {
        let run_end = self
            .comments_to_emit_between(item_end, next_start)
            .take_while(|c| {
                c.is_block
                    && self.comment_follows_content_on_its_line(c)
                    && (c.span.start < comma_pos || self.comment_on_comma_line(comma_pos, c))
            })
            .find(|c| c.span.start > comma_pos && !self.comment_hugs_next(c))
            .map(|c| c.span.end)?;
        let declined = self
            .find_comma_in_range(comma_pos + 1, next_start)
            .is_some()
            || item.is_some_and(|item| {
                self.d().may_hold_run_at_end(item, self.source)
                    && !self.multiline_block_ends_at_comma(comma_pos)
            });
        (!declined).then_some(run_end)
    }

    /// Whether the block run written right ahead of the comma at `comma_pos` holds a multi-line
    /// block. It prints ahead of the comma, and its newlines flush whatever the item before it
    /// holds back, so nothing is held at the comma. Read back from the comma because a caller
    /// may have claimed that side of the gap already; the item's own doc answers for a block
    /// printed inside it. The run then stays behind an item the doc alone reads as holding a
    /// comment it prints inside (`f(x + (a // c⏎)) /* d⏎d */, /* e */⏎y`).
    fn multiline_block_ends_at_comma(&self, comma_pos: u32) -> bool {
        let mut pos = comma_pos;
        loop {
            let ahead = Span::new(0, pos).text(self.source);
            let trimmed = ahead
                .trim_end_matches(|c| is_es_whitespace(c) || is_es_line_terminator(c))
                .len() as u32;
            match self
                .comment_ending_within(trimmed, pos)
                .filter(|c| c.is_block)
            {
                Some(block) if block.multiline => return true,
                Some(block) => pos = block.span.start,
                None => return false,
            }
        }
    }

    /// Push a separator comma and the block run the author left on its line
    /// ([`Self::comma_line_run_end`]), for the list builders that emit their own commas.
    /// Returns where the next item's leading run resumes, or `None` when the comma took no
    /// run and the caller's own anchor stands.
    pub(in crate::printer) fn push_comma_and_line_run(
        &self,
        parts: &mut DocBuf,
        item: Option<DocId>,
        item_end: u32,
        next_start: u32,
    ) -> Option<u32> {
        parts.push(self.d().text(","));
        if !self.has_comments_to_emit_between(item_end, next_start) {
            return None;
        }
        let comma_pos = self.find_comma_in_range(item_end, next_start)?;
        let run_end = self.comma_line_run_end(item, item_end, comma_pos, next_start)?;
        self.push_inline_block_run(parts, comma_pos + 1, run_end);
        Some(run_end)
    }

    /// The trailing RUN in a list element's gap: the prefix of `[start, end)`'s to-emit
    /// comments that FOLLOW CONTENT on their line, ending AT the first line comment.
    ///
    /// The **positional** half of the element-comma partition, stated once for
    /// [`Self::collect_trailing_comments`] and the array literal's split
    /// (`element_gap_split`, which layers the comma-side test on top per block). The two
    /// have drifted apart before, and both properties are load-bearing:
    ///
    /// - **The source reading** ([`Self::comment_follows_content_on_its_line`]), because
    ///   two kinds of text no item span covers sit in this gap — a stripped paren shell's
    ///   `)` and the list's own comma — and an `is_same_line(elem_end, …)` gate is blind
    ///   to both, so a comment glued to either read as own-line and crossed the separator.
    ///   Asked of BOTH kinds: [`Self::is_own_line_comment`]'s `!is_block` short-circuit is
    ///   a layout answer and calls every line comment own-line. It also subsumes the
    ///   anchor walk this replaces — what the author wrote after a multi-line block's `*/`
    ///   (`{ a: 1 } /* c⏎c2 */ // t`) follows content on its line, so no anchor has to be
    ///   advanced over the block to keep the rest of the run claimed.
    /// - **Ending at the first line comment**, which an anchored gate would guarantee
    ///   for free: a `//` runs to end of line, so nothing could share the element's line
    ///   behind one. Per-comment, every comment after a `//` starts a fresh line and would
    ///   pass the gate — and a second deferred `//` WELDS onto the first's output line,
    ///   its delimiter becoming text inside the first comment, swallowing the code behind
    ///   it (`[A// c⏎,// c2⏎B]`). The print-once ledger is blind to the weld (each comment
    ///   is printed exactly once); `gaps:audit`'s swallow arm is what catches it.
    ///
    /// The run is therefore always a PREFIX of the gap's comments, which is what lets a
    /// caller resume its own leading scan at its end and see everything left over. See
    /// docs/comments.md §The element-comma seam.
    pub(in crate::printer) fn trailing_comment_run(
        &self,
        start: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + '_ {
        let mut past_line_comment = false;
        self.comments_to_emit_between(start, end)
            .take_while(move |c| {
                let claimed = !past_line_comment && self.comment_follows_content_on_its_line(c);
                past_line_comment |= !c.is_block;
                claimed
            })
    }

    /// The LAST item→closer gap's trailing claim — the same prefix walk as
    /// [`Self::trailing_comment_run`], with one deliberate difference on **line**
    /// comments.
    ///
    /// A **block** takes the source reading, exactly as the inter-item seam does, and for
    /// the same reason: the list's own comma sits in this gap covered by no item span, so
    /// an `is_same_line(item_end, …)` reading calls a comment glued to it own-line and
    /// opens a list that fits.
    ///
    /// A **line** comment keeps an ANCHOR reading, which is the sanctioned divergence
    /// `last_item_line_after_comma_prettier_divergence` (conformance_prettier_ts_comments.md
    /// §Comment relocation, "**Last**-item trailing-comma line comment"). Prettier hoists a
    /// `//` written after a comma the author gave its own line onto the item; tsv keeps the
    /// line the author gave it, because a last item's comma is **deleted** under
    /// `trailingComma: 'none'` and so is not a position in the output that a comment could
    /// be pulled back onto. A `//` on the item's own line still trails it, which is what
    /// the anchor answers.
    ///
    /// ⚠️ **The two kinds genuinely part ways here, and that is the whole point of a
    /// second walk.** The after-comma anchor's argument — the printer pulls the comma back
    /// onto the item's line — reaches a *block* through the source it is glued to, and
    /// stops at a `//` that has no comma left to be written against
    /// (`docs/comments.md` §Own-line-ness is a SOURCE question).
    ///
    /// ⚠️ **The anchor is the last CLAIMED comment, not `item_end`** — the sanction's
    /// licence stops where its argument does, and its argument is about the **comma**. A
    /// comment this run already claimed is content the printer *itself* pulls onto the
    /// item's line, so a `//` the author glued behind its `*/` has to come along: leaving
    /// it on `item_end`'s line strands it, splitting a pair the author wrote as one
    /// (`f(a⏎, /* b */ // c)` → `a /* b */` with `// c` dropped to its own line, while the
    /// block it was written against moved up without it). Only a `//` with **nothing but
    /// the deleted comma** ahead of it on its line is the sanctioned case, and that is
    /// exactly what an un-advanced anchor still answers. Pinned by
    /// `calls/trailing_arg_glued_run`.
    pub(in crate::printer) fn closer_trailing_comment_run(
        &self,
        item_end: u32,
        end: u32,
    ) -> impl Iterator<Item = &'a Comment> + '_ {
        let mut past_line_comment = false;
        let mut anchor = item_end;
        self.comments_to_emit_between(item_end, end)
            .take_while(move |c| {
                let claimed = !past_line_comment
                    && if c.is_block {
                        self.comment_follows_content_on_its_line(c)
                    } else {
                        self.is_same_line(anchor, c.span.start)
                    };
                if claimed {
                    anchor = c.span.end;
                }
                past_line_comment |= !c.is_block;
                claimed
            })
    }

    /// Where a LAST item→closer gap's trailing run ends — the closer twin of
    /// [`Self::inline_trailing_run_end`], over [`Self::closer_trailing_comment_run`] instead
    /// of the inter-item walk.
    ///
    /// The run is a PREFIX, so its end is also where the gap's own-line half begins: an
    /// emitter walking the whole gap asks `comment.span.end <= run_end` per comment and the
    /// two halves partition it by construction. `item_end` when the run is empty, which is
    /// what makes that comparison false for every comment.
    pub(in crate::printer) fn closer_trailing_run_end(&self, item_end: u32, end: u32) -> u32 {
        self.closer_trailing_comment_run(item_end, end)
            .last()
            .map_or(item_end, |c| c.span.end)
    }

    /// Collect trailing comments for a list element (property or array element)
    ///
    /// Trailing comments are the ones that follow CONTENT on their line
    /// ([`Printer::comment_follows_content_on_its_line`] — the source reading, so the
    /// erased `)` of a stripped paren shell and the comma both count as content):
    /// - Block comments: BEFORE the comma, or after it when a line comment follows or the
    ///   run ends the comma's line (see [`TrailingComments::after_comma`])
    /// - Line comments: always belong to this element (they consume the rest of the line)
    ///
    /// The claimed run is always a **prefix** of the gap's comments, so a caller resumes
    /// its own scan at [`TrailingComments::end_pos`] and sees everything left over: an
    /// after-comma block that leads the next element sits behind no claimed comment.
    ///
    /// `item` is the element's doc, for [`Self::comma_line_run_end`].
    pub(in crate::printer) fn collect_trailing_comments(
        &self,
        item: Option<DocId>,
        elem_end: u32,
        upper_bound: u32,
        is_last: bool,
    ) -> TrailingComments<'_> {
        self.collect_element_trailing_comments(item, elem_end, upper_bound, is_last, None)
    }

    /// [`Self::collect_trailing_comments`] for an element that may carry a stripped-paren
    /// interior — a spread in an object literal, a rest in an array or object pattern
    /// (`interior`, `None` for anything else or a frozen element, which printed its interior
    /// verbatim). Where the interior stands between the element's text and its run
    /// ([`Printer::paren_interior_separates_run`]), the run is collected to follow it
    /// ([`TrailingComments::behind_interior`]).
    pub(in crate::printer) fn collect_element_trailing_comments(
        &self,
        item: Option<DocId>,
        elem_end: u32,
        upper_bound: u32,
        is_last: bool,
        interior: Option<Span>,
    ) -> TrailingComments<'_> {
        let behind_interior = interior.filter(|_| self.paren_interior_separates_run(interior));
        // Zero-comment fast gate: the comma position only classifies comments, so
        // with no comment in the window there is nothing to collect — skip the
        // comma scan entirely.
        if !self.has_comments_to_emit_between(elem_end, upper_bound) {
            return TrailingComments {
                before_comma: SmallVec::new(),
                after_comma: SmallVec::new(),
                line: None,
                behind_interior,
                leads_next: SmallVec::new(),
                end_pos: elem_end,
                blank_ahead_of_comma: false,
            };
        }

        // Find the separator comma in source (if any), skipping commas that sit
        // inside comments or strings so `a /* , */ /* x */, b` is split on the
        // real comma, not the one in `/* , */`. The scan is bounded by
        // `upper_bound` (the old unbounded-then-filter form scanned to the next
        // comma anywhere in the rest of the source).
        let comma_pos = self.find_comma_in_range(elem_end, upper_bound);

        // The element's own trailing run — the positional half of the partition, shared
        // with the array literal's split so the two cannot answer it differently.
        let run: CommentVec<'_> = self.trailing_comment_run(elem_end, upper_bound).collect();

        // Whether the run ends in a `//`, which makes everything ahead of it deferred —
        // what binds an after-comma block to this element rather than to the next one.
        let defers_line = run_defers_line(&run);

        // The run the author left on the comma's own line. It adds nothing where the comma is
        // not emitted (a last element's blocks are all before it) or has moved up against the
        // element (a run behind an interior is claimed below, by its own rule).
        let comma_line_end =
            comma_pos.and_then(|comma| self.comma_line_run_end(item, elem_end, comma, upper_bound));

        // Any other block comment after the comma belongs to the next element as
        // leading — except on the LAST element, where it is preserved after the comma
        // (prettier relocates it before — see conformance_prettier_ts_comments.md
        // §Comment relocation). With no trailing comma emitted, a last element's after-comma
        // block trails the element in the same run as its before-comma blocks, so all
        // the run's blocks collect into one source-ordered `before_comma` (the comma
        // between them is `None`).
        //
        // Behind an interior the comma is emitted against the element itself, ahead of the
        // interior and the run, so on an element the list continues past no block of the
        // run is before it.
        let is_before_comma = |c: &Comment| {
            block_is_before_comma(is_last, comma_pos, c.span.start)
                && (is_last || behind_interior.is_none())
        };
        // …and every displaced block is claimed here, whichever side of the comma the
        // author wrote it on: it either follows the interior or leads the next element,
        // which is decided below, once the run is known.
        let displaced = behind_interior.is_some() && !is_last;

        let mut before_comma = SmallVec::new();
        let mut after_comma = SmallVec::new();
        let mut line = None;
        let mut end_pos = elem_end;
        for c in run {
            if !c.is_block {
                line = Some(c);
            } else if is_before_comma(c) {
                before_comma.push(c);
            } else if defers_line
                || (displaced && !self.comment_hugs_next_item(c, upper_bound))
                || comma_line_end.is_some_and(|end| c.span.end <= end)
            {
                after_comma.push(c);
            } else {
                // Leads the next element — not this element's to print, and nothing
                // claimed after it (see the prefix note above).
                break;
            }
            end_pos = c.span.end;
        }

        let leads_next = if displaced
            && line.is_none()
            && self.run_leads_next_item(&after_comma, comma_pos, upper_bound)
        {
            std::mem::take(&mut after_comma)
        } else {
            SmallVec::new()
        };

        // The blank the author left ahead of a comma this element took a run past. Any other
        // gap still opens ahead of that comma, where the separator's own scan sees the blank.
        let blank_ahead_of_comma = comma_line_end.zip(comma_pos).is_some_and(|(_, comma)| {
            let before_end = before_comma
                .last()
                .map_or(elem_end, |c: &&Comment| c.span.end);
            self.item_gap_has_blank_line(before_end, comma)
        });

        TrailingComments {
            before_comma,
            after_comma,
            line,
            behind_interior,
            leads_next,
            end_pos,
            blank_ahead_of_comma,
        }
    }

    /// Build docs for block comments (go before comma)
    fn build_block_comments_doc(&self, comments: &[&Comment]) -> DocId {
        let d = self.d();
        let mut parts = DocBuf::new();
        for comment in comments {
            parts.push(d.text(" "));
            parts.push(self.build_comment_doc(comment));
        }
        d.concat(&parts)
    }

    /// Push one element's trailing comments around its `comma` doc, in the order
    /// that preserves comment position: the run's before-comma blocks (source-ordered,
    /// including a last element's after-comma block since its comma is `None`),
    /// the comma, the after-comma blocks the author wrote there, then the run's line
    /// comment as a suffix. That is source order for every arrangement of the run, which
    /// is the point: the pieces land on the same side of the comma and in the same
    /// sequence the author gave them. Shared by the object/array pattern element loops and
    /// the object-literal loop so this ordering — the comment-position contract — can't
    /// drift between them.
    ///
    /// Behind a stripped-paren interior ([`TrailingComments::behind_interior`]) the order
    /// is the comma, then the interior's share, then the run
    /// ([`Printer::push_element_share_and_run`]) — the order the same element prints in
    /// without its parens.
    pub(in crate::printer) fn push_element_comma_trailing(
        &self,
        parts: &mut DocBuf,
        trailing: &TrailingComments<'_>,
        comma: Option<DocId>,
    ) {
        if let Some(interior) = trailing.behind_interior {
            let site = if let Some(comma) = comma {
                parts.push(comma);
                ShareSite::NextElement
            } else {
                ShareSite::Closer
            };
            let run = trailing
                .before_comma
                .iter()
                .chain(&trailing.after_comma)
                .chain(&trailing.line)
                .copied();
            self.push_element_share_and_run(parts, Some(interior), site, run);
            return;
        }
        // The comment runs are empty on the common (comment-free) path — collected as
        // empty vecs by the zero-comment gate in `collect_trailing_comments`. Skip
        // pushing their `empty()` docs so a comment-free element leaves no wasted child
        // in the enclosing list concat (which render + every fits pass would still walk).
        // Byte-identical: an empty comment run builds `concat(&[]) == empty()`, so pushing
        // it vs not is the same rendered output.
        // The last element's comma is `None` (trailingComma: 'none'): nothing is pushed,
        // for the same reason the empty runs are not.
        if !trailing.before_comma.is_empty() {
            parts.push(self.build_block_comments_doc(&trailing.before_comma));
        }
        if let Some(comma) = comma {
            parts.push(comma);
        }
        if !trailing.after_comma.is_empty() {
            parts.push(self.build_block_comments_doc(&trailing.after_comma));
        }
        if let Some(comment) = trailing.line {
            parts.push(self.build_trailing_line_comment_doc(comment));
        }
    }
}
