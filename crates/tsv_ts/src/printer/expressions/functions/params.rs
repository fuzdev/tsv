// Function parameter lists: the item docs, the comment-aware list builder and its gap readers

use crate::ast;
use crate::printer::LeadingGlue;
use crate::printer::{CommentVec, Printer, ShareTag};
use smallvec::smallvec;
use tsv_lang::PRINT_WIDTH;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// A non-last param's `[param_end, next_start)` gap, read once ([`Printer::param_comma_gap`])
/// for the two claims asked of each comment in it. The param's own emitters and
/// [`Printer::leading_param_comments`]'s exclusions both ask here, because the two must
/// PARTITION the gap: a spelling that drifts either drops a comment or prints it twice. The
/// facts are the gap's, not a comment's, so a long run costs one scan and not one per comment.
struct ParamCommaGap {
    /// Where the param's own line ends ([`Printer::gap_anchor_line_end`]).
    anchor_line_end: u32,
    /// The comma the printer **emits** behind the param. A last param emits none
    /// (`trailingComma: 'none'`) and has no such gap: its trailing region belongs to the
    /// shared last-item→closer walk ([`Printer::build_trailing_gap_comments`]).
    comma: u32,
    /// Whether a comment written **before** the comma leads the next param: one past the
    /// param's own line, ahead of the comma (`a⏎/* p */, b`). Everything behind it in the gap
    /// has to lead that param too, or the comments change places.
    next_run_opens_before_comma: bool,
    /// Where the gap's first `//` starts. It ends its output line, so nothing past it is
    /// claimed onto that line ([`Printer::gap_emitted_line_comment_before`], the type-side
    /// comma emitter's spelling of the same stop).
    first_line_comment: Option<u32>,
}

impl ParamCommaGap {
    /// Whether the gap has already emitted a `//` by the time it reaches `comment`.
    fn line_comment_before(&self, comment: &ast::Comment) -> bool {
        self.first_line_comment
            .is_some_and(|first| first < comment.span.start)
    }

    /// Whether a **line** comment trails the param — it sits on the param's line, or on the
    /// line of the comma that closes it.
    ///
    /// The param's line is `anchor_line_end`, not `is_same_line(param_end, …)`: it follows a
    /// multi-line block to its closing `*/` line, and a `//` written after that `*/`
    /// (`aaaa /* x⏎y */ /* c */ // d⏎,`) is on the param's rendered line even though it is two
    /// source lines below the param's end. Answering with the bare anchor left it claimed by
    /// NEITHER arm — the block arm skips it for its kind, the leading arm for its line —
    /// which is a DROP.
    ///
    /// The **comma** half is what an item-anchored reading cannot give. The comma is
    /// re-emitted structure — the printer pulls it back onto the param's line whatever the
    /// author did with it — so a `//` written after a comma the author pushed onto a line
    /// of its own (`a⏎, // c⏎ b`) belongs to that comma, and reading only the param's line
    /// hands it to the next param's leading run, re-binding it to a param it was never
    /// written against. It yields where that leading run already opened before the comma:
    /// `a⏎/* p */, // c⏎b` keeps the pair in source order below the comma, where a claim here
    /// would print `// c` first.
    ///
    /// ⚠️ **At most ONE can trail**, which is why the two anchors alone do not answer it: the
    /// claim ends at the first line comment in the gap, and the rest leads the next param on
    /// its own line, as it does in prettier.
    fn trails_line_comment(&self, printer: &Printer<'_>, comment: &ast::Comment) -> bool {
        if comment.is_block || self.line_comment_before(comment) {
            return false;
        }
        comment.span.start < self.anchor_line_end
            || (comment.span.start >= self.comma
                && !self.next_run_opens_before_comma
                && printer.comment_on_comma_line(self.comma, comment))
    }

    /// Whether the comma keeps this **block** comment on its line, ahead of the next param:
    /// it is stranded there ([`Printer::is_stranded_after_comma_block`]) and nothing earlier
    /// in the gap prints after it. Two things would: a comment that leads the next param from
    /// before the comma, and a `//` already trailing the param, which defers through
    /// `line_suffix` to the end of this same line. Behind either one the block leads the next
    /// param in source order, as at a call's arguments (`f(a // p⏎, /* t */⏎b)` →
    /// `a, // p⏎/* t */⏎b`).
    fn keeps_block(&self, printer: &Printer<'_>, comment: &ast::Comment, next_start: u32) -> bool {
        !self.next_run_opens_before_comma
            && !self.line_comment_before(comment)
            && printer.is_stranded_after_comma_block(comment, self.comma, next_start)
    }
}

