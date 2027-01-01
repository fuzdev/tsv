// Array expression printing for TypeScript
//
// Handles printing of array expressions with:
// - Width-based wrapping
// - Fill mode for number-only arrays
// - Comment preservation

use super::objects::{LiteralRole, is_compound_target_value};
use crate::ast::AstView;
use crate::ast::{self, Expression, ExpressionKind, LiteralValue};
use crate::printer::comments::{
    ShareSite, block_is_before_comma, next_real_element_start, run_defers_line,
};
use crate::printer::{CommentVec, Printer};
use smallvec::{SmallVec, smallvec};
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// The gap after array slot `i`, in this container's terms: [`next_real_element_start`]
/// with the literal's own fallback — just inside `]`, where a comment past the last real
/// element slides to. The array PATTERN's twin is `array_pattern_gap_end`, whose fallback
/// stops before a `: T` the pattern's span swallowed; each container names its own end
/// once and the walk past the holes is shared.
fn array_gap_end(view: AstView<'_>, arr: &ast::ArrayExpression, span: Span, i: usize) -> u32 {
    next_real_element_start(view, view.expr_opt_list(arr.elements), i).unwrap_or(span.end - 1)
}

/// The last REAL element an array printer emitted, carried to the readers of the gap behind it.
///
/// **A hole does not replace it.** The next real element's leading scan resumes at `split`,
/// however many elisions lie in between: everything from there on leads that element, the
/// complement of this one's trailing claim, so the gap is partitioned exactly once.
///
/// ⚠️ A scan started past the hole's comma instead, located by *counting* commas, reads the
/// region before that comma as "the hole seams' business". No hole seam prints, so it is
/// nobody's — every comment in it is DROPPED (`[x⏎/* c */, , y]`, `[/* c */, y]`,
/// `[x, /* c */ , y]`, and a run of two comes back with only its tail). A hole is a **slot**,
/// not an element: it prints nothing and its comma is re-emitted structure outside every
/// element span, so a comment slides *forward* past it to the element it leads. Sliding
/// backward across the previous element's own comma is the move tsv refuses — see
/// conformance_prettier_ts_comments.md §Comment relocation (`across an elision`).
#[derive(Clone, Copy)]
struct LastReal {
    /// Where the element's printed content ends ([`Printer::element_printed_end`]): never
    /// inside a last spread's stripped parens, whose own-line share the expanding printer's
    /// loop emits, so an end-of-array scan from here cannot print it twice.
    end: u32,
    /// Where its trailing claim ends ([`Printer::element_gap_split`]).
    split: u32,
}

impl LastReal {
    /// Where the next leading scan starts: the split, or past `[` with no real element yet.
    fn next_scan_start(last_real: Option<Self>, arr_span: Span) -> u32 {
        last_real.map_or(arr_span.start + 1, |real| real.split)
    }
}

/// The SHAPE half of prettier's `isConciselyPrintedArray` (`print/array.js`): a non-empty
/// array whose every element is a numeric literal, or a SIGNED one — prettier's
/// `isSignedNumericLiteral`, `+`/`-` over a numeric literal and deliberately NOT recursive,
/// so `- -1` is not a signed number and its array is not concise.
///
/// A hole is not an element, so any elision disqualifies the array — which is what keeps
/// the fill printer, whose slot builder has nothing to push for a hole, off a sparse one.
///
/// Free and shape-only so it can be read (and tested) without a printer; the comment clause
/// that completes the predicate needs the comment array and lives on
/// [`Printer::is_concisely_printed_array`], the one entry every caller asks.
fn array_elements_are_signed_numbers(view: AstView<'_>, arr: &ast::ArrayExpression) -> bool {
    !arr.elements.is_empty()
        && view.expr_opt_list(arr.elements).iter().all(|elem| {
            match elem.as_ref().map(|e| &view.expr(*e).kind) {
                Some(ExpressionKind::Literal(lit)) => matches!(lit.value, LiteralValue::Number(_)),
                Some(ExpressionKind::UnaryExpression(unary)) => {
                    matches!(
                        unary.operator,
                        ast::UnaryOperator::Minus | ast::UnaryOperator::Plus
                    ) && matches!(
                        &view.expr(unary.argument).kind,
                        ExpressionKind::Literal(lit) if matches!(lit.value, LiteralValue::Number(_))
                    )
                }
                _ => false,
            }
        })
}

impl<'a> Printer<'a> {
    /// Check if array should force break based on Prettier's heuristic
    ///
    /// Returns true when:
    /// - More than 1 element
    /// - ALL elements are arrays (or ALL are objects - no mixing)
    /// - EACH inner array/object has more than 1 item
    ///
    /// This matches prettier's shouldBreak logic in `printArray` (`print/array.js`)
    fn should_break_nested_array(&self, arr: &ast::ArrayExpression) -> bool {
        if arr.elements.len() <= 1 {
            return false;
        }

        let mut expect_arrays: Option<bool> = None;

        for elem in self.view.expr_opt_list(arr.elements) {
            let Some(expr) = self.view.opt_expr(*elem) else {
                return false;
            };

            let (is_array, inner_len) = match &expr.kind {
                ExpressionKind::ArrayExpression(inner) => (true, inner.elements.len()),
                ExpressionKind::ObjectExpression(inner) => (false, inner.properties.len()),
                _ => return false,
            };

            // All elements must be same type (all arrays or all objects)
            if expect_arrays.is_some_and(|expected| expected != is_array) {
                return false;
            }
            expect_arrays = Some(is_array);

            // Each inner must have more than 1 item
            if inner_len <= 1 {
                return false;
            }
        }

        true
    }

