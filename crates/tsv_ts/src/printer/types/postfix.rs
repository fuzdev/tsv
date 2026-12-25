// Array and indexed access types (`A[][]`, `A['k']['k']`), built down the whole postfix chain without a recursion per link.

use super::helpers::{
    TypeParenRule, type_needs_parens_for_array_element,
    type_needs_parens_for_indexed_access_object, unwrap_parenthesized,
};
use super::{CommentSpacing, Printer, TrailingBlock, UnionValueDoc, probe_type_build};
use crate::ast::{TSIndexedAccessType, TSType};
use crate::printer::comments::TrailingBlank;
use smallvec::{SmallVec, smallvec};
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// One level of [`Printer::build_postfix_type_doc`]'s chain, waiting for its element /
/// object: an array type's `[]` suffix, built ahead of its element, or an indexed access,
/// whose suffix is built after its object.
#[derive(Clone, Copy)]
enum PostfixLevel<'a> {
    Array(DocId),
    IndexedAccess(&'a TSIndexedAccessType),
}

/// What an array type's own arms make of it ([`Printer::array_type_head`]).
pub(super) enum ArrayTypeHead {
    /// One of the terminal arms built the whole type.
    Whole(DocId),
    /// The element is built through its required-pair seam, then `suffix` follows it.
    Element { suffix: DocId },
}