/// A parameter whose source is shorter than this is far from the print width on a line of its
/// own, at any nesting a source file reaches.
pub(super) const SHORT_PARAM: usize = PRINT_WIDTH / 4;

impl<'a> Printer<'a> {
    /// A value-side parameter list item: the freeze-aware layer over
    /// `build_function_parameter_doc`. An alone-on-line format-ignore directive in
    /// parameter `i`'s leading gap freezes the parameter verbatim (Rule A); one written
    /// between its decorators and its binding freezes just the binding. The type-side
    /// twin is `build_function_type_param_item_doc`.
    ///
    /// `list_frozen` is the caller's already-resolved outer freeze
    /// ([`Printer::param_frozen_span`]) rather than a lookup of its own: the caller needs
    /// the same answer for the comment seam's claim anchor, and one lookup shared is what
    /// keeps the doc and the anchor from disagreeing about what was printed.
    fn build_function_parameter_item_doc(
        &self,
        list_frozen: Option<Span>,
        param: &ast::Expression,
    ) -> DocId {
        if let Some(frozen) = list_frozen {
            return self.build_frozen_span_doc(frozen);
        }
        // A parameter is a list element: a run its default deferred out of a stripped pair
        // flushes at its comma.
        self.build_list_element_doc(param.span().start, || {
            self.build_frozen_param_binding_doc(param)
                // FunctionParameter context for object patterns
                .unwrap_or_else(|| self.build_shared_parameter_doc(param))
        })
    }

    /// `build_function_parameter_doc`, built once for every layout a member chain prints a
    /// callback in and for the measurement of the parameter's own line
    /// ([`Self::param_line_doc`]). A chain in the parameter's default value does the same for
    /// its own callback, so unshared each level is rebuilt for every one above it.
    ///
    /// A short parameter is cheaper to build again than to look up.
    fn build_shared_parameter_doc(&self, param: &ast::Expression) -> DocId {
        let Span { start, end } = param.span();
        let key = if ((end - start) as usize) < SHORT_PARAM {
            None
        } else {
            self.chain_share_key(param, ShareTag::Parameter)
        };
        self.chain_shared_doc(key, || self.build_function_parameter_doc(param))
    }

    /// The line parameter `i` of a callback takes in its broken-out parameter list, for a
    /// state's gate to measure flat: the comments ahead of a first parameter, the parameter,
    /// and the comma another one puts behind it. Measured only, never rendered.
    ///
    /// `None` where another comment stands in or beside the parameter — its line is then the
    /// list's to place — or where the parameter breaks on its own. `open` is the list's `(`;
    /// `close` finds its `)`, asked only for a last parameter in a document with comments.
    ///
    /// The parameter's doc is the list's own ([`Self::build_shared_parameter_doc`]).
    pub(super) fn param_line_doc(
        &self,
        params: &[ast::Expression],
        i: usize,
        open: Option<u32>,
        close: impl FnOnce() -> Option<u32>,
    ) -> Option<DocId> {
        let d = self.d();
        let param = &params[i];
        let Span { start, end } = param.span();
        let mut line = DocBuf::new();
        if !self.comments.is_empty() {
            let gap_end = match params.get(i + 1) {
                Some(next) => next.span().start,
                None => close().unwrap_or(end),
            };
            if self.has_comments_on_page_between(start, gap_end) {
                return None;
            }
            if i == 0 {
                line.push(self.build_leading_param_comments(
                    open.unwrap_or(start),
                    start,
                    None,
                    None,
                ));
            } else if self.has_comments_on_page_between(params[i - 1].span().end, start) {
                return None;
            }
        }
        line.push(self.build_shared_parameter_doc(param));
        if i + 1 < params.len() {
            line.push(d.text(","));
        }
        let line = d.concat(&line);
        (!d.will_break(line)).then_some(line)
    }

