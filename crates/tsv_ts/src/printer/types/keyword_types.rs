// Types led or joined by a keyword: predicates (`x is T`), operators (`keyof T`), queries (`typeof x`) and `infer U`.

use super::helpers::type_operator_operand_rule;
use super::{CommentSpacing, Printer, ShiftRescan, TrailingBlock, prefix_operator_shell_pair};
use crate::ast::{TSInferType, TSType, TSTypeOperator, TSTypePredicate, TSTypeQuery};
use crate::printer::ShellPair;
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::find_char_skipping_comments;

impl<'a> Printer<'a> {
    /// A type predicate: `x is T`, `asserts x`, `asserts this is T`.
    pub(super) fn build_type_predicate_doc(&self, p: &TSTypePredicate) -> DocId {
        let d = self.d();
        let mut parts = smallvec![];
        if p.asserts {
            // Comments between `asserts` and parameter name
            let asserts_end = p.span.start + "asserts".len() as u32;
            let param_start = p.parameter_name.span.start;
            parts.push(d.text("asserts "));
            parts.push(self.build_comments_between(
                asserts_end,
                param_start,
                CommentSpacing::Trailing,
            ));
        }
        parts.push(self.identifier_name_doc(&p.parameter_name));
        if let Some(type_ann) = self.view.opt_ty(p.type_annotation) {
            // A transparent one-member composite is its member here, the `|`
            // dropped and its head gap folded into the `is`→type gap
            // ([`Self::transparent_value`]).
            let type_ann = self.transparent_value(type_ann);
            // Comments between `is` keyword and the type
            // Find `i` of `is` skipping comments (plain find("is") could match
            // inside a comment like `/* crisis */`)
            let param_end = p.parameter_name.span.end;
            let type_start = type_ann.span().start;
            let is_end = find_char_skipping_comments(
                self.source.as_bytes(),
                param_end as usize,
                type_start as usize,
                b'i',
            )
            .map(|i_pos| (i_pos + "is".len()) as u32);
            // Block comment(s) in the parameter→`is` gap (`x /* c */ is T`,
            // also `asserts x /* c */ is T` and `this /* c */ is T`) are
            // preserved inline before `is`, matching prettier. A line comment
            // can't occur here — a newline before `is` is a parse error — so
            // only the block form reaches this gap; emitting nothing (the
            // previous behavior) was silent content loss. See
            // predicate_param_is_block_comment.
            if let Some(is_end) = is_end {
                let is_start = is_end - "is".len() as u32;
                parts.push(self.build_comments_between(
                    param_end,
                    is_start,
                    CommentSpacing::Leading,
                ));
            }
            // An alone-on-line format-ignore directive in the `is`→type gap
            // freezes a non-composite predicate type verbatim
            // (`single_child_frozen`; a union/intersection type declines and
            // freezes via its own leading-run walk). The frozen path keeps the
            // UNWIDENED window — an in-shell directive stays on the ordinary
            // paths — and the directive keeps its own line (an `is`-trailing
            // placement is inert, so the relocated form would lose the freeze
            // on the second pass). `head.frozen` joins the routing below so a
            // block-spelling alone-on-line directive takes the own-line branch.
            // A redundant paren shell with a leading line-comment run
            // (`x is (// c\n T)`, and the double-nested form) strips to the same
            // hang as bare `x is // c\n T`; the shared keyword→value seam routes
            // it so the paren form is idempotent (the outer paren would otherwise
            // hide the comment from the gate below). A mixed / trailing shell
            // hoists losslessly too — the trailing comment via
            // `build_hang_value_doc`.
            let head = is_end.map(|is_end| self.keyword_value_head(is_end, type_ann));
            // A line comment or multiline block after `is` hangs the predicate
            // type on the next line; a single-line block comment (own-line,
            // trailing, or glued) collapses inline (the else branch). Prettier
            // relocates the collapsed comment before `is`. See
            // predicate_is_line_comment / predicate_is_own_line_block_comment.
            //
            // The hang gate is the keyword→value one, both halves: a comment that
            // forces its own line, OR a block run the author BROKE AFTER holding
            // a multi-line block ([`Self::broke_after_run_holds_multiline_block`] —
            // the half of the function the shell's ownership claim reads that this
            // gap does not already answer; the other half, an isolated own-line
            // block, this gap deliberately COLLAPSES (`x is⏎/* a */⏎T`), at both
            // authorings alike). Asking only the first left the run the author
            // GLUED — a multi-line block ahead of a single-line one, broken after
            // that — to the flat arms below while the claim still took it, so pass 1
            // printed the shell's soft `line` at the enclosing group's own indent
            // and pass 2, reading the bare bytes, welded the type back onto the `*/`
            // line: the F1 shape docs/comments.md names.
            if let Some((is_end, head)) = is_end.zip(head.as_ref())
                && (head.frozen
                    || self.comments_force_own_line_between(is_end, head.value_start)
                    || self.broke_after_run_holds_multiline_block(is_end, head.value_start))
            {
                // Type position: a trailing block lifted from the shell trails
                // the type inline before the body `{`.
                let value_doc = self.build_keyword_value_doc(head, TrailingBlock::Inline);
                parts.push(d.text(" is"));
                self.append_keyword_value_line_comments(
                    &mut parts,
                    is_end,
                    head.value_start,
                    value_doc,
                );
            } else {
                let comments_doc = is_end.map_or_else(
                    || d.empty(),
                    |is_end| {
                        self.build_comments_between(is_end, type_start, CommentSpacing::Trailing)
                    },
                );
                // A long union/intersection hangs after `is` (redundant parens
                // stripped first); everything else stays inline after `is `.
                let value_type = self.unwrap_redundant_parens(type_ann);
                match value_type {
                    TSType::Union(u) => {
                        let type_doc = self.build_union_type_doc(u);
                        // The same hug arm as the annotation `:` seam, the
                        // predicate's `is` standing in for the `:` — `a is { … }
                        // | null` hugs exactly as `(): { … } | null` does; every
                        // other union hangs after `is`. Deliberately NOT the
                        // value seam's `build_union_value_doc`: prettier binds a
                        // block glued in the `is`→union gap to the predicate's
                        // annotation, not to the first member, so the union keeps
                        // hugging behind it (`a is /* c */ {⏎…⏎} | null`) where
                        // the `:` and `=>` seams decline — the bare predicate is
                        // this seam's right ask (`UnionLeadingGap::Parent`).
                        let hugged = self.build_hugged_union_after_operator_doc(
                            " is ",
                            self.union_prints_hugged(u),
                            || Some(comments_doc),
                            type_doc,
                        );
                        match hugged {
                            Some(hugged) => parts.push(hugged),
                            None => {
                                parts.push(d.text(" is"));
                                parts.push(hang_after_operator(
                                    d,
                                    d.concat(&[comments_doc, type_doc]),
                                ));
                            }
                        }
                    }
                    TSType::Intersection(i) => {
                        parts.push(d.text(" is "));
                        parts.push(comments_doc);
                        parts.push(self.intersection_hanging_with_indent(i));
                    }
                    _ => {
                        parts.push(d.text(" is "));
                        parts.push(comments_doc);
                        parts.push(self.build_type_doc(type_ann));
                    }
                }
            }
        }
        d.concat(&parts)
    }