    /// Blank-line rule for the gap after array slot `i` — prettier's
    /// `node && isLineAfterElementEmpty(node)` (`print/array.js`, `printArrayElements`).
    ///
    /// Both terms are load-bearing for elisions:
    ///
    /// - A **hole carries no blank line after it** (prettier's `node &&`): it has no node
    ///   to anchor the scan on, and its own line break is structure, not authorship.
    /// - The scan stops at **slot `i + 1`**, not at the next real element. A hole is empty
    ///   — its slot is the point just before the comma that terminates it — so when slot
    ///   `i + 1` is a hole the next real element lies past that comma, and a scan running
    ///   that far reads the hole's own line break as an author's blank line.
    ///
    /// The scan stops where slot `i + 1`'s **printed content** begins, so a blank line the
    /// author left ahead of that content is inside the measured range. That position has
    /// three spellings, and this function owns all three so no caller can answer with a
    /// subset:
    ///
    /// 1. slot `i + 1`'s first **emitted** leading comment — the only one a caller can know,
    ///    since which comments a gap emits is the caller's own collection
    ///    (`emitted_leading_start`, from the expanding printer's list, and from
    ///    [`Self::next_leading_start`] in the inline ones);
    /// 2. else slot `i + 1`'s **owned** comment, which prints ahead of the element's first
    ///    token from *inside* the element's own doc and so is invisible to the **to emit**
    ///    axis a caller's list rides — a bound taken from that list alone lands past the
    ///    comment, putting the author's blank line, which lies *before* it, outside the
    ///    range where it is silently dropped;
    /// 3. else the element itself.
    ///
    /// ⚠️ 2 is not the expanding printer's business either, though it once derived it
    /// alongside 1: a glued block comment is not an expansion trigger (neither a line, a
    /// multi-line, nor an own-line comment), so it reaches the width-wrapping and
    /// multiline-content printers too. Two copies of one derivation, and only the copy here
    /// carried the range guard.
    ///
    /// The hole guard runs first, so the scan always anchors on a real element's end —
    /// which also keeps a nested element's commas (`[[1, 2], , x]`) behind it.
    ///
    /// ⚠️ **There is a SECOND implementation of this rule**, in the array PATTERN's
    /// expanding builder (`expressions/patterns.rs`), and it is not foldable into this one:
    /// the pattern anchors on the claimed run's shell-peeled end and takes its bound from
    /// the first comment in SOURCE, where this one anchors on the element's span end and
    /// takes the caller's emitted-leading list. The two share what they *can* — the walk
    /// past the holes ([`next_real_element_start`]) and the hole ceiling
    /// ([`Printer::hole_slot_comma`]) — so a change to either of THOSE is already shared,
    /// but a change to the rule itself has to be made twice. The pattern lacking the hole
    /// arm entirely is what DROPPED an author blank line before an elision.
    fn has_blank_line_after_slot(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
        i: usize,
        emitted_leading_start: Option<u32>,
    ) -> bool {
        let Some(elem) = self
            .view
            .opt_expr(self.view.expr_opt_list(arr.elements)[i].as_ref().copied())
        else {
            return false;
        };
        let elem_end = elem.span().end;
        // The next real element's start, or the closing `]`. It bounds the SEPARATOR
        // search, which runs past `upper`: the comma may sit below slot `i + 1`'s leading
        // comment, and `upper` stops at that comment's start
        // ([`Printer::has_blank_line_after_comma`]).
        let next_real = array_gap_end(self.view, arr, arr_span, i);

        // A HOLE's printed content is its comma alone, so none of the three spellings above
        // applies — whatever a caller emits in this gap prints *past* that comma, and
        // bounding there reads the hole's own line break as an author's blank line.
        if matches!(self.view.expr_opt_list(arr.elements).get(i + 1), Some(None)) {
            let hole_comma = self.hole_slot_comma(elem_end, next_real);
            // …but a comment BELOW this element's line does not print at that comma either —
            // it slides forward past it to lead the next real element — so the scan still
            // stops at the comment. Left to run the whole span,
            // `has_blank_line_after_comma`'s own comment-skip steps over it and takes the
            // author's blank line in FRONT of it along (`x,⏎⏎// c⏎,⏎y`).
            // The ceiling opens at the element-comma SPLIT, not at `elem_end`: a comment the
            // split claims TRAILS this element on its line, and prettier's
            // `isNextLineEmptyAfterIndex` skips exactly those before measuring, so bounding
            // at one would read the blank *after* it as absent (`x, // c⏎⏎,⏎y`). Both
            // spellings are live, one per side of the split.
            // No doc: a gap that holds a hole keeps no run on its comma's line, whatever the
            // element holds back.
            let split = self.element_gap_split(arr, arr_span, None, i, elem_end, next_real);
            let upper = self.blank_scan_end(split, hole_comma);
            return self.has_blank_line_after_comma(elem_end, upper, next_real);
        }

        let upper = emitted_leading_start
            .or_else(|| {
                // Guarded to this gap: the lookup is keyed on the element's own span start,
                // which says nothing about which gap the comment it finds sits in.
                self.view
                    .expr_opt_list(arr.elements)
                    .get(i + 1)
                    .and_then(|e| e.as_ref())
                    .and_then(|e| self.owned_leading_comment_start(self.view.expr(*e)))
                    .filter(|&p| p > elem_end && p < next_real)
            })
            .unwrap_or(next_real);
        self.has_blank_line_after_comma(elem_end, upper, next_real)
    }

    /// Where the comments that lead the element behind slot `i` begin: the first one past the
    /// claim of slot `i`'s element (`last_real`). `None` where the gap leaves none, the slot is a
    /// hole, or the array holds no comment to emit.
    ///
    /// Without it [`Self::has_blank_line_after_slot`] falls back to the comment the next element
    /// OWNS, the last of its run, and a blank line ahead of a longer run (`a,⏎⏎/* c */ /* d */ b`)
    /// lies outside the range.
    fn next_leading_start(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
        i: usize,
        last_real: Option<LastReal>,
    ) -> Option<u32> {
        let LastReal { split, .. } = last_real?;
        let elem = self.view.expr_opt_list(arr.elements)[i]?;
        // A spread's claim may open inside its stripped pair, which its span covers.
        let from = split.max(self.view.expr(elem).span().end);
        self.comments_in_source_between(from, array_gap_end(self.view, arr, arr_span, i))
            .next()
            .map(|c| c.span.start)
    }

    /// Format a block comment for inline use (with appropriate spacing)
    ///
    /// - `leading: true` for comments before elements → space after: `/*c*/ elem`
    /// - `leading: false` for comments after elements → space before: `elem /*c*/`
    fn format_inline_block_comment(&self, comment: &tsv_lang::Comment, leading: bool) -> DocId {
        let d = self.d();
        // One text node either way (the full span is the verbatim `/*content*/`,
        // delimiters included) — array fill items must not gain a separate
        // space node.
        let mut w = d.pool_writer();
        if leading {
            w.push_str(comment.span.text(self.source));
            w.push(' ');
        } else {
            w.push(' ');
            w.push_str(comment.span.text(self.source));
        }
        let doc = w.finish_text();
        // A comment emission that can't route through `build_comment_doc` (the space must
        // share the node), so it tags its own ledger node.
        #[cfg(feature = "_internal_comment_check")]
        d.tag_comment_doc(doc, comment.span, self.source);
        doc
    }

    /// Does this **block** comment trail the element before it, rather than lead the one after?
    /// The separator decides, and is the whole rule: before the comma the comment trails
    /// (`[A /* c */, B]`); past it, it leads the next element (`[A, /* c */ B]`). On the
    /// LAST element (`is_last`) there is no next element to lead and the comma is never
    /// emitted (`trailingComma: 'none'`), so the whole same-line run trails — the shared
    /// comma arm, [`block_is_before_comma`], stated once with the collector's classifier.
    ///
    /// A newline after the comment does **not** carry it across the comma. Prettier classifies
    /// on newlines alone (`endOfLine`, `main/comments/attach.js` — a comma is not a node) and so
    /// rewrites `[A, /* c */⏎B]` to `[A /* c */, B]`; tsv preserves the authored position, on
    /// the comma's own line ([`Printer::comma_line_run_end`], which
    /// [`Self::element_gap_split`] asks beside this). The comma is what carries the
    /// association, and unlike a
    /// `//` — which runs to end-of-line, so trailing it past the comma is the only rendering
    /// that exists (the sanctioned pure-separator trail) — a block comment renders fine either
    /// side, making the move unforced. See conformance_prettier_ts_comments.md §Comment relocation.
    ///
    /// The separator rule has one exception, and it is the run's **order**:
    /// `run_defers_line` — the run ends in a `//` (`A, /* c */ // x⏎B`), which defers
    /// through `line_suffix`, so a block left to lead `B` would render *after* it and the
    /// authored pair comes back reversed across two lines. Such a block trails `A`
    /// instead — emitted past the comma, in front of the suffix, exactly where it was
    /// written. Same rule, same reason as `Printer::push_trailing_comments_in_range`'s
    /// deferred-run block, and as the shared element-comma emitter's `after_comma` run.
    /// It is a **boolean, not a position**, because the deferring `//` can only be the
    /// run's last member, so every block being classified provably precedes it.
    ///
    /// Behind a spread's stripped-paren interior (`behind_interior`,
    /// [`Printer::paren_interior_separates_run`]) the comma is emitted against the spread
    /// itself, ahead of the interior and the run, so on a slot the array continues past no
    /// block is before it — and every block is claimed here, whichever side of the comma the
    /// author wrote it on. The expanding printer then either prints the run behind the
    /// interior or hands it to the next element to lead (`...(b⏎/* i */⏎) /* t */, c` →
    /// `...b,⏎/* i */⏎/* t */ c`, [`Printer::run_leads_next_item`]), as the shared
    /// collector does ([`Printer::collect_element_trailing_comments`]).
    ///
    /// ⚠️ **This decides the comma SIDE only. The positional half — is the comment in this
    /// element's run at all — is [`Printer::trailing_comment_run`]**, which every caller
    /// goes through first, so the source reading and the run's end are answered once for
    /// both this family and the shared collector. An own-line comment therefore never
    /// reaches here: the run stops before it.
    ///
    /// Only the expanding printer can reach the order exception, and the whole-array gate
    /// is what guarantees it: a `//` anywhere between `[` and `]` sets
    /// `has_expanding_comments`, so a gap holding one is never classified by the
    /// non-expanding callers, where the second arm is provably inert. That is a
    /// statement about *reachability* only — the complement does not rest on it, since
    /// [`Self::add_inline_leading_block_comments`] emits a range the split already ends.
    ///
    /// The `is_last` arm's double-print hazard is the end-of-array scans, which must not
    /// re-emit what it claims; [`Self::end_scan_emits_comment`] is the one statement of
    /// that exclusion, and it too keys on the split rather than re-deriving this question.
    fn block_comment_trails_prev_element(
        comment: &tsv_lang::Comment,
        comma_pos: Option<u32>,
        is_last: bool,
        run_defers_line: bool,
        behind_interior: bool,
    ) -> bool {
        block_is_before_comma(is_last, comma_pos, comment.span.start)
            || run_defers_line
            || behind_interior
    }

