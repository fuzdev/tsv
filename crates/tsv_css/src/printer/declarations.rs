//! CSS declaration printing and wrapping logic
//!
//! Handles:
//! - Declaration printing (property: value;)
//! - Multiline wrapping decisions
//! - Width-based wrapping for long lists
//! - Doc building for width calculations

use super::values::{MemberList, ValueCtx, function_stays_flat};
use super::{Printer, first_line, value_normalization};
use crate::ast::{self, CssValue};
use crate::parser::is_one_value;
use crate::url::opens_url;
use std::borrow::Cow;
use tsv_lang::Span;
use tsv_lang::doc::{DocBuf, arena::DocId};
use tsv_lang::printing::{format_string_literal_into, visual_width};
use tsv_lang::{PRINT_WIDTH, TAB_WIDTH};

/// How a declaration's broken comma list lays out, decided once.
///
/// Its existence *is* the break decision: `multiline_plan` returns `Some` exactly when
/// `comma_list_should_break` does. The routing question and the answers the printing needs
/// are one computation, so they cannot disagree — a split between them would reintroduce
/// the glued-vs-spaced 2-cycle — and a comment-bearing declaration lexes its value once
/// rather than at both sites.
struct MultilinePlan<'v> {
    /// The leading comment run to emit on the colon's line — postcss `raws.between`
    /// material (`leading_value_comment_run`).
    hoisted: Option<Span>,
    /// Element 0's own content members once the hoisted run is cut away. `None` when
    /// nothing was hoisted, and then element 0 prints whole.
    first_members: Option<&'v [CssValue]>,
}

/// How a grid property's multi-row value lays out, decided once — the grid twin of
/// `MultilinePlan`, and like it, its existence *is* the layout decision:
/// `grid_multirow_plan` returns `Some` exactly when the value takes one row per line.
struct GridMultirowPlan<'v> {
    /// The leading comment run to emit on the colon's line — postcss `raws.between`
    /// material (`leading_value_comment_run`), outside the row decision entirely.
    hoisted: Option<Span>,
    /// The members beneath it, at least two: every row string, and every comment run
    /// between them, in source order. Which member opens a row is `grid_row_opens_at`'s
    /// question — the source line read against the value rule's glue — asked again at
    /// emit time.
    members: &'v [CssValue],
}

/// Is this comma-list element the **empty** one — the nothing between two top-level
/// commas (`transition: a,,b`, `,a`)?
///
/// The value parser emits it as the zero-width empty-identifier sentinel (see
/// `CssValue::Identifier`), which prints as the nothing it is. It is a real list entry —
/// CSS Syntax 3's comma-list algorithm produces a group for it — so it is never dropped;
/// what it *does* need is a layout rule of its own, since every other break trigger is
/// phrased in terms of an element holding more than one node and this one holds none.
fn is_empty_element(value: &CssValue) -> bool {
    matches!(value, CssValue::Identifier { span } if span.start >= span.end)
}

/// Peel the leading comment run off a value's space-split `words` — the `/* … */` items
/// ahead of its first content word — for the colon's line, where postcss holds it
/// (`raws.between`, the same reading `print_decl_multiline` hoists by).
///
/// Peels only when content remains: an all-comment slice stays whole, since hoisting it
/// would strand a comma list's bare `,` beneath the colon. Returns the peeled run, empty when
/// nothing was.
fn peel_leading_comment_run<'s>(words: &mut Vec<&'s str>) -> Vec<&'s str> {
    let run_len = words
        .iter()
        .take_while(|word| word.starts_with("/*"))
        .count();
    if run_len < words.len() {
        words.drain(..run_len).collect()
    } else {
        Vec::new()
    }
}

/// Did the author write a **closing** comma — a separator with nothing after it — at the
/// end of this comma list?
///
/// `values` are the list's elements and `list_end` the byte offset the list runs to (a
/// declaration value's span end, a function's `)`), so the answer is whatever text sits
/// between the last element and that bound: a comma there terminated no element, and one
/// must be written back. Every case falls out of the one question:
///
/// - `a,` → elements `[a]`, tail `,` — the source's last comma produced no element (CSS
///   Syntax 3 §"parse a comma-separated list of component values" stops once the input is
///   empty), so joining the elements would drop it.
/// - `a,,` → elements `[a, ""]`, tail `,` — the trailing **empty** element is real, and
///   joining N elements writes only N-1 commas, so its spelling still needs one more.
/// - `a, b` → tail empty. `a, b\,` → tail empty too: an escaped comma is content, so it
///   lives *inside* the last element's span and closes nothing.
///
/// Asking the source rather than the elements is what makes those one rule instead of
/// two. Reading it off the elements can only see the empty-element case (`values.last()`
/// empty), which left the plain trailing comma deleted — the parse is unchanged, but that
/// is not the question a declaration asks. css-values-4 §"Component value combinators"
/// requires a comma to be omitted when "all items following the comma have been omitted",
/// so `transition: a,` is invalid where `transition: a` is valid and the deletion turns a
/// dead declaration live; a **custom property** has no grammar to invalidate at all, and
/// its verbatim token sequence (css-variables-1) simply loses a token. Prettier deletes it
/// in every position — see `css/values/lists/comma_closing_prettier_divergence`.
///
/// The `<media-query-list>` is the one construct where the deletion *is* correct, because
/// mediaqueries-4 §Syntax delegates to the split itself; that path has its own reader
/// (`atrules::media_query_list`) and never comes here.
pub(super) fn list_has_closing_comma(source: &str, values: &[CssValue], list_end: usize) -> bool {
    let Some(last) = values.last() else {
        return false;
    };
    // The last element nearly always reaches the list's end: no tail, no comma.
    let last_end = last.span().end_usize();
    if last_end >= list_end {
        return false;
    }
    source
        .get(last_end..list_end)
        .is_some_and(|tail| crate::escapes::trim_end_preserving_escape(tail).ends_with(','))
}

/// Does this property's value take prettier's `font`-shorthand gap rule?
///
/// `getPropOfDeclNode` reaches for the enclosing declaration's property from inside the
/// value walk; tsv sets it on the printer for the declaration's duration instead
/// (`Printer::value_scope`). A standard property's name is ASCII case-insensitive, and
/// prettier lowercases it before it asks; a custom property answers to its `--` alone.
fn property_is_font_shorthand(property: &str) -> bool {
    property.eq_ignore_ascii_case("font") || property.starts_with("--")
}

