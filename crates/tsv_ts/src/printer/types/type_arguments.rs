// Type-argument instantiation (`<T, U>`) rendering

use super::Printer;
use super::helpers::{
    is_huggable_type, is_simple_type_arg, type_arguments_hold_later_brace_intersection,
    union_has_brace_member,
};
use crate::ast::{self, TSType};
use smallvec::smallvec;
use tsv_lang::doc::arena::DocId;

/// Whether tsc re-scans a `<<` token into `<` `<` at the position a `<…>` opens in — the
/// one fact that decides if the list's `<` may print glued to a first type that opens with
/// its own `<` (a generic function type, the only type that does).
///
/// tsc re-scans wherever it parses the list through `reScanLessThanToken` — a call, `new`,
/// an instantiation, a tagged template, a type reference, an import type — and those print
/// glued (`fn<<T>() => U>(x)`), as prettier does. Where it parses with the token as lexed —
/// a `typeof` query's list, a heritage clause's, an angle-bracket assertion — the glued
/// pair is a shift to it, so the printer keeps the two apart
/// ([`Printer::angle_open_meets_angle`]). See conformance_prettier_ts.md §TypeScript
/// (`<` `<` kept apart where tsc never splits a `<<`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::printer) enum ShiftRescan {
    /// tsc splits a `<<` here: the pair prints glued.
    Splits,
    /// tsc reads a `<<` here as lexed: the pair takes a space while it shares a line.
    Never,
}

impl<'a> Printer<'a> {
    /// Whether the type printed straight after an opening `<` — at `open_end`, the byte
    /// past it — opens with a `<` of its own, so the two would lex as one `<<` token.
    ///
    /// Asked of what PRINTS, not of the node: a redundant paren shell strips here (a
    /// trailing-comment one included — its comment prints after the type), and a
    /// one-member union prints as its member, so all of them put a generic function type's
    /// `<` first. A comment anywhere between the `<` and that type prints between them and
    /// is separator enough (`</* c */ <T>() => R>x`), a format-ignore directive among them.
    /// A constructor type opens with `new` / `abstract` and is never in the class.
    pub(in crate::printer) fn angle_open_meets_angle(&self, open_end: u32, first: &TSType) -> bool {
        let mut ty = first;
        loop {
            ty = match ty {
                TSType::Parenthesized(p) => self.view.ty(p.type_annotation),
                other => match self.transparent_sole_member(other) {
                    Some(member) => member,
                    None => break,
                },
            };
        }
        matches!(ty, &TSType::Function(_, f) if self.view.fn_type(f).type_parameters.is_some())
            && !self.has_comments_on_page_between(open_end, ty.span().start)
    }

    /// Build doc for a type used as a type argument.
    ///
    /// For single type arg contexts, uses normal doc (allows object types to break).
    /// For multiple type arg contexts, uses hugging (objects don't break independently).
    pub(in crate::printer) fn build_type_arg_doc(
        &self,
        param: &TSType,
        is_multi_arg: bool,
    ) -> DocId {
        if is_multi_arg {
            self.build_type_doc_for_type_arg(param)
        } else {
            self.build_type_doc(param)
        }
    }

    /// Emit a single type argument inline: `<` + leading inline block comments + the
    /// type doc + trailing inline block comments + `>`. No group, no softlines — the
    /// argument is atomic, so an overflowing head breaks *around* the `<…>` (the call
    /// arguments, the assignment `=`) rather than inside it; any brace-delimited member
    /// carries its own group and still breaks block-style within the hugged `<…>`.
    ///
    /// Assumes `args.params.len() == 1` **and** that the caller has gated on the argument
    /// actually hugging — [`Self::type_arg_hugs`] for both builders here, and its split
    /// spelling in `type_params.rs` (whose object case routes through
    /// `sole_type_arg_hug`, a documented divergence). Own-line and line
    /// comments are routed to the multiline path before this runs, so only inline block
    /// comments remain to preserve here. Shared by the type-position builder and the
    /// call/`new`/instantiation builder.
    /// `has_comments` is the caller's whole-`<…>` window answer: `false` proves both
    /// gaps below are comment-free, so neither is searched.
    pub(in crate::printer) fn build_single_type_arg_inline(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
    ) -> DocId {
        let type_doc = self.build_type_doc(self.view.ty(self.view.ty_list(args.params)[0]));
        self.build_single_type_arg_inline_with(args, has_comments, type_doc)
    }