impl<'a> Printer<'a> {
    /// An array or indexed access type and the array and indexed access types down its
    /// element / object side (`A[][]`, `A['k']['k']`, mixed), built without recursing down
    /// that side: the chain's length is bounded only by `SPINE_LIMIT`, so a recursion per
    /// link would spend a frame per suffix — and its doc is ONE flat concat, the innermost
    /// head's doc and then each level's suffix, so no later walk of the doc recurses per
    /// link either.
    ///
    /// Each level is what the recursion through [`Self::build_type_doc`] built, in the same
    /// order: an array level settles its terminal arms ([`Self::array_type_head`]) and
    /// builds its `[]` suffix BEFORE its element, an indexed access level builds its suffix
    /// AFTER its object; a level whose element / object takes a pair, or is no postfix type,
    /// is the head, built whole. Its caller has taken `ts_type`'s fanout probe; every head
    /// down the chain takes its own here.
    ///
    /// Out of line, so its buffers stay off the frame of [`Self::build_type_doc_probed`],
    /// which every type's build recurses through.
    #[inline(never)]
    pub(super) fn build_postfix_type_doc(&self, ts_type: &TSType) -> DocId {
        let mut levels: SmallVec<[PostfixLevel<'_>; 4]> = SmallVec::new();
        let mut node = ts_type;
        let head_doc = loop {
            let (child, needs_parens): (&TSType, TypeParenRule) = match node {
                TSType::Array(arr) => match self.array_type_head(arr) {
                    ArrayTypeHead::Whole(doc) => break doc,
                    ArrayTypeHead::Element { suffix } => {
                        levels.push(PostfixLevel::Array(suffix));
                        (
                            self.view.ty(arr.element_type),
                            type_needs_parens_for_array_element,
                        )
                    }
                },
                TSType::IndexedAccess(i) => {
                    levels.push(PostfixLevel::IndexedAccess(i));
                    // A comment-free parenthesized union OBJECT expands its parens when it
                    // breaks (`(⏎\t| A⏎\t| B⏎)[K]`); any other object keeps the existing
                    // layout. See the shared `build_expanded_parenthesized_union_opt`.
                    if let Some(doc) =
                        self.build_expanded_parenthesized_union_opt(self.view.ty(i.object_type))
                    {
                        break doc;
                    }
                    (
                        self.view.ty(i.object_type),
                        type_needs_parens_for_indexed_access_object,
                    )
                }
                _ => break self.build_type_doc_probed(node),
            };
            // a required pair builds the child whole (`build_required_paren_pair_doc`); a
            // bare child descends the chain
            if needs_parens(self, child) {
                break self.build_required_paren_pair_doc(child);
            }
            probe_type_build(child);
            node = child;
        };
        let mut parts: DocBuf = smallvec![head_doc];
        for level in levels.iter().rev() {
            match *level {
                PostfixLevel::Array(suffix) => parts.push(suffix),
                PostfixLevel::IndexedAccess(i) => self.push_indexed_access_suffix(&mut parts, i),
            }
        }
        self.d().concat(&parts)
    }

    /// Everything an indexed access type prints after its object's doc — the
    /// object→`[` gap, the bracketed index and the index→`]` gap — pushed onto `parts`,
    /// which already ends with that doc ([`Self::build_postfix_type_doc`]).
    fn push_indexed_access_suffix(&self, parts: &mut DocBuf, i: &TSIndexedAccessType) {
        let d = self.d();
        // A transparent one-member composite index is its member here, the `|`
        // dropped and its head gap folded into the `[`→index gap
        // ([`Self::transparent_value`]).
        let index_type = self.transparent_value(self.view.ty(i.index_type));
        let index_type_start = index_type.span().start;
        let bracket_area_start = self.view.ty(i.object_type).span().end;
        // The access `[`, located outside comments so a `[` glyph inside a
        // comment before it (`A /* [ */[K]`) isn't mistaken for the bracket.
        let bracket_open =
            self.find_char_outside_comments(bracket_area_start, index_type_start, b'[');
        // Comments in the object→`[` gap (`A /* c */[K]`) trail the object
        // in place; comments in the `[`→index gap (`A[/* c */ K]`) lead the
        // index — both preserved where the user placed them.
        //
        // The object→`[` gap can hold only a single-line block: a type's index
        // suffix may not follow a line break, so a `//` (or a multiline block)
        // there means the source never parsed as an indexed access at all
        // (`type X = A // c⏎[K];` is `type X = A;` plus an `ArrayExpression`
        // statement). Hence the plain inline run — no break to keep a comment
        // from swallowing the `[`. The `[`→index gap below, which *can* hold a
        // line comment, takes the hanging emitter instead.
        let object_comments = bracket_open.and_then(|bp| {
            debug_assert!(
                !self.has_line_comments_between(bracket_area_start, bp),
                "a line comment before `[` means this never parsed as an indexed access"
            );
            self.build_inline_comments_between_doc_opt(bracket_area_start, bp)
        });
        // An alone-on-line format-ignore directive in the `[`→index gap stays
        // OWN-LINE inside the brackets — the trailing-hang emitter below would
        // glue it to the `[` (`[// prettier-ignore`), an inert placement that
        // loses the freeze on the second pass — and freezes a non-composite
        // index verbatim (`single_child_frozen`; a composite index declines and
        // freezes via its own leading-run walk). The brackets expand around the
        // run: `A[⏎⇥// prettier-ignore⏎⇥K⏎]`.
        if let Some(bp) = bracket_open
            && self.member_gap_frozen(bp + 1, index_type_start)
        {
            let index_doc = self.build_routed_child_doc(index_type);
            if let Some(c) = object_comments {
                parts.push(c);
            }
            parts.push(d.text("["));
            self.append_keyword_value_line_comments(parts, bp + 1, index_type_start, index_doc);
            // Comments in the index→`]` gap trail the index line (a line
            // comment rides `line_suffix`, flushing before the `]`'s
            // hardline) — this route claims the whole bracket interior, so
            // nothing here may go unemitted.
            //
            // `indent`, because this route already expanded the brackets and put
            // the index one level in: a second comment in the run takes its own
            // line and belongs in that same interior column, not out at the `[`'s.
            // Inert for the run's first comment, which trails the index's line.
            let mut gap: DocBuf = DocBuf::new();
            self.push_trailing_comments_in_range(&mut gap, index_type.span().end, i.span.end);
            if !gap.is_empty() {
                parts.push(d.indent(d.concat(&gap)));
            }
            parts.push(d.hardline());
            parts.push(d.text("]"));
            return;
        }
        // A line comment (or multiline block) in the `[`→index gap breaks the
        // index onto its own line so a `//` can't swallow it
        // (indexed_access_line_comment). A single-line block comment (own-line,
        // trailing, or glued) collapses the index inline (`A[/* c */ K]`);
        // prettier relocates the comment out before `[` (`A /* c */[K]`) — see
        // indexed_access_own_line_block_comment.
        // Built lazily: the expanding-union arm below carries the gap inside the
        // union's hang and never emits it here.
        //
        // The window is the shared keyword→value one
        // ([`Self::keyword_value_stripped_paren_hang`]), not the index's own span
        // start: a redundant paren SHELL around the index puts its `(` there, so a
        // window ending at it is EMPTY and the gate saw nothing at all. The shell
        // then laid its own run out — at its own indent, which the reparse, finding
        // the comment in this gap with the shell gone, re-lays. Reading the hang's
        // `value_start` gives the gate the run either authoring wrote, and the value
        // is built from the substituted inner under the shell's claim + lift
        // ([`Self::with_stripped_shell_value`]) so the run is emitted once and the
        // shell's trailing gap travels out past the index. Both are no-ops where
        // nothing stripped, which is every bare authoring.
        //
        // The gate itself is the keyword→value pair: a comment that forces its own
        // line, OR a block run the author BROKE AFTER holding a multi-line block
        // ([`Self::broke_after_run_holds_multiline_block`]) — the half
        // `comments_force_own_line_between`, reading each comment against its own
        // neighbour, answers no for (`[/* a⏎b */ /* c */⏎K]`). A **routed** head (an
        // alone-on-line directive inside the shell) keeps the existing paths: the
        // freeze is `member_gap_frozen`'s above, and this seam owes it nothing.
        let hang = self.keyword_value_stripped_paren_hang(index_type);
        let index_hangs = !hang.routed
            && bracket_open.is_some_and(|bp| {
                self.comments_force_own_line_between(bp + 1, hang.value_start)
                    || self.broke_after_run_holds_multiline_block(bp + 1, hang.value_start)
            });
        let index_comments = || {
            bracket_open.map(|bp| {
                if index_hangs {
                    self.build_trailing_comments_hang_next(bp + 1, hang.value_start)
                } else {
                    self.build_comments_between(bp + 1, index_type_start, CommentSpacing::Trailing)
                }
            })
        };
        // A comment-free union INDEX expands the bracket when it breaks:
        // `Foo[⏎\t| A⏎\t| B]` — the `]` hugs the last member (prettier's
        // `printUnionType` indent branch, `group(indent([softline, printed]))`,
        // with no trailing softline). The brackets are the delimiter, so a
        // parenthesized index union is unwrapped first — its (redundant) parens
        // strip and the bare union expands, matching prettier (the object arm
        // unwraps the same way). A comment anywhere in the `[`…`]` region keeps
        // the existing hang layout so comment placement is untouched. See
        // `type_param_fits_rhs_long`.
        //
        // The `[`→index gap is this seam's: a union index routes through
        // `build_union_value_doc` on it, so a block run glued to its first member
        // is handed in — declining the hug and landing after the pipe once the
        // index breaks (`T[⏎| /* c */ {…}⏎| null]`,
        // `union_hug_gap_block_comment_container`) — and any other run leads the
        // union inside the expanded bracket. The seam's glue answer decides the
        // expansion, so a run in the gap never welds `/* c */ | {` onto the `[`.
        // The union→`]` gap keeps the hang layout below when it holds a comment —
        // measured from the UNION's end, since a paren shell the arm strips holds
        // its trailing gap inside `index_type`'s span, where a `]`-gap window
        // cannot see it (the shell's leading gap rides `prepend_rhs_comments`).
        let index_inner = unwrap_parenthesized(self.view, index_type);
        let (index_doc, index_comments) = match (index_inner, bracket_open) {
            (TSType::Union(u), Some(bp))
                if !self.union_seam_hugs(bp + 1, u)
                    && !self.has_comments_to_emit_between(u.span.end, i.span.end) =>
            {
                let UnionValueDoc {
                    doc, run_handed, ..
                } = self.build_union_value_doc(bp + 1, u);
                let hung = if run_handed {
                    doc
                } else {
                    self.prepend_rhs_comments(doc, bp + 1, u.span.start)
                };
                (d.group(d.indent(d.concat(&[d.softline(), hung]))), None)
            }
            _ => {
                // Under the hang, the claim + lift pair the stripped shell owes
                // (a no-op on every bare authoring — `value_type` is then the index
                // itself and `claimed_shell` is `None`). Type position, so a
                // trailing block lifted out of the shell trails the index inline
                // inside the brackets.
                let doc = if index_hangs {
                    self.with_stripped_shell_value(
                        hang.claimed_shell,
                        index_type,
                        hang.value_type,
                        TrailingBlock::Inline,
                        || self.build_type_doc(hang.value_type),
                    )
                } else {
                    self.build_type_doc(index_type)
                };
                (doc, index_comments())
            }
        };
        if let Some(c) = object_comments {
            parts.push(c);
        }
        parts.push(d.text("["));
        // Comments in the index→`]` gap trail the index and STAY INSIDE the
        // brackets — the treatment every other bracketed type region already
        // gives its own trailing gap (a type literal's `}`, a type-argument
        // list's `>`, a tuple's `]`, a function type's `)`, and the retained
        // paren shell), so the construct answers the question one way. A
        // **line** comment there runs to end of line, so the `]` cannot follow
        // it: the brackets open, the index sits one level in, and the run
        // takes that same interior column. Letting the comment ride out to
        // end-of-line instead would re-bind it from the index to the whole
        // statement and land it on a line that may already hold one, where
        // the two weld irreversibly — see
        // [conformance_prettier_ts_comments.md](../../../../../docs/conformance_prettier_ts_comments.md)
        // §Comment relocation. The expanding-union index layout is
        // comment-gated, so it never carries one of these.
        let gap_start = index_type.span().end;
        if self.has_line_comments_between(gap_start, i.span.end) {
            let mut inner: DocBuf = DocBuf::new();
            if let Some(c) = index_comments {
                inner.push(c);
            }
            inner.push(index_doc);
            // The author BLANK above an own-line comment in that run survives, as
            // it does in the retained paren shell's gap
            // ([`Self::build_open_paren_shell_doc`]): the run stays inside the
            // brackets it was written in, and [`TrailingBlank`] is a question about
            // the run's destination. The two shapes are one claim — the
            // `type_suffix_trailing_comment_run` divergence pairs them.
            self.push_trailing_comments_in_range_blank(
                &mut inner,
                gap_start,
                i.span.end,
                TrailingBlank::Keep,
            );
            parts.push(d.indent_hardline(d.concat(&inner)));
            parts.push(d.hardline());
        } else {
            if let Some(c) = index_comments {
                parts.push(c);
            }
            parts.push(index_doc);
            self.push_trailing_comments_in_range(parts, gap_start, i.span.end);
        }
        parts.push(d.text("]"));
    }
}
