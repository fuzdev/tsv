// Delimiter and keyword scans, and verbatim-source and identifier-name docs.

use super::Printer;
use crate::ast;
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;
use tsv_lang::printing;
use tsv_lang::source_scan::{
    OperandAnchor, PAREN_HOP_NEEDLES, TriviaProfile, is_hop_needle, skip_regex_literal, skip_trivia,
};

impl<'a> Printer<'a> {
    /// Find the closing `)` between a start position and end boundary.
    ///
    /// Scans the source to find the `)` that closes the params. Returns
    /// the position AFTER the `)` for use as a boundary.
    pub(crate) fn find_closing_paren(&self, start: u32, end: u32) -> Option<u32> {
        let source = self.source.as_bytes();
        let end = (end as usize).min(source.len());
        let mut depth = 0;
        let mut i = start as usize;
        // The regex-vs-division anchor, rebuilt where a `/` asks for it rather than
        // maintained per byte; `OperandAnchor` owns the rule, including which kinds
        // of skipped trivia end an operand.
        let mut anchor = OperandAnchor::new(start as usize);
        // The grammar's walk of this range, advanced by each ask.
        let mut walk = tsv_lang::source_scan::ScanWalk::default();

        while i < end {
            // Only `PAREN_HOP_NEEDLES` can move this scan; every other byte
            // reaches the `_ => {}` arm below and was stepped over one at a time,
            // so the walk hops between them a word at a time
            // (`swar::next_byte_of`). Sound past `anchor` for the reason
            // `source_scan::scan_to_matching_brace` states: `OperandAnchor`
            // resolves lazily and backwards from the `/` that asks.
            //
            // Per pass over 1,666 TypeScript files this crosses 458,874 inert
            // bytes — the largest inert mass in the family — 94% of them in runs
            // of eight or more. ⚠️ Its run distribution is two modes: 80% of the
            // hops are adjacent (a `()`/`))` pair) and the rest average 18.7. The
            // `is_hop_needle` pre-test in front is what makes the first mode
            // free; see the note on `matching_paren_close`, which measures the
            // pair with and without it.
            if !is_hop_needle(source[i], PAREN_HOP_NEEDLES) {
                i = tsv_lang::swar::next_byte_of(&source[..end], i, PAREN_HOP_NEEDLES);
                if i >= end {
                    break;
                }
            }
            if let Some(past) = crate::parser::skip_trivia_in_grammar(source, i, end) {
                if source[i] == b'`' && past < end {
                    walk.skipped_template(i, past);
                }
                anchor.skipped_trivia(
                    source,
                    i,
                    past,
                    start as usize,
                    crate::__private::OPERAND_GRAMMAR,
                    &mut walk,
                );
                i = past;
                continue;
            }
            match source[i] {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((i + 1) as u32);
                    }
                }
                // Regex literals are the one trivia kind the shared cursor leaves
                // significant (it needs previous-token context), so they are
                // skipped here. A regex whose body holds comment bytes — `/\//`,
                // `/[//]/`, `/\/*/` — would otherwise read as a comment from the
                // inside and swallow the rest of the line, losing the `)` this
                // scan is looking for and running its range on to some unrelated
                // paren. The scan reaches the literal's OPENING `/` first, whose
                // next byte is never `/` or `*`, so `skip_trivia` can't claim it.
                // A `/` the grammar cannot read ends the scan, as the end of its range does.
                b'/' => {
                    if anchor.starts_regex(
                        source,
                        i,
                        start as usize,
                        crate::__private::OPERAND_GRAMMAR,
                        &mut walk,
                    )? && let Some(past) = skip_regex_literal(source, i, end)
                    {
                        i = past;
                        anchor.skipped_operand(i);
                        continue;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    }

    /// Position of the `)` that closes the `(` at `open` — the index OF the `)`,
    /// located with the depth-tracked, comment-aware scan over the rest of the
    /// source. Use when only the open-paren position is known and the close lies
    /// somewhere ahead; call `find_closing_paren` directly when a tighter search
    /// bound is available. Returns `None` if no matching `)` is found.
    pub(crate) fn matching_close_paren(&self, open: u32) -> Option<u32> {
        self.find_closing_paren(open, self.source.len() as u32)
            .map(|after| after - 1)
    }

    /// Just past the `)` closing a parenthesized list or operand, read FORWARD from
    /// `from`, the end of the last item the parens hold — the `)`
    /// [`Self::find_closing_paren`] looks for from the `(`, read short. Between `from` and
    /// that `)` only trivia (a space, tab, `\n` or `\r`, and comments) may sit, plus one `,` when
    /// `trailing_comma` (a list's trailing comma) and the `extra` redundant `)` that close
    /// the pairs wrapping the item. Any other byte, or reaching `end`, answers `None`, and
    /// the caller runs the full scan.
    ///
    /// Sound because an item's span covers the item whole — a parameter's runs through
    /// its annotation, `?`, default and rest, and an expression's through every operand
    /// and argument list it holds, a parenthesized one included — while a redundant pair
    /// around an item opens before its span and closes after it. So every pair the full
    /// scan meets before `from` is balanced by `from`, and past it the `extra + 1`-th
    /// `)` is the list's own. A span that ended early could only turn this into `None`
    /// (the bytes it left out are not trivia), never into another `)`, unless the bytes it
    /// left out were themselves only `)` the item owns — the case the span rule excludes.
    fn close_paren_after_last(
        &self,
        from: u32,
        end: u32,
        extra: u32,
        trailing_comma: bool,
    ) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let end = (end as usize).min(bytes.len());
        let mut i = from as usize;
        let mut need = extra + 1;
        let mut comma = trailing_comma;
        while i < end {
            match bytes[i] {
                b' ' | b'\t' | b'\n' | b'\r' => i += 1,
                // A `/` that opens no comment is not trivia here: a regex or a
                // division would be part of an item, so the short reading declines.
                b'/' => i = skip_trivia(bytes, i, end, TriviaProfile::COMMENTS)?,
                b',' if comma && need == 1 => {
                    comma = false;
                    i += 1;
                }
                b')' => {
                    i += 1;
                    need -= 1;
                    if need == 0 {
                        return Some(i as u32);
                    }
                }
                _ => return None,
            }
        }
        None
    }

    /// How many redundant `(` open in `[from, to)`, the run between a list's `(` (or an
    /// operand's keyword) and the first byte of the one item it holds — `None` when
    /// anything but those and trivia sits there. The left half of
    /// [`Self::close_paren_around`], which needs the count to know how many `)` to pass.
    fn redundant_open_parens(&self, from: u32, to: u32) -> Option<u32> {
        let bytes = self.source.as_bytes();
        let to = (to as usize).min(bytes.len());
        let mut i = from as usize;
        let mut extra = 0;
        while i < to {
            match bytes[i] {
                b' ' | b'\t' | b'\n' | b'\r' => i += 1,
                b'/' => i = skip_trivia(bytes, i, to, TriviaProfile::COMMENTS)?,
                b'(' => {
                    extra += 1;
                    i += 1;
                }
                _ => return None,
            }
        }
        (i == to).then_some(extra)
    }

    /// The index OF the `)` closing the `(` at `open` whose last item is the operand
    /// spanning `operand` — the `)` [`Self::matching_close_paren`] looks for, read short
    /// where it can be: when only trivia and redundant `(` lie between `lead` and the
    /// operand, the close is the `)` [`Self::close_paren_after_last`] finds past those
    /// pairs' own. `lead` is where that run starts: just past the `(` for an `if` /
    /// `while` condition, just past the keyword for a for-in / for-of right side (the
    /// bytes before it — the `(`, the binding, the keyword — are balanced on their own).
    pub(in crate::printer) fn close_paren_around(
        &self,
        open: u32,
        lead: u32,
        operand: Span,
    ) -> Option<u32> {
        self.redundant_open_parens(lead, operand.start)
            .and_then(|extra| {
                self.close_paren_after_last(operand.end, self.source.len() as u32, extra, false)
            })
            .map(|after| after - 1)
            .or_else(|| self.matching_close_paren(open))
    }

    /// Just past the `)` closing the parameter list whose `(` is at `open`, bounded by
    /// `end` — [`Self::find_closing_paren`]'s answer, read short from the last
    /// parameter's end when there is one, else from just past the `(`
    /// ([`Self::close_paren_after_last`]). The full scan answers whatever that cannot,
    /// and every position where `open` is not a `(`.
    pub(in crate::printer) fn close_paren_after_params(
        &self,
        open: u32,
        last_param_end: Option<u32>,
        end: u32,
    ) -> Option<u32> {
        if self.source.as_bytes().get(open as usize) == Some(&b'(') {
            let (from, trailing_comma) = last_param_end.map_or((open + 1, false), |e| (e, true));
            if let Some(after) = self.close_paren_after_last(from, end, 0, trailing_comma) {
                return Some(after);
            }
        }
        self.find_closing_paren(open, end)
    }

    /// The index OF the `)` closing the non-empty parameter list `params` whose `(` is at
    /// `open` — [`Self::matching_close_paren`]'s answer, through
    /// [`Self::close_paren_after_params`]'s short reading.
    pub(in crate::printer) fn matching_close_paren_of_params(
        &self,
        open: u32,
        params: &[ast::Expression],
    ) -> Option<u32> {
        self.close_paren_after_params(
            open,
            params.last().map(|p| p.span().end),
            self.source.len() as u32,
        )
        .map(|after| after - 1)
    }

    /// Find the end position of a keyword in source text.
    ///
    /// Searches backward from `end` for `keyword` as a whole word (not part of
    /// an identifier). Returns the byte position after the last character of the keyword,
    /// or `None` if not found.
    pub(crate) fn find_keyword_end(&self, keyword: &str, start: u32, end: u32) -> Option<u32> {
        // The LAST whole-word occurrence that is not inside a comment — so a
        // keyword buried in a comment (`from /* from */ 'x'`) isn't mistaken for
        // the real one (which dropped/relocated the comment), while a later real
        // keyword still wins over an earlier identifier containing it.
        tsv_lang::source_scan::rfind_keyword(
            self.source.as_bytes(),
            start as usize,
            end as usize,
            keyword.as_bytes(),
            TriviaProfile::JS,
        )
        .map(|i| (i + keyword.len()) as u32)
    }

    /// Find a keyword between a start position and end boundary.
    ///
    /// Returns the position of the first character of the keyword if found.
    /// Skips over comments and strings. Checks for word boundaries (keyword
    /// must not be part of a larger identifier).
    pub(crate) fn find_keyword_in_range(&self, start: u32, end: u32, keyword: &str) -> Option<u32> {
        let source = self.source.as_bytes();
        let end = (end as usize).min(source.len());
        tsv_lang::source_scan::find_keyword(
            source,
            start as usize,
            end,
            keyword.as_bytes(),
            TriviaProfile::JS,
        )
        .map(|i| i as u32)
    }

    /// Find the position of the first non-whitespace, non-comment token after `start`.
    ///
    /// Skips spaces, tabs, newlines, line comments (`//`), and block comments (`/* */`).
    /// Used to find where the first modifier keyword or identifier begins after decorators.
    pub(crate) fn find_first_token_after(&self, start: u32) -> u32 {
        let bytes = self.source.as_bytes();
        let mut pos = start as usize;
        while pos < bytes.len() {
            match bytes[pos] {
                b' ' | b'\t' | b'\n' | b'\r' => pos += 1,
                b'/' if bytes.get(pos + 1) == Some(&b'/') => {
                    // Skip line comment
                    pos += 2;
                    while pos < bytes.len() && bytes[pos] != b'\n' {
                        pos += 1;
                    }
                }
                b'/' if bytes.get(pos + 1) == Some(&b'*') => {
                    // Skip block comment
                    pos += 2;
                    while pos + 1 < bytes.len() {
                        if bytes[pos] == b'*' && bytes[pos + 1] == b'/' {
                            pos += 2;
                            break;
                        }
                        pos += 1;
                    }
                }
                _ => return pos as u32,
            }
        }
        pos as u32
    }

    /// Find the source position of a keyword that follows decorators.
    ///
    /// Searches for `keyword` in the source text after the last decorator's end.
    /// Returns `fallback` if there are no decorators or the keyword isn't found.
    pub(crate) fn find_keyword_after_decorators(
        &self,
        decorators: Option<&[ast::Decorator]>,
        keyword: &str,
        fallback: u32,
    ) -> u32 {
        decorators
            .and_then(|decs| decs.last())
            .and_then(|last| {
                // Comment-aware + word-boundaried, so a keyword inside a comment
                // between the decorator and the declaration (`@dec /* class */
                // class C {}`) isn't matched (which would drop the comment).
                self.find_keyword_in_range(last.span.end, self.source.len() as u32, keyword)
            })
            .unwrap_or(fallback)
    }

    /// Emit a node's source span verbatim. Used to round-trip the source of a
    /// format-ignored node (statement, block statement, object/pattern
    /// property, class/enum/interface/type-literal member) instead of
    /// reformatting it.
    /// Trailing whitespace is trimmed: a node's significant tokens never end in
    /// whitespace, and prettier never preserves it — some spans (e.g. a
    /// `TSConstructSignatureDeclaration`'s) over-extend to the next line's start.
    pub(super) fn raw_source_doc(&self, span: Span) -> DocId {
        self.raw_source_range(span.start, span.end)
    }

    /// Emit `[start, end)` of the source verbatim. Like `raw_source_doc` but for a
    /// format-ignored member whose verbatim slice must exclude a separator
    /// the surrounding loop emits itself (e.g. a type-literal member's `;`), so
    /// the terminator isn't duplicated.
    ///
    /// Emitted as a `verbatim_source_span` over the whitespace-trimmed sub-span —
    /// an ignored region can be large, and the verbatim slice needs no pool copy;
    /// the variant keeps the frozen slice's embedded newlines opaque to
    /// `will_break` (source layout, not a break the enclosing group must honor).
    pub(super) fn raw_source_range(&self, start: u32, end: u32) -> DocId {
        let trimmed = self.source[start as usize..end as usize].trim_end();
        let span = Span {
            start,
            end: start + trimmed.len() as u32,
        };
        // The comments inside a format-ignored node ride out in the raw slice, never
        // reaching `build_comment_doc` — tell the ledger so they don't read as dropped.
        #[cfg(feature = "_internal_comment_check")]
        tsv_lang::comment_ledger::record_verbatim_range(self.source, span.start, span.end);

        self.d().verbatim_source_span(span, self.source)
    }

    /// Emit an identifier-name doc node — the doc-side name-emission seam.
    /// Span-identity names render as verbatim source (`DocText::SourceSpan`, width
    /// resolved at build like every other doc text — the deferral names once had cost
    /// more than it saved, see `DocArena::source_span`); the rare escaped name copies
    /// its decoded `&str` into the doc text pool (`DocText::Pooled`).
    ///
    /// ⭐ **A plain-ASCII name is not measured at all.** Its width IS its byte length,
    /// which the lexer already established (`IdentName::plain_ascii`), so it goes to
    /// `DocArena::source_span_plain` — and that is the majority of every width call a
    /// format run makes, not a corner: 483,358 of 640,428 on a 1,666-file TypeScript
    /// corpus, three of which hold a non-ASCII byte.
    pub(in crate::printer) fn ident_name_doc(
        &self,
        name: ast::IdentName,
        name_start: u32,
    ) -> DocId {
        let d = self.d();
        match name.escaped {
            Some(id) => self.escaped_name_doc(id),
            None => {
                let span = Span::new(name_start, name_start + name.raw_len);
                // Graded BOTH ways on every name in every debug build, because both
                // directions are load-bearing and neither is visible in the output:
                // over-claiming is a silent width error, and under-claiming silently
                // retires the lever the flag exists for.
                debug_assert_eq!(
                    name.plain_ascii,
                    !span
                        .text(self.source)
                        .bytes()
                        .any(printing::is_width_relevant),
                    "`IdentName::plain_ascii` disagrees with the name's own bytes"
                );
                if name.plain_ascii {
                    d.source_span_plain(span)
                } else {
                    d.source_span(span, self.source)
                }
            }
        }
    }

    /// [`Self::ident_name_doc`]'s escaped arm: the name's decoded text as a pooled doc.
    ///
    /// Cold and out of line for the reason [`Self::with_escaped_name`] is: inline, its two
    /// reads (the row, then the text) grew [`Self::ident_name_doc`] past the inliner's
    /// budget, and every name doc paid a call for the rare escaped arm.
    #[cold]
    #[inline(never)]
    fn escaped_name_doc(&self, escaped: ast::EscapedNameId) -> DocId {
        self.d().text_pooled(self.view.escaped_text(escaped))
    }

    /// [`Self::ident_name_doc`] for an `Identifier` node (the name is the
    /// leading token of the node span).
    #[inline]
    pub(in crate::printer) fn identifier_name_doc(&self, id: &ast::Identifier) -> DocId {
        self.ident_name_doc(id.ident_name(), id.span.start)
    }

    /// Run `f` over a name channel resolved at `name_start` — the compare/width
    /// seam. Span-identity names borrow the source slice; an escaped name compares its
    /// pool text (so an escaped name still compares decoded).
    ///
    /// The escaped arm is handed whole to [`Self::with_escaped_name`]: a caller whose
    /// answer is `f`'s leaves by that call, so its span-identity path keeps nothing live
    /// across a call and saves no register for one.
    pub(in crate::printer) fn with_ident_name_at<R>(
        &self,
        name: ast::IdentName,
        name_start: u32,
        f: impl FnOnce(&str) -> R,
    ) -> R {
        match name.escaped {
            Some(escaped) => self.with_escaped_name(escaped, f),
            None => {
                f(&self.source[name_start as usize..name_start as usize + name.raw_len as usize])
            }
        }
    }

    /// [`Self::with_ident_name_at`]'s escaped arm: `f` over the name's decoded text.
    ///
    /// Cold and out of line, the text read and `f` together, so the read's call sits in
    /// no caller's body. Taken only for a name its span cannot spell: one written with a
    /// `\u` escape, one longer than an `Identifier`'s `u16` name length, or a synthesized one.
    #[cold]
    #[inline(never)]
    fn with_escaped_name<R>(&self, escaped: ast::EscapedNameId, f: impl FnOnce(&str) -> R) -> R {
        f(self.view.escaped_text(escaped))
    }

    /// [`Self::with_ident_name_at`] for an `Identifier` node.
    pub(in crate::printer) fn with_ident_name<R>(
        &self,
        id: &ast::Identifier,
        f: impl FnOnce(&str) -> R,
    ) -> R {
        self.with_ident_name_at(id.ident_name(), id.span.start, f)
    }

    /// Run `f` with [`Self::expr_stmt_paren_target`] set to `target`, restoring whatever
    /// was there before.
    ///
    /// Every write of the target goes through here. Restore, not clear: a statement-head
    /// position nests inside another one — a function, class or object the outer statement
    /// starts with holds statements of its own — and the outer node asks for its pair after
    /// they are built (`(function () { a; }).call(this);`), so clearing would strand it.
    /// Scoped rather than open-coded because a restore skipped by an early return leaks a
    /// paren onto the next sibling — a shape the fixtures don't reach.
    pub(crate) fn with_expr_stmt_paren_target<R>(
        &self,
        target: Option<Span>,
        f: impl FnOnce() -> R,
    ) -> R {
        let saved = self.expr_stmt_paren_target.replace(target);
        let result = f();
        self.expr_stmt_paren_target.set(saved);
        result
    }
}