    /// [`Self::build_single_type_arg_inline`] with a caller-built argument doc — the
    /// shared emission for the instantiation curly-hug arm, whose argument doc comes
    /// from the type literal or mapped type builder rather than `build_type_doc`.
    /// Applies the Rule A freeze itself (swapping `type_doc` for the frozen verbatim
    /// slice), so every single-argument hug path honors it.
    pub(in crate::printer) fn build_single_type_arg_inline_with(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
        type_doc: DocId,
    ) -> DocId {
        let d = self.d();
        let param = self.view.ty(self.view.ty_list(args.params)[0]);
        // Rule A: an alone-on-line directive before the sole argument freezes it whole
        // (`//` spellings route to the expansion builder before this; an alone-on-line
        // block spelling can reach this inline path).
        let frozen =
            has_comments && self.list_item_frozen(args.span.start + 1, &|_| param.span(), 0);
        let arg_doc = if frozen {
            self.build_frozen_list_member_doc(param)
        } else {
            type_doc
        };
        let mut parts = smallvec![d.text("<")];
        if has_comments {
            let after_open = args.span.start + 1; // After the opening `<`
            let before_close = args.span.end - 1; // Before the closing `>`
            self.append_leading_inline_block_comments(&mut parts, after_open, param.span().start);
            parts.push(arg_doc);
            self.append_trailing_inline_block_comments(&mut parts, param.span().end, before_close);
        } else {
            parts.push(arg_doc);
        }
        parts.push(d.text(">"));
        d.concat(&parts)
    }

    /// Whether a sole type argument's comment run ends with a block the author BROKE AFTER
    /// — the last comment in the `<`→argument gap, or in the argument→`>` gap, has a
    /// newline after it — which declines the atomic inline `<T>` for the width-decided
    /// group, prettier's own `shouldInline` clause (`printTypeParameters`: a `Last` comment
    /// with `hasNewline` after it). The inline emission has no break point, so it glued the
    /// argument onto a multi-line block's `*/` line; in the group the run's soft `line`
    /// collapses while the list fits (`Foo</* c */ T>`, the same text) and a multi-line
    /// block — a forced break — opens the list with the argument on its own line.
    ///
    /// Line comments and a block the author isolated on a line never reach the callers
    /// (`type_arguments_force_expansion` routes them first), so this reads only the runs
    /// the hug arms would otherwise inline. `has_comments` is the caller's whole-`<…>`
    /// window answer; `false` proves both gaps empty without a search.
    pub(in crate::printer) fn single_type_arg_run_breaks_after(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
    ) -> bool {
        if !has_comments {
            return false;
        }
        let param = self.view.ty(self.view.ty_list(args.params)[0]);
        // Read past a redundant shell carrying only leading comments
        // ([`Self::leading_paren_unwrapped`]): the shell strips, so its run is this gap's
        // — and exactly where the reparse reads it. Asked of the shell's `(` instead, the
        // inline path kept the hug on pass 1 and the group opened on pass 2.
        let printed = self.leading_paren_unwrapped(param);
        let breaks_after = |start: u32, end: u32| {
            self.comments_to_emit_between(start, end)
                .last()
                .is_some_and(|c| c.is_block && !self.comment_hugs_next(c))
        };
        breaks_after(args.span.start + 1, printed.span().start)
            || breaks_after(param.span().end, args.span.end - 1)
    }