    /// Shared implementation for building params doc with comment handling
    ///
    /// Used by arrow functions, function expressions, function declarations, and class methods.
    pub(crate) fn build_params_doc_with_comments(
        &self,
        params: &[ast::Expression],
        params_start: Option<u32>,
        trailing_comments_end: Option<u32>,
    ) -> DocId {
        let d = self.d();
        // A test call's callback keeps its parameter LIST flat at any width — prettier's
        // `isParametersInTestCall` (`print/function-parameters.js`), which returns
        // `["(", ...printed, ")"]`: `", "` separators, no indent, no softlines, and each
        // parameter's OWN doc left breakable. Consumed here, at the top and before any child
        // doc is built, so it reaches this list and nothing under it — a function nested in a
        // parameter default keeps ordinary width-driven params. See the field doc on
        // `Printer::test_call_flat_params`.
        let test_call_flat = self.test_call_flat_params.replace(false);
        if params.is_empty() {
            // Search to the end of source rather than `trailing_comments_end` — that
            // boundary is clamped to the `)` position for non-empty params, which is
            // too tight here (the depth-tracked search must reach the `)` itself).
            return self
                .build_empty_params_with_comments_doc(params_start, self.source.len() as u32);
        }

        // Zero-comment fast gate: one binary search over the whole params window.
        // Every comment sub-query below (the hug/force-break predicates and the
        // per-gap lookups in the build loop) is bounded within
        // [window_start, window_end] — so when no comment lies inside the window, every
        // sub-query is provably empty/false. Skip them all, including the per-gap
        // `find_comma_after` trivia scans, whose results feed only comment placement.
        //
        // **On page**, not to-emit: this gate guards layout decisions (the single-pattern
        // hug, the force-break legs, the blank-line scan's comment-aware bound), and an
        // owned comment still occupies the page for every one of them. An emit-keyed gate
        // here would make an owned comment vanish from a decision it is visibly part of
        // (`Printer::has_comments_on_page_between`). The sub-queries stay emit-keyed —
        // they answer "what must *this* caller print", which is the other question.
        let comments_present = {
            let window_start = params_start.unwrap_or_else(|| params[0].span().start);
            let last_end = params[params.len() - 1].span().end;
            let window_end = trailing_comments_end.map_or(last_end, |end| end.max(last_end));
            self.has_comments_on_page_between(window_start, window_end)
        };

        // Prettier's shouldHugFunctionParameters: single param that's an object/array pattern
        // gets hugged - no breaks added around it, the pattern handles its own expansion.
        // This keeps `({` and `}: Type)` together, letting the pattern's content break:
        //   function fn({
        //       a,
        //       b,
        //   }: Type): void {}
        // NOT:
        //   function fn(
        //       {a, b}: Type,
        //   ): void {}
        //
        // Also applies to parameters with TypeLiteral type annotations like `a?: { b: T }`:
        //   function fn(a?: {
        //       b: T;
        //   }): void {}
        // NOT:
        //   function fn(
        //       a?: { b: T },
        //   ): void {}
        let should_hug_single_pattern = self.hugs_sole_parameter(
            params,
            params_start,
            trailing_comments_end,
            comments_present,
        );

        if should_hug_single_pattern {
            // Hug mode: `(` + param + `)`. An object pattern or an object-literal
            // annotation takes the shared group-less arm
            // (`build_group_less_hugged_param_doc`) so the object breaks before a breakable
            // return type; every other shape hugs its ordinary doc.
            let param_doc = self
                .build_group_less_hugged_param_doc(&params[0], comments_present)
                .unwrap_or_else(|| self.build_function_parameter_doc(&params[0]));
            return d.parens(param_doc);
        }

        // A line comment trailing the opening `(` (`fn( // c`) is kept on the `(`
        // line, matching the function-type / call-signature `(` and the whole
        // open-delimiter family — via the same `delimiter_line_comment_prefix`
        // helper as `build_type_params_multiline_parts`. Prettier relocates it to
        // the first param's own line (function expression / arrow) or floats it
        // past the declaration (function declaration). The pull fires only for a
        // same-line comment forcing expansion, so it always forces the break path
        // below. See conformance_prettier_ts_comments.md §Comment relocation and
        // open_paren_line_comment_prettier_divergence.
        //
        // The gap ends where the first param's doc STARTS PRINTING
        // ([`Printer::param_start_with_decorators`]), not at its binding: a decorated
        // param prints its own decorator region, comments included
        // (`build_param_decorators_doc`), so a gap reaching past the `@` is claimed
        // twice — once here and once by that builder — and one authored comment is
        // printed twice (`docs/comments.md` §The element-comma seam). The leading run
        // this pull partitions against (`build_leading_param_comments`) already stops
        // at the same position, which is why `skip_delim` cannot see, let alone
        // suppress, a comment pulled from inside the decorators.
        let (paren_prefix, paren_pull_pos) = match params_start {
            Some(open) if comments_present => self
                .delimiter_line_comment_prefix(open, self.param_start_with_decorators(&params[0])),
            _ => (None, None),
        };

        // Check if any trailing line comments exist on params
        // If so, we must use hardlines to force the group to break
        let has_trailing_line_comment = comments_present
            && self.has_trailing_line_comment_in_params(params, trailing_comments_end);

        // Check if any leading line comments exist on their own line before params
        // Line comments on their own line also force break
        let has_leading_own_line_comment =
            comments_present && self.has_leading_own_line_comment_in_params(params, params_start);

        // Prettier rule: force break when 2+ params and at least one is TSParameterProperty
        // (has access modifiers like private/public/protected/readonly)
        let should_break_for_param_properties = params.len() > 1
            && params
                .iter()
                .any(|p| matches!(p.kind, ast::ExpressionKind::TSParameterProperty(_)));

        // A blank line the author left between two params forces the list to expand,
        // and the separator emission preserves it — matching prettier and tsv's own
        // object-literal behavior (a bare blank is authorial intent, like one around
        // a comment).
        let has_blank_line_between_params = self.has_blank_line_between_params(params);

        // Force multiline when comments, param-property modifiers, or an author blank
        // line require it.
        // A test call's flat separator outranks the blank-line arm, as it does in prettier
        // (`isParametersInTestCall` is checked BEFORE `isNextLineEmpty`), so an author blank
        // inside the callback's parameter list does not open the list. It does NOT outrank the
        // comment arms: a comment there breaks the list in both formatters.
        let force_break = has_trailing_line_comment
            || has_leading_own_line_comment
            || should_break_for_param_properties
            || (has_blank_line_between_params && !test_call_flat)
            || paren_pull_pos.is_some();
        let flat_list = test_call_flat && !force_break;

        let mut inner_parts = d.pooled_docbuf();
        // The comma closing the PREVIOUS param, carried across the iteration rather than
        // re-scanned: the gap `params[i-1].end → params[i].start` holds exactly one comma,
        // and iteration `i-1` already located it as its own `comma_pos`. Scanning it again
        // as this iteration's `prev_comma_pos` would ask the same source range twice.
        let mut prev_comma_pos: Option<u32> = None;
        // The previous param's claim anchor (`Printer::element_claim_anchor`), carried for
        // the same reason as `prev_comma_pos`: it is one answer about one gap, and the
        // trailing side has already computed it.
        let mut prev_param_end: Option<u32> = None;
        for (i, param) in params.iter().enumerate() {
            let param_start = param.span().start;
            let is_last = i == params.len() - 1;

            // Where this param's leading gap opens: the previous param's CLAIM anchor
            // ([`Printer::element_claim_anchor`]), which its span end overshoots by a
            // stripped-paren shell (`a = (1 /* c */)`) whose interior would then belong to
            // no emitter at all (`docs/comments.md` §The element-comma seam). Carried from
            // the previous iteration rather than recomputed, so the two sides of the gap
            // cannot disagree — in particular about the FREEZE arm, where the anchor stays
            // at the frozen slice's end and a printed-end reading here would re-emit a
            // comment that slice already printed.
            //
            // Every question in this iteration opens here, the blank-line one included: it
            // takes the DISTANCE anchor derived from this position (`element_shell_end`,
            // below), never the raw span end, so the shell is peeled with a comment inside
            // it left measurable.
            let gap_start = prev_param_end.unwrap_or_else(|| {
                // First param: from just after `(`.
                params_start.map_or(param_start, |pos| pos + 1)
            });

            // The three facts that decide which comments lead this param, derived ONCE and
            // shared by the separator and the leading-comment emitter below. They are the
            // whole input to that split, so two derivations of them are two answers — the
            // separator would measure its gap against a boundary the emitter never agrees to.
            // (`prev_comma_pos` is carried from the previous iteration; both consumers sit
            // under `comments_present`, so a comment-free list never locates a comma at all.)
            //
            // The first param excludes any comment already pulled onto the `(`
            // line by `delimiter_line_comment_prefix`, so it isn't emitted twice.
            let skip_delim = if i == 0 { paren_pull_pos } else { None };
            let param_render_start = self.param_start_with_decorators(param);

            // Add separator before non-first params
            if i > 0 {
                // Use hardline when forcing break (trailing line comments or param properties)
                if force_break {
                    // Preserve a blank line the author left before this param's printed
                    // content — prettier keeps one blank line in the expanded list.
                    //
                    // The DISTANCE anchor: the previous param's shell end
                    // (`Printer::element_shell_end`), the same peel every list that shares
                    // the item separator takes (`Printer::push_item_blank_separator`). With
                    // no comment in the shell it lands on the span end, which is where the
                    // break gate (`has_blank_line_between_params`) measures from, so the
                    // gate and this emitter still cannot disagree about a bare blank — and
                    // where they could, a comment in the shell, that comment has already
                    // forced the break on its own.
                    //
                    // The scan stops at this param's content start, and `is_next_line_empty`
                    // steps past the previous param's same-line trailing comment (`a, // x`)
                    // rather than treating it as the boundary, so a blank line *after* it
                    // still counts.
                    let blank_start = self.element_shell_end(gap_start, param_start);
                    let content_start = if comments_present {
                        self.param_content_start(
                            gap_start,
                            param_render_start,
                            prev_comma_pos,
                            skip_delim,
                            param,
                        )
                    } else {
                        param_start
                    };
                    self.push_next_line_empty_hardline(
                        &mut inner_parts,
                        blank_start,
                        content_start,
                    );
                } else if flat_list {
                    inner_parts.push(d.text(" "));
                } else {
                    inner_parts.push(d.line());
                }
            }

            // Add leading comments for this param
            // Use proper line breaks for line comments on their own line
            if comments_present {
                inner_parts.push(self.build_leading_param_comments(
                    gap_start,
                    param_render_start,
                    prev_comma_pos,
                    skip_delim,
                ));
            }

            // A parameter has TWO freeze positions and the item doc takes whichever fired
            // — the list gap first, then the decorators→binding gap. Resolved here rather
            // than inside that builder because the claim anchor below needs the same
            // answer, and the second position is the one an outer-only reading misses.
            let list_frozen = self.param_frozen_span(params_start, params, i);
            inner_parts.push(self.build_function_parameter_item_doc(list_frozen, param));

            // Where this param's doc STOPS PRINTING. Every comment question in this
            // iteration takes it, so the trailing arms and the next param's leading run
            // partition one gap from one anchor.
            let param_end = Self::element_claim_anchor(
                list_frozen.or_else(|| self.param_binding_frozen_span(param)),
                param.printed_end(self.view),
            );

            // Handle trailing same-line comments. One spelling for both arms
            // ([`Self::param_trailing_end`]) — the non-last bound is the next param's
            // printed start, which is also what the force-break gate reads, so the gate
            // and these emitters agree by construction rather than by coincidence.
            let search_end = self.param_trailing_end(params, i, trailing_comments_end);

            // Find this param's separator comma, bounded by `search_end` — the next param's
            // start, or (last param) the end of its trailing range. The bound is what makes
            // one arm serve both: a last param usually has NO comma, and an unbounded scan
            // would run to the next comma anywhere later in the file and read it as this
            // param's separator, relocating an after-comma block comment across it. Same
            // hazard the element-comma collector names (`collect_trailing_comments`).
            // Consumed only by comment placement, so the zero-comment gate skips the scan.
            let comma_pos = comments_present
                .then(|| self.find_comma_in_range(param_end, search_end))
                .flatten();

            if is_last {
                // The LAST param's whole trailing region — its printed end to the `)` — in
                // ONE ordered pass through the shared last-item→closer walk, since no comma
                // is emitted here to split it around. `true`: a `//` in the run defers
                // through `line_suffix` (zero width) and can only be the run's LAST member,
                // so nothing is emitted behind it on that line; the `)` this list is forced
                // open around ends it.
                //
                // The gate over this seam ([`Self::has_trailing_line_comment_in_params`])
                // reads the same source, and must: a gate that forces the break for a
                // comment this emitter trails inline opens the list around nothing.
                if comments_present {
                    inner_parts.extend(self.build_trailing_gap_comments(param_end, search_end));
                }
            } else {
                // The param's same-line **block** comments, split by side of the comma
                // below. Line comments are deliberately not in here: their claim asks the
                // comma as well as the param (`ParamCommaGap::trails_line_comment`), so a shared
                // "same-line run" would read as answering for them too while quietly using
                // the narrower anchor.
                //
                // "Same line" is the gap's anchor-line run ([`Printer::gap_anchor_line_end`]),
                // which FOLLOWS a multi-line block to its closing `*/` line — a bare
                // `is_same_line(param_end, …)` reads a comment glued past that `*/`
                // (`aaaa /* x⏎y */ /* c */,`) as own-line and hands it to the next param's
                // leading run. `leading_param_comments` reads the same split, so the two
                // still partition the gap.
                let anchor_line_end = if comments_present {
                    self.gap_anchor_line_end(param_end, search_end)
                } else {
                    param_end
                };
                let same_line_blocks: CommentVec<'_> = if comments_present {
                    self.comments_to_emit_between(param_end, search_end)
                        .filter(|c| c.is_block && c.span.start < anchor_line_end)
                        .collect()
                } else {
                    CommentVec::new()
                };
                let comma_gap = comma_pos.map(|comma| {
                    self.param_comma_gap(param_end, anchor_line_end, comma, search_end)
                });

                // Block comments BEFORE comma go before comma
                for comment in same_line_blocks
                    .iter()
                    .filter(|c| comma_pos.is_none_or(|pos| c.span.start < pos))
                {
                    inner_parts.push(d.text(" "));
                    inner_parts.push(self.build_comment_doc(comment));
                }

                // Add inter-param separator comma (only between params; the last param
                // gets no trailing comma — trailingComma: 'none').
                inner_parts.push(d.text(","));
                // A stranded after-comma block (on the comma's line, but a newline
                // before the next param) trails the comma — preserving the author's
                // placement, matching call args / declarators (prettier relocates it
                // before the comma). A block hugging the next param leads it instead
                // (as a leading comment), and so does one behind a comment that would come
                // out after it (`ParamCommaGap::keeps_block`). See
                // conformance_prettier_ts_comments.md §Comment relocation.
                if let Some(gap) = &comma_gap {
                    let next_start = self.param_start_with_decorators(&params[i + 1]);
                    for comment in self
                        .comments_to_emit_between(gap.comma, next_start)
                        .take_while(|c| gap.keeps_block(self, c, next_start))
                    {
                        inner_parts.push(d.text(" "));
                        inner_parts.push(self.build_comment_doc(comment));
                    }
                }

                // Line comments trailing this param go after the comma (excluded from
                // width). Block comments AFTER the comma are handled as leading for the
                // next param.
                //
                // Scanned rather than filtered out of `same_line_blocks`: the claim's
                // anchor is the COMMA as well as the param
                // (`ParamCommaGap::trails_line_comment`), and a comment on a comma the author
                // pushed onto its own line is not on the param's line at all.
                // `leading_param_comments` excludes exactly this set, so the two partition
                // the gap.
                if let Some(gap) = &comma_gap {
                    for comment in self
                        .comments_to_emit_between(param_end, search_end)
                        .filter(|c| gap.trails_line_comment(self, c))
                    {
                        inner_parts.push(self.build_trailing_line_comment_doc(comment));
                    }
                }
            }

            prev_comma_pos = comma_pos;
            prev_param_end = Some(param_end);
        }