    /// A type operator: `keyof T`, `unique symbol`, `readonly T[]`.
    pub(super) fn build_type_operator_doc(&self, o: &TSTypeOperator) -> DocId {
        let d = self.d();
        // One reading of the operand's paren rule, used twice: as the layout's
        // `needs_parens` below, and as the [`ShellPair`] the hang seam and its gate
        // are told (see the ⚠️ further down). Asking it twice is how the emitter and
        // the seam would come to disagree about one operand.
        let operand_rule = type_operator_operand_rule(o.operator);
        let operand_type = self.view.ty(o.type_annotation);
        let operand_pair = prefix_operator_shell_pair(self, o.operator, operand_type);
        let needs_parens = operand_pair == ShellPair::Kept;
        // Comments between keyword and operand type
        let keyword_end = o.span.start + o.operator.as_str().len() as u32;
        // An alone-on-line format-ignore directive in the keyword→operand gap hangs the
        // same way and freezes a non-composite operand verbatim
        // (`single_child_frozen`; a union / intersection operand declines and freezes
        // via its own leading-run walk, which reaches the directive across the gap's
        // whitespace and the transparent `(`). The precedence parens are the
        // printer's, not the author's, so they ride outside the slice — the freeze is
        // told the same operand rule (`type_operator_operand_rule`) the layouts below
        // apply, so a bare operand that needs them gets them re-synthesized and a
        // source-parenthesized one freezes whole.
        if self.single_child_frozen(keyword_end, operand_type) {
            return self.build_keyword_hang_doc(
                o.operator.as_str(),
                keyword_end,
                operand_type.span().start,
                self.build_frozen_head_doc(operand_type, operand_rule),
            );
        }
        // A line comment, a multiline block, or a block run whose break is forced
        // (`keyword_value_hang_doc`) keeps the comment with the operator and hangs the
        // operand on the next line, indented one level (the shared keyword→value
        // layout). A single-line block comment (own-line, trailing,
        // or glued) collapses inline (`keyof /* c */ B`) — matching prettier's
        // fixed point, since the prefix operators are an in-place-collapse gap,
        // not a relocation. See type_operator_keyword_line_comment /
        // type_operator_keyword_own_line_block_comment.
        // A redundant paren shell with a leading line-comment run
        // (`keyof (// c\n T)`) strips to the same hang as bare `keyof // c\n T`;
        // route the operand through the shared keyword→value seam so the paren form
        // is idempotent (the outer paren would otherwise hide the comment from the
        // gate). `needs_parens` is recomputed on the *unwrapped* operand: a
        // semantically-required paren (a union under `keyof`) is re-added rather
        // than dropped, a redundant one is shed. A mixed / trailing shell hoists
        // losslessly too — the trailing comment via `with_stripped_paren_trailing`,
        // applied after the operand's own parens are (re-)added.
        //
        // ⚠️ Except a shell the trailing-run rule RETAINS, which the seam hands
        // back whole. Taking the hang there stripped a shell whose pair the
        // operand needs anyway, re-added it bare, and lifted the `//` out past the
        // `;` — `keyof (// c1⏎ B extends C ? D : E // c2)` printing
        // `keyof // c1⏎(B extends C ? D : E); // c2`, where a second trailing `//`
        // then welds onto the first. The seam's decline lands this one on the same
        // emitter the hang-less required-pair positions use: the gap left to
        // measure is `keyof`→`(`, which holds nothing, so the inline path below
        // runs and `build_required_paren_operand_doc` hands the shell to its own
        // builder.
        // The pair this position RE-MINTS is the run's own emitter, so a shell
        // holding one is not stripped out from under it ([`ShellPair`]): a union
        // under `keyof` keeps its parens, keeps the author's isolated block inside
        // them — where prettier keeps it too — and stays a fixed point, where
        // hoisting made the glued and isolated spellings of one comment disagree
        // across a pass. Asked of the UNWRAPPED operand, the shape the pair would
        // be re-minted around; a `//` hoists either way.
        let hang = self.keyword_value_stripped_paren_hang_with_pair(operand_type, operand_pair);
        let (operand_hang_start, operand_hang_type) = (hang.value_start, hang.value_type);
        // Type position: a trailing block lifted from the shell trails the
        // operand inline.
        let hang_value_doc = || {
            self.with_stripped_shell_value(
                hang.claimed_shell,
                operand_type,
                operand_hang_type,
                TrailingBlock::Inline,
                || {
                    // A shell the seam stripped on a format-ignore DIRECTIVE's
                    // account: the run hangs in the `keyof`→operand gap below, so
                    // the operand is the frozen slice the next pass also reads
                    // there ([`StrippedParenHang::routed`]). The pair rule is the
                    // position's own either way — a re-minted required pair closes
                    // around the slice exactly as it does around a built operand.
                    let operand_doc = if hang.routed {
                        self.build_frozen_single_child_doc(operand_hang_type)
                    } else {
                        self.build_type_doc(operand_hang_type)
                    };
                    if operand_rule(self, operand_hang_type) {
                        d.parens(operand_doc)
                    } else {
                        operand_doc
                    }
                },
            )
        };
        if let Some(value_doc) =
            self.keyword_value_hang_doc(keyword_end, operand_hang_start, hang_value_doc)
        {
            return self.build_keyword_hang_doc(
                o.operator.as_str(),
                keyword_end,
                operand_hang_start,
                value_doc,
            );
        }
        // `None` on the comment-free `keyof T` / `readonly T[]` — no empty child.
        // The window is the hang's: a block in a transparent one-member composite's
        // head gap (`keyof (| /* c */ A)`) is this gap's to print, glued, and the
        // claim below stands the composite's own emitter down (docs/comments.md
        // hazard 3) — the line path above reads the same pair.
        let comments_doc = self
            .build_inline_comments_between_doc_trailing_space_opt(keyword_end, operand_hang_start);
        let mut parts: DocBuf = smallvec![d.text(o.operator.as_str()), d.text(" ")];
        if let Some(comments) = comments_doc {
            parts.push(comments);
        }
        // A comment-free parenthesized union operand EXPANDS its (required) parens
        // when it breaks — `keyof (⏎\t'a' | 'b'⏎)` — instead of gluing the leading
        // `|` to the `(`, like the array-element / indexed-access-object arms. A
        // union under a prefix operator always needs parens, so the helper's parens
        // are exactly the required ones.
        // Built from the hang's value: a transparent one-member composite (and the
        // comment-free shell the grammar made it wear) is substituted by its member
        // there, so building the original would print the head run this gap just
        // printed a second time. The required pair is re-added around the member
        // exactly as around any bare operand. A shell stripped for a single-line block on
        // its own line (`keyof (⏎/* c */⏎A /* t */)`) comes this way too, so its trailing
        // comments are lifted here as they are in the hang above.
        let operand_doc = self.with_stripped_shell_value(
            hang.claimed_shell,
            operand_type,
            operand_hang_type,
            TrailingBlock::Inline,
            || {
                if let Some(union_doc) =
                    self.build_expanded_parenthesized_union_opt(operand_hang_type)
                {
                    union_doc
                } else if needs_parens {
                    self.build_required_paren_operand_doc(operand_hang_type, |operand| {
                        d.concat(&[d.text("("), operand, d.text(")")])
                    })
                } else {
                    self.build_type_doc(operand_hang_type)
                }
            },
        );
        parts.push(operand_doc);
        d.concat(&parts)
    }