    /// Whether a **single type argument** hugs — i.e. whether `<T>` inlines atomically.
    /// Prettier's `shouldHugType` (`print/type-annotation.js`), and the whole answer, so no
    /// type-argument site re-derives it from parts. Three clauses:
    ///
    /// 1. a **simple** type ([`is_simple_type_arg`]) — atomic, never benefits from breaking;
    /// 2. an **object** type ([`is_huggable_type`] — `TypeLiteral`/`Mapped`), which carries
    ///    its own group and breaks block-style *inside* the hugged `<…>`;
    /// 3. a **hugged union** ([`Self::type_arg_union_prints_hugged`] — `{ … } | null`), whose
    ///    object member likewise owns the expansion.
    ///
    /// For TypeScript this is prettier's `shouldInline` at `len == 1` minus one half of its
    /// hugged union: a union whose object-like member is a type REFERENCE takes its own
    /// layout ([`Self::type_arg_is_nullable_reference_union`]). Its remaining disjunct,
    /// `NullableTypeAnnotation`, is Flow-only, and its `isArrowFunctionVariable` clause is
    /// the type-position builder's own check ahead of this one (`arrow_variable_type_args`).
    ///
    /// ⚠️ A non-hugging argument (an intersection, a function type, a conditional) must
    /// **not** inline: `build_single_type_arg_inline` emits no group and no softlines, so an
    /// inlined `<…>` has no break point and an overflowing head breaks *around* the brackets
    /// (the enclosing operand, or the assignment `=`) instead of inside them.
    ///
    /// `gap_start` is the byte after the list's `<`: the `<`→argument gap is this seam's,
    /// and a block comment in it declines the union hug at the seam
    /// ([`Self::type_arg_union_prints_hugged`]).
    ///
    /// Asked of the **effective** argument ([`Self::unwrap_redundant_parens`]): a
    /// comment-free one-member union is its member, so `Foo<| A>` inlines exactly as
    /// `Foo<A>` does — read as a union it failed the brace-member narrowing, took the
    /// group, and broke inside the `<>` where pass 2 (reading the bare member) breaks
    /// after the `=` instead (`union_single_member_collapse_long`).
    fn type_arg_hugs(&self, gap_start: u32, ty: &TSType) -> bool {
        let ty = self.unwrap_redundant_parens(ty);
        is_simple_type_arg(self.view, ty)
            || is_huggable_type(self.view, ty)
            || self.type_arg_union_prints_hugged(gap_start, ty)
    }

    /// Whether a **single type argument** is a nullable reference union — the half of
    /// prettier's `shouldHugUnionType` set ([`Self::union_seam_hugs`]: exactly one
    /// object-like member plus only `null` / `void`, no member comment) whose object-like
    /// member is a type REFERENCE (`B | null`, `null | Map<K, V>`) rather than a
    /// brace-delimited type, which [`Self::type_arg_hugs`] already inlines.
    ///
    /// Prettier prints such an argument as an unbreakable `<…>` in every type-argument
    /// list, so an enclosing layout breaks around it — the call's arguments, the
    /// assignment's `=` — and where nothing encloses a break the line overflows. tsv takes
    /// the unbreakable form wherever it fits and breaks inside the `<…>` only past print
    /// width ([`Self::build_nullable_union_type_args_doc`]). Asked of the effective
    /// argument, as [`Self::type_arg_hugs`] is.
    pub(in crate::printer) fn type_arg_is_nullable_reference_union(
        &self,
        gap_start: u32,
        ty: &TSType,
    ) -> bool {
        matches!(self.unwrap_redundant_parens(ty), TSType::Union(u)
            if !union_has_brace_member(self.view, u) && self.union_seam_hugs(gap_start, u))
    }

