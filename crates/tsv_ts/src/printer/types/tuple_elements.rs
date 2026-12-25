// The element forms only a tuple holds: rest (`...T`), optional (`T?`) and named members (`label: T`).

use super::helpers::type_needs_parens_for_operator_operand;
use super::{CommentSpacing, Printer};
use crate::ast::{TSNamedTupleMember, TSOptionalType, TSRestType, TSType};
use crate::printer::ignore::RoutedScope;
use smallvec::smallvec;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::after_operator::hang_after_operator;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::find_char_skipping_comments;

impl<'a> Printer<'a> {
    /// A rest element type: `...T`.
    pub(super) fn build_rest_type_doc(&self, r: &TSRestType) -> DocId {
        let d = self.d();
        // Comments between `...` and the type. A transparent one-member composite
        // is its member here, the `|` dropped and its head gap folded into the
        // `...`→type gap ([`Self::transparent_value`]): built as the composite,
        // its own leading-pipe layout kept a pipe the reparse drops
        // (`...| // c⏎  A[]`), and the `&` spelling's indent shell read back one
        // level shallower — two fixed points for one program
        // (`tuple/rest_single_member_head_line_comment`).
        let dots_end = r.span.start + "...".len() as u32;
        let ty = self.transparent_value(self.view.ty(r.type_annotation));
        let type_start = ty.span().start;
        // The `...`→type head, the type-side twin of a spread's `...`→argument gap
        // ([`Self::build_spread_doc`]): an own-line directive freezes the element
        // type, and the directive keeps the line the author gave it.
        //
        // It is asked AHEAD of the ordinary emission below, which glues the gap's run
        // to the `...` itself — a delimiter's line, which tsv's placement floor reads
        // as inert. Pass 1 would print the frozen bytes under a welded directive and
        // pass 2 would read no freeze and normalize them: a silent loss with nothing
        // dropped and no gate firing. So the directive keeps its own line and the type
        // hangs below it through the uniform forced-continuation indent — the same
        // answer the spread's `...`, `keyof`'s operand and a named member's `label:`
        // give their own gaps, and the same divergence: prettier pulls the directive
        // onto the `...` line and honors it there anyway.
        //
        // Composite-transparent through [`Self::build_routed_child_doc`]: a Union /
        // Intersection operand declines the freeze and applies Rule A instead, since
        // the directive is ADJACENT to it — the composite's own leading run reaches
        // back across whitespace alone and claims it, so its first member freezes.
        // The head still owns the own-line emission, so the two can never both claim
        // one directive.
        //
        // An IN-SHELL directive ([`Self::paren_interior_routed_inner`]) takes the
        // same emission with the window widened to the paren-stripped inner's
        // start, so the whole leading run reaches the hang and the shell drops —
        // converging in ONE pass to the fixed point the bare authoring already
        // holds, which is the value-side spread's answer at this same delimiter.
        // Without it the shell's run was hoisted onto the `...` line and the freeze
        // it had just earned was inert on the next pass.
        let routed = if self.member_gap_frozen(dots_end, type_start) {
            Some((type_start, self.build_routed_child_doc(ty)))
        } else {
            self.paren_interior_routed_inner(ty).map(|inner| {
                (
                    inner.span().start,
                    self.build_routed_inner_doc(ty, inner, RoutedScope::Transparent),
                )
            })
        };
        if let Some((gap_end, value)) = routed {
            d.concat(&[
                d.text("..."),
                self.build_continuation_indent(dots_end, gap_end, value),
            ])
        } else {
            // Break a line comment so it can't swallow the rest-element type.
            let comments_doc = self.build_trailing_comments_hang_next(dots_end, type_start);
            d.concat(&[d.text("..."), comments_doc, self.build_type_doc(ty)])
        }
    }

    /// An optional tuple element: `T?`.
    pub(super) fn build_optional_type_doc(&self, o: &TSOptionalType) -> DocId {
        let d = self.d();
        // The optional element is the SOLE emitter of its operand shell's leading
        // line-comment run — no union-member relocation, no stripped-shell hang
        // upstream — so it takes the variant that keeps the run inside the parens
        // rather than the shared entry point, which declines it.
        let inner = self.build_optional_element_type_doc(
            self.view.ty(o.type_annotation),
            type_needs_parens_for_operator_operand,
        );
        let mut parts: DocBuf = smallvec![inner];
        // Comments in the element→`?` gap (`[T /* c */?]`) take the same
        // landing `build_named_tuple_member_doc` gives the label→`?` gap
        // (`[a /* c */?: T]`) — a gap no other emitter claims, so left
        // unclaimed it is a silent drop. The element's span end is the gap's left edge: a
        // parenthesized operand keeps its `TSType::Parenthesized` wrapper, so
        // the scan starts after the `)`, and an in-paren comment stays inside.
        // Only a *same-line block* comment can be here — the `?` is a
        // `[no LineTerminator here]` position, so the emitter's line-comment
        // branch is unreachable from this caller (`parse_tuple_element_inner`).
        self.push_modifier_marker_doc(&mut parts, self.view.ty(o.type_annotation).span().end, b'?');
        d.concat(&parts)
    }