    /// A type query: `typeof x`, `typeof x<T>`.
    pub(super) fn build_type_query_doc(&self, q: &TSTypeQuery) -> DocId {
        let d = self.d();
        // Comments between `typeof` and the expression
        let typeof_end = q.span.start + "typeof".len() as u32;
        let expr_start = q.expr_name.span().start;
        // An alone-on-line format-ignore directive in the `typeof`→name gap hangs the
        // same way and freezes the entity NAME verbatim. The slice is the name's own
        // span, so type arguments — which sit past it — stay parent-owned and still
        // normalize, the same scope split as `new`'s frozen callee.
        // Everything from the entity name rightwards, which is what the gap HANGS:
        // the name (verbatim when frozen), the name→`<` gap's comments and the type
        // arguments. Both are past the frozen slice, so they stay parent-owned and
        // normalize — the same scope split as `new`'s frozen callee. ⚠️ They belong
        // INSIDE the hung value, not concatenated after it: appended outside, a
        // type-argument list that breaks renders a level short of the indent its
        // unfrozen twin gives it. And the gap must be ASKED — omitting it DROPPED
        // `typeof⏎// prettier-ignore⏎b /* c */ <D>`'s comment (docs/comments.md
        // hazard 4).
        let query_value_doc = |name_doc: DocId| {
            let mut value_parts: DocBuf = smallvec![name_doc];
            if let Some(type_args) = &q.type_arguments {
                if let Some(doc) = self.build_name_to_type_params_comments_opt(
                    q.expr_name.span().end,
                    type_args.span.start,
                    CommentSpacing::Trailing,
                ) {
                    value_parts.push(doc);
                }
                value_parts.push(self.build_type_arguments_doc(type_args, ShiftRescan::Never));
            }
            d.concat(&value_parts)
        };
        // An alone-on-line format-ignore directive in the `typeof`→name gap hangs the
        // same way and freezes the entity NAME verbatim.
        if let Some(frozen) = self.gap_frozen_span(typeof_end, q.expr_name.span()) {
            return self.build_keyword_hang_doc(
                "typeof",
                typeof_end,
                expr_start,
                query_value_doc(self.build_frozen_span_doc(frozen)),
            );
        }
        // A line comment, a multiline block, or a block run whose break is forced keeps
        // the comment with `typeof` and hangs the expression on the next line (the
        // shared keyword→value layout). A single-line block comment (own-line, trailing, or glued)
        // collapses inline (`typeof /* c */ x`) like the other prefix operators
        // (in-place-collapse, not relocation).
        let hang_value_doc = || query_value_doc(self.build_type_query_expr_name_doc(&q.expr_name));
        if let Some(value_doc) = self.keyword_value_hang_doc(typeof_end, expr_start, hang_value_doc)
        {
            return self.build_keyword_hang_doc("typeof", typeof_end, expr_start, value_doc);
        }
        let mut parts: DocBuf = smallvec![d.text("typeof ")];
        if let Some(comments) =
            self.build_inline_comments_between_doc_trailing_space_opt(typeof_end, expr_start)
        {
            parts.push(comments);
        }
        parts.push(self.build_type_query_expr_name_doc(&q.expr_name));
        if let Some(type_args) = &q.type_arguments {
            // Preserve comments: `typeof fn/* c */ <string>`
            let gap_start = q.expr_name.span().end;
            if let Some(doc) = self.build_name_to_type_params_comments_opt(
                gap_start,
                type_args.span.start,
                CommentSpacing::Trailing,
            ) {
                parts.push(doc);
            }
            parts.push(self.build_type_arguments_doc(type_args, ShiftRescan::Never));
        }
        d.concat(&parts)
    }