    /// The `<…>` of a sole nullable reference union
    /// ([`Self::type_arg_is_nullable_reference_union`]): **unbreakable first, broken inside
    /// as the fallback** — a conditional group of the atomic inline list (its member's own
    /// type arguments flattened, so the union stays whole), the list broken one argument
    /// per line, and the atomic list again as a measure-only last state
    /// (`DocArena::measure_only_state`).
    ///
    /// The last state is what an enclosing measurement reads (a break-mode look-ahead
    /// takes a conditional group's last state), so to every layout around it the `<…>`
    /// has no break point: a call breaks its arguments, an assignment or type alias
    /// breaks after the `=`, a hugged parameter pattern expands — exactly prettier's
    /// unbreakable `<…>`. Rendered, the atomic state wins whenever it fits; past print
    /// width the broken state takes the line (a return type after an empty parameter
    /// list, a property signature, an annotation), where prettier overflows — also when
    /// the line up to the `<` is already past print width, since the render never prints
    /// the measure-only state and falls back to the broken one. The broken state is a
    /// forced break, so the ladder measures it only up to the `<`. A union that must
    /// break anyway (`Array<{⏎…⏎}> | null`) has no unbreakable form: the inline list itself,
    /// hugging its member as a sole object type argument hugs, the member breaking inside.
    pub(in crate::printer) fn build_nullable_union_type_args_doc(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
        rescan: ShiftRescan,
    ) -> DocId {
        let d = self.d();
        let inline = self.build_single_type_arg_inline(args, has_comments);
        // A union that must break (an authored-expanded object inside its member's type
        // arguments) has no unbreakable form, and needs none: the `<…>` hugs the member as
        // prettier's `shouldInline` prints it, `<` and `>` on the member's first and last
        // lines, the break the member forces taken inside the member's own list. The inline
        // list is that form — its hardlines kept, which the atomic state below would flatten.
        if d.will_break(inline) {
            return inline;
        }
        let atomic = d.remove_lines(inline);
        let broken = d.group_break(self.build_type_arguments_list_doc(args, has_comments, rescan));
        let doc = d.conditional_group(&[atomic, broken, d.measure_only_state(atomic)]);
        self.nullable_union_type_args
            .borrow_mut()
            .push((args.span.start, doc, broken));
        doc
    }

    /// `value_doc` with the nullable-union `<…>` at `args` broken inside
    /// ([`Self::build_nullable_union_type_args_doc`]'s broken state in place of its
    /// conditional, every build of it — `DocArena::replace_subdoc`), for an
    /// after-operator layout's fallback states, whose fit test must see the `<…>`
    /// open. `None` when no build of that list is found in `value_doc`, or
    /// when one cannot be swapped (`replace_subdoc` declines a path through a keyed
    /// group, and through a conditional group — a member chain's layouts, chosen from the
    /// unbroken `<…>`; a call's argument ladders sit after the callee, outside that path).
    pub(in crate::printer) fn value_with_nullable_union_broken(
        &self,
        value_doc: DocId,
        args: &ast::TSTypeParameterInstantiation,
    ) -> Option<DocId> {
        let d = self.d();
        let builds: smallvec::SmallVec<[(DocId, DocId); 2]> = self
            .nullable_union_type_args
            .borrow()
            .iter()
            .filter(|&&(start, ..)| start == args.span.start)
            .map(|&(_, doc, broken)| (doc, broken))
            .collect();
        let mut value = value_doc;
        let mut replaced = false;
        for (doc, broken) in builds {
            let copy = d.replace_subdoc(value, doc, broken)?;
            replaced |= copy != value;
            value = copy;
        }
        replaced.then_some(value)
    }