    /// The SPLIT POINT of the gap after the real element in slot `idx`: where that
    /// element's claimed trailing run ends and the next element's leading run begins.
    ///
    /// The one place the array's partition is decided. The trailing side asks it once, right
    /// after building the element, and the answer is carried ([`LastReal`]) to the gap's other
    /// readers — the next element's leading scan and the end-of-array scan — so none can
    /// disagree about a comment. **Every emitter in this file goes through here**, each
    /// taking a *range* from the position rather than re-asking a predicate and hoping the
    /// readings stay complementary; they did not, in all three directions at once.
    ///
    /// ⚠️ **The claim is a PREFIX of the gap's comments**, which is why this is a walk and
    /// not a filter: it stops at the first comment that does not trail, so a later comment
    /// can never be claimed over an earlier one left to lead. Dropping that invariant
    /// REORDERS the authored run — `[a⏎/* c1 */ /* c2 */, b]` has c1 leading its line
    /// (so it leads `b`) while c2, with c1 before it on that line, reads as trailing `a`,
    /// and the pair comes back as `a /* c2 */, /* c1 */ b`. Same rule and same reason as
    /// [`Printer::collect_trailing_comments`]' `break`; see docs/comments.md §The
    /// element-comma seam.
    ///
    /// ⚠️ `is_last` is derived here, not passed in, and it is the **slot** question —
    /// whether `idx` is the final slot, not whether it is the final real element. It is
    /// load-bearing: on the last slot no comma is emitted (`trailingComma: 'none'`), so
    /// "before" and "after" the separator are one position and the whole run trails. Every
    /// hand-written copy of this rule has at some point got that half wrong.
    ///
    /// `item` is the element's doc ([`Printer::comma_line_run_end`]).
    fn element_gap_split(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        item: Option<DocId>,
        idx: usize,
        elem_end: u32,
        gap_end: u32,
    ) -> u32 {
        let comma_pos = self.find_comma_in_range(elem_end, gap_end);
        let is_last = idx + 1 == arr.elements.len();

        // The positional half is the shared run — the source reading, ending at the first
        // line comment — so this printer and the collector cannot disagree about which
        // comments are even candidates. A line comment in the run always trails (nothing
        // can follow it on its line); a block additionally has to keep the author's side
        // of the comma, which is this family's own arm. The run's deferring `//` is read
        // ONCE, above the loop: it is the run's last member, so the answer is the same for
        // every block being classified.
        let run: CommentVec<'_> = self.trailing_comment_run(elem_end, gap_end).collect();
        let defers_line = run_defers_line(&run);
        let behind_interior = self.slot_run_is_behind_interior(arr, span, idx);
        // The run the author left on the comma's own line, as the shared collector reads it
        // ([`Printer::collect_element_trailing_comments`]).
        let comma_line_end = comma_pos
            .filter(|_| !run.is_empty())
            .and_then(|comma| self.comma_line_run_end(item, elem_end, comma, gap_end));
        // Only a REAL next element has a leading run to hand a glued block to: with only
        // holes after the slot, `gap_end` is the array's own end, and the run travels with
        // the share past the elisions.
        let has_next =
            next_real_element_start(self.view, self.view.expr_opt_list(arr.elements), idx)
                .is_some();

        let mut split = elem_end;
        for comment in run {
            if comment.is_block
                && !Self::block_comment_trails_prev_element(
                    comment,
                    comma_pos,
                    is_last,
                    defers_line,
                    // An after-comma block glued to the next element leads it, in every
                    // family (`Printer::comment_hugs_next_item`).
                    behind_interior && !(has_next && self.comment_hugs_next_item(comment, gap_end)),
                )
                && comma_line_end.is_none_or(|end| comment.span.end > end)
            {
                break;
            }
            split = comment.span.end;
        }
        split
    }

    /// The stripped-paren interior of the spread in slot `idx` — `None` for anything else,
    /// and for a slot a format-ignore directive FROZE: its verbatim slice already printed
    /// the interior, so it has no share to emit and its run is an ordinary one.
    fn slot_paren_interior(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        idx: usize,
    ) -> Option<Span> {
        let interior = self.printed_paren_interior(
            self.view
                .expr(*self.view.expr_opt_list(arr.elements)[idx].as_ref()?),
        )?;
        self.element_frozen_span(span.start + 1, self.view.expr_opt_list(arr.elements), idx)
            .is_none()
            .then_some(interior)
    }

    /// Whether the run after the element in slot `idx` follows that element's
    /// stripped-paren interior ([`Printer::paren_interior_separates_run`]) — a spread whose
    /// parens held an own-line share or a same-line `//`. Asked by the split
    /// ([`Self::element_gap_split`]) and by the expanding printer, which emits such a run
    /// behind the interior ([`Printer::push_element_share_and_run`]), so the claim and the
    /// emission cannot disagree about it.
    fn slot_run_is_behind_interior(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        idx: usize,
    ) -> bool {
        self.paren_interior_separates_run(self.slot_paren_interior(arr, span, idx))
    }