    /// An inferred type: `infer T`, `infer T extends C`.
    pub(super) fn build_infer_type_doc(&self, i: &TSInferType) -> DocId {
        let d = self.d();
        // Comments between `infer` and the type parameter name
        let infer_end = i.span.start + "infer".len() as u32;
        let name_start = i.type_parameter.name.span.start;
        // An alone-on-line format-ignore directive in the `infer`→name gap hangs the
        // same way and freezes the type parameter verbatim — the whole
        // `C extends D` clause, since the constraint is part of the parameter the
        // directive precedes.
        if let Some(frozen) = self.gap_frozen_span(infer_end, i.type_parameter.span) {
            return self.build_keyword_hang_doc(
                "infer",
                infer_end,
                name_start,
                self.build_frozen_span_doc(frozen),
            );
        }
        // Delegate the name + optional `extends C` constraint to the shared
        // type-parameter doc builder — prettier's `printInferType` is
        // `["infer ", print("typeParameter")]`, so an infer constraint lays
        // out identically to a `<T extends C>` declaration constraint.
        let type_param_doc = self.build_type_parameter_doc(&i.type_parameter);
        // A line comment, a multiline block, or a block run whose break is forced keeps
        // the comment with `infer` and hangs the name on the next line, indented one
        // level (the shared keyword→value layout). A single-line block comment
        // (own-line, trailing, or glued) collapses inline (`infer /* c */ R`) —
        // matching prettier's fixed point, an in-place-collapse gap. See
        // infer/keyword_line_comment / infer/keyword_own_line_block_comment.
        if let Some(type_param_doc) =
            self.keyword_value_hang_doc(infer_end, name_start, || type_param_doc)
        {
            return self.build_keyword_hang_doc("infer", infer_end, name_start, type_param_doc);
        }
        // A block comment glued to the name stays inline (`infer /* c */ R`).
        let comments_doc = self.build_trailing_comments_hang_next(infer_end, name_start);
        d.concat(&[d.text("infer "), comments_doc, type_param_doc])
    }
}