    /// Comments that force the `<...>` list to the multiline layout: line
    /// comments anywhere (including before the first argument, e.g.
    /// `Foo<// leading\n  a>`) or own-line block comments — neither can render
    /// inline. Shared by both type-argument builders (the type-position
    /// `build_type_arguments_doc*` and the call/`new` instantiation
    /// `build_type_parameter_instantiation_doc`).
    /// `has_comments` is the caller's whole-`<…>` window answer. Every sub-query below
    /// is bounded within `[args.span.start, args.span.end]`, and `has_comments_to_emit_between`
    /// only yields comments fully inside its range — so when no comment lies inside the
    /// `<…>`, all three are provably false. Callers hold the flag rather than
    /// recomputing it here, because they gate their own per-argument comment work
    /// (and its trivia scans) on the same answer.
    pub(in crate::printer) fn type_arguments_force_expansion(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
    ) -> bool {
        if !has_comments {
            return false;
        }
        // Every clause below asks the **effective** argument span — the node left once a
        // redundant paren shell carrying only leading comments is stripped
        // ([`Self::leading_paren_unwrapped`]), the same node the expansion builder emits.
        // The shell is stripped in this position, so a comment the author wrote just
        // inside it physically lands in one of the list's own gaps (`<`→argument,
        // argument→argument, argument→`>`) and must route the list here like any other
        // comment there. Asking `TSType::span` left those gaps empty, so the shape fell
        // through to the group path and the comment rendered from the argument's own
        // doc — reaching a different fixed point than the same comment written without
        // the parens (`Foo<(⏎/* c */⏎T)>` collapsing inline where the bare authoring
        // expands; `Foo<A, (// c⏎B)>` leading `B` where the bare authoring trails the
        // comma). Both spellings are idempotent, so only a bare-vs-paren comparison
        // shows the split — the `unformatted_parens` variants are that claim.
        //
        // The strip is also what settles the second case against the element-comma seam
        // ([`comments.md`](../../../../docs/comments.md)): the two authorings have
        // byte-identical stripped forms, so the shell carries no position signal past
        // its own deletion, and the seam's partition claims the comment for the previous
        // argument's trailing run exactly as it does for the bare form.
        //
        // Own-line-ness is measured on the SOURCE for the same reason the strip happens at
        // all: the `(` occupies the comment's line whether or not the item span still
        // covers it, so a block glued to the shell (`Foo<A,⏎(/* c */⏎B)>`) collapses inline
        // — matching prettier, and matching the tuple's identical spelling. Asking the item
        // BOUNDARY instead reads that block as own-line and expands the list, a third fixed
        // point neither the bare authoring nor prettier produces;
        // `type_position_parens_glued_block_comment_prettier_divergence` is that claim. Only
        // a block the author gave a line of its own expands.
        //
        // The same reading covers a shell one link DOWN — at the argument's leading printed
        // edge (`Foo<A, (⏎// c⏎B) & C>`), where the argument node itself is not the shell:
        // [`Self::list_item_printed_span`] starts the argument past that run, so the run is
        // in this list's own gap here and at every emitter below.
        //
        // `false` for the widening's decline: a FROZEN argument's run rides inside its
        // verbatim slice rather than this list's gaps, but a freeze implies an
        // alone-on-line directive in that same gap, which is itself an expanding comment
        // — so both readings force expansion and the router cannot disagree with the
        // emitter (which does hold the per-item verdict).
        let arg_span = |&ty: &ast::TyId| {
            self.list_item_printed_span(false, self.leading_paren_unwrapped(self.view.ty(ty)))
        };
        self.has_expanding_comments_in_bracket_list(
            args.span,
            self.view.ty_list(args.params),
            arg_span,
        )
    }