    /// Emit the block comments of a trailing-elision region that stays on the elision
    /// comma's line — the grouped array literal's and the grouped array pattern's run past
    /// the last hole (a line comment routes both to their expanded printers). The first
    /// hugs the comma (`[x, ,/* c */]`) and each later one takes a space ahead of it: the
    /// separator goes before each comment and is never left out, or two blocks weld into
    /// `/* c1 *//* c2 */` (`docs/comments.md` §Trailing and dangling runs).
    pub(in crate::printer) fn push_trailing_elision_blocks<'c>(
        &self,
        parts: &mut DocBuf,
        comments: impl IntoIterator<Item = &'c tsv_lang::Comment>,
    ) {
        let mut first = true;
        for comment in comments.into_iter().filter(|c| c.is_block) {
            if !first {
                parts.push(self.d().text(" "));
            }
            parts.push(self.build_comment_doc(comment));
            first = false;
        }
    }

    /// Emit block comments in `[search_start, elem_start)` as inline-leading
    /// (`/*c*/ elem`). Used by both the first-element and subsequent-element
    /// paths in the non-expanding array printers.
    ///
    /// `search_start` is the gap's split point — everything from there on leads this
    /// element, by [`Self::element_gap_split`] — so no trailing-side filter is
    /// applied or needed here.
    ///
    /// ⚠️ That split must be computed from the previous element's END, not from past the
    /// separator. A scan starting at `comma + 1` cannot see what the author wrote on the
    /// other side of a comma, and the trailing side claims only what precedes the comment
    /// on its line — so a block the author put on its own line before a glued comma
    /// (`[a⏎/* c */, b]`) had no emitter at all. Same rule and same drop as the four
    /// sites `Printer::collect_trailing_comments`' callers were converged onto; see
    /// docs/comments.md §The element-comma seam.
    fn add_inline_leading_block_comments(
        &self,
        search_start: u32,
        elem_start: u32,
        parts: &mut DocBuf,
    ) {
        for comment in self.comments_to_emit_between(search_start, elem_start) {
            if comment.is_block {
                parts.push(self.format_inline_block_comment(comment, true));
            }
        }
    }

    /// Push the trailing block comments of an array element — its claim, below
    /// [`Self::element_gap_split`] — around its separator comma, each on the author's side
    /// of it. The element's doc is the last of `parts`, and `has_comma` is whether the slot
    /// prints a comma. Returns the split and whether a comment followed the comma.
    ///
    /// `is_last` is the SLOT question, not the real-element one: a trailing elision keeps
    /// its (syntactically significant) comma, and the comments past it belong to the
    /// trailing-hole seams — so a real element followed by holes must not claim them.
    fn push_trailing_array_comments(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        elem_end: u32,
        current_index: usize,
        has_comma: bool,
        parts: &mut DocBuf,
    ) -> (u32, bool) {
        // Bounded at `next_boundary`: this element's separator, if it has one, lies before the
        // next element. A SOURCE trailing comma past the last element is still found — the
        // `is_last` arm is what keeps the comments past it on this element.
        let next_boundary = array_gap_end(self.view, arr, span, current_index);
        let item = parts.last().copied();
        let split = self.element_gap_split(arr, span, item, current_index, elem_end, next_boundary);

        // Everything below the split is this element's, by construction — the next
        // element's leading scan resumes exactly there.
        let mut comma_pos = (has_comma && split > elem_end)
            .then(|| self.find_comma_in_range(elem_end, split))
            .flatten();
        let past_comma = comma_pos.is_some();
        for comment in self.comments_to_emit_between(elem_end, split) {
            if comma_pos.is_some_and(|pos| comment.span.start > pos) {
                parts.push(self.d().text(","));
                comma_pos = None;
            }
            if comment.is_block {
                parts.push(self.format_inline_block_comment(comment, false));
            }
        }
        if has_comma && !past_comma {
            parts.push(self.d().text(","));
        }
        (split, past_comma)
    }

    /// Is this comment the end-of-array scan's to emit as an array sibling, rather than
    /// already printed by someone closer?
    ///
    /// The one statement of that exclusion, shared by [`Self::build_array_group_doc`]'s
    /// end-of-array scan and [`Self::build_array_doc_with_expanding_comments`]'s final
    /// scan (it drifted between them once — the group side learned the element anchor and
    /// the final scan kept re-emitting what the element claimed).
    ///
    /// It emits what BOTH closer emitters left, so the two exclusions compose rather than
    /// pick one:
    ///
    /// - **The last real element's trailing CLAIM** — everything below its gap SPLIT
    ///   ([`LastReal`]) is already printed. Re-deriving that from
    ///   an anchor plus a same-line test is what let the two drift: the claim's own gate is
    ///   a source reading (a block glued to a stripped `)`, or one written before a glued
    ///   comma, is claimed though it does not share the element's line), so a same-line
    ///   re-derivation DOUBLE-PRINTS every one of those. Taking the split makes the
    ///   exclusion exact by construction, including its prefix rule, which no per-comment
    ///   test can reproduce.
    /// - **The anchor's own line** — a comment glued there belongs to whoever owns that
    ///   line: the element's own trailing claim, and the hole seams past a **trailing
    ///   elision**, where the last real element's claim stops at its comma and the region
    ///   beyond is not this scan's to re-parent.
    ///
    /// `last_real` is `None` only when the array holds no real element at all.
    fn end_scan_emits_comment(
        &self,
        comment: &tsv_lang::Comment,
        scan_start: u32,
        last_real: Option<LastReal>,
    ) -> bool {
        if let Some(LastReal { end, split }) = last_real
            && comment.span.start >= end
            && comment.span.start < split
        {
            return false;
        }
        !self.is_same_line(scan_start, comment.span.start)
    }

    /// [`LiteralRole::printed_end`] for slot `idx`, read through a format-ignore freeze: a
    /// frozen element's verbatim slice prints its whole span, the value shell included
    /// ([`Printer::element_claim_anchor`]).
    fn element_printed_end(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        idx: usize,
        elem: &Expression,
        role: LiteralRole,
    ) -> u32 {
        let frozen =
            self.element_frozen_span(span.start + 1, self.view.expr_opt_list(arr.elements), idx);
        Self::element_claim_anchor(frozen, role.printed_end(self.view, elem))
    }

    /// Whether any slot is a spread whose stripped parens hold an own-line share — an
    /// expansion trigger, so the one printer that orders that share against the run past
    /// the `)` is the only one to reach it. Its comments lie inside the spread's own span,
    /// out of every gap scan the other triggers make. A frozen slot has no share
    /// ([`Self::slot_paren_interior`]): its verbatim slice printed the interior.
    fn spread_has_share(&self, arr: &ast::ArrayExpression, span: Span) -> bool {
        // A share is a comment inside the array: none in its span, none to find.
        if self.gap_known_comment_free(span.start, span.end) {
            return false;
        }
        (0..arr.elements.len()).any(|idx| {
            !self
                .paren_interior_own_line_comments(self.slot_paren_interior(arr, span, idx))
                .is_empty()
        })
    }

    /// Whether the end-of-array scan past the last real element finds a block comment no
    /// closer emitter prints ([`Self::end_scan_emits_comment`]) — the grouped printer's
    /// routing invariant, asserted in debug builds: `build_array_doc` sends every such array
    /// to the expanding printer.
    ///
    /// ⚠️ Keyed on the last SLOT, not the last real element: past a trailing elision the
    /// region belongs to the grouped printer's `has_trailing_elision` branch, which emits
    /// it. Keying it on the last real element alone reads a spread's own-line
    /// interior there (`[...(b⏎/* i */⏎), , ]`) as unprinted.
    fn grouped_end_scan_finds_comment(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
        last_real: Option<LastReal>,
    ) -> bool {
        let last_slot_real = self
            .view
            .expr_opt_list(arr.elements)
            .last()
            .is_some_and(Option::is_some);
        let Some(LastReal { end, .. }) = last_real.filter(|_| last_slot_real) else {
            return false;
        };
        self.comments_to_emit_between(end, arr_span.end - 1)
            .any(|c| c.is_block && self.end_scan_emits_comment(c, end, last_real))
    }

    /// Build a Doc for an array expression, wrapping on width.
    ///
    /// The single entry point for every array position — top-level and nested alike — so
    /// one layout decision serves every one of them.
    pub(in crate::printer) fn build_array_doc(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
    ) -> DocId {
        self.build_array_doc_as(arr, arr_span, LiteralRole::Expression)
    }

    /// [`Self::build_array_doc`] in a [`LiteralRole`]. A compound target's array prints as
    /// prettier prints an array PATTERN: an element it reads as a nested pattern or a
    /// default takes the target's own print, and the nested-literal break
    /// ([`Self::should_break_nested_array`], an `ArrayExpression` rule) does not apply.
    pub(in crate::printer) fn build_array_doc_as(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
        role: LiteralRole,
    ) -> DocId {
        self.mark_relational_sibling_authored_pairs(
            self.view.expr_opt_list(arr.elements).iter().copied(),
        );
        if arr.elements.is_empty() {
            return self.build_empty_brackets_inline_with_comments_doc(arr_span);
        }

        // Whole-array comment-presence flag (one binary search over the `[…]` span).
        // A false gate is exact: every per-element comment sub-range — the
        // expanding-comment checks below, and the inline leading/trailing lookups in
        // the fill/group builders — lies within [span.start, span.end], so when the
        // array holds no comment, none can lie in any of them (canonical reference:
        // build_params_doc_with_comments).
        let has_comments = self.has_comments_on_page_between(arr_span.start, arr_span.end);

        // Check for comments that force expansion: line comments (can't be inline),
        // multi-line block comments (contain hardlines that must propagate),
        // or own-line single-line block comments (on a separate line from adjacent tokens).
        // The gate skips all three sub-queries — and sub-query 3's eager element
        // collect — on the comment-free common case.
        let has_expanding_comments = has_comments
            && (self.has_line_comments_between(arr_span.start, arr_span.end)
                || self.has_multiline_block_comments_on_page_between(arr_span.start, arr_span.end)
                || self.has_own_line_block_comments_in_array(arr, arr_span, role)
                || self.spread_has_share(arr, arr_span));

        if has_expanding_comments {
            return self.build_array_doc_with_expanding_comments(arr, arr_span, role);
        }

        // A concisely printed array (numbers only) packs as a fill; everything else goes
        // one per line.
        //
        // An element carrying its own newline — a line-continuation string, a multiline
        // template — needs no arm of its own: its text node reports
        // `CachedWidth::HasNewline`, so `will_break` breaks the group below exactly as
        // prettier's `literalline`-borne `breakParent` does.
        if self.is_concisely_printed_array(arr) {
            // Use fill for greedy packing of numbers
            self.build_array_fill_doc(arr, arr_span, has_comments)
        } else {
            // Use group with one-per-line for other content
            self.build_array_group_doc(arr, arr_span, has_comments, role)
        }
    }

    /// An element's doc in a [`LiteralRole`]: the target's own print for a value a compound
    /// target reads as a nested pattern or a default ([`is_compound_target_value`]), the
    /// array-element doc ([`Printer::build_array_element_doc`]) every array element takes
    /// otherwise.
    fn build_array_element_doc_as(&self, expr: &Expression, role: LiteralRole) -> DocId {
        if role == LiteralRole::CompoundTarget && is_compound_target_value(expr) {
            return self.build_list_element_doc(expr.span().start, || {
                self.build_compound_target_doc(expr)
            });
        }
        self.build_array_element_doc(expr)
    }

    /// Check if array contains own-line single-line block comments that force expansion.
    ///
    /// Delegates to the generic `has_own_line_block_comments_in_bracket_list` helper,
    /// filtering out holes (elisions) from the element list.
    ///
    /// The helper reads the SOURCE, the same reading the element→`,` seam takes
    /// ([`Self::block_comment_trails_prev_element`]): a comment with the comma or a
    /// stripped `)` before it on its line is not own-line, so it collapses onto the
    /// element it binds to instead of expanding the list. On an item-boundary reading
    /// those two spellings expanded — a third fixed point neither the bare authoring nor
    /// prettier produces, and, since the reprint puts the comment back on the element's
    /// line, one the next pass immediately collapsed (`[a⏎, /* c */⏎b]` was a 2-pass).
    fn has_own_line_block_comments_in_array(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        role: LiteralRole,
    ) -> bool {
        let non_null: SmallVec<[_; 8]> = self
            .view
            .expr_opt_list(arr.elements)
            .iter()
            .flatten()
            .collect();
        // The element's PRINTED span ([`LiteralRole::printed_end`]): a comment in a compound
        // target's erased value shell is not inside the element, its doc not printing it.
        self.has_own_line_block_comments_in_bracket_list(span, &non_null, |e| {
            Span::new(
                self.view.expr(**e).span().start,
                role.printed_end(self.view, self.view.expr(**e)),
            )
        })
    }

    /// Prettier's `isConciselyPrintedArray` (`print/array.js`) — the ONE reading of "this
    /// array packs as a fill", at all three sites prettier asks it: the array printer's own
    /// fill-vs-group choice below, and the two call-argument sites that refuse the
    /// expand-last hug over one (`call-arguments.js`'s `!(args.length > 1 &&
    /// isConciselyPrintedArray(lastArg, options))`), whose break characteristics the hug
    /// states can't express — reached through [`Self::arg_is_concisely_printed_array`].
    ///
    /// [`array_elements_are_signed_numbers`] is the shape half; the rest is prettier's
    /// comment clause, `!hasComment(element.argument)`. A comment INSIDE a signed literal
    /// binds to its argument and refuses the fill (`[-/* c */ 1, …]` prints one per line);
    /// one past the element binds to the element and does not (`[-1 /* c */, …]` still
    /// packs). The element's own span is exactly that line — it closes on the argument, or
    /// on a retained paren shell around it (`-(1 /* c */)`, which prettier also refuses).
    /// Only a signed literal has room for one: a bare numeric literal's span is the number.
    ///
    /// Prettier's other clause — a same-line trailing LINE comment refuses too — needs no
    /// arm here: a line comment anywhere in the array diverts it to
    /// [`Self::build_array_doc_with_expanding_comments`] before either caller asks.
    ///
    /// No array-wide zero-comment gate: the per-element ask is a signed literal's own span,
    /// which for all but a huge number is narrower than a comment can be, so
    /// `range_too_narrow_for_a_comment` answers it at the call site without a search.
    fn is_concisely_printed_array(&self, arr: &ast::ArrayExpression) -> bool {
        array_elements_are_signed_numbers(self.view, arr)
            && !self
                .view
                .expr_opt_list(arr.elements)
                .iter()
                .flatten()
                .any(|elem| {
                    matches!(
                        self.view.expr(*elem).kind,
                        ExpressionKind::UnaryExpression(_)
                    ) && self.has_comments_on_page_between(
                        self.view.expr(*elem).span().start,
                        self.view.expr(*elem).span().end,
                    )
                })
    }

    /// [`Self::is_concisely_printed_array`] read off a call ARGUMENT, which the caller holds
    /// as a bare expression: a non-array is never concisely printed.
    pub(in crate::printer) fn arg_is_concisely_printed_array(&self, expr: &Expression) -> bool {
        matches!(&expr.kind, ExpressionKind::ArrayExpression(arr) if self.is_concisely_printed_array(arr))
    }

    /// The break behind an element's comma in a bracketed list that prints one element per line
    /// once broken — an array's or a tuple type's. An author blank line there is kept when the
    /// list breaks (an empty line, then the indented one), and a list that fits prints on one
    /// line whether or not it holds one.
    pub(in crate::printer) fn bracket_list_separator(&self, blank: bool) -> DocId {
        let d = self.d();
        if blank {
            d.if_break(d.concat(&[d.literalline(), d.hardline()]), d.text(" "))
        } else {
            d.line()
        }
    }

    /// Build fill doc for numbers-only arrays (greedy packing)
    ///
    /// Includes inline block comments between elements.
    /// Uses binary search to find comments: O(log n + k)
    ///
    /// The fill's content/separator alternation is prettier's
    /// (`printArrayElementsConcisely`): each content is the slot's element, its glued
    /// comments AND — every slot but the last — its comma as ONE doc. The comma must sit
    /// in the content, not the separator, because the fill's pairwise measure is
    /// `[content, separator, next content]` — with a `comma_line` separator the next item
    /// is measured without ITS comma, so an item whose comma would land on column 101
    /// still "fits" and the break lands one item late (the numbers-fill 101-column line).
    ///
    /// The separator is a `line`, except across an author's blank line
    /// ([`Self::has_blank_line_after_slot`], prettier's `isLineAfterElementEmpty`), where
    /// it is the group builder's blank pair — `literalline` for the empty line, `hardline`
    /// for the indented one. Both are hard, so the pair also expands the array, exactly as
    /// the `breakParent` in prettier's `[hardline, hardline]` does. Prettier's third
    /// spelling — a `hardline` when the next element carries a leading LINE comment —
    /// cannot be reached here: a line comment anywhere in the array diverts it to
    /// [`Self::build_array_doc_with_expanding_comments`] before the fill is built.
    ///
    /// A comment that ends the comma's own line ([`Printer::comma_line_run_end`]) ends the
    /// fill there: the numbers below it are a fill of their own, behind a `line` the ARRAY's
    /// group decides, so they start a new line whenever the array breaks. A `line` inside the
    /// fill would break on width alone, and joined to the next number the comment would read
    /// as leading it on the next pass.
    fn build_array_fill_doc(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        has_comments: bool,
    ) -> DocId {
        let d = self.d();
        let last = arr.elements.len() - 1;
        let mut parts = DocBuf::with_capacity(arr.elements.len() * 2);
        // One slot's docs — element, glued comments, comma — assembled into a single
        // fill content; the buffer is reused across slots.
        let mut slot = DocBuf::new();
        // The fills already closed, each with the separator behind it.
        let mut rows = DocBuf::new();
        let mut last_real = None;

        for i in 0..arr.elements.len() {
            slot.clear();
            // Elements, their glued comments and their comma (`is_concisely_printed_array`
            // already excludes elisions from this path).
            let comma_line_ends = self.push_array_element_with_inline_comments(
                arr,
                span,
                i,
                has_comments,
                LiteralRole::Expression,
                &mut last_real,
                &mut slot,
            );
            parts.push(d.concat(&slot));
            if i < last {
                let leading_start = self.next_leading_start(arr, span, i, last_real);
                let separator = if self.has_blank_line_after_slot(arr, span, i, leading_start) {
                    d.concat(&[d.literalline(), d.hardline()])
                } else {
                    d.line()
                };
                if comma_line_ends {
                    rows.push(d.fill(&parts));
                    rows.push(separator);
                    parts.clear();
                } else {
                    parts.push(separator);
                }
            }
        }
        rows.push(d.fill(&parts));

        let inner = d.concat(&[d.softline(), d.concat(&rows)]);

        d.group(d.concat(&[d.text("["), d.indent(inner), d.softline(), d.text("]")]))
    }

    /// Push slot `i`'s element doc plus its inline leading/trailing block comments and, where
    /// a slot follows, its separator comma — here rather than at the caller, because a comment
    /// may stand on either side of it. Returns whether one follows the comma, ending its line.
    ///
    /// The one definition of "an array element and the comments glued around it",
    /// shared by [`Self::build_array_fill_doc`] and [`Self::build_array_group_doc`] — the
    /// two printers a *glued* block comment can reach, since gluing is not an expansion
    /// trigger and so does not divert the array to the expanding printer. Emitting the element alone DROPS the
    /// trailing side (the leading side is owned by the element and rides inside its own
    /// doc), so the pairing is an invariant worth having one home rather than three.
    ///
    /// In the fill printer the slot's pushed docs — comments included — fold into ONE fill
    /// content ([`Self::build_array_fill_doc`]), so a glued trailing block comment is
    /// measured with its element and wraps with it, rather than landing in the fill's
    /// content/separator alternation as an item of its own that nothing measures.
    ///
    /// Takes the slot INDEX rather than the element, and resolves it here: the comment
    /// lookups are keyed on `(arr, i)` while the doc comes from the element, so handing
    /// in both would let a caller pair them wrongly and bind an element's comments to its
    /// neighbour. A hole (elision) resolves to nothing and pushes its comma alone — it has no
    /// span to anchor a gap on.
    ///
    /// `has_comments` is the array-wide zero-comment fast gate: with no comment anywhere
    /// in the array none can lie in this element's leading/trailing gap, so both the
    /// block-comment collection and its comma scan are skipped. Blank-line detection is
    /// comment-independent and stays with the callers, outside the gate.
    ///
    /// `last_real` is carried from slot to slot: the leading side resumes at its split, and the
    /// trailing side replaces it. A hole leaves it alone ([`LastReal`]). It stays `None` in an
    /// array without a comment, where nothing reads it.
    #[expect(clippy::too_many_arguments)]
    fn push_array_element_with_inline_comments(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        i: usize,
        has_comments: bool,
        role: LiteralRole,
        last_real: &mut Option<LastReal>,
        parts: &mut DocBuf,
    ) -> bool {
        let has_comma = i + 1 < arr.elements.len();
        let Some(expr) = self
            .view
            .opt_expr(self.view.expr_opt_list(arr.elements)[i].as_ref().copied())
        else {
            if has_comma {
                parts.push(self.d().text(","));
            }
            return false;
        };

        if has_comments {
            let elem_start = expr.span().start;
            let search_start = LastReal::next_scan_start(*last_real, span);
            self.add_inline_leading_block_comments(search_start, elem_start, parts);
        }

        parts.push(self.build_array_element_doc_as(expr, role));

        if has_comments {
            // Trailing block comments — the ones `element_gap_split` leaves with this
            // element (before its comma, or ending the comma's line; on the last slot the
            // whole same-line run, its comma never being emitted).
            let end = self.element_printed_end(arr, span, i, expr, role);
            let (split, past_comma) =
                self.push_trailing_array_comments(arr, span, end, i, has_comma, parts);
            *last_real = Some(LastReal { end, split });
            return past_comma;
        }
        if has_comma {
            parts.push(self.d().text(","));
        }
        false
    }

    /// Build group doc for non-numeric arrays (one per line when broken)
    ///
    /// Includes inline block comments between elements.
    /// Uses binary search to find comments: O(log n + k)
    ///
    /// Note: Arrays with expanding comments use build_array_doc_with_expanding_comments instead.
    fn build_array_group_doc(
        &self,
        arr: &ast::ArrayExpression,
        arr_span: Span,
        has_comments: bool,
        role: LiteralRole,
    ) -> DocId {
        let d = self.d();
        let mut parts = d.pooled_docbuf();

        // Check if last element is an elision (requires mandatory trailing comma)
        let has_trailing_elision = self
            .view
            .expr_opt_list(arr.elements)
            .last()
            .is_some_and(Option::is_none);

        // Check Prettier's shouldBreak heuristic for nested arrays/objects
        let should_break = role == LiteralRole::Expression && self.should_break_nested_array(arr);

        let mut last_real = None;
        for i in 0..arr.elements.len() {
            // Elements, their glued comments and the comma between elements (a hole pushes
            // its comma alone).
            let is_last = i == arr.elements.len() - 1;
            self.push_array_element_with_inline_comments(
                arr,
                arr_span,
                i,
                has_comments,
                role,
                &mut last_real,
                &mut parts,
            );

            if !is_last {
                let leading_start = self.next_leading_start(arr, arr_span, i, last_real);
                let has_blank_after =
                    self.has_blank_line_after_slot(arr, arr_span, i, leading_start);
                parts.push(self.bracket_list_separator(has_blank_after));
            } else if has_trailing_elision {
                // Trailing comma for elision - MUST be preserved (semantically significant)
                parts.push(d.text(","));

                // The trailing-hole region: everything past the last real element's own
                // claim (e.g. `[, , ,/* c */]`, `[x, /* c */ , ]`). No hole slot prints an
                // element, so add_leading/add_trailing never run for it and this is the
                // region's only emitter — it takes the last real element's SPLIT
                // ([`LastReal`]) so the two sides partition the gap. Anchoring on the last comma
                // instead dropped everything the author
                // wrote *before* one of the elision commas, which no other emitter sees.
                //
                // With no real element at all the region opens at `[`. The split is at or
                // past the element's end either way, so a LAST spread's stripped-paren
                // interior stays the spread doc's share and is never re-emitted here.
                let scan_start = LastReal::next_scan_start(last_real, arr_span);
                self.push_trailing_elision_blocks(
                    &mut parts,
                    self.comments_to_emit_between(scan_start, arr_span.end - 1),
                );
            }
        }

        // Nothing past the last element is this path's to print: an own-line block there
        // lies outside every element span, so `has_own_line_block_comments_in_array`
        // routes the array to the expanding printer, and so does a spread's own-line share
        // (`spread_has_share`), which that printer orders against the run past the `)`.
        debug_assert!(
            !(has_comments && self.grouped_end_scan_finds_comment(arr, arr_span, last_real)),
            "an array with a comment past its last element must route to the expanding printer"
        );

        let inner_parts: DocBuf = smallvec![d.softline(), d.concat(&parts)];
        let inner = d.concat(&inner_parts);

        // Build group contents
        let group_contents = d.concat(&[d.text("["), d.indent(inner), d.softline(), d.text("]")]);

        // Use group_break() when shouldBreak heuristic matched or spread comments force it.
        // This sets shouldBreak on the GROUP ITSELF rather than using break_parent().
        // The difference: shouldBreak is local to this group, while break_parent()
        // propagates up and forces enclosing groups to break.
        // Prettier passes this heuristic as the group's `shouldBreak` (`printArray`,
        // `print/array.js`).
        if should_break {
            d.group_break(group_contents)
        } else {
            d.group(group_contents)
        }
    }

    /// Build a Doc for an array with comments that force expansion.
    ///
    /// Used for arrays containing line comments (can't be inline) or multi-line
    /// block comments (hardlines must propagate). Always expands to multiline.
    fn build_array_doc_with_expanding_comments(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
        role: LiteralRole,
    ) -> DocId {
        let elements = self.view.expr_opt_list(arr.elements);
        let d = self.d();
        let mut parts = d.pooled_docbuf();

        // A comment trailing the opening `[` on its own line is kept on the `[`
        // line (divergence from prettier, which relocates it to its own line as the
        // first element's leading comment). See conformance_prettier_ts_comments.md
        // §Comment relocation (Array literal `[`).
        let first_elem_start = self
            .view
            .expr_opt_list(arr.elements)
            .iter()
            .flatten()
            .next()
            .map_or(span.end - 1, |e| self.view.expr(*e).span().start);
        let (bracket_line_prefix, bracket_pull_pos) =
            self.delimiter_line_comment_prefix(span.start, first_elem_start);

        // The most recently emitted REAL element. Holes don't replace it, which lets the next
        // real element's leading-comment range walk back across any intervening hole commas
        // to claim the comments between them and the previous real element.
        let mut last_real: Option<LastReal> = None;

        // End position of the last trailing-on-array comment emitted by the
        // trailing-hole iteration (when present). The post-loop scan starts here
        // to avoid re-emitting those comments.
        let mut trailing_hole_comments_end: Option<u32> = None;

        // A spread's stripped-paren interior and the trailing run that follows it, which
        // the array still owes the page, held across the elisions that follow the spread —
        // see the emission site below.
        let mut pending_behind_interior: Option<(Option<Span>, CommentVec<'_>)> = None;
        // A run displaced past a spread's comma that leads the next REAL element
        // (`Printer::run_leads_next_item`), held across any elisions until that element.
        let mut pending_leads_next: CommentVec<'_> = smallvec![];

        for (i, elem) in elements.iter().enumerate() {
            // O(remaining elements) — compute once and reuse below.
            let next_boundary = array_gap_end(self.view, arr, span, i);
            let (elem_start, elem_end) = match elem {
                Some(e) => (
                    self.view.expr(*e).span().start,
                    self.element_printed_end(arr, span, i, self.view.expr(*e), role),
                ),
                None => (next_boundary, next_boundary),
            };

            // Hole at the LAST element index: its leading comments are trailing
            // on the array as a whole (no future real element to attach to).
            // Collect them and emit inline after the hole's comma below.
            let is_trailing_hole = elem.is_none() && i + 1 == arr.elements.len();

            // For real elements: comments in the gap behind the last real one.
            // For a trailing hole: same range, but extended to the closing `]`.
            // Other holes contribute nothing — their comments belong to the next
            // real element's leading-comment range.
            //
            // Filter rule: comments same-line with the previous real element are
            // trailing on it, EXCEPT block comments past its comma, which are
            // leading on this element.
            let leading_upper = if elem.is_some() {
                Some(elem_start)
            } else if is_trailing_hole {
                Some(span.end - 1)
            } else {
                None
            };
            let leading_comments: CommentVec<'_> = if let Some(upper) = leading_upper {
                // Resume at the previous element's split point — the complement of its
                // trailing claim, stated once rather than re-derived as a filter here.
                let scan_start = LastReal::next_scan_start(last_real, span);
                self.comments_to_emit_between(scan_start, upper)
                    .filter(|c| {
                        // Bracket-line comments pulled onto the `[` line above are
                        // emitted as the prefix, not as leading on the first element.
                        // (Only the first element's gap can be same-line as `[`.)
                        !bracket_pull_pos
                            .is_some_and(|dpos| self.comment_on_delimiter_line(dpos, c))
                    })
                    .collect()
            } else {
                smallvec![]
            };

            // The separator for the gap BEFORE this slot. It is emitted here, by the slot
            // that follows the gap, because the ONE thing only this slot knows is which
            // comments its gap actually emits — and the blank-line scan must stop at the
            // first of them, so that a blank line the author left ahead of it is inside the
            // measured range. Everything else about that bound (the owned-comment case, the
            // hole case, the plain element case) is `has_blank_line_after_slot`'s, since
            // those reach printers that emit no leading run at all.
            //
            // ⚠️ A **hole** hands over nothing, whatever this slot's list holds. Its printed
            // content is the comma alone, and the trailing-hole branch below fills
            // `leading_comments` with the ARRAY's trailing run, which sits *past* that
            // comma: bounding the scan there reads the hole's own line break as an author's
            // blank line. That fabricated blank was an F1 break, since the reprint puts the
            // comment on its own line where the next pass measures a real blank
            // (`[x⏎/* c */, , ]` → `[x,⏎,⏎/* c */]` → `[x,⏎⏎,⏎/* c */]`).
            if i > 0 {
                let emitted_leading_start = elem
                    .as_ref()
                    .and_then(|_| leading_comments.first())
                    .map(|c| c.span.start);
                if self.has_blank_line_after_slot(arr, span, i - 1, emitted_leading_start) {
                    parts.push(d.literalline());
                }
                parts.push(d.hardline());
            }

            // The element's leading run and the element form one group — see
            // `build_list_element_group` for why. A hole takes neither. An own-line
            // format-ignore directive in the element's gap freezes it verbatim (Rule A);
            // this is the only element printer a directive reaches, since either spelling
            // of an own-line comment routes the whole array here.
            if let Some(e) = self.view.opt_expr(*elem) {
                let element_doc = match self.element_frozen_span(span.start + 1, elements, i) {
                    // A compound target's default prints bare frozen too: the pair the
                    // argument position gives an assignment is not the target's.
                    Some(frozen)
                        if role == LiteralRole::CompoundTarget && is_compound_target_value(e) =>
                    {
                        self.build_frozen_expression_doc(e, frozen)
                    }
                    Some(frozen) => self.build_frozen_arg_doc(e, frozen),
                    None => self.build_array_element_doc_as(e, role),
                };
                self.push_run_leading_next_item(&mut parts, &pending_leads_next, elem_start);
                pending_leads_next.clear();
                parts.push(self.build_list_element_group_from_comments(
                    leading_comments.iter().copied(),
                    elem_start,
                    element_doc,
                ));
            }

            let is_last = i + 1 == arr.elements.len();

            // Same-line trailing comments (real elements only).
            let trailing_comma_pos = elem
                .is_some()
                .then(|| self.find_comma_in_range(elem_end, next_boundary))
                .flatten();
            let trailing: CommentVec<'_> = if elem.is_some() {
                let item = parts.last().copied();
                // The claimed prefix of this gap; the next slot's leading scan resumes at
                // the same split, so every comment lands on exactly one side.
                let split = self.element_gap_split(arr, span, item, i, elem_end, next_boundary);
                last_real = Some(LastReal {
                    end: elem_end,
                    split,
                });
                self.comments_to_emit_between(elem_end, split).collect()
            } else {
                smallvec![]
            };
            let interior = self.slot_paren_interior(arr, span, i);
            if self.paren_interior_separates_run(interior) {
                // A spread whose stripped parens held an own-line share or a same-line `//`:
                // the comma moves up against the spread, and the share and the run past the
                // `)` follow it in source order (`Printer::push_element_share_and_run`) — the
                // order the same spread prints in without its parens. The LAST slot has no
                // comma, and its share is emitted here, so the final scan below never reaches
                // into the interior.
                if !is_last {
                    parts.push(d.text(","));
                }
                // A run that leads the next real element (`Printer::run_leads_next_item`) is
                // carried to it instead of following the interior.
                let leads = next_real_element_start(self.view, elements, i).is_some_and(|next| {
                    self.run_leads_next_item(&trailing, trailing_comma_pos, next)
                });
                if leads {
                    pending_leads_next = trailing;
                    pending_behind_interior = Some((interior, smallvec![]));
                } else {
                    pending_behind_interior = Some((interior, trailing));
                }
            } else {
                // Which side of the comma each trailing block keeps — the author's side. A
                // block past a non-last element's comma is here because it ends the comma's
                // line (`comma_line_run_end`) or because a line comment follows it (see
                // `block_comment_trails_prev_element`); the second must render in front of
                // that deferred suffix, so the run comes out in source order. On the
                // LAST element the comma below is never emitted, so its after-comma blocks
                // render straight against the element — the only position left once the
                // separator the author wrote them against is gone (prettier agrees).
                let past_comma = |c: &tsv_lang::Comment| {
                    trailing_comma_pos.is_some_and(|pos| c.span.start > pos)
                };
                for comment in trailing.iter().filter(|c| c.is_block && !past_comma(c)) {
                    parts.push(d.text(" "));
                    parts.push(self.build_comment_doc(comment));
                }

                // Separator comma between elements; under `trailingComma: 'none'` the last
                // REAL element gets no trailing comma, but a trailing-elision hole keeps its
                // (syntactically significant) comma.
                if !is_last || elem.is_none() {
                    parts.push(d.text(","));
                }

                for comment in trailing.iter().filter(|c| c.is_block && past_comma(c)) {
                    parts.push(d.text(" "));
                    parts.push(self.build_comment_doc(comment));
                }
                for comment in trailing.iter().filter(|c| !c.is_block) {
                    parts.push(self.build_trailing_line_comment_doc(comment));
                }
            }

            // The array's share of a spread's stripped-paren interior and the run behind it,
            // past the comma — the own-line comments the spread's own doc leaves behind.
            //
            // Carried across any elisions that follow the spread, so it lands past their
            // commas too — the same forward slide every other hole-region comment takes. On
            // the next pass the parens are gone and the carried comments ARE hole-region
            // comments: leading the next real element, or — with only holes after the
            // spread — the trailing-hole region's run, printed by the emitter below, whose
            // separators the carried form matches.
            //
            // The drain slot says whether it was in fact carried: `elem` is the spread
            // itself when the next slot is real, and a HOLE when elisions intervened —
            // which is exactly when the authored blank inside the parens must be dropped,
            // the elision's line break being structure rather than authorship.
            if !matches!(elements.get(i + 1), Some(None))
                && let Some((interior, run)) = pending_behind_interior.take()
            {
                let site = if elements[i + 1..].iter().any(Option::is_some) {
                    ShareSite::NextElement
                } else {
                    ShareSite::Closer
                };
                self.push_element_share_and_run_with_blanks(
                    &mut parts,
                    interior,
                    site,
                    elem.is_some(),
                    run.iter().copied(),
                );
            }

            // Trailing-hole iter: emit collected trailing-on-array comments inline
            // after this hole's comma. First same-line block comment hugs the comma
            // (no separator); a later comment the author glued to the one before it keeps
            // that line behind a space — the separator goes before each comment, never
            // omitted (`/* i */ /* t */`, `/* i */ // h`) — and every other one takes a
            // hardline.
            if is_trailing_hole && !leading_comments.is_empty() {
                // Source position of the LAST comma before `]` (the comma we just
                // emitted for this hole). Used as the same-line anchor for the
                // first comment.
                let last_comma = self.find_last_comma_before(
                    last_real.map_or(span.start + 1, |real| real.end),
                    span.end - 1,
                );

                for (ci, comment) in leading_comments.iter().enumerate() {
                    if ci == 0 {
                        if comment.is_block
                            && last_comma.is_some_and(|c| self.is_same_line(c, comment.span.start))
                        {
                            parts.push(self.build_comment_doc(comment));
                            continue;
                        }
                    } else if self.trailing_run_hugs_previous(
                        Some(leading_comments[ci - 1]),
                        comment.span.start,
                    ) {
                        parts.push(d.text(" "));
                        parts.push(self.build_comment_doc(comment));
                        continue;
                    }
                    if ci > 0 {
                        let prev_comment_end = leading_comments[ci - 1].span.end;
                        if self.has_blank_line_between(prev_comment_end, comment.span.start) {
                            parts.push(d.literalline());
                        }
                    }
                    parts.push(d.hardline());
                    parts.push(self.build_comment_doc(comment));
                }
                trailing_hole_comments_end = leading_comments.last().map(|c| c.span.end);
            }

            // No separator is emitted here: the gap after this slot belongs to the slot that
            // follows it, which emits it on the way in. That slot is the only one that knows
            // where its own printed content begins — a fact this end-of-iteration position
            // could only *predict*, by re-deriving the next slot's leading comments before
            // they are collected. Two derivations of one fact drift: the prediction read the
            // **in source** axis while the collection read **to emit**, so a glued (owned)
            // comment bounded one and not the other, and the separator went missing on
            // exactly the arrays that had one.
        }

        // Final comments before closing bracket. Skip what trailing-hole emission
        // already handled; past that, only what no one closer prints — see
        // `end_scan_emits_comment` for the two exclusions it composes.
        //
        // The scan never reaches inside a LAST spread's stripped parens: the loop above
        // emitted that share, ordered against the run past the `)`: it
        // starts at that spread's end.
        let final_scan_start = trailing_hole_comments_end
            .or_else(|| last_real.map(|real| real.end))
            .unwrap_or(span.start + 1);
        let mut prev_end = final_scan_start;
        // The comment this scan emitted last — `None` after one it skipped, which another
        // emitter put on a line of its own, so nothing here has it to glue to.
        let mut prev_comment: Option<&ast::Comment> = None;
        for comment in self.comments_to_emit_between(final_scan_start, span.end - 1) {
            if self.end_scan_emits_comment(comment, final_scan_start, last_real) {
                // A pair the author GLUED onto one line keeps that line
                // ([`Printer::trailing_run_hugs_previous`], the rule every end-of-container
                // run reads); otherwise the comment takes its own line, preserving an
                // author blank before it.
                self.push_trailing_run_separator(
                    &mut parts,
                    prev_comment,
                    prev_end,
                    comment.span.start,
                );
                parts.push(self.build_comment_doc(comment));
                prev_end = comment.span.end;
                prev_comment = Some(comment);
            } else {
                prev_comment = None;
            }
        }

        let inner = d.concat(&[d.hardline(), d.concat(&parts)]);

        self.build_delimited_doc(
            d.text("["),
            bracket_line_prefix,
            d.indent(inner),
            d.hardline(),
            d.text("]"),
        )
    }

    /// Build a Doc for an array expression with forced expansion (hardlines).
    ///
    /// Used by chain arg formatting when we need the array to expand internally
    /// with hardlines so fits() can correctly measure the first line.
    /// Produces: `[\n  elem,\n]` with actual hardlines.
    pub(in crate::printer) fn build_array_doc_expanded(
        &self,
        arr: &ast::ArrayExpression,
        span: Span,
    ) -> DocId {
        self.mark_relational_sibling_authored_pairs(
            self.view.expr_opt_list(arr.elements).iter().copied(),
        );
        let d = self.d();
        // A commented array hands off to `build_array_doc` wholesale — the element-doc-only
        // loop below would DROP every structural comment, the empty-`[]` dangling one
        // included. The object twin (`build_object_doc_expanded`) carries the same gate for
        // the same reason; the rationale lives there in full.
        if self.has_comments_on_page_between(span.start, span.end) {
            return self.build_array_doc(arr, span);
        }
        if arr.elements.is_empty() {
            return d.text("[]");
        }

        let mut parts = DocBuf::new();
        for (i, elem) in self.view.expr_opt_list(arr.elements).iter().enumerate() {
            // Elements are Option<Expression> where None = hole/elision
            if let Some(expr) = self.view.opt_expr(*elem) {
                parts.push(self.build_array_element_doc(expr));
            }
            // Holes are represented by just a comma (no element content)

            if i < arr.elements.len() - 1 {
                parts.push(d.text(","));
                parts.push(d.hardline());
            } else if elem.is_none() {
                // Trailing-elision hole keeps its (syntactically significant) comma;
                // a real last element gets no trailing comma under `trailingComma: 'none'`.
                parts.push(d.text(","));
            }
        }

        d.concat(&[
            d.text("["),
            d.indent_hardline(d.concat(&parts)),
            d.hardline(),
            d.text("]"),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run `f` over a bare array expression parsed from `src` (its spans index into `src`) and
    /// the view of the stores it was parsed into.
    fn with_array<R>(
        src: &str,
        f: impl for<'a> FnOnce(AstView<'a>, &'a ast::ArrayExpression) -> R,
    ) -> R {
        let mut stores = ast::AstStores::new();
        let (id, _) = crate::__private::parse_expression(
            src,
            0,
            crate::__private::IslandHost::default(),
            &mut stores,
            "end of input",
            &|_, _| Ok(()),
        )
        .expect("expression should parse");
        let view = stores.view();
        match view.expr(id) {
            Expression {
                kind: ExpressionKind::ArrayExpression(arr),
                ..
            } => f(view, arr),
            other => panic!("expected an array expression, got: {other:?}"),
        }
    }

    /// The shape half alone — the comment clause it composes with is
    /// `Printer::is_concisely_printed_array`, pinned by the `arrays/fill_signed_operand`
    /// fixture.
    #[test]
    fn concise_array_shape_detection() {
        assert!(with_array("[1, 2, 3]", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
        // A single +/- prefix over a numeric literal is a signed number.
        assert!(with_array("[-1, +2]", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
        // …but the rule is NOT recursive (prettier's `isSignedNumericLiteral`), so a
        // doubled sign is not one.
        assert!(!with_array("[- -1, -2]", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
        // An empty array is not concisely printed.
        assert!(!with_array("[]", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
        // A non-numeric element disqualifies it.
        assert!(!with_array("[1, 'x']", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
        // A hole is not a numeric element (unlike is_simple_call_argument) — the fill
        // printer has nothing to push for one.
        assert!(!with_array("[1, , 2]", |view, arr| {
            array_elements_are_signed_numbers(view, arr)
        }));
    }
}