    /// A named tuple member: `label: T`, `label?: T`.
    pub(super) fn build_named_tuple_member_doc(&self, n: &TSNamedTupleMember) -> DocId {
        let d = self.d();
        let mut parts = smallvec![self.identifier_name_doc(&n.label)];
        let label_end = n.label.span.end;
        let element_type = self.view.ty(n.element_type);
        let type_start = element_type.span().start;
        // Comments between label and `?` (e.g., `[a /* c */?: T]`)
        let after_modifier = if n.optional {
            self.push_modifier_marker_doc(&mut parts, label_end, b'?')
        } else {
            label_end
        };
        // Find `:` between label/`?` and type, skipping comments
        let after_colon = find_char_skipping_comments(
            self.source.as_bytes(),
            after_modifier as usize,
            type_start as usize,
            b':',
        )
        .map(|p| (p + 1) as u32); // +1 for after `:`
        // The whole `: element` tail, built before the label/`?`→`:` gap is
        // emitted so a line comment there can wrap it in the continuation
        // indent below.
        //
        // A format-ignore directive in the `:`→element gap freezes a
        // non-composite element type (`single_child_frozen`; a
        // union/intersection element declines and freezes via its own walk —
        // the union hang below already keeps its comments own-line). The
        // directive — alone on its line by the placement floor — keeps its own
        // line: the default emission below trails the first comment after `:`,
        // a placement that reads as inert on the second pass.
        // An IN-SHELL directive (`paren_interior_routed_inner`) takes the same
        // hang with the window widened to the paren-stripped inner's start, so the
        // shell's leading run reaches the emitter and the shell drops — converging
        // in one pass to the fixed point the bare authoring holds (and to prettier's
        // own form). Without it the run was hoisted onto the `label:` line, where
        // the placement floor reads it as inert and the next pass loses the freeze.
        let frozen_tail = after_colon.and_then(|after_colon| {
            let (gap_end, value_doc) = if self.single_child_frozen(after_colon, element_type) {
                (type_start, self.build_frozen_single_child_doc(element_type))
            } else {
                let inner = self.paren_interior_routed_inner(element_type)?;
                (
                    inner.span().start,
                    self.build_routed_inner_doc(element_type, inner, RoutedScope::Transparent),
                )
            };
            Some(self.build_keyword_hang_doc(":", after_colon, gap_end, value_doc))
        });
        let tail = frozen_tail.unwrap_or_else(|| {
            // Comments between `:` and the element type; a line comment breaks so it
            // can't swallow the type.
            let comments_doc = after_colon.map_or_else(
                || d.empty(),
                |after_colon| self.build_trailing_comments_hang_next(after_colon, type_start),
            );
            // A long union/intersection element hangs after `:` (redundant parens
            // stripped first); everything else stays inline after `: `.
            match self.unwrap_redundant_parens(element_type) {
                TSType::Union(u) => {
                    let type_doc = self.build_union_type_doc(u);
                    d.concat(&[
                        d.text(":"),
                        hang_after_operator(d, d.concat(&[comments_doc, type_doc])),
                    ])
                }
                TSType::Intersection(i) => d.concat(&[
                    d.text(": "),
                    comments_doc,
                    self.intersection_hanging_with_indent(i),
                ]),
                _ => d.concat(&[
                    d.text(": "),
                    comments_doc,
                    self.build_type_doc(element_type),
                ]),
            }
        });
        // Comments between label/`?` and `:` (e.g., `[b /* c */: T]`). A **line**
        // comment keeps the comment trailing the head and drops the whole
        // `: element` tail to a continuation line indented one level (the uniform
        // forced-continuation indent) — emitting the `:` inline after a `//` would
        // swallow it. A block comment stays in its authored gap, glued to the `:`,
        // which is prettier's form too. See conformance_prettier.md §Uniform
        // Forced-Continuation Indent.
        if let Some(colon_pos) = after_colon.map(|after_colon| after_colon - 1)
            && self.has_comments_to_emit_between(after_modifier, colon_pos)
        {
            if self.has_line_comments_between(after_modifier, colon_pos) {
                parts.push(self.build_continuation_indent(after_modifier, colon_pos, tail));
                return d.concat(&parts);
            }
            parts.push(self.build_comments_between(
                after_modifier,
                colon_pos,
                CommentSpacing::Leading,
            ));
        }
        parts.push(tail);
        d.concat(&parts)
    }
}