    /// Build doc for type arguments: `<T, U>`.
    ///
    /// One builder for every type-argument position — there is no "wrapping" variant, because
    /// there is nothing for one to do differently. A single **hugging** argument inlines
    /// atomically ([`Self::type_arg_hugs`]); everything else — a non-hugging single argument
    /// and every multi-argument list alike — gets the group, so the `<…>` breaks at print
    /// width independently of its parent:
    ///
    /// ```text
    /// Array<{        Promise<
    ///     prop: T;       A & B & C
    /// }>             >
    /// ```
    ///
    /// Inlining a hugging argument matters beyond layout taste: the group/softlines it avoids
    /// would create Break-mode Line nodes in `fits()` rest_commands, causing upstream groups
    /// (like arrays in Fluid assignment layout) to incorrectly appear to "fit" — Line in Break
    /// mode returns true from `fits()`, short-circuiting the width check.
    ///
    /// `rescan` is the caller's position ([`ShiftRescan`]): a `typeof` query's list and a
    /// heritage clause's pass [`ShiftRescan::Never`] and keep their `<` off a first
    /// argument that opens with its own; a type reference's and an import type's split.
    /// Every caller names it, so a new position cannot default into the glued form.
    pub(in crate::printer) fn build_type_arguments_doc(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        rescan: ShiftRescan,
    ) -> DocId {
        let d = self.d();
        if args.params.is_empty() {
            return d.text("<>");
        }

        // One window search over the `<…>`, threaded into everything below it. **On-page**:
        // this is the builder's zero-comment fast gate, so it short-circuits the layout gates
        // below (`type_arguments_force_expansion` above all) — an emit-keyed answer would make
        // every one of them blind to an owned comment. Sound today either way (ownership is
        // set only in expression position, and a `<…>` window holds types), but the question
        // asked here is "does a comment occupy the page", so that is the axis it asks.
        let has_comments = self.has_comments_on_page_between(args.span.start, args.span.end);

        if self.type_arguments_force_expansion(args, has_comments) {
            return self.build_type_arguments_doc_with_line_comments(args);
        }

        // An arrow-function variable's annotation takes the ordinary group whatever its
        // argument (prettier's `isArrowFunctionVariable`, `Self::arrow_variable_type_args`).
        if self.arrow_variable_type_args.get() == Some(args.span.start) {
            return self.build_type_arguments_group_doc(args, has_comments, rescan);
        }
        // A single argument inlines only when it hugs; a non-hugging one (an intersection, a
        // function type, a conditional) falls through to the group below, which is what gives
        // the `<…>` a break point of its own — as does a hugging one whose comment run breaks
        // after ([`Self::single_type_arg_run_breaks_after`]).
        if args.params.len() == 1
            && self.type_arg_hugs(
                args.span.start + 1,
                self.view.ty(self.view.ty_list(args.params)[0]),
            )
            && !self.single_type_arg_run_breaks_after(args, has_comments)
        {
            return self.build_single_type_arg_inline(args, has_comments);
        }
        // A sole nullable reference union: unbreakable first, broken inside past print
        // width (`build_nullable_union_type_args_doc`).
        if self.sole_nullable_reference_union_routes(args, has_comments) {
            return self.build_nullable_union_type_args_doc(args, has_comments, rescan);
        }

        self.build_type_arguments_group_doc(args, has_comments, rescan)
    }

    /// The width-decided `<…>` tail, shared by **both** type-argument families — the
    /// type-position list above and the call/`new` instantiation
    /// (`build_type_parameter_instantiation_doc`). Matches Prettier's
    /// `group([<, indent([softline, join([",", line], args)]), softline, >])` via the
    /// shared angle-list core; each argument renders in multi-arg (hugging) mode — also
    /// for a non-hugging single argument, preserving the pre-merge behavior of the
    /// type-position path.
    ///
    /// The two families differ **only** in which single arguments they hug before
    /// reaching here (the instantiation's curly-hug arm is a documented divergence);
    /// everything past that decision is one body, so neither can drift from the other.
    ///
    /// A list holding a forced break (an authored-expanded type literal) is a broken group
    /// up front: prettier's `propagateBreaks` marks the group broken, so an enclosing flat
    /// measurement ends its line at the `<`. tsv has no propagation and the fits walk's
    /// group arm reads only `should_break`, so a plain group here would be walked flat up
    /// to the literal's `{` and an outer layout (a member chain's one-line state) would
    /// measure a longer line than prettier does. Render is the same either way.
    ///
    /// Except for a list holding an intersection with an object type after its first
    /// member, or a member after it that holds one (`{…} & Partial<{ x: 1 }>`,
    /// [`type_arguments_hold_later_brace_intersection`]), which keeps the plain group.
    /// Prettier glues an object type to either neighbour with `" & "`, so its first pass
    /// breaks that object type for width, and the next pass reads the break as authored:
    /// read here as forced, the enclosing layout changes on the second pass (an expanded
    /// member chain collapses onto one line), so the first pass's output would not be a
    /// fixed point.
    pub(in crate::printer) fn build_type_arguments_group_doc(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
        rescan: ShiftRescan,
    ) -> DocId {
        let d = self.d();
        let list = self.build_type_arguments_list_doc(args, has_comments, rescan);
        if d.will_break(list) && !type_arguments_hold_later_brace_intersection(self.view, args) {
            d.group_break(list)
        } else {
            d.group(list)
        }
    }

