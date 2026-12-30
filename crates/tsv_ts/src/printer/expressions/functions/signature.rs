// Arrow and function signature printing: return type, parameter list, the end offsets and
// the comment gates that read them

use crate::ast;
use crate::ast::AstView;
use crate::printer::{Printer, unwrap_parenthesized};
use smallvec::smallvec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// The offset just past an arrow's `=>` — where the gap before its body opens.
///
/// One spelling of that bound. Its readers had two: `arrow.arrow_token` raw at the
/// expand-last-arg hug gate, `arrow_token + "=>".len()` everywhere else. The `=>` token's own
/// bytes can hold no comment, so both ranges held the same comments and the drift stayed
/// invisible — which is the argument for not carrying two of them, not for tolerating it.
pub(in crate::printer) fn arrow_token_end(arrow: &ast::ArrowFunctionExpression) -> u32 {
    arrow.arrow_token + "=>".len() as u32
}

/// The start an arrow shares with its lone **unparenthesized** parameter — the one shape
/// where a node and its child begin at the same byte while the parent still prints ahead of
/// it (the `(` the printer synthesizes around that parameter).
///
/// `None` for every other arrow, the async paren-less one included (`async /* c */ x => x`):
/// its span starts at `async`, so the two positions differ and the comment is never the
/// arrow's to begin with — [`Printer::push_async_arrow_head`] prints it positionally.
///
/// Read only by [`Printer::build_arrow_params_doc_ungrouped`], to suppress the parameter's
/// duplicate owned-comment claim; see the ⚠️ there.
fn bare_param_sharing_arrow_start(
    view: AstView<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> Option<u32> {
    if arrow.params_start.is_some() {
        return None;
    }
    let start = view.exprs(arrow.params).first()?.span().start;
    (start == span.start).then_some(start)
}

/// Whether `arrow`'s signature — its params' `(` through its `=>` — holds a comment that
/// **forces** a break.
///
/// The expand-last-arg hug renders that signature on one line, which such a comment makes
/// impossible: the break is forced out mid-hug (`map(([/* a⏎b */ x, y]) => …`) instead of
/// breaking the call, which is neither layout anyone asked for.
///
/// Prettier reaches the same conclusion by another route: the hug state's hard line
/// propagates a break to its enclosing `conditionalGroup`, whose printer then jumps
/// straight to the most-expanded state (`call-arguments.js`, `printer.js`'s `doc.break`
/// arm). tsv has no break-propagation pass — `should_break` is only ever set explicitly —
/// so the question is asked here instead, of the **source**, before either hug path builds
/// anything. Asking pre-build is also what keeps this off the exponential-rebuild rake: the
/// alternative, building the arrow and inspecting `will_break`, needs a second build of the
/// same subtree on the fall-through.
///
/// Both hug paths (`call_formatting.rs`'s plain call, `chain_args.rs`'s member chain) route
/// through this one predicate — the two disagreeing about when a hug is legal is exactly
/// how the mangle survived on `arr.map(…)` while `fn(…)` was fine.
///
/// A **glued single-line** block comment is deliberately absent:
/// `fn(([/* c */ x, y]) => [y, x])` hugs, in tsv and prettier alike, because it inlines
/// without forcing anything.
///
/// An **own-line** single-line block is not that case — it does force the signature open —
/// but it is asked for over the *trailing-parameter* region only, never over the whole
/// signature, and the reason is idempotence rather than taste: breaking a parameter list is
/// itself what puts a comment glued to `(` or to a comma at a line start, so a signature-wide
/// own-line test answers differently on the output of the hug it just permitted. See
/// [`Printer::range_has_layout_stable_break_forcing_comment`] for the F1 failure that spells
/// this out, and [`Printer::arrow_trailing_param_comment_forces_break`] for the region where
/// the question *is* stable. The two disjuncts below are exactly that split.
pub(in crate::printer) fn arrow_signature_has_breaking_comments(
    printer: &Printer<'_>,
    arrow: &ast::ArrowFunctionExpression,
    span: Span,
) -> bool {
    // `arrow_token` is the `=>`, captured by the parser for exactly this kind of question.
    //
    // **An EMPTY parameter list refuses nothing that `printFunctionParameters` owns.** Its
    // `parameters.length === 0` arm returns the `(…)` doc *before* the bailout throw, so
    // neither a broken type-parameter list nor a dangling `()` comment can defeat the hug
    // (`fn(x, <⏎// c⏎T>() => {…})` and `fn(x, ( // c⏎): T => {…})` both stay hugged). What
    // survives an empty list is the return type, because `printArrowFunctionSignature` asks
    // `willBreak(returnTypeDoc)` itself, outside that early return — so the region shrinks
    // to what follows `)`.
    //
    // With parameters present the region opens at the **type parameters**, not at the `(`:
    // the bailout is `willBreak(typeParametersDoc) || willBreak(printed)`, one question over
    // both, so a break forced inside `<…>` refuses the hug exactly as one inside the
    // parameter list does — and the `>`→`(` gap between them belongs to the same region.
    // Starting at the `(` asked only the second half, which hugged
    // `fn(x, <⏎// c⏎T>(a: T) => {…})` onto the callee's line in every spelling.
    // An unparenthesized `x => …` has no `(` either, so the region then opens at the arrow
    // node itself — which still catches `x /* a⏎b */ => y`.
    let signature_start = arrow.type_parameters.as_ref().map_or_else(
        || arrow.params_start.unwrap_or(span.start),
        |type_params| type_params.span.start,
    );
    // Zero-comment gate: both disjuncts below read comments inside `[signature_start, body)`,
    // so with no comment on page there neither can fire, and the `)` scans that locate their
    // regions are skipped. The signature region `[start, arrow_token)` opens at or after
    // `signature_start` — at it with parameters, and past the `(` (itself at or after the type
    // parameters) without, since only a parenthesized list can be empty — and ends at the `=>`,
    // before the body; the trailing-parameter region `[last parameter's end, params end)` sits
    // inside the list, its end found by a scan bounded by the body's start. A comment yielded
    // by either walk lies inside the window, and the window's walk meets it or an earlier one;
    // the trailing walk is to-emit, a subset of on-page, which counts an owned comment too.
    if !printer.has_comments_on_page_between(signature_start, arrow.body.span(printer.view).start) {
        return false;
    }
    let start = if arrow.params.is_empty() {
        arrow
            .params_start
            .and_then(|open| printer.find_closing_paren(open, arrow.arrow_token))
            .unwrap_or(arrow.arrow_token)
    } else {
        signature_start
    };
    printer.range_has_layout_stable_break_forcing_comment(start, arrow.arrow_token)
        || printer.arrow_trailing_param_comment_forces_break(arrow)
}

/// [`arrow_signature_has_breaking_comments`] for a `function` expression — the same refusal,
/// over a **strictly smaller region**, because `printFunction` reaches the bailout by only
/// one of the arrow's three routes.
///
/// The **expand-last-argument hug asks one question regardless of the callback's kind.** Its
/// arrow twin was gated at every hug state and this had no gate at all, so a `function`
/// callback whose signature is forced to break kept a hug the arrow refuses
/// (`fn(x, function (y // c⏎) { … })`).
///
/// But the region is the **parameter list only**, and its two exclusions are the oracle's,
/// not an omission:
///
/// - **Type parameters are out.** `printFunction` prints them itself
///   (`print("typeParameters")`, beside the group) and passes no `shouldPrintTypeParameters`,
///   so `typeParametersDoc` is `""` where the throw reads it — `fn(x, function <⏎// c⏎T>(a: T)
///   {…})` keeps the hug where its arrow spelling loses it.
/// - **The return type is out.** The `willBreak(returnTypeDoc)` throw lives in
///   `printArrowFunctionSignature`; `printFunction` has no counterpart, so it hugs
///   `fn(x, function (p): // c⏎T {…})`. The region therefore stops at the return type's `:`
///   — but not before it, since a comment in the `)`→`:` gap attaches to the **last
///   parameter** and so does break `printed`.
/// - And as for the arrow, an **empty** parameter list takes the
///   `parameters.length === 0` early return, ahead of the throw, so nothing in it refuses.
pub(in crate::printer) fn function_signature_has_breaking_comments(
    printer: &Printer<'_>,
    func: &ast::FunctionExpression,
) -> bool {
    // Zero-comment gate, as for the arrow: both regions below lie inside
    // `[params_start, body)` — the parameter-list region ends at or before the body (at the
    // return type or the body itself), and the trailing-parameter region runs from the last
    // parameter's end to a `)` found by a scan bounded by the body's start — so with no
    // comment on page there neither fires, and the `)` scan is skipped.
    if !printer.has_comments_on_page_between(func.params_start, func.body.span.start) {
        return false;
    }
    let end = if func.params.is_empty() {
        func.params_start
    } else {
        func.return_type
            .as_ref()
            .map_or(func.body.span.start, |return_type| return_type.span.start)
    };
    printer.range_has_layout_stable_break_forcing_comment(func.params_start, end)
        || printer.function_trailing_param_comment_forces_break(func)
}

impl<'a> Printer<'a> {
    /// Build doc for return type annotation in arrow function context
    /// Union return types get special handling when the signature breaks:
    ///
    /// Flat: (): A | B | C =>
    /// Break: ):
    ///            | A
    ///            | B
    ///            | C =>
    ///
    /// Function types as return types get wrapped in parentheses for disambiguation:
    /// `(x: T): ((y: T) => U) =>` not `(x: T): (y: T) => U =>`
    pub(super) fn build_arrow_return_type_doc(
        &self,
        annotation: &ast::TSTypeAnnotation,
        params_start: Option<u32>,
    ) -> DocId {
        // One depth-tracked close-`)` scan feeds both `)`→`:` questions below.
        let close_paren_after = self.return_type_close_paren(params_start, annotation.span.start);
        // An alone-on-line format-ignore directive in the `)`→`:` gap freezes the whole
        // `: type` annotation and keeps its own line — before the function-type paren
        // wrapping below, which would rebuild a frozen type from parts.
        if let Some(frozen) = self.build_frozen_return_type_doc(close_paren_after, annotation) {
            return frozen;
        }
        // Preserve a block comment between `)` and the return type `:`
        // (`(x) /* c */ : T => ...`); prettier adds a space before `:`.
        let comment_prefix = self
            .build_close_paren_to_return_type_comments(close_paren_after, annotation.span.start);

        // Function types need parentheses to disambiguate from the arrow's `=>`
        // (`(x: T): ((y: T) => U) =>`, never `(x: T): (y: T) => U =>`). The pair is the
        // POSITION's, not the annotation's, so it rides the ordinary return-type emitter
        // as an `AnnotationParens::ArrowReturn` rather than a hand-rolled
        // `": (" + type + ")"`. That reassembly was hazard 4: it ran no gap lookup, so
        // every comment in the `:`→type gap and in the authored shell — `(x: T): /* c */
        // ((y: T) => T)`, `(x: T): (/* c */ (y: T) => T)`, `(x: T): ((y: T) => T /* c */)`
        // — reached no emitter and was DROPPED, at the one return-type position that has
        // no comment-aware twin to fall back to.
        let inner_type = unwrap_parenthesized(self.view, self.view.ty(annotation.type_annotation));
        // The pair a comment written last in the type keeps ahead of the `=>`, decided here
        // once and read by the shell's own emitter and every layout that asks about it.
        let outer = self
            .arrow_tail_shell
            .replace(self.arrow_tail_shell(annotation));
        let doc = if matches!(inner_type, ast::TSType::Function(..)) {
            self.build_arrow_return_type_annotation_doc(annotation)
        } else {
            // Use return type version - only wraps for complex type args (unions/intersections)
            // Simple cases like Promise<void> let params break first
            self.build_type_annotation_doc_for_return_type(annotation)
        };
        self.arrow_tail_shell.set(outer);
        self.prepend_opt(comment_prefix, doc)
    }

    /// Build doc for arrow params NOT in their own group (outer signature group controls breaking)
    ///
    /// Structure matches prettier's function-parameters.js:
    /// `[typeParams, "(", indent([softline, ...params]), ifBreak(","), softline, ")"]`
    ///
    /// ⚠️ **A paren-less arrow's parameter starts where the ARROW does**, so the arrow's
    /// owned leading comment answers the parameter's position-keyed lookup too and both
    /// claimed it — `/* c */ x => x` printed as `/* c */ (/* c */ x) => x`, at every
    /// position an arrow reaches. The claim belongs to the arrow: the `(` here is
    /// *synthesized*, so pushing the claim down would move the comment inside a paren the
    /// author never wrote (prettier keeps it outside too — `/* c */ (x) => x`). The
    /// parameter declines through [`Self::with_owned_comment_claimed_above`], whose mark is
    /// scoped to this list so a nested arrow in the body still claims its own.
    pub(super) fn build_arrow_params_doc_ungrouped(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> DocId {
        // The trailing boundary stops at `)`, not at the return type or the body:
        // comments between `)` and `=>` belong to the arrow printer
        // ([`Self::append_pre_arrow_comments`]).
        let build = || {
            // A lone parameter written bare inside a comma-list region prints as written
            // (`Printer::region_param_is_bare`). It is an identifier with no annotation —
            // the only bare parameter the grammar admits — so its doc is the whole list,
            // and every comment around it is the arrow's: before it the arrow's own, after
            // it the pre-`=>` gap's.
            if self.region_param_is_bare(arrow, span)
                && let [param] = self.view.exprs(arrow.params)
            {
                self.test_call_flat_params.set(false);
                return self.build_function_parameter_doc(param);
            }
            if arrow.params.is_empty()
                && let Some(open) = arrow.params_start
                && let Some(doc) = self.build_empty_arrow_params_with_comments_doc(open)
            {
                self.test_call_flat_params.set(false);
                return doc;
            }
            self.build_params_doc_with_comments(
                self.view.exprs(arrow.params),
                arrow.params_start,
                self.arrow_params_end(arrow),
            )
        };
        match bare_param_sharing_arrow_start(self.view, arrow, span) {
            Some(start) => self.with_owned_comment_claimed_above(start, build),
            None => build(),
        }
    }

    /// Emit an async arrow's `async` keyword and the gap between it and the head of
    /// its parameters — the type-parameter `<`, the params `(`, or a bare single
    /// parameter's own start.
    ///
    /// A comment there is kept where the author wrote it (prettier relocates it into
    /// the body, into the parameter list, or not at all, keyed on which of the three
    /// heads follows — see `docs/conformance_prettier_ts_comments.md` §Comment
    /// relocation). Nothing else prints the gap, so an emitter here is what keeps the
    /// comment from being dropped.
    ///
    /// Only a **single-line block** comment can occupy the gap: every other kind puts
    /// a line terminator between `async` and the parameters, which
    /// `AsyncArrowFunction : async [no LineTerminator here] ArrowFormalParameters`
    /// forbids and the parser rejects. The shared keyword-gap emitter handles the
    /// line-comment shapes anyway rather than assuming that stays true.
    ///
    /// The gap is scanned from the arrow's own span start rather than from a computed
    /// end of the `async` token: the keyword cannot contain a comment, so the two
    /// ranges hold the same comments and this one needs no arithmetic on a keyword
    /// position. (An async arrow's span starts at `async` — the `<T>async (…)` graft
    /// acorn admits is a type assertion to tsv and does not parse.)
    fn push_async_arrow_head(
        &self,
        parts: &mut DocBuf,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) {
        if !arrow.r#async {
            return;
        }
        let d = self.d();
        parts.push(d.text("async"));
        let head_start = arrow
            .type_parameters
            .as_ref()
            .map(|tp| tp.span.start)
            .or(arrow.params_start)
            .or_else(|| {
                self.view
                    .exprs(arrow.params)
                    .first()
                    .map(|p| p.span().start)
            })
            .unwrap_or_else(|| arrow.body.span(self.view).start);
        parts.push(self.build_keyword_to_name_comments(span.start, head_start));
    }

    /// Where an arrow's **parameter list** ends — just past its `)`, or, for a lone
    /// unparenthesized parameter, at that parameter's own end.
    ///
    /// **The one spelling of that bound**, shared by the three readers that must agree on
    /// it: the parameter-list emitter ([`Self::build_arrow_params_doc_ungrouped`]'s
    /// `trailing_comments_end`, and through it the per-parameter
    /// [`Self::param_trailing_end`]), the force-break gate over that emitter
    /// ([`Self::arrow_trailing_param_comment_forces_break`]), and the signature end
    /// ([`Self::arrow_signature_end`]). A second derivation is how the gate and the emitter
    /// come to disagree about which comments are in the list — the gate opening a list for
    /// a comment no emitter there claims, or the pre-`=>` emitter reaching back over one
    /// the list already printed.
    ///
    /// `None` only for a shape the grammar does not produce — a parenthesized list whose
    /// `)` cannot be found, or no parens and no parameter — which is why the readers that
    /// need a concrete offset supply their own floor rather than this returning one.
    pub(super) fn arrow_params_end(&self, arrow: &ast::ArrowFunctionExpression) -> Option<u32> {
        match arrow.params_start {
            // Find closing `)` to get accurate boundary
            Some(params_start) => self.close_paren_after_params(
                params_start,
                self.view.exprs(arrow.params).last().map(|p| p.span().end),
                arrow.body.span(self.view).start,
            ),
            // No parens (single param arrow like `x => x`) - use param end
            None => self.view.exprs(arrow.params).last().map(|p| p.span().end),
        }
    }

    /// Where an arrow's **signature** ends — after its return type when it has one,
    /// otherwise after its parameter list. The start of the gap before `=>`.
    pub(super) fn arrow_signature_end(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> u32 {
        // The floor is reached only on the shape [`Self::arrow_params_end`] calls out, and
        // it still lands past the parameter list either way — so the pre-`=>` emitter can
        // never reach back over a parameter's own comment and print it a second time.
        arrow_signature_end_from(arrow, || self.arrow_params_end(arrow)).unwrap_or_else(|| {
            arrow
                .params_start
                .map_or(span.start, |_| arrow.body.span(self.view).start)
        })
    }

    /// Whether `arrow` holds a comment prettier attaches to the arrow node itself, as a
    /// dangling comment: one inside an empty parameter list (`(/* c */) => …`,
    /// `handleCommentInEmptyParens`), or one between the signature — the parameter list, or
    /// the return type — and the `=>` (`(a) /* c */ => …`, `handleCommentAfterArrowParams`),
    /// type parameters or not.
    ///
    /// Prettier's `hasComment(arrow)` reads exactly these: the arrow's leading and trailing
    /// comments are its argument's, which the call layouts that ask this refuse first. Two
    /// readers: a test call carrying one is no test call (`isTestCall`), and an
    /// `expandLastArg` arrow carrying one prints no softline before the call's `)`
    /// (`printArrowFunctionBody`'s `trailingSpace`).
    ///
    /// **On-page axis**: an owned block comment there is the arrow's all the same.
    pub(in crate::printer) fn arrow_holds_dangling_comment(
        &self,
        arrow: &ast::ArrowFunctionExpression,
    ) -> bool {
        // Both windows sit between the parameter list's start and the `=>`, so an empty wider
        // range settles it before the `)` scan ([`Self::arrow_params_end`]) runs, as at
        // [`Self::append_pre_arrow_comments`].
        let floor = arrow.params_start.or_else(|| {
            self.view
                .exprs(arrow.params)
                .first()
                .map(|p| p.span().start)
        });
        if !floor.is_some_and(|floor| self.has_comments_on_page_between(floor, arrow.arrow_token)) {
            return false;
        }
        let params_end = self.arrow_params_end(arrow);
        self.arrow_empty_params_enclose_comments_before(arrow, params_end)
            || arrow_signature_end_from(arrow, || params_end)
                .is_some_and(|end| self.has_comments_on_page_between(end, arrow.arrow_token))
    }

    /// Whether a comment after an arrow's last parameter forces its parameter list
    /// **multiline**:
    ///
    /// ```text
    /// (a: string, // comment
    /// ) => {}
    /// ```
    ///
    /// Two readers, both in this module: the curried-arrow arm, which drops the chain onto
    /// separate lines, and [`arrow_signature_has_breaking_comments`], which takes this as the
    /// **trailing half** of the signature-wide question the call printers ask. (Those printers
    /// once called this directly, and asking only about the trailing region is what left a
    /// break-forcing comment in a *leading* parameter, between parameters, or in the
    /// return-type gap hugging where prettier expands.)
    ///
    /// ⚠️ It asks whether the comment **forces a break**, not whether one is merely present.
    /// A single-line block glued to its parameter forces nothing — `(y /* c */) => z` is
    /// legal on one line — so the presence reading broke a layout no comment had opened,
    /// at every reader: `const f = (x) => (y /* c */) => z` split a curried chain three
    /// ways, and `fn((y /* c */) => { … })` (plus its member-chain and `new` twins) lost
    /// prettier's callback hug. The break-forcing kinds are the ones
    /// [`Self::comment_cannot_glue_to_operator`] names — a line comment, a multiline
    /// block, or a block on its own line — and prettier converges with tsv on all three
    /// here, which is what makes the narrowing a pure deletion of the wrong cases.
    /// tsv's own catalog already stated the target
    /// ([conformance_prettier_ts_comments.md](../../../../docs/conformance_prettier_ts_comments.md)
    /// §Comment relocation: the sanctioned divergence is the *multiline* block's, and a
    /// single-line block "forces nothing and hugs everywhere in both").
    ///
    /// ⚠️ **The narrow region is what makes the own-line kind safe to ask about**, and that is
    /// the whole reason this is not folded into [`arrow_signature_has_breaking_comments`].
    /// Own-line-ness is manufactured by breaking (see
    /// [`Printer::range_has_layout_stable_break_forcing_comment`]) — but only for a comment the
    /// break can move to a line start. A comment *after the last parameter* stays glued to that
    /// parameter however the list breaks, so here, and only here, the question is stable. The
    /// signature-wide predicate reads on past [`Self::arrow_params_end`] to the `=>` precisely
    /// because it drops the own-line disjunct when it does.
    ///
    /// ⚠️ Bounding it at [`Self::arrow_params_end`] is also what keeps the *presence* reading's
    /// old over-reach from returning: `fn((a) /* c */ => { … })`, `fn((a): T /* c */ => …)` and
    /// `fn((a): /* c */ T => …)` each lost prettier's hug when this swept the return type and the
    /// signature→`=>` gap. The break-forcing question would not fire on those glued blocks today,
    /// but the bound states the intent rather than relying on the kind test to cover for it.
    ///
    /// A `Printer` method rather than one more predicate in `calls/arg_predicates.rs`: it needs
    /// the comment table, and it owns its own bound, so no call site can hand it a different
    /// one.
    pub(super) fn arrow_trailing_param_comment_forces_break(
        &self,
        arrow: &ast::ArrowFunctionExpression,
    ) -> bool {
        self.trailing_param_comment_forces_break(
            self.view.exprs(arrow.params),
            self.arrow_params_end(arrow),
        )
    }

    /// [`Self::arrow_trailing_param_comment_forces_break`] for a `function` expression — the
    /// same question about the same region, differing only in how the `)` is located (a
    /// `function`'s parameter list always has parens, so there is no bare-parameter case).
    ///
    /// Its one reader is [`function_signature_has_breaking_comments`], the `function` half of
    /// the callback-hug refusal. It exists because that hug **asks one question regardless of
    /// the callee's shape** and the arrow twin was gated while this was not, so a `function`
    /// callback whose signature is forced to break kept the hug where the arrow refused it —
    /// `fn(function (y // c⏎) { … })` against `fn((y // c⏎) => { … })`, one arm apart in the
    /// same builder (`docs/comments.md`, and the standing
    /// two-parallel-call-argument-printers hazard).
    ///
    /// ⚠️ Prettier splits here and tsv deliberately does not: it expands only when the last
    /// parameter is a **bare identifier**, and hugs once that parameter carries a type
    /// annotation or a default. That is not a layout rule — it falls out of which node the
    /// comment attached to (`handle-comments.js`'s last-function-arg handler fires on an
    /// `Identifier` preceding node, and an annotation puts the type node there instead), so
    /// tsv answers uniformly and catalogs the annotated case
    /// ([conformance_prettier_ts_comments.md](../../../../docs/conformance_prettier_ts_comments.md)
    /// §Comment relocation).
    ///
    /// ⚠️ **`new` is deliberately NOT on this rule.** Prettier hugs a `function` argument under
    /// `new` uniformly — annotated or not — so there is no incoherence there to correct, and
    /// tsv already matches it on both kinds. The uniformity this predicate buys is over the
    /// *callback kind*, not over every construct that can hold one.
    fn function_trailing_param_comment_forces_break(&self, func: &ast::FunctionExpression) -> bool {
        self.trailing_param_comment_forces_break(
            self.view.exprs(func.params),
            self.find_closing_paren(func.params_start, func.body.span.start),
        )
    }

    /// The shared core of the two predicates above: whether a comment between the last
    /// parameter and the list's `)` forces that list multiline. Split so the *question* is
    /// stated once and only the **bound** derivation differs per callable — two copies of the
    /// break-forcing test is exactly how the arrow's readers and the `function`'s came to
    /// disagree in the first place.
    fn trailing_param_comment_forces_break(
        &self,
        params: &[ast::Expression],
        params_end: Option<u32>,
    ) -> bool {
        let (Some(last_param), Some(params_end)) = (params.last(), params_end) else {
            return false;
        };
        self.comments_to_emit_between(last_param.span().end, params_end)
            .any(|comment| self.comment_cannot_glue_to_operator(comment))
    }

    /// Append the comments an author wrote between an arrow's signature and its `=>`
    /// (`(x) /* c */ =>`), returning `sig` untouched when that gap is empty — the
    /// overwhelmingly common case, which costs one span search and no doc node.
    ///
    /// ⚠️ **One gap, one emitter.** Every call-argument state reassembles an arrow as
    /// signature + `" =>"` + body without routing it through
    /// [`Self::build_arrow_doc`](Self::build_arrow_doc), so a gap those states don't ask
    /// about is a gap **nobody** prints (`docs/comments.md` hazard 4). That dropped the
    /// comment outright in `fn((x) /* c */ => call(x))`, `new Comp(…)` and the
    /// return-type spelling alike — at every reassembly site — while the plain arrow and
    /// the member chain printed it, which is what made the loss look context-dependent
    /// rather than structural.
    ///
    /// Only block-shaped payloads can occur here: `=>` is preceded by
    /// `[no LineTerminator here]`, so a `//` in this gap is a parse error, not a layout
    /// question.
    pub(in crate::printer) fn append_pre_arrow_comments(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        arrow_span: Span,
        sig: DocId,
    ) -> DocId {
        let arrow_pos = arrow.arrow_token;
        // The gap this prints starts at the signature end, and locating that costs a
        // depth-tracked `)` scan ([`Self::arrow_params_end`]) — for a bound that is only
        // ever the floor of this emptiness test, which almost always answers "nothing
        // here". Nothing can sit in the gap without also sitting in the arrow's own span,
        // so an empty WIDER range settles it and the scan never runs; the exact floor is
        // derived only once a comment is known to be somewhere ahead of `=>`. Same axis
        // on both queries, so the widening can only over-approximate.
        if !self.has_comments_to_emit_between(arrow_span.start, arrow_pos) {
            return sig;
        }
        let sig_end = self.arrow_signature_end(arrow, arrow_span);
        if !self.has_comments_to_emit_between(sig_end, arrow_pos) {
            return sig;
        }
        let d = self.d();
        let mut parts: DocBuf = smallvec![sig];
        for comment in self.comments_to_emit_between(sig_end, arrow_pos) {
            parts.push(d.text(" "));
            parts.push(self.build_comment_doc(comment));
        }
        d.concat(&parts)
    }

    /// Build just the arrow function signature (async + type params + params + return type)
    /// WITHOUT the ` =>` and body. Used by call printer for expand-last-arg pattern.
    ///
    /// This is extracted from `build_arrow_doc_wrapping` to support the special case
    /// where call expressions need to build arrows with conditional parens around the body.
    pub(in crate::printer) fn build_arrow_signature_doc(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> DocId {
        let d = self.d();
        if !arrow.r#async && arrow.type_parameters.is_none() {
            // No head at all — the common arrow — so the signature IS its tail: no
            // buffer, and no separator ahead of it.
            return self.build_arrow_signature_tail_doc(arrow, span);
        }
        let mut parts = DocBuf::new();

        self.push_async_arrow_head(&mut parts, arrow, span);

        // Type parameters: always their own group so they break independently of
        // the rest of the signature (Prettier's printTypeParameters semantics) —
        // which is what `_wrapping` is, so an arrow shares the declaration printer
        // rather than restating its layout. A hand-copied twin lived here and emitted
        // only its children's docs, so every block comment in the list's own gaps was
        // DROPPED (`<T /* c */, U>` → `<T, U>`, and the three sibling positions) —
        // hazard 4, masked by the line-comment arm routing to the comment-aware
        // builder, which is why only a `//` survived.
        if let Some(tp) = &arrow.type_parameters {
            parts.push(self.build_type_parameter_declaration_doc_wrapping(tp));
        }

        // The signature TAIL — parameters plus return type — belongs to the `>`→`(` gap's
        // emitter, not to `parts`: a `//` in that gap drops the whole tail to a continuation
        // line, which it can only do while holding it.
        let tail = self.build_arrow_signature_tail_doc(arrow, span);

        self.append_signature_head_gap_comments(
            &mut parts,
            self.type_params_paren_gap(arrow.type_parameters.as_ref()),
            None,
            tail,
        );

        d.concat(&parts)
    }

    /// An arrow signature's tail — its parameters, plus its return type when it has one.
    fn build_arrow_signature_tail_doc(
        &self,
        arrow: &ast::ArrowFunctionExpression,
        span: Span,
    ) -> DocId {
        let params_doc = self.build_arrow_params_doc_ungrouped(arrow, span);
        match &arrow.return_type {
            Some(return_type) => self.d().concat(&[
                params_doc,
                self.build_arrow_return_type_doc(return_type, arrow.params_start),
            ]),
            None => params_doc,
        }
    }

    /// Check if any param has a trailing line comment or own-line block comment.
    ///
    /// The last param's arm reads own-line-ness from the SOURCE
    /// ([`Printer::block_comment_owns_its_line`] with `item_follows: false` — no item is
    /// left to lead, so the `)` sharing the comment's line is not glue and the predicate
    /// reduces to its leading half). Anchoring it on the param's line instead called a
    /// comment glued to the list's own comma own-line and opened a list that fits
    /// (`docs/comments.md` §Own-line-ness is a SOURCE question). Paired with
    /// [`Self::build_trailing_gap_comments`], which the last param's arm of
    /// `build_function_params_doc` emits that region through: it trails exactly the comments
    /// this does not force a break for.
    pub(super) fn has_trailing_line_comment_in_params(
        &self,
        params: &[ast::Expression],
        trailing_comments_end: Option<u32>,
    ) -> bool {
        params.iter().enumerate().any(|(i, param)| {
            // The PRINTED end, the same anchor the loop's trailing arms claim from: a `//`
            // inside a stripped-paren shell (`a = (1 // c⏎)`) is in the gap they emit, so a
            // gate that starts past the shell lets that comment defer out of a list that
            // never breaks — past the `)` and the body, swallowing whatever follows.
            let param_end = param.printed_end(self.view);
            let trailing_end = self.param_trailing_end(params, i, trailing_comments_end);
            if self.has_line_comments_between(param_end, trailing_end) {
                return true;
            }
            // For the last param, also check for own-line block comments before `)`
            i == params.len() - 1
                && self.has_own_line_block_comment_before_closer(param_end, trailing_end)
        })
    }

    /// Where the trailing region after `params[index]` ENDS: the next param's printed
    /// start ([`Self::param_start_with_decorators`]), or — for the last param — the
    /// list's trailing bound. The one spelling of that bound, shared by the emitters in
    /// `build_params_doc_with_comments` and by the force-break gate over them
    /// ([`Self::has_trailing_line_comment_in_params`]), so a comment the gate opens the
    /// list for is the same set the emitters claim.
    ///
    /// A DECORATED next param prints its own decorator region (`build_param_decorators_doc`),
    /// so this bound stops at its first `@`, never at its binding: the region past the `@`
    /// is that builder's to claim, and a trailing scan reaching into it prints the
    /// decorator's comment a second time on the previous param's comma
    /// (`docs/comments.md` §The element-comma seam).
    pub(super) fn param_trailing_end(
        &self,
        params: &[ast::Expression],
        index: usize,
        trailing_comments_end: Option<u32>,
    ) -> u32 {
        params.get(index + 1).map_or_else(
            || trailing_comments_end.unwrap_or_else(|| params[index].span().end),
            |next| self.param_start_with_decorators(next),
        )
    }
}

/// Where an arrow's signature ends given its parameter list's end — the return type's end
/// when it has one, otherwise `params_end` ([`Printer::arrow_params_end`], asked only then).
/// The one rule [`Printer::arrow_signature_end`] and [`Printer::arrow_holds_dangling_comment`]
/// share.
fn arrow_signature_end_from(
    arrow: &ast::ArrowFunctionExpression,
    params_end: impl FnOnce() -> Option<u32>,
) -> Option<u32> {
    match &arrow.return_type {
        Some(rt) => Some(rt.span.end),
        None => params_end(),
    }
}