        // No group - outer signature group controls breaking
        let mut result: DocBuf = smallvec![d.text("(")];
        // A pulled `( // c` comment renders on the `(` line before the break.
        if let Some(prefix) = paren_prefix {
            result.push(prefix);
        }

        if force_break {
            // When forcing break (trailing comments or param properties), use hardlines.
            result.push(d.indent_hardline(d.concat(&inner_parts)));
            result.push(d.hardline());
        } else if flat_list {
            // No indent and no softlines: the list itself offers no break point, exactly as
            // the single-pattern hug above already does. Each parameter's own doc is
            // untouched, so a destructured pattern still expands on its own.
            result.push(d.concat(&inner_parts));
        } else {
            // No trailing comma (trailingComma: 'none').
            result.push(d.indent_softline(d.concat(&inner_parts)));
            result.push(d.softline());
        }

        result.push(d.text(")"));

        d.concat(&result)
    }

    /// Whether any param is led by a comment on its own line — the single answer to "does a
    /// comment force this param list open?", shared by the value-level router
    /// (`build_function_params_doc`) and the type-level one (`function_types`), so the two
    /// cannot disagree about the same gap. See [`Self::has_own_line_comment_between`] for the
    /// per-gap rule.
    ///
    /// The gap opens at the previous param's PRINTED end, like every other gate over this
    /// seam (`docs/comments.md` §The element-comma seam): a comment inside a stripped paren
    /// shell (`a = (1⏎/* c */)`) sits before the span end, so a span-anchored gate calls the
    /// list comment-free while the leading-run emitter prints the comment anyway. The list
    /// then breaks on that comment's own hardline with `force_break` still false — and the
    /// separator, which is the only thing that preserves an author blank, never runs.
    pub(in crate::printer) fn has_leading_own_line_comment_in_params(
        &self,
        params: &[ast::Expression],
        params_start: Option<u32>,
    ) -> bool {
        for (i, param) in params.iter().enumerate() {
            let search_start = if i == 0 {
                params_start.map_or_else(|| param.span().start, |pos| pos + 1)
            } else {
                params[i - 1].printed_end(self.view)
            };

            // Check if there's a line comment on its own line before this param
            if self
                .has_own_line_comment_between(search_start, self.param_start_with_decorators(param))
            {
                return true;
            }
        }
        false
    }

    /// Whether a comment between two params forces the param list to expand.
    ///
    /// A **line** comment always forces it (it runs to end-of-line, so the following param
    /// can't share the line). A **block** comment forces it under the shared classification
    /// ([`Printer::block_comment_owns_its_line`], which carries the argument): either
    /// adjacency keeps it inline, matching prettier, which collapses `a,⏎/* c */ b` and
    /// `a /* c */,⏎b` both back to `a, /* c */ b`.
    ///
    /// A parameter list is the container `docs/conformance_prettier.md` §Comment Position
    /// Philosophy names outright — it flattens when it fits — so this gate exists for the
    /// comment the author gave a line of its own, and for nothing else.
    fn has_own_line_comment_between(&self, start: u32, end: u32) -> bool {
        self.comments_on_page_between(start, end).any(|c| {
            // `end` is the next param's start, so an item always follows; the trailing
            // position past the last param is `has_own_line_block_comment_before_closer`'s.
            !c.is_block || self.block_comment_owns_its_line(c, true)
        })
    }

    /// Whether the author left a blank line between any two consecutive params.
    /// A bare blank is authorial intent (like one around a comment), so it forces
    /// the param list to expand and the separator emission preserves it — matching
    /// prettier. Shared by regular function params and the type-level param lists
    /// (function/constructor types, method/call/construct signatures).
    ///
    /// This gate and the separator that *emits* the blank must answer **one** question:
    /// they both route through [`Printer::is_next_line_empty`]. They did not always — the
    /// gate measured the whole gap while the emitter measured only past the comma, so
    /// `f(a⏎⏎, b)` broke the list and then dropped the blank, and the second pass (no blank
    /// left to force the break) collapsed it again.
    pub(in crate::printer) fn has_blank_line_between_params(
        &self,
        params: &[ast::Expression],
    ) -> bool {
        params.windows(2).any(|pair| {
            // Measure to the next param's first decorator, not its binding — a
            // decorator written on its own line sits between the two bindings but
            // is not an author blank line.
            self.is_next_line_empty(
                pair[0].span().end,
                self.param_start_with_decorators(&pair[1]),
            )
        })
    }

    /// **to emit**: the comments this gap prints ahead of the param at `param_render_start` —
    /// the ones that lead it, as opposed to those trailing the *previous* param.
    ///
    /// The single definition of that split. Both the leading-comment emitter and the
    /// separator ([`Self::param_content_start`]) read it, so neither can drift from the
    /// other's idea of which comments belong to this param.
    fn leading_param_comments(
        &self,
        start: u32,
        param_render_start: u32,
        prev_comma_pos: Option<u32>,
        skip_delim: Option<u32>,
    ) -> CommentVec<'_> {
        // The previous param's anchor-line run, the same split its trailing arm claims
        // ([`Printer::gap_anchor_line_end`] — it follows a multi-line block to its closing
        // `*/` line, so a comment glued past that `*/` still trails the previous param).
        let anchor_line_end = self.gap_anchor_line_end(start, param_render_start);
        let comma_gap = prev_comma_pos
            .map(|comma| self.param_comma_gap(start, anchor_line_end, comma, param_render_start));
        self.comments_to_emit_between(start, param_render_start)
            .filter(|c| {
                // A comment already pulled onto the opening `(` line (first param)
                // must not be re-emitted as a leading comment here.
                if let Some(dpos) = skip_delim
                    && self.comment_on_delimiter_line(dpos, c)
                {
                    return false;
                }
                let Some(gap) = &comma_gap else {
                    return true; // First param - keep all comments
                };
                // A stranded after-comma block (on the comma's line, newline before
                // this param) trails the comma — emitted by the loop right behind the
                // comma it pushes, not led here.
                if c.span.start >= gap.comma && gap.keeps_block(self, c, param_render_start) {
                    return false;
                }
                // A line comment trailing the previous param — on its line, or on the
                // line of the comma that closes it — is emitted by the loop's
                // trailing-line arm, so it never leads this one. The comma reading is
                // what the item reading cannot give: an author who pushed the comma onto
                // its own line (`a⏎, // c⏎ b`) wrote the comment against the comma.
                if gap.trails_line_comment(self, c) {
                    return false;
                }
                // Past the prev param's anchor-line run - definitely a leading comment
                if c.span.start >= anchor_line_end {
                    return true;
                }
                // On the prev param's line: only keep block comments after the comma
                // (block comments before the comma are trailing)
                c.is_block && c.span.start >= gap.comma
            })
            .collect()
    }

    /// Read a non-last param's `[param_end, next_start)` gap once, for the claims
    /// [`ParamCommaGap`] answers about each of its comments. `anchor_line_end` is where the
    /// param's own line ends ([`Printer::gap_anchor_line_end`]).
    fn param_comma_gap(
        &self,
        param_end: u32,
        anchor_line_end: u32,
        comma: u32,
        next_start: u32,
    ) -> ParamCommaGap {
        ParamCommaGap {
            anchor_line_end,
            comma,
            next_run_opens_before_comma: self
                .comments_to_emit_between(anchor_line_end.max(param_end), comma)
                .next()
                .is_some(),
            first_line_comment: self
                .comments_to_emit_between(param_end, next_start)
                .find(|c| !c.is_block)
                .map(|c| c.span.start),
        }
    }

    /// **on page**: where the param at `param_render_start`'s printed content begins in
    /// source — the position a blank-line scan over the gap before it must stop at, so that
    /// a blank line the author left ahead of that content is inside the measured range.
    ///
    /// Three answers, in order: a comment this gap leads with; else the comment the param
    /// OWNS, which prints from inside the param's own doc and so is invisible to the **to
    /// emit** axis above; else the param itself.
    ///
    /// Bounding at the first comment *in source* instead is the subtle wrong answer: that
    /// comment may be the **previous** param's trailing one (`a, // x`), which ends the
    /// previous param's line rather than starting this one's — leaving any blank line
    /// after it inside no one's range, and silently dropped.
    fn param_content_start(
        &self,
        start: u32,
        param_render_start: u32,
        prev_comma_pos: Option<u32>,
        skip_delim: Option<u32>,
        param: &ast::Expression,
    ) -> u32 {
        self.leading_param_comments(start, param_render_start, prev_comma_pos, skip_delim)
            .first()
            .map(|c| c.span.start)
            .or_else(|| {
                // Guarded to this gap: the lookup is keyed on the param's own span start,
                // which a leading decorator run sits ahead of, so a hit outside
                // `[start, param_render_start)` is not this gap's to measure against.
                self.owned_leading_comment_start(param)
                    .filter(|&p| p >= start && p < param_render_start)
            })
            .unwrap_or(param_render_start)
    }

    /// Build doc for leading comments before a parameter, through the shared
    /// leading-comment emitter ([`Printer::push_leading_comment_run`]) — so every
    /// separator here is prettier's `printLeadingComment`, read of the source around
    /// *that* comment: a space when nothing follows the `*/` on its line, a **soft
    /// `line`** when something precedes the `/*` but not follows it, a hardline only
    /// when the author isolated the comment on a line of its own.
    ///
    /// ⚠️ **The soft `line` is load-bearing and this site once lacked it.** Collapsing
    /// prettier's three separators into space-or-hardline gives one document two fixed
    /// points: a glued run the author gave its own line (`f(⏎/* c1 */ /* c2 */⏎a)`) took
    /// the hardline and forced the list open, while the same run written on the param's
    /// line stayed flat — and in a list broken on WIDTH the space glued the pair to a
    /// param prettier drops below it. One `line` answers both, because it is the only
    /// separator whose rendering follows the list's own group.
    ///
    /// `prev_comma_pos`: if Some, filter out trailing comments for the previous param
    ///
    /// `param_render_start` is where the param's rendered form begins — its first
    /// decorator when it carries parameter decorators, else the binding itself. It
    /// bounds the collection on **both** ends of the concern: only comments *before*
    /// the first decorator are leading param comments (anything interleaved with the
    /// decorators is emitted in place by `with_param_decorators`), and the final
    /// own-line/blank decision measures against it so an own-line decorator between
    /// the last comment and the binding isn't miscounted as an author blank line.
    /// Same decorator-aware anchor as `has_blank_line_between_params`.
    fn build_leading_param_comments(
        &self,
        start: u32,
        param_render_start: u32,
        prev_comma_pos: Option<u32>,
        skip_delim: Option<u32>,
    ) -> DocId {
        let d = self.d();
        let comments =
            self.leading_param_comments(start, param_render_start, prev_comma_pos, skip_delim);
        if comments.is_empty() {
            return d.empty();
        }

        let mut parts: DocBuf = DocBuf::new();
        self.push_leading_comment_run(
            &mut parts,
            comments.iter().copied(),
            param_render_start,
            LeadingGlue::Adjacent,
        );
        d.concat(&parts)
    }
}