    /// [`Self::build_type_arguments_group_doc`]'s list without its group.
    fn build_type_arguments_list_doc(
        &self,
        args: &ast::TSTypeParameterInstantiation,
        has_comments: bool,
        rescan: ShiftRescan,
    ) -> DocId {
        let params = self.view.ty_list(args.params);
        // The only layout that can glue the pair: the expansion builder starts every
        // argument on its own line, and a function type never takes the inline hug.
        let open_separated = rescan == ShiftRescan::Never
            && self.angle_open_meets_angle(args.span.start + 1, self.view.ty(params[0]));
        self.build_angle_list_doc(
            args.span,
            args.params.len(),
            |i| self.view.ty(params[i]).span(),
            |i, frozen, gap_start| {
                let param = self.view.ty(params[i]);
                if frozen {
                    self.build_frozen_list_member_doc(param)
                } else if let TSType::Union(u) = param {
                    // The `<`/`,`→argument gap is this seam's: a block run glued to
                    // the union's first member is handed in (`build_union_value_doc`),
                    // declining the hug and landing after the pipe once the argument
                    // breaks (`union_hug_gap_block_comment_container`); the list's gap
                    // emitter stopped at the claim below.
                    self.build_union_value_doc(gap_start, u).doc
                } else {
                    self.build_type_arg_doc(param, true)
                }
            },
            |i, gap_start| self.union_seam_run_handoff(gap_start, self.view.ty(params[i])),
            |i| self.frozen_list_member_multiline(self.view.ty(params[i])),
            has_comments,
            open_separated,
        )
    }

    /// Build doc for type arguments with expanding comments (line or own-line block),
    /// which force multiline because they can't appear inline. Shared by **both**
    /// type-argument families, like the width-decided tail above — a call/`new`
    /// argument *is* a type argument, so both route here rather than keeping twin
    /// bodies in step by hand.
    ///
    /// Spans and docs both come from `leading_paren_unwrapped`, so this builder's gap
    /// emitters and the item docs agree on where each argument starts — see that
    /// function for why a leading-only paren shell must not reach here.
    pub(in crate::printer) fn build_type_arguments_doc_with_line_comments(
        &self,
        args: &ast::TSTypeParameterInstantiation,
    ) -> DocId {
        let is_multi = args.params.len() > 1;
        let param_at = |i: usize| {
            self.leading_paren_unwrapped(self.view.ty(self.view.ty_list(args.params)[i]))
        };
        // Rule A, asked on each argument's OWN span. It decides whether the printed span
        // may widen over a leading-edge shell, so it is resolved here rather than inside
        // the list core — reading it from the widened span would let a frozen argument
        // both slice its shell verbatim and hand the same run to this list's gap emitter
        // ([`Printer::leading_edge_claim_and_start`]).
        let raw_span = |i: usize| param_at(i).span();
        let frozen_at = |i: usize| self.list_item_frozen(args.span.start + 1, &raw_span, i);
        self.build_angle_list_with_line_comments(
            args.span,
            args.params.len(),
            frozen_at,
            |i| self.list_item_printed_span(frozen_at(i), param_at(i)),
            |i, frozen| {
                let param = param_at(i);
                if frozen {
                    return self.build_frozen_list_member_doc(param);
                }
                // The list emits this argument's leading-edge shell run (its span above
                // starts past it), so the shell declines its own copy.
                let claim = self.leading_edge_shell_claim(param);
                self.with_claimed_shell_leading_run(claim, || {
                    self.build_type_arg_doc(param, is_multi)
                })
            },
        )
    }
}