/// Walk an important declaration's tail — from the value's end to its `;`/`}` — and
/// hand `emit` each piece of its printed form, in order: ` !important` at the bang (the
/// keyword itself skipped, so any spelling or casing prints one way), and a space plus
/// the comment's verbatim text for each comment, wherever it sits relative to the bang.
///
/// The one spelling of the tail, shared by the width measure
/// (`Printer::declaration_tail`) and the emit (`Printer::write_important_tail`).
fn for_each_important_tail_piece(
    source: &str,
    decl: &ast::CssDeclaration,
    mut emit: impl FnMut(&str),
) {
    let bytes = source.as_bytes();
    let mut i = decl.span.end_usize();
    while i < bytes.len() {
        match bytes[i] {
            b';' | b'}' => break,
            b'/' if crate::comments::is_comment_start(bytes, i) => {
                let end = crate::comments::comment_end(bytes, i);
                emit(" ");
                emit(&source[i..end]);
                i = end;
            }
            b'!' => {
                emit(" !important");
                i += 1;
            }
            c if c.is_ascii_alphabetic() => {
                // the `important` keyword itself — already emitted at the `!`
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
}

/// What a declaration's last list item is followed by on its line: the authored closing comma,
/// if any, then the declaration's `tail`.
fn last_item_end(closing_comma: bool, tail: &str) -> Cow<'_, str> {
    if closing_comma {
        Cow::Owned(format!(",{tail}"))
    } else {
        Cow::Borrowed(tail)
    }
}

/// Does this word of a value's text end in the `)` of a function or a group?
fn ends_in_group(word: &str) -> bool {
    value_normalization::paren_groups(word)
        .last()
        .is_some_and(|group| group.end == word.len())
}

impl<'a> Printer<'a> {
    /// Build the declaration's trailing text after the value: the `!important`
    /// keyword (normalized to ` !important`) plus any comments trailing it, or
    /// empty when the declaration isn't important.
    ///
    /// Every value path measures its last line with this text behind it
    /// ([`Self::declaration_tail_line`]), and the emit (`write_declaration_end`) writes the
    /// same pieces (`for_each_important_tail_piece`) — so a wrap decision counts exactly the
    /// bytes the emit appends.
    fn declaration_tail(&self, decl: &ast::CssDeclaration) -> String {
        let mut out = String::new();
        if decl.is_important() {
            for_each_important_tail_piece(self.source, decl, |piece| out.push_str(piece));
        }
        out
    }

    /// What the declaration's end adds to its value's last line, and so what that line is
    /// measured with: the `;`, behind the ` !important` tail when there is one. A comment in
    /// the tail that spans lines carries the rest of it down, so the text stops at its first
    /// line.
    #[inline]
    fn declaration_tail_line(&self, decl: &ast::CssDeclaration) -> Cow<'static, str> {
        if decl.is_important() {
            self.important_tail_line(decl)
        } else {
            Cow::Borrowed(";")
        }
    }

    /// [`Self::declaration_tail_line`]'s `!important` arm: one constant, unless a comment can
    /// stand in the tail.
    #[cold]
    #[inline(never)]
    fn important_tail_line(&self, decl: &ast::CssDeclaration) -> Cow<'static, str> {
        if !decl.has_block_comment {
            let tail = " !important;";
            debug_assert_eq!(tail, self.declaration_tail(decl) + ";");
            return Cow::Borrowed(tail);
        }
        let mut tail = self.declaration_tail(decl);
        let first_line_len = first_line(&tail).len();
        if first_line_len == tail.len() {
            tail.push(';');
        } else {
            tail.truncate(first_line_len);
        }
        Cow::Owned(tail)
    }

    /// Write the declaration ending: the optional `!important` tail and the semicolon
    /// with newline.
    ///
    /// The value span ends before the `!important` region, so that region — and any
    /// comments around it (`blue /* a */ !important /* b */;`) — is invisible to the
    /// value printers. It is re-emitted from source here with comments preserved in
    /// place (like prettier) and `!`/`important` normalized to a single ` !important`.
    ///
    /// Almost every declaration ends here and almost none is important, so the common case is
    /// the flag test and the `;\n` write inline; the tail is written piece by piece into
    /// the output from a cold body, with no intermediate `String`.
    #[inline]
    fn write_declaration_end(&mut self, decl: &ast::CssDeclaration) {
        if decl.is_important() {
            self.write_important_tail(decl);
        }
        self.write(";\n");
    }

    /// [`Self::write_declaration_end`]'s `!important` arm.
    #[cold]
    #[inline(never)]
    fn write_important_tail(&mut self, decl: &ast::CssDeclaration) {
        let source = self.source;
        for_each_important_tail_piece(source, decl, |piece| self.write(piece));
    }

    /// The `!important` tail of an empty value, written straight after the `: ` separator:
    /// [`Self::write_important_tail`] less the space its first piece leads with, which the
    /// separator already supplies.
    #[cold]
    #[inline(never)]
    fn write_important_tail_after_separator(&mut self, decl: &ast::CssDeclaration) {
        let source = self.source;
        let mut first = true;
        for_each_important_tail_piece(source, decl, |piece| {
            let piece = if first {
                piece.trim_start_matches(' ')
            } else {
                piece
            };
            first = false;
            self.write(piece);
        });
    }

    /// Emit a format-ignored declaration verbatim from source, through its `;` or, where the
    /// block ends without one, through its last token: the value's, or the `!important` tail's
    /// (the keyword or a comment after it), which the span stops short of. Nothing is added
    /// but the line's end. Shared by the rule and at-rule block loops.
    pub(super) fn write_format_ignore_declaration(&mut self, decl: &ast::CssDeclaration) {
        let through_semicolon = self.end_after_semicolon(decl.span.end);
        let end = if through_semicolon > decl.span.end {
            through_semicolon
        } else {
            self.unterminated_declaration_end(decl)
        };
        self.write_indent();
        self.write_verbatim_span(self.frozen_slice_span(Span::new(decl.span.start, end)));
        self.write("\n");
    }

    /// Where the text of a declaration with no `;` ends, the whitespace ahead of the block's
    /// `}` left out.
    ///
    /// The value's own end already leaves it out, and is not trimmed again: a value can end in
    /// a space of its own, one a `\` escapes (`a: b\ `). Only an empty value holds nothing
    /// else, read in the value's own whitespace: a vertical tab, which the lexer skips, is
    /// content here.
    fn unterminated_declaration_end(&self, decl: &ast::CssDeclaration) -> u32 {
        if let Some(important_end) = decl.important_end {
            // Past the tail's trivia to the terminator, then back over its whitespace.
            let from = important_end as usize;
            let terminator = crate::comments::skip_trivia_forward(
                self.source.as_bytes(),
                from,
                self.source.len(),
            );
            let tail = self.source[from..terminator].trim_end_matches(|c: char| {
                c.is_ascii() && crate::lexer::is_ascii_css_whitespace(c as u8)
            });
            return important_end + tail.len() as u32;
        }
        let value_start = decl.colon_offset + 1;
        let value = &self.source[value_start as usize..decl.span.end_usize()];
        if value.chars().all(crate::whitespace::is_css_whitespace) {
            value_start
        } else {
            decl.span.end
        }
    }

    /// Check if any value in a list requires one-per-line formatting
    ///
    /// This matches Prettier's `shouldBreakList` which checks:
    /// `node.groups.some((node) => node.type === "value-comma_group")`
    ///
    /// Returns true if any value is a space-separated list (box-shadow, text-shadow, etc.)
    /// or an **empty** element (`transition: a,,b`) — postcss-value-parser materializes the
    /// nothing between two commas as a group too, so prettier's predicate sees it and
    /// breaks; putting each element on its own line is also the layout that makes an empty
    /// one visible rather than hiding it in a run of commas.
    /// Functions are NOT checked here - they use doc-based wrapping with group/softline.
    fn any_value_needs_own_line(&self, values: &[CssValue]) -> bool {
        values
            .iter()
            .any(|v| matches!(v, CssValue::List { .. }) || is_empty_element(v))
    }

    /// This declaration's broken-comma-list layout, or `None` when the list does not break
    /// and takes one of the inline paths instead.
    ///
    /// The break is purely structural — prettier's `shouldBreakList`. A newline the
    /// *source* puts after the colon breaks nothing, since that would make the output
    /// authoring-dependent on a shape nothing else in CSS honors (`margin:⏎1px 2px`,
    /// `color:⏎red` and `translate(⏎1px,⏎2px)` all collapse). Pinned by
    /// `comma_separated`'s `unformatted_authored_break` variant.
    fn multiline_plan<'v>(&self, decl: &'v ast::CssDeclaration) -> Option<MultilinePlan<'v>>
    where
        'a: 'v,
    {
        // Only comma-separated values with multiple items.
        let CssValue::CommaSeparated { values, .. } = &decl.value else {
            return None;
        };
        let values = self.view.values(*values);
        if values.len() <= 1 {
            return None;
        }

        // Custom properties skip structure-based multiline (one-per-line for List values).
        // They take the self-deciding width path via `print_decl_value_list` instead.
        // See fixture: declaration_long_multiline (continuation indent for space-separated items)
        if decl.property_text(self.view, self.source).starts_with("--") {
            return None;
        }

        let hoist = self.hoistable_leading_run(decl, values);
        // Element 0's node count starts where its own content does, past any hoisted run.
        let content_start = hoist.map(|(_, members)| members[0].span().start);
        if !self.comma_list_should_break(decl, values, content_start) {
            return None;
        }

        Some(MultilinePlan {
            hoisted: hoist.map(|(run, _)| run),
            first_members: hoist.map(|(_, members)| members),
        })
    }

    /// Whether this declaration's comma list breaks one element per line — prettier's
    /// `shouldBreakList`: some element holds more than one node.
    ///
    /// The single predicate `multiline_plan` derives the whole layout from — the break, the
    /// hoist, and the members element 0 emits — so they cannot disagree.
    ///
    /// A comment-free value answers from the AST alone: an element holds more than one
    /// node exactly when the value parser built it as a space-separated `List`, so the
    /// common path keeps its O(1) shape and pays nothing for the comment rules. Only a
    /// declaration that actually carries a `/* … */` (the O(1) `has_block_comment` gate)
    /// pays the per-element lex, and there a comment counts as a node — see
    /// `value_node_count` for why that is what makes the glued and spaced authorings
    /// converge. Element 0's own leading comment run is excluded via `content_start`: it
    /// is postcss `raws.between` material, not value content.
    fn comma_list_should_break(
        &self,
        decl: &ast::CssDeclaration,
        values: &[CssValue],
        content_start: Option<u32>,
    ) -> bool {
        if !decl.has_block_comment {
            return self.any_value_needs_own_line(values);
        }
        values.iter().enumerate().any(|(i, value)| {
            let from = if i == 0 { content_start } else { None };
            // An empty element holds *zero* nodes, so the count alone would miss it —
            // it is the one element kind whose break reason is its emptiness.
            is_empty_element(value) || self.value_node_count(value.span(), from) > 1
        })
    }

    /// The leading comment run `print_decl_multiline` hoists onto the colon's line, paired
    /// with element 0's own content members — the ones that print beneath it. `None` when
    /// there is nothing to hoist.
    ///
    /// Two things must hold, and both are about **element 0**. It has to be a
    /// space-separated `List` whose members the run can be cut from at a boundary
    /// (`content_members`), and content has to remain on the other side of that cut. A
    /// comment-only element 0 (`font-family: /* c */, b`) fails the second: hoisting would
    /// strand a bare `,` on its own line, which is what prettier does there and tsv
    /// declines — see the `comma_comment_only_element_prettier_divergence` fixture.
    ///
    /// Gated on the O(1) `has_block_comment`, so a comment-free comma list — the common
    /// case — never pays the lex.
    fn hoistable_leading_run<'v>(
        &self,
        decl: &ast::CssDeclaration,
        values: &'v [CssValue],
    ) -> Option<(Span, &'v [CssValue])>
    where
        'a: 'v,
    {
        let CssValue::List {
            values: members, ..
        } = values.first()?
        else {
            return None;
        };
        self.hoistable_leading_run_of(decl, self.view.values(*members))
    }

    /// The leading comment run of this declaration's value, paired with the `members` at
    /// or after it — the hoist's two halves, for a value whose space-separated members
    /// are `members`. `None` when there is nothing to hoist, or when the run's end is not a
    /// member boundary (`content_members`). The comma list asks for element 0's members
    /// (`hoistable_leading_run`), the grid multirow for the whole value's.
    ///
    /// Gated on the O(1) `has_block_comment`, so a comment-free value never pays the lex.
    fn hoistable_leading_run_of<'v>(
        &self,
        decl: &ast::CssDeclaration,
        members: &'v [CssValue],
    ) -> Option<(Span, &'v [CssValue])> {
        if !decl.has_block_comment {
            return None;
        }
        let (run, content_start) = self.leading_value_comment_run(decl.value.span())?;
        Some((run, Self::content_members(members, content_start)?))
    }

    /// Element 0's content members — those at or after `content_start` — or `None` when
    /// `content_start` does not land on a member boundary.
    ///
    /// That boundary is the hoist's precondition, and checking it here is what keeps the
    /// hoist lossless. A member that *contains* `content_start` holds the comment and the
    /// token after it fused into one: there is nothing to cut there, dropping the member
    /// whole would drop its content, and keeping it would print the comment twice. The
    /// value parser splits a leading comment run into its own member precisely so the
    /// boundary exists (`split_top_level`'s `comment_is_element`); this returns `None` for
    /// anything that still arrives fused, and the caller then declines to hoist rather
    /// than losing either the content or the print-once property.
    ///
    /// `None` also covers an all-comment element (no member is at or after
    /// `content_start`), which is the comment-only element 0 case above.
    fn content_members(members: &[CssValue], content_start: u32) -> Option<&[CssValue]> {
        let kept = members
            .iter()
            .position(|member| member.span().start >= content_start)?;
        (members[kept].span().start == content_start).then_some(&members[kept..])
    }

    /// Print a declaration whose comment-free value is a comma- or space-separated
    /// list, as one self-deciding doc: the renderer's own fit check chooses inline
    /// vs. wrapped, so the wrap decision and the emission are a single representation
    /// and cannot drift (the doc-first shape the at-rule prelude and the function /
    /// multiline-continuation paths already use). One doc both decides and emits — never a
    /// flat join measured to decide and then a *different* fill emitted.
    /// The flat form is tried first on the fill alone (`try_write_value_list_flat`), the
    /// same fit question the declaration doc's own flat try asks, so that doc is built
    /// only for a list that breaks.
    ///
    /// The two list kinds wrap differently, so each builds its own shape:
    /// - **comma** breaks *after* the colon — flat `prop: a, b`, broken
    ///   `prop:\n\ta,\n\tb` — via `group(indent([line, comma_fill]))`. The group measures
    ///   the declaration's tail with the fill, whose last item holds it, and the `line` covers
    ///   the colon-space, so the boundary is exactly the width check
    ///   `indent + property + ": " + join + tail <= PRINT_WIDTH`.
    /// - **space** keeps `: ` literal and wraps only the tail — flat `prop: a b c`,
    ///   broken `prop: a b\n\tc` — via `indent(space_fill)`. A `space_fill` that fits
    ///   renders byte-identical to a flat join.
    ///
    /// Both hold the declaration's tail — the `;`, or ` !important;` — in the fill's last item
    /// (`append_to_last_item`), so a last word drops to a line of its own, and a function
    /// alone on one opens its parens, rather than carry the tail past the print width.
    ///
    /// Value comments aren't in the CSS AST, so a comment-bearing list isn't routed
    /// here (the dispatch guard); it stays on the source-extracting comment path.
    fn print_decl_value_list(&mut self, decl: &ast::CssDeclaration) {
        debug_assert!(
            matches!(
                decl.value,
                CssValue::CommaSeparated { .. } | CssValue::List { .. }
            ),
            "the declaration dispatch routes only comma and space lists here"
        );
        let ctx = self.value_ctx();
        let tail = self.declaration_tail_line(decl);
        let doc = match &decl.value {
            CssValue::CommaSeparated { values, span } => {
                let values = self.view.values(*values);
                let closing_comma = list_has_closing_comma(self.source, values, span.end_usize());
                let (mut parts, mut last_words) =
                    self.build_comma_fill_parts(values, closing_comma, ctx);
                if self.try_write_value_list_flat(self.d().fill(&parts), &tail) {
                    self.write_declaration_end(decl);
                    return;
                }
                let tail_doc = self.d().text_pooled(&tail);
                match parts.last_mut() {
                    Some(last) if !last_words.is_empty() => {
                        self.append_to_last_item(&mut last_words, tail_doc);
                        *last = self.space_fill_value_doc(&last_words);
                    }
                    _ => self.append_to_last_item(&mut parts, tail_doc),
                }
                self.build_broken_head_value_decl_doc(self.d().fill(&parts), &[])
            }
            CssValue::List { values, .. } => {
                let grid = Self::is_grid_row_property(decl.property_text(self.view, self.source));
                // A grid property's top-level members take prettier's grid arm, which
                // answers every gap ahead of its operator arm (`MemberList::GridRows`).
                let members_ctx = if grid {
                    ValueCtx {
                        members: MemberList::GridRows,
                        ..ctx
                    }
                } else {
                    ctx
                };
                let mut parts = self.build_space_fill_parts(self.view.values(*values), members_ctx);
                if self.try_write_value_list_flat(self.d().fill(&parts), &tail) {
                    self.write_declaration_end(decl);
                    return;
                }
                self.append_to_last_item(&mut parts, self.d().text_pooled(&tail));
                let fill = self.d().fill(&parts);
                if grid {
                    self.build_broken_head_value_decl_doc(fill, &[])
                } else {
                    self.build_space_value_decl_doc(fill)
                }
            }
            // The dispatch in `print_css_declaration` only routes comma/space lists here
            // (debug-asserted above, and never reached by the fixtures, the injection audits
            // or the corpus); a release build falls back to the plain `: value` form rather
            // than panicking, like the crate's other defensive value guards.
            _ => {
                let value_doc = self.build_css_value_doc(&decl.value);
                let d = self.d();
                let doc = d.concat(&[d.text(": "), value_doc]);
                self.write_arena_doc(doc);
                self.write_declaration_end(decl);
                return;
            }
        };
        // The list's flat form was refused above, and the declaration doc's own flat try
        // would refuse it too, so the doc renders directly.
        self.render_arena_doc(doc, &tail);
        self.write_declaration_end(decl);
    }

    /// A list value's flat form — `: ` and the fill, measured with the declaration's `tail`
    /// behind it — written without the declaration doc around the fill: `true` when it fit and
    /// was appended, `false` (buffer untouched) when the list breaks and its declaration doc
    /// renders it.
    fn try_write_value_list_flat(&mut self, fill: DocId, tail: &str) -> bool {
        let mark = self.buffer.len();
        self.write(": ");
        if self.try_write_arena_doc_flat(fill, visual_width(tail, TAB_WIDTH)) {
            return true;
        }
        self.buffer.as_append_target().truncate(mark);
        false
    }

    /// Format a CSS declaration (property: value;)
    pub(super) fn print_css_declaration(&mut self, decl: &ast::CssDeclaration) {
        // The `font` / custom-property gap rule is this declaration's, so it is set here
        // and cleared at the end rather than threaded through the value builders. Saved
        // and restored like `in_keyframes`, so a nested context cannot leak it.
        let was_scope = self.value_scope;
        self.value_scope.font_shorthand =
            property_is_font_shorthand(decl.property_text(self.view, self.source));
        // The whole-value `{…}` block keeps its own braces spaced as authored
        // (`ValueScope::whole_value_block`); read off the value's text, since the block's
        // braces are ordinary members once parsed.
        let value_span = decl.value.span();
        self.value_scope.whole_value_block =
            crate::parser::is_whole_value_block(value_span.text(self.source)).then_some(value_span);
        self.value_scope.holds_comment = self.has_value_comments_in_decl(decl);
        self.print_css_declaration_in(decl);
        self.value_scope = was_scope;
    }

    fn print_css_declaration_in(&mut self, decl: &ast::CssDeclaration) {
        self.write_indent();

        // The block-child juncture's boundary run (`a {<NBSP>color: red }`,
        // `color: red;<NBSP>top: 0`), which the parser skipped and this rebuilt head would
        // otherwise drop — the declaration spelling of the claim a rule child gets from its
        // selector and an at-rule from its `@`. Flush against the property, past the indent
        // this printer regenerates; the backward scan settles on the first non-whitespace
        // byte, which is the `{` or the previous declaration's `;`.
        self.write_head_boundary_ws(decl.span.start);

        // Extract property name from source to preserve escape sequences, then
        // lowercase it (property names are ASCII case-insensitive; prettier
        // lowercases — custom properties and escaped/comment-bearing names are
        // preserved by `lowercase_property_name`).
        let decl_source = decl.span.text(self.source);
        let property_normalized = value_normalization::lowercase_property_name(
            value_normalization::extract_property_name(
                decl_source,
                decl.colon_pos(),
                decl.has_block_comment,
            ),
        );
        // The property→colon gap's own runs (`color<NBSP>: red`, `top <NBSP>: 0`,
        // `left<NBSP> /* c */ : 0`) ride inside that text: the gap is an `allow_whitespace()`
        // juncture (`read_declaration` ends the name at JS `\s`), and the head is rebuilt
        // from the trimmed name, so `extract_property_name` puts each run back where it
        // stood — see `boundary_run_spelling`.
        self.write(&property_normalized);

        // A property carrying a block comment (`color /* c */`) takes a space before
        // the colon in tsv's normalized form (`color /* c */ : value`; fixture
        // `css/tokens/comments/in_property_value_before_colon_prettier_divergence`).
        // Emit it here, once, so every value-kind dispatch path below agrees on the
        // separator. Deciding it per-path (only `print_decl_default` did) left the
        // comma/space-list/string/function/value-comment paths emitting `: ` while the
        // single-value path emitted ` : ` — a symmetric-position inconsistency that
        // became a non-idempotency when a leading-comma value (`,ed`) drops its comma
        // across passes and flips CommaSeparated→Identifier, oscillating the separator.
        // See `tests/css_property_comment_colon_idempotent.rs`.
        if self.property_colon_needs_leading_space(decl, &property_normalized) {
            self.write(" ");
        }

        // Dispatch to appropriate handler based on value type and formatting needs
        if let Some((run, content_start)) = self.progid_opaque_value(decl, decl_source) {
            self.print_decl_progid_opaque(decl, run, content_start);
        } else if let Some(plan) = self.grid_multirow_plan(decl) {
            self.print_decl_grid_multirow(decl, plan);
        } else if let Some(plan) = self.multiline_plan(decl) {
            self.print_decl_multiline(decl, plan);
        } else if matches!(
            &decl.value,
            CssValue::CommaSeparated { .. } | CssValue::List { .. }
        ) && !self.has_value_comments_in_decl(decl)
        {
            self.print_decl_value_list(decl);
        } else if let CssValue::Function {
            name_span,
            args,
            span,
        } = &decl.value
        {
            self.print_decl_function(
                decl,
                decl_source,
                *name_span,
                self.view.values(*args),
                *span,
            );
        } else if self.has_value_comments_in_decl(decl) {
            self.print_decl_with_comments(decl, decl_source);
        } else if matches!(&decl.value, CssValue::String { .. }) {
            self.print_decl_string(decl, decl_source);
        } else {
            self.print_decl_default(decl);
        }
    }

    /// Is this declaration's value the opaque `progid:` kind — the legacy IE filter syntax
    /// (`filter: progid:DXImageTransform.Microsoft.gradient(startColorstr='#FF0000', …)`),
    /// which no value grammar describes and which prettier freezes verbatim?
    ///
    /// Returns the leading comment run to keep on the colon's line, if any, and the
    /// absolute offset where the frozen content begins. The trigger is prettier's
    /// (`parser-postcss.js`: `value.startsWith("progid:")` on the value postcss hands it,
    /// which has already moved a leading comment run into `raws.between`), read here
    /// ASCII-case-insensitively: postcss's parser only recognizes the lowercase spelling
    /// ahead of a top-level `:` and throws "Missed semicolon" on any other, so prettier has
    /// no output for `PROGID:` at all, and tsv — whose parser accepts it — freezes it by the
    /// same reasoning rather than normalizing a value it does not understand
    /// (`css/values/progid_opaque_case_prettier_divergence`).
    ///
    /// The comment-free check is a byte compare on the value's first bytes; only a
    /// declaration that both carries a block comment (`has_block_comment`, O(1)) and opens
    /// its value with one pays the run lex.
    fn progid_opaque_value(
        &self,
        decl: &ast::CssDeclaration,
        decl_source: &str,
    ) -> Option<(Option<Span>, u32)> {
        fn starts_with_progid(text: &str) -> bool {
            matches!(text.as_bytes().first(), Some(b'p' | b'P'))
                && text
                    .as_bytes()
                    .get(..7)
                    .is_some_and(|head| head.eq_ignore_ascii_case(b"progid:"))
        }
        let value = &decl_source[decl.colon_pos() + 1..];
        let trimmed = crate::escapes::trim_start_css(value);
        let value_start = decl.colon_offset + 1 + (value.len() - trimmed.len()) as u32;
        if starts_with_progid(trimmed) {
            return Some((None, value_start));
        }
        if !decl.has_block_comment || !trimmed.starts_with("/*") {
            return None;
        }
        let (run, content_start) =
            self.leading_value_comment_run(Span::new(value_start, decl.span.end))?;
        starts_with_progid(&self.source[content_start as usize..])
            .then_some((Some(run), content_start))
    }

    /// Print the opaque `progid:` value (`progid_opaque_value`): `: `, the leading comment
    /// run whitespace-normalized on the colon's line (`raws.between` material, as on every
    /// other value path), then the content **verbatim** from source — numbers, quotes, hex,
    /// unit case, interior whitespace and newlines all as written, never wrapped — and the
    /// `!important` tail through `write_declaration_end` as usual. Prettier's shape, with
    /// one deliberate difference: a comment inside the value is content here and stays,
    /// where prettier prints postcss's comment-stripped `value` string and drops it
    /// (`css/values/progid_opaque_prettier_divergence`). The trailing whitespace before
    /// the `;` is the one thing trimmed, as postcss's `raw()` trims it too.
    fn print_decl_progid_opaque(
        &mut self,
        decl: &ast::CssDeclaration,
        run: Option<Span>,
        content_start: u32,
    ) {
        self.write(": ");
        if let Some(run) = run {
            self.write_hoisted_run(run);
            self.write(" ");
        }
        let content = &self.source[content_start as usize..decl.span.end_usize()];
        let content = crate::escapes::trim_end_preserving_escape(content);
        self.write_verbatim_span(Span::new(
            content_start,
            content_start + content.len() as u32,
        ));
        self.write_declaration_end(decl);
    }

    /// The head of a declaration whose value breaks beneath its colon: the `:`, the hoisted
    /// leading comment run if any, and the newline — `prop:⏎` or `prop: /* c */⏎`.
    ///
    /// Shared by the broken comma list (`print_decl_multiline`) and the grid multirow
    /// (`print_decl_grid_multirow`), so the two spell the hoist one way. The run is
    /// `raws.between` material: it stays on the colon's line and the value breaks beneath
    /// it. Whitespace normalization only, so a run of comments is joined single-spaced —
    /// deliberately NOT the value seam (`normalize_value_with_comments`) the comment-bearing
    /// paths take, because the run is between-material rather than value content and holds
    /// nothing but comments and the gaps between them. The value's own members print from
    /// the AST beneath, where every value-level rule already runs.
    fn write_broken_value_head(&mut self, hoisted: Option<Span>) {
        self.write(":");
        if let Some(run) = hoisted {
            self.write(" ");
            self.write_hoisted_run(run);
        }
        self.write("\n");
    }

    /// Write a value's leading comment run onto the colon's line — postcss `raws.between`
    /// material, whitespace-normalized so a run of comments is joined single-spaced.
    /// One spelling for the span-based emitters (`write_broken_value_head`,
    /// `print_decl_progid_opaque`); the text-path twins join their already-split words.
    fn write_hoisted_run(&mut self, run: Span) {
        let text = value_normalization::normalize_css_whitespace(run.text(self.source));
        self.write(&text);
    }

    /// Print declaration with multiline formatting, per the layout `multiline_plan`
    /// already decided.
    fn print_decl_multiline<'v>(&mut self, decl: &'v ast::CssDeclaration, plan: MultilinePlan<'v>) {
        self.write_broken_value_head(plan.hoisted);
        self.indent_level += 1;
        let ctx = self.value_ctx();
        let tail = self.declaration_tail_line(decl);
        self.print_css_value_multiline(&decl.value, plan.first_members, ctx, &tail);
        self.indent_level -= 1;
        self.write_declaration_end(decl);
    }

    /// Print declaration with function value.
    ///
    /// A comment-free value renders through the shared `build_value_function_doc`
    /// group: the renderer's own fit check — with the trailing `;` behind it, via
    /// `write_arena_doc_before` — decides flat-vs-wrapped, so the wrap decision
    /// and the emission are a single doc and cannot drift. A value with comments
    /// stays on the imperative source-extraction path, since CSS value comments
    /// aren't stored in the AST and so can't be expressed as a doc — but it takes the
    /// same value-level rules there (`normalize_value_with_comments`), so a number, a
    /// hex color, a unit's case and a quote answer the same with a comment as without.
    fn print_decl_function(
        &mut self,
        decl: &ast::CssDeclaration,
        decl_source: &str,
        name_span: Span,
        args: &[CssValue],
        span: Span,
    ) {
        if self.has_value_comments_in_decl(decl) {
            self.print_decl_function_with_comments(decl, decl_source, name_span, args, span);
        } else {
            self.write(": ");
            let doc = self.build_value_function_doc(name_span, args, span, self.value_ctx());
            // The declaration's tail counts against the OUTERMOST function group's fit (the
            // property + `: ` + value + tail boundary), so an `!important` function wraps when
            // the keyword would push it past the print width, matching prettier.
            self.write_arena_doc_before(doc, &self.declaration_tail_line(decl));
        }
        self.write_declaration_end(decl);
    }

    /// Print a function-valued declaration whose value contains comments.
    ///
    /// CSS value comments aren't stored in the AST, so the value is reconstructed
    /// from source text: a wrapped function splits its args from source (preserving
    /// the comments in place), an inline one re-emits the whole value. Both go through
    /// `normalize_value_with_comments`, so "reconstructed from source" means the source's
    /// comments in the source's positions — never its number, hex, unit or quote spellings.
    fn print_decl_function_with_comments(
        &mut self,
        decl: &ast::CssDeclaration,
        decl_source: &str,
        name_span: Span,
        args: &[CssValue],
        span: Span,
    ) {
        // Width check uses the source the emit will produce, comments included, since the
        // comments aren't in the doc and the value must round-trip verbatim. It is the
        // NORMALIZED text and not the author's, because normalizing shortens
        // (`1.50px` → `1.5px`): measuring the raw form wraps a value that fits, which is
        // what prettier's own group does not do — it measures the doc it printed.
        let func_source = span.text(self.source);
        // Named for its slice: this is the FUNCTION's own text, while the inline arm below
        // emits the whole post-colon value. The two coincide here — `extract_function_parts`
        // accepts a value as a function only when the matching `)` is its last byte, so a
        // `CssValue::Function` value has no tail — but they are different slices of different
        // strings, so they keep different names rather than shadowing.
        let func_normalized = value_normalization::normalize_value_with_comments(func_source);
        // Visual width (not byte length) of `property: value !important;`. The multibyte
        // comment's byte inflation is excluded by `visual_width`; the declaration's tail is
        // what the emit puts behind the value on its line, so an important value wraps rather
        // than overrunning the print width. `: ` is 2 cols.
        let inline_len = visual_width(decl.property_text(self.view, self.source), TAB_WIDTH)
            + 2
            + visual_width(&func_normalized, TAB_WIDTH)
            + visual_width(&self.declaration_tail_line(decl), TAB_WIDTH);
        // An unquoted url is one token, whose text has no arguments to break over lines.
        let open = name_span.end_usize();
        let is_url =
            self.source.as_bytes().get(open) == Some(&b'(') && opens_url(self.source, open);
        let needs_wrap = !is_url && self.indent_width() + inline_len > PRINT_WIDTH;

        self.write(": ");
        if needs_wrap {
            // Wrapped: func(\n\targ1,\n\targ2\n)
            self.write(name_span.text(self.source));
            self.write("(\n");
            self.indent_level += 1;
            self.print_function_args_from_source(span, args);
            self.indent_level -= 1;
            self.write("\n");
            self.write_indent();
            self.write(")");
        } else {
            let value_normalized =
                value_normalization::extract_value_with_comments(decl_source, decl.colon_pos());
            self.write(&value_normalized);
        }
    }

    /// Print a non-function declaration value that holds comments.
    ///
    /// CSS value comments aren't in the AST as comments, so the value is re-emitted from its
    /// normalized source text (`extract_value_with_comments`) — all but a grid property's that
    /// wraps, whose lines are rows (`build_grid_wrap_doc`) — and as a **fill over its
    /// space-separated parts**, not one write, so it wraps at the print width the way its
    /// comment-free twin does (`build_space_value_decl_doc`: `: ` + `indent(fill)`, the tail in
    /// its last item).
    /// Every part is a fill item, a comment included: a trailing comment wraps onto the
    /// continuation by itself, and a **leading** run (`prop: /* c */ word`) parts from the
    /// first word when the head does not fit — where prettier, which holds that run in postcss
    /// `raws.between` glued to the word, overruns
    /// (`space_separated_leading_comment_long_prettier_divergence`). Rendering the doc from the
    /// real current column is what makes a long property move the boundary with it; a width test
    /// measured from the indent alone would not.
    ///
    /// A **comma** list that reaches here (one `multiline_plan` declined to break: a leading
    /// run before single-node elements, a comment inside a function element, a custom
    /// property's list) takes the comma twin's shape instead — `build_comma_fill_parts`'s
    /// break-after-the-colon group over a greedy element fill — via
    /// `build_comma_fill_doc_from_text`. The two are told apart by the AST's value kind, not
    /// the text: a comma inside a function's parens is not a list.
    fn print_decl_with_comments(&mut self, decl: &ast::CssDeclaration, decl_source: &str) {
        let normalized =
            value_normalization::extract_value_with_comments(decl_source, decl.colon_pos());
        let is_comma_list = matches!(
            &decl.value,
            CssValue::CommaSeparated { values, .. } if self.view.values(*values).len() > 1
        );
        let tail = self.declaration_tail_line(decl);
        let doc = if is_comma_list {
            self.build_comma_fill_doc_from_text(&normalized, &tail)
        } else {
            let parts = value_normalization::split_by_space_preserving_parens(&normalized);
            match &decl.value {
                CssValue::List { values, .. }
                    if Self::is_grid_row_property(decl.property_text(self.view, self.source)) =>
                {
                    let flat = self.build_fill_doc_from_strings(&parts, None, MemberList::Plain);
                    if self.try_write_value_list_flat(flat, &tail) {
                        self.write_declaration_end(decl);
                        return;
                    }
                    self.build_grid_wrap_doc(decl, self.view.values(*values), &tail)
                }
                _ => {
                    let tail_doc = self.d().text_pooled(&tail);
                    self.build_space_value_decl_doc(self.build_fill_doc_from_strings(
                        &parts,
                        Some(tail_doc),
                        MemberList::Plain,
                    ))
                }
            }
        };
        self.write_arena_doc_holding(doc, &tail);
        self.write_declaration_end(decl);
    }

    /// The doc of a grid property's space-separated value that holds a comment and does not fit
    /// on one line.
    ///
    /// Built from the value's members and not from its text: each line it wraps onto is a row
    /// to the next pass, which `print_decl_grid_multirow` prints from the members, so a member
    /// the two spell apart (an operator the text keeps glued) would take a second pass to
    /// settle. The leading comment run is the colon's, as on the comma shape, and an
    /// all-comment value keeps its comments as rows (`hoistable_leading_run_of`).
    fn build_grid_wrap_doc(
        &self,
        decl: &ast::CssDeclaration,
        members: &[CssValue],
        tail: &str,
    ) -> DocId {
        let hoist = self.hoistable_leading_run_of(decl, members);
        let ctx = ValueCtx {
            members: MemberList::GridRows,
            ..self.value_ctx()
        };
        let mut parts = self.build_space_fill_parts(hoist.map_or(members, |(_, rest)| rest), ctx);
        self.append_to_last_item(&mut parts, self.d().text_pooled(tail));
        let run = hoist
            .map(|(run, _)| value_normalization::normalize_css_whitespace(run.text(self.source)));
        let run: Vec<&str> = run.iter().map(AsRef::as_ref).collect();
        self.build_broken_head_value_decl_doc(self.d().fill(&parts), &run)
    }

    /// The comment-bearing comma list's doc — `build_comma_fill_parts`'s shape built from the
    /// normalized value TEXT, since the comments live in the text and not in the AST.
    ///
    /// Returns the whole `: value` doc, the colon included, because a **leading comment run**
    /// belongs to the colon's line and not to the list: it is postcss `raws.between` material
    /// (the same reading `print_decl_multiline` hoists by), so it prints as `: /* c */` ahead
    /// of the group whose `line` breaks the elements beneath it — `font-family: /* c */⏎\tf0,
    /// f1;`, the comment-free twin's `font-family:⏎\tf0, f1;` with the run in the gap. A
    /// comment-only element 0 (`/* c */, b`) is not peeled: hoisting it would strand a bare
    /// `,` on the continuation, the same decline `hoistable_leading_run` makes.
    ///
    /// Each element splits at its top-level spaces into its own `group(indent(fill))`, the
    /// per-element continuation the comment-free twin gives a space-separated item, its
    /// comma rides the element's content with a bare `line` after it, and the closing comma
    /// is spelled back onto the last element (`has_closing_comma`), the declaration's `tail`
    /// behind it — the same reasons as there.
    fn build_comma_fill_doc_from_text(&self, value: &str, tail: &str) -> DocId {
        let d = self.d();
        let content = crate::escapes::trim_end_preserving_escape(value);
        let elements = value_normalization::split_args_by_comma(content);
        let closing_comma = value_normalization::has_closing_comma(content, &elements);

        let mut leading_run: Vec<&str> = Vec::new();
        let mut parts = DocBuf::with_capacity(elements.len() * 2);
        for (i, element) in elements.iter().enumerate() {
            let element =
                crate::escapes::trim_start_css(crate::escapes::trim_end_preserving_escape(element));
            let mut words = value_normalization::split_by_space_preserving_parens(element);
            if i == 0 {
                leading_run = peel_leading_comment_run(&mut words);
            }
            let is_last = i == elements.len() - 1;
            let end = if is_last {
                d.text_pooled(&last_item_end(closing_comma, tail))
            } else {
                d.text(",")
            };
            parts.push(match words.as_slice() {
                [] => end,
                [word] => d.concat(&[self.build_word_doc(word), end]),
                words => self.build_item_doc_from_strings(words, Some(end)),
            });
            if !is_last {
                parts.push(d.line());
            }
        }

        self.build_broken_head_value_decl_doc(d.fill(&parts), &leading_run)
    }

    /// Print declaration with string value
    fn print_decl_string(&mut self, decl: &ast::CssDeclaration, decl_source: &str) {
        // The original quote is the first byte of the string value's span (recovered
        // from source, not stored).
        let quote = self.source.as_bytes()[decl.value.span().start_usize()] as char;
        self.write(": ");
        // Re-quote the source's raw interior, so escapes stay verbatim, written straight
        // into the output buffer (no `String` per declaration). A value too short to hold
        // its two quotes prints the empty literal `''`.
        let value_part = decl_source[decl.colon_pos() + 1..].trim();
        let raw_content = if value_part.len() >= 2 {
            &value_part[1..value_part.len() - 1]
        } else {
            ""
        };
        format_string_literal_into(raw_content, quote, self.buffer.as_append_target());
        self.write_declaration_end(decl);
    }

    /// Whether the property→colon gap takes a space before the colon.
    ///
    /// tsv's normalized form puts one after a property that carries a block comment
    /// (`color /* c */ : value`) — the parser-recorded `has_block_comment` is false
    /// iff the declaration holds no `/* … */` anywhere, so a false value proves the
    /// property text has none and the substring scan is skipped. Consulted once in
    /// `print_css_declaration`, before the value-kind dispatch, so every path agrees;
    /// it is the single predicate that keeps the separator from oscillating across a
    /// value-kind flip (see `tests/css_property_comment_colon_idempotent.rs`).
    fn property_colon_needs_leading_space(
        &self,
        decl: &ast::CssDeclaration,
        property: &str,
    ) -> bool {
        decl.has_block_comment && property.contains("/*")
    }

    /// Print declaration with default formatting
    fn print_decl_default(&mut self, decl: &ast::CssDeclaration) {
        // The property→colon separator's leading space (for a comment-bearing property)
        // is emitted once in `print_css_declaration`; every path writes the bare `: `.
        self.write(": ");
        // Empty custom-property value carrying !important (`--a: !important;`): the `: `
        // separator already supplies the single space, so emit `!important` without the
        // extra leading space `write_declaration_end` adds — avoids `--a:  !important;`.
        // "Empty" is a CSS-whitespace question (CSS Syntax 3 §4.2): a value that is one
        // non-ASCII space (`--a: <NBSP>!important;`) is content, printed like any other.
        // The rest of the tail is the shared walk's, so a comment around the bang
        // (`--a: !important /* c */;`) prints where the author wrote it.
        if decl.is_important()
            && matches!(&decl.value, CssValue::Identifier { span } if crate::escapes::trim_start_css(span.text(self.source)).is_empty())
        {
            self.write_important_tail_after_separator(decl);
            self.write(";\n");
            return;
        }
        self.print_css_value(&decl.value);
        self.write_declaration_end(decl);
    }

    /// This declaration's one-row-per-line grid layout, or `None` when the value prints
    /// inline like any other.
    ///
    /// Prettier's source-position-dependent grid formatting
    /// (`comma-separated-value-group.js` §"Formatting `grid` property"): on `grid` and
    /// `grid-template*`, two consecutive value nodes whose source **start lines** differ are
    /// separated by a hardline, otherwise by a space — the one place CSS formatting reads
    /// the author's line breaks. A comment is a node there, so it takes part in the
    /// decision like a row string and rides the row its line puts it on; the run that
    /// *opens* the value is `raws.between` material instead, hoisted to the colon's line
    /// and outside the decision (`grid-template-areas: /* c */⏎'a' 'b'` stays inline).
    ///
    /// tsv takes the rule for every space-separated value of those properties — the row
    /// strings of `grid-template-areas`, and the track lists of `grid-template-columns` /
    /// `-rows` (line names, sizes, `repeat()` / `minmax()` / `fit-content()`, `subgrid`),
    /// and the `grid` / `grid-template` shorthands' mix of both with `/`. A member's kind
    /// plays no part beyond a string's interior not counting; which line a member starts
    /// on is the question, read against the value rule's glue (`grid_row_opens_at`).
    ///
    /// The comment members come from the value parser: the whitespace split makes a
    /// top-level comment run its own `Identifier` member (`split_top_level`'s
    /// `comment_is_element`), so the rows are readable from the AST plus source
    /// positions, and the emitter prints them through the same leaf printers the
    /// comment-free value uses — no text path, and nothing to keep in step with one.
    fn grid_multirow_plan<'v>(&self, decl: &'v ast::CssDeclaration) -> Option<GridMultirowPlan<'v>>
    where
        'a: 'v,
    {
        if !Self::is_grid_row_property(decl.property_text(self.view, self.source)) {
            return None;
        }
        let CssValue::List { values, .. } = &decl.value else {
            return None;
        };
        // An all-comment value has no content to hoist away from and declines the hoist
        // (`leading_value_comment_run`), so its comments stay members.
        let all = self.view.values(*values);
        let hoist = self.hoistable_leading_run_of(decl, all);
        let members = hoist.map_or(all, |(_, members)| members);
        if members.len() < 2 {
            return None;
        }
        // A value of nothing but comments qualifies too: postcss leaves the run in the
        // value when no word follows it (it is `raws.between` only ahead of one), so
        // prettier's grid rule reads those comments as nodes and breaks them one per line
        // like rows.
        let ctx = self.value_ctx();
        (1..members.len())
            .any(|i| self.grid_row_opens_at(members, i, ctx))
            .then_some(GridMultirowPlan {
                hoisted: hoist.map(|(run, _)| run),
                members,
            })
    }

    /// Does `next` open a new grid row — do the two members' source lines differ?
    ///
    /// Prettier compares the nodes' `source.start.line`, and the line its value tokenizer
    /// assigns is what decides: the count advances through a **comment**'s interior and a
    /// **function**'s (`repeat(2,⏎1fr) auto` breaks before `auto`; a comment after the
    /// `)` opens a row of its own and the word after the comment stays beside it), but not
    /// through a **string**'s (an escaped-newline continuation, `'a\⏎b'`), so the question
    /// is whether a newline sits anywhere from `prev`'s start to `next`'s — or from
    /// `prev`'s end when `prev` is a string — `'a' /* c⏎d */ 'b'` breaks before `'b'`,
    /// `'a\⏎b' 'c'` stays inline.
    ///
    /// A string nested inside a function member is the one shape this reading misreads: its
    /// escaped newline does not advance prettier's count either, but the scan here does not
    /// step over it. That cell is already a different divergence — tsv expands a function
    /// holding such a string on every property — so the row read is not what decides it.
    fn grid_row_breaks_before(&self, prev: &CssValue, next: &CssValue) -> bool {
        let from = if matches!(prev, CssValue::String { .. }) {
            prev.span().end_usize()
        } else {
            prev.span().start_usize()
        };
        let to = next.span().start_usize();
        from <= to && self.source.as_bytes()[from..to].contains(&b'\n')
    }

    /// Does member `i` open a grid row?
    ///
    /// `grid_row_breaks_before` is the line read; the value rule's glue is what it is read
    /// against, since prettier's grid arm sits behind every operator arm. A newline the
    /// author wrote IN the gap is a row break whatever the rule would glue there (a head
    /// `/`, an operator ahead of its group) — authored glue never spans a newline, so only
    /// glue the rule would introduce is declined. A line difference that comes from the
    /// previous member's own interior (a function broken across lines) opens no row at a
    /// glued gap: `fn(⏎…⏎)-a` is one run. A comment member is the exception, and tsv's
    /// own: its interior newline ends the row whatever is glued behind it, where
    /// prettier's operator arm keeps the run on the comment's last line
    /// (`/* c⏎d */-[y]`).
    fn grid_row_opens_at(&self, members: &[CssValue], i: usize, ctx: ValueCtx) -> bool {
        let (prev, next) = (&members[i - 1], &members[i]);
        if !self.grid_row_breaks_before(prev, next) {
            return false;
        }
        let (from, to) = (prev.span().end_usize(), next.span().start_usize());
        // A comment run is an `Identifier` member, so its text is the one thing that
        // tells it from a word.
        (from <= to && self.source.as_bytes()[from..to].contains(&b'\n'))
            || prev.span().text(self.source).starts_with("/*")
            || !self.value_gap_is_glued(members, i - 1, ctx)
    }

    /// Print a grid property's value one row per line, per the layout `grid_multirow_plan`
    /// already decided.
    ///
    /// Format: `property:⏎\trow1⏎\trow2;` — a hoisted comment run stays on the colon's line
    /// (`property: /* c */⏎\trow1…`, the shape `print_decl_multiline` gives a comma list). A
    /// row is a line, not a fill: its members are joined by plain spaces and never wrap,
    /// whatever its width — prettier's rows do not either. A gap the value rule glues
    /// (`Printer::value_gap_is_glued` — `1fr/auto`, a sign on its group) takes no space
    /// here either, and the run it joins is written as the one doc the fill makes of it
    /// (`Printer::glued_run_doc`), so a row the one-line fill produced reads back as the
    /// members it was built from and lays out the same. Which member opens a row is
    /// `grid_row_opens_at`'s, the question the plan asked.
    fn print_decl_grid_multirow<'v>(
        &mut self,
        decl: &'v ast::CssDeclaration,
        plan: GridMultirowPlan<'v>,
    ) {
        self.write_broken_value_head(plan.hoisted);
        self.indent_level += 1;
        let ctx = self.value_ctx();
        let tail = self.declaration_tail_line(decl);
        let members = plan.members;
        let mut i = 0;
        // Whether member `i` opens a row, answered where the run before it ended.
        let mut opens_row = false;
        while i < members.len() {
            if i == 0 {
                self.write_indent();
            } else if opens_row {
                self.write("\n");
                self.write_indent();
            } else {
                if self.value_gap_holds_hex_terminator(&members[i - 1], &members[i], ctx) {
                    self.write(" ");
                }
                self.write(" ");
            }
            // The glued run opening at `i`: one doc, as it is one fill item.
            let mut end = i + 1;
            while end < members.len() {
                opens_row = self.grid_row_opens_at(members, end, ctx);
                if opens_row || !self.value_gap_is_glued(members, end - 1, ctx) {
                    break;
                }
                end += 1;
            }
            if end - i == 1 && end < members.len() {
                self.print_css_value(&members[i]);
            } else {
                let mut docs = DocBuf::with_capacity(end - i);
                for member in &members[i..end] {
                    docs.push(self.build_css_value_doc_in(member, ctx));
                }
                let run = match docs.as_slice() {
                    [member] => *member,
                    docs => self.glued_run_doc(docs),
                };
                // The value's last run shares its line with the declaration's tail.
                if end == members.len() {
                    self.write_arena_doc_before(run, &tail);
                } else {
                    self.write_arena_doc(run);
                }
            }
            i = end;
        }
        self.indent_level -= 1;
        self.write_declaration_end(decl);
    }

    /// Emit a broken comma list, one element per line.
    ///
    /// Reached only through `multiline_plan`, which returns `Some` exactly when
    /// `comma_list_should_break` does — so there is one arm, not a choice between
    /// one-per-line and greedy packing. A list that does *not* break is not routed here at
    /// all: it takes `print_decl_value_list`'s self-deciding doc (or, with comments,
    /// `print_decl_with_comments`), which does its own width-based wrapping.
    ///
    /// `tail` is what the caller writes behind the list, on the last element's line.
    fn print_css_value_multiline<'v>(
        &mut self,
        value: &'v CssValue,
        first_members: Option<&'v [CssValue]>,
        ctx: ValueCtx,
        tail: &str,
    ) {
        debug_assert!(
            matches!(value, CssValue::CommaSeparated { .. }),
            "`multiline_plan` routes only a comma list here"
        );
        let CssValue::CommaSeparated { values, span } = value else {
            // Unreachable via `multiline_plan` (which matches on `CommaSeparated`; asserted
            // above); a release build falls back rather than panicking, like the crate's
            // other defensive value guards.
            self.print_nested_value(value);
            return;
        };

        let values = self.view.values(*values);
        let closing_comma = list_has_closing_comma(self.source, values, span.end_usize());
        for (i, val) in values.iter().enumerate() {
            self.write_indent();
            // Every item is measured with what its own line ends with, so a wrappable item
            // breaks that many columns early rather than letting the terminator push the line
            // to 101: the `,` a non-final item takes, or the declaration's tail for the final
            // one, a closing comma ahead of it. A space-separated List value self-wraps via
            // `space_fill_value_doc`'s `group(indent(fill))`; a non-List value (e.g. a
            // gradient function) wraps via its own value group.
            let is_last = i == values.len() - 1;
            let end = if is_last {
                last_item_end(closing_comma, tail)
            } else {
                Cow::Borrowed(",")
            };
            if let CssValue::List {
                values: list_values,
                ..
            } = val
            {
                // Element 0 prints only its own content: the leading comment run
                // `print_decl_multiline` hoisted onto the colon's line is already
                // gone from `first_members`, so the run prints exactly once.
                let members = match first_members {
                    Some(members) if i == 0 => members,
                    _ => self.view.values(*list_values),
                };
                let item = ValueCtx {
                    members: MemberList::CommaItem,
                    ..ctx
                };
                let mut parts = self.build_space_fill_parts(members, item);
                let flat = self.space_fill_value_doc(&parts);
                if !self.try_write_arena_doc_flat(flat, visual_width(&end, TAB_WIDTH)) {
                    self.append_to_last_item(&mut parts, self.d().text_pooled(&end));
                    let doc = self.space_fill_value_doc(&parts);
                    self.render_arena_doc(doc, &end);
                }
            } else {
                let doc = self.build_css_value_doc(val);
                self.write_arena_doc_before(doc, &end);
            }
            if !is_last {
                self.write(",\n");
            }
        }
        if closing_comma {
            self.write(",");
        }
    }

    /// Build the fill parts for comma-separated values
    ///
    /// The fill packs values greedily:
    /// - In flat mode: `item1, item2, item3`
    /// - When broken: `item1, item2,\n  item3, item4,\n  item5`
    ///
    /// For space-separated items (CssValue::List), each item is wrapped as
    /// `group(indent(fill([sub1, line, sub2, ...])))` so fill can break within
    /// items with continuation indent. This matches prettier's
    /// `printCommaSeparatedValueGroup` which returns `group(indent(fill(parts)))`.
    ///
    /// Each element's `,` is part of the element's CONTENT, and the separator is a bare
    /// `line` — prettier's `chunk(join(",", groups), 2)` in `printParenthesizedValueGroup`.
    /// The fill measures a content by itself and a separator by the content after it, so
    /// the comma has to ride the content for either measurement to see it: an element that
    /// fits only without its comma breaks (a function opens its parens), and a word whose
    /// comma would reach column 101 wraps (`comma_item_comma_long`). Carried by the
    /// separator instead, the comma is charged to neither, and both land it at 101.
    ///
    /// An authored **closing** comma (`list_has_closing_comma`) rides the last element the
    /// same way. The declaration's tail joins it there once the list is known to break: the
    /// caller adds it, and wraps the fill in the break-after-the-colon group
    /// (`build_broken_head_value_decl_doc`).
    ///
    /// A space-separated element is a fill of its own, and what follows it goes into THAT
    /// fill's last item (`append_to_last_item`). So the second half of the answer is the last
    /// element's own parts, for the caller to add the tail to; empty when that element is not
    /// a list.
    fn build_comma_fill_parts(
        &self,
        values: &[CssValue],
        closing_comma: bool,
        ctx: ValueCtx,
    ) -> (DocBuf, DocBuf) {
        let d = self.d();
        let mut parts = DocBuf::new();
        let mut last_words = DocBuf::new();
        for (i, val) in values.iter().enumerate() {
            let is_last = i == values.len() - 1;
            let has_comma = !is_last || closing_comma;
            parts.push(if let CssValue::List { values, .. } = val {
                let mut words = self.build_space_fill_parts(self.view.values(*values), ctx);
                if has_comma {
                    self.append_to_last_item(&mut words, d.text(","));
                }
                let doc = self.space_fill_value_doc(&words);
                if is_last {
                    last_words = words;
                }
                doc
            } else {
                let doc = self.build_css_value_doc_in(val, ctx);
                if has_comma {
                    d.concat(&[doc, d.text(",")])
                } else {
                    doc
                }
            });
            if !is_last {
                parts.push(d.line());
            }
        }
        (parts, last_words)
    }

    /// The declaration doc of a space-separated value given its fill: `: ` + `indent(fill)`.
    ///
    /// One shape for the AST fill (`print_decl_value_list`) and the text fill the
    /// comment-bearing value takes (`print_decl_with_comments`), so the two cannot drift;
    /// a grid property's value takes `build_broken_head_value_decl_doc` from both instead.
    /// The fill packs greedily — flat `item1 item2 item3`, broken `item1 item2⏎\titem3` —
    /// and its last item holds the declaration's tail (`append_to_last_item`). The `: `
    /// is **inside** the doc: when the fill drops an over-wide first item to a fresh line
    /// (`prop:⏎\titem`) the renderer trims it there, where a `: ` written ahead of the doc
    /// survived as a trailing space.
    fn build_space_value_decl_doc(&self, fill: DocId) -> DocId {
        let d = self.d();
        d.concat(&[d.text(": "), d.indent(fill)])
    }

    /// Is this the `grid` shorthand or a `grid-template*` property — the properties whose
    /// value prettier lays out by the author's source lines (`grid_multirow_plan`)? A
    /// property's name is ASCII case-insensitive, so any casing is that property. So is an
    /// escape-spelled one (`\67 rid-template-areas`): the caller hands the decoded name, and
    /// an escape spells the same identifier (css-syntax-3 §4.3.7).
    fn is_grid_row_property(property: &str) -> bool {
        let name = property.as_bytes();
        matches!(name.first(), Some(b'g' | b'G'))
            && (name.eq_ignore_ascii_case(b"grid")
                || name
                    .get(.."grid-template".len())
                    .is_some_and(|head| head.eq_ignore_ascii_case(b"grid-template")))
    }

    /// The declaration doc of a value that breaks **after the colon** given its fill: `:` +
    /// `group(indent([line, fill]))`, the declaration's tail in the fill's last item, a leading
    /// comment run kept on the colon's line ahead of the group (`: /* c */`).
    ///
    /// One shape for three values: the comma list (`build_comma_fill_parts`, and its text twin
    /// `build_comma_fill_doc_from_text` for the comment-bearing list), and a **grid**
    /// property's space-separated value, with a comment (`build_grid_wrap_doc`) or without — the
    /// row-shaped twin of `build_space_value_decl_doc`. The group breaks exactly when the fill would,
    /// and then the fill packs greedily beneath the colon.
    ///
    /// A grid value takes it because prettier's grid rule reads the OUTPUT's line breaks as
    /// rows on the next pass (`grid_multirow_plan` takes the same rule): each wrapped line
    /// is a row, and a first row left on the colon's line is re-rowed beneath it — by
    /// prettier and by tsv alike. So the plain fill shape (`prop: item1 item2⏎\titem3`) was
    /// never a fixed point for a grid property; it converged only on the second pass.
    /// Breaking the head with the value puts the wrap straight onto the row layout that pass
    /// would produce, the leading run staying where the row read leaves it (postcss
    /// `raws.between`, outside the row decision). Prettier itself never wraps a grid value —
    /// it overruns — so the shape is tsv's print-width stance applied to prettier's own row
    /// rule (`grid_template_wrap_long_prettier_divergence`).
    fn build_broken_head_value_decl_doc(&self, fill: DocId, leading_run: &[&str]) -> DocId {
        let d = self.d();
        let body = d.group(d.indent(d.concat(&[d.line(), fill])));
        if leading_run.is_empty() {
            d.concat(&[d.text(":"), body])
        } else {
            let run = leading_run.join(" ");
            d.concat(&[d.text(": "), d.text_pooled(&run), body])
        }
    }

    /// Print function arguments from source, preserving comments
    ///
    /// Used when a function has comments in its arguments and needs wrapping.
    /// Extracts each argument from the source string to preserve comments.
    fn print_function_args_from_source(&mut self, span: Span, args: &[CssValue]) {
        // Extract function args content from the function's OWN span, or fall back to
        // semantic printing — lossy, so asserted unreachable: a parsed function's span is in
        // bounds and holds its `(`, and neither the fixtures, the injection audits nor the
        // corpus has ever reached the fallback.
        let args_content = self.function_args_source(span);
        debug_assert!(
            args_content.is_some(),
            "a parsed function's span holds its `(`"
        );
        let Some(args_content) = args_content else {
            self.print_function_args_semantic(args);
            return;
        };

        // Split by top-level commas and print each normalized arg. The trailing trim is
        // what lets `has_closing_comma` see a closing comma the author padded (`…, )`) —
        // untrimmed, that space becomes a whitespace-only final part, which both hides the
        // comma and prints as a blank argument line. It is the escape-aware trim, so an
        // argument legitimately ending in an escaped space (`calc(1px\ )`) keeps it.
        let args_content = crate::escapes::trim_end_preserving_escape(args_content);
        let arg_strs = value_normalization::split_args_by_comma(args_content);
        // A comma in final position produced no part: it ends the last argument's line.
        let closing_comma = value_normalization::has_closing_comma(args_content, &arg_strs);
        for (i, arg_str) in arg_strs.iter().enumerate() {
            self.write_indent();
            let normalized = value_normalization::normalize_value_with_comments(arg_str);

            // An argument too wide for its line, its comma counted, wraps between its words, and a
            // function in it opens its own parens.
            let is_last = i == arg_strs.len() - 1;
            let end = if is_last && !closing_comma { "" } else { "," };
            if self.arg_string_exceeds_width(&normalized, end) {
                let d = self.d();
                let doc = d.concat(&[self.build_argument_doc(&normalized), d.text(end)]);
                self.write_arena_doc(doc);
            } else {
                self.write(&normalized);
                self.write(end);
            }
            if !is_last {
                self.write("\n");
            }
        }
    }

    /// The text between a function value's parentheses, sliced from the function's own
    /// span.
    ///
    /// The span is the exact bound: `extract_function_parts` accepts a value as a function
    /// only when the matching close paren is its **last byte**, and a function name cannot
    /// contain a `(`, so the first one in the span opens the arguments. Locating the
    /// function by *name* instead — searching the whole declaration text for `name(` — is
    /// what this replaces: the name is routinely also part of the property
    /// (`--linear-gradient: linear-gradient(…)`), and the search then measures from the
    /// wrong occurrence, which lands on the right paren only because nothing between them
    /// can be a `(` — until a comment in the property→colon gap is (`--linear-gradient
    /// /* ( */: linear-gradient(…)`), and the whole extraction fails to the semantic
    /// fallback, dropping every argument comment and the closing comma.
    ///
    /// `None` only if the span is out of bounds or holds no `(` — neither reachable for a
    /// parsed function, so the caller's fallback is defensive, like the crate's other
    /// value guards.
    fn function_args_source(&self, span: Span) -> Option<&'a str> {
        if span.end_usize() > self.source.len() {
            return None;
        }
        let raw = span.text(self.source);
        let open = raw.as_bytes().iter().position(|&b| b == b'(')?;
        raw.get(open + 1..raw.len().checked_sub(1)?)
    }

    /// Does an argument written at the current position, `end` behind it, exceed the print width?
    ///
    /// Width is the arg's **visual** width (`visual_width`), not its byte length —
    /// a multibyte arg (e.g. an accented comment) is narrower than `str::len()`
    /// reports, and byte math would wrongly route it to the wrapping path.
    fn arg_string_exceeds_width(&self, arg: &str, end: &str) -> bool {
        self.indent_width() + visual_width(arg, TAB_WIDTH) + end.len() > PRINT_WIDTH
    }

    /// A fill over string parts — `[part1, line, part2, …]` — the text-path twin of
    /// `build_space_fill_parts`, for the comment-bearing values whose parts are slices of the
    /// normalized source rather than AST nodes. The last item holds `end`, what follows the
    /// fill on its last line (`append_to_last_item`).
    ///
    /// `members` says whose parts they are. One item's (`build_item_doc_from_strings`) line up
    /// what follows its leading comments with them (`behind_leading_comment`), and lay out one
    /// value there as they do without them (`lone_value_behind_leading_comment`). An operator
    /// behind a function or a group stays on its `)` (`value_gap_joins_operator`); a grid
    /// property's rows, where it doesn't, are never built here (`build_grid_wrap_doc`).
    fn build_fill_doc_from_strings(
        &self,
        parts: &[&str],
        end: Option<DocId>,
        members: MemberList,
    ) -> DocId {
        let d = self.d();
        let mut doc_parts = DocBuf::with_capacity(parts.len() * 2);
        let mut in_leading_run = members == MemberList::CommaItem;
        let mut i = 0;
        while let Some(part) = parts.get(i) {
            let run_open = in_leading_run;
            in_leading_run = run_open && part.starts_with("/*");
            // A part keeps the terminator a separator follows (`split_by_space_preserving_parens`);
            // it belongs to the separator, which trims it where it breaks.
            let body = crate::escapes::strip_hex_terminator(part);
            let mut item = self.build_word_doc(body.unwrap_or(part));
            i += 1;
            if run_open && !in_leading_run && i == parts.len() && is_one_value(part) {
                item = self.lone_value_behind_leading_comment(item);
            }
            if let Some(operator @ &("*" | "/" | "+" | "-")) = parts.get(i)
                && ends_in_group(part)
            {
                item = d.concat(&[item, d.text(" "), d.text_pooled(operator)]);
                i += 1;
            }
            doc_parts.push(item);
            if i < parts.len() {
                let line = d.line();
                doc_parts.push(match body {
                    Some(_) => self.behind_hex_terminator(line),
                    None if in_leading_run => self.behind_leading_comment(line),
                    None => line,
                });
            }
        }
        if let Some(end) = end {
            self.append_to_last_item(&mut doc_parts, end);
        }
        d.fill(&doc_parts)
    }

    /// One item of a comma list, or one argument of a function, over its string parts — the
    /// text-path twin of `build_space_fill_value_doc`: a fill whose wrapped lines stand one
    /// level in.
    fn build_item_doc_from_strings(&self, parts: &[&str], end: Option<DocId>) -> DocId {
        let d = self.d();
        d.group(d.indent(self.build_fill_doc_from_strings(parts, end, MemberList::CommaItem)))
    }

    /// One word of a value read from its text: the text-path twin of `build_value_function_doc`,
    /// and of `glued_run_doc`, which a word holding text beside its group takes (`-fn(a)`,
    /// `fn(a)*2`, `fn(a)-fn(b)`).
    ///
    /// Its flat form is the word itself. A comment that spans lines keeps the whole word as
    /// written: a newline in a group would open it however little it holds.
    fn build_word_doc(&self, word: &str) -> DocId {
        let d = self.d();
        if word.contains('\n') {
            return d.text_pooled(word);
        }
        let mut pieces = DocBuf::new();
        let mut from = 0;
        let groups = value_normalization::paren_groups(word);
        for group in groups.iter().filter(|group| !group.url) {
            let interior = &word[group.open + 1..group.end - 1];
            pieces.push(self.build_group_doc(&word[from..group.open], interior));
            from = group.end;
        }
        if pieces.is_empty() {
            return d.text_pooled(word);
        }
        if from < word.len() {
            pieces.push(d.text_pooled(&word[from..]));
        }
        match pieces.as_slice() {
            [group] => *group,
            pieces => self.glued_run_doc(pieces),
        }
    }

    /// `name(interior)`, one argument per line once it opens. `name` is empty for a bare group.
    fn build_group_doc(&self, name: &str, interior: &str) -> DocId {
        let d = self.d();
        let args = value_normalization::split_args_by_comma(interior);
        let closing_comma = value_normalization::has_closing_comma(interior, &args);
        let head = d.concat(&[d.text_pooled(name), d.text("(")]);
        if interior.is_empty() || function_stays_flat(name, closing_comma) {
            return d.concat(&[head, d.text_pooled(interior), d.text(")")]);
        }
        let mut parts = DocBuf::with_capacity(args.len() * 3);
        parts.push(d.softline());
        for (i, arg) in args.iter().enumerate() {
            // A comma's own space is the break behind it.
            let arg = if i == 0 {
                arg
            } else if let Some(spaced) = arg.strip_prefix(' ') {
                parts.push(d.line());
                spaced
            } else {
                parts.push(d.softline());
                arg
            };
            parts.push(self.build_argument_doc(arg));
            if closing_comma || i + 1 < args.len() {
                parts.push(d.text(","));
            }
        }
        d.group(d.concat(&[head, d.indent(d.concat(&parts)), d.softline(), d.text(")")]))
    }

    /// One argument of a function read from its text.
    fn build_argument_doc(&self, arg: &str) -> DocId {
        match value_normalization::split_by_space_preserving_parens(arg).as_slice() {
            words @ [_, _, ..] => self.build_item_doc_from_strings(words, None),
            _ => self.build_word_doc(arg),
        }
    }

    /// Print function arguments semantically — the defensive arm for when
    /// `function_args_source` can't slice the arguments out of the function's span.
    ///
    /// ⚠️ Lossy by construction, unlike the crate's other defensive guards: it prints from
    /// the AST, which holds neither the closing comma nor any argument comment that isn't
    /// glued into an argument's own span. That is tolerable only because it is
    /// **unreachable** for a parsed function — the span is in bounds and a function value
    /// always holds its `(`. It exists so an impossible state degrades instead of
    /// panicking; if a shape ever *does* reach it, the fix is to make the slice total, not
    /// to improve this.
    fn print_function_args_semantic(&mut self, args: &[CssValue]) {
        for (i, arg) in args.iter().enumerate() {
            self.write_indent();
            self.print_nested_value(arg);
            if i < args.len() - 1 {
                self.write(",\n");
            }
        }
    }
}
