// Reading through what does not print: redundant parens, and unions or intersections of a single member.

use super::Printer;
use crate::ast::{TSType, TyId};

impl<'a> Printer<'a> {
    /// Unwrap redundant, comment-free `TSParenthesizedType` layers — and comment-free
    /// **one-member** union / intersection nodes — to find the effective inner type for a
    /// layout decision. Parens around a union / intersection in type-alias-RHS, cast
    /// (`as` / `satisfies`), return-type, and type-member positions are redundant —
    /// prettier strips them — so a `(union)` / `(intersection)` should get the same break
    /// layout as the bare form (leading `| ` for unions, hanging indent for intersections)
    /// rather than hanging inline. Stops at a paren that carries comments — those are
    /// preserved in place by `build_parenthesized_type_unwrap_doc`.
    ///
    /// A one-member composite (`| A`, `& A`) is the same question one node deeper: prettier
    /// drops the node in postprocess, so the member prints in the composite's position and
    /// the enclosing seam must lay it out as the BARE member — a lone `TSTypeReference`
    /// otherwise reads as a hugging union (`union_hug_shape`) and glues over-width at `=`
    /// where the bare reference breaks after it, a sole type argument breaks inside the
    /// `<>` where the bare one breaks after `=`, and a `keyof` operand keeps a paren shell
    /// the bare member never needed — each a two-pass F1 break, since pass 2 reads the
    /// pipe-less output as the bare member (`union_single_member_collapse_long`). The
    /// composite's own builder already collapses to the member's doc, so a seam that asks
    /// this and builds from the answer prints exactly what the bare authoring does. Unlike
    /// the paren rule the peel does NOT stop at a commented head gap: a comment between the
    /// operator and the sole member is the ENCLOSING gap's once the operator is dropped,
    /// and the head-region descent ([`Self::head_stripped_paren_shell`]'s composite links)
    /// widens the seam's window over it and claims it, so the seam's own emitter prints the
    /// run and the composite's stands down. A frozen head is the one stop
    /// ([`Self::sole_member_peels`]).
    pub(in crate::printer) fn unwrap_redundant_parens<'t>(&self, ty: &'t TSType) -> &'t TSType
    where
        'a: 't,
    {
        match ty {
            TSType::Parenthesized(p) if self.paren_inner_comment_flags(p) == (false, false) => {
                self.unwrap_redundant_parens(self.view.ty(p.type_annotation))
            }
            other => match self.transparent_sole_member(other) {
                Some(member) => self.unwrap_redundant_parens(member),
                None => other,
            },
        }
    }

    /// `ty` with every transparent one-member composite layer peeled
    /// ([`Self::transparent_sole_member`], repeated) — the node a seam lays out and
    /// builds where the source spelled `| A`. Parens are NOT peeled: a shell is its own
    /// emitter ([`Self::unwrap_redundant_parens`] is the layout-decision peel that also
    /// crosses comment-free shells).
    pub(in crate::printer) fn transparent_value<'t>(&self, ty: &'t TSType) -> &'t TSType
    where
        'a: 't,
    {
        let mut ty = ty;
        loop {
            if let Some(member) = self.transparent_sole_member(ty) {
                ty = member;
            } else if let TSType::Parenthesized(p) = ty
                && self.paren_inner_comment_flags(p) == (false, false)
                && self.shell_wraps_transparent_composite(self.view.ty(p.type_annotation))
            {
                // A comment-free shell around a transparent composite (`: (|⏎/* c */⏎A)`)
                // is redundant around the member it prints as, and left on it hid the
                // composite's head gap from the seam: the seam laid the member out bare
                // while the shell's doc printed the run by the composite's rules — the
                // very two-pass break the peel above closes. The shell's own gaps hold
                // nothing, so nothing is lost with it.
                ty = self.view.ty(p.type_annotation);
            } else {
                return ty;
            }
        }
    }

    /// Whether `ty`, through comment-free paren layers, is a transparent one-member
    /// composite — the test for peeling such a layer in [`Self::transparent_value`].
    fn shell_wraps_transparent_composite(&self, ty: &TSType) -> bool {
        match ty {
            TSType::Parenthesized(p) => {
                self.paren_inner_comment_flags(p) == (false, false)
                    && self.shell_wraps_transparent_composite(self.view.ty(p.type_annotation))
            }
            other => self.transparent_sole_member(other).is_some(),
        }
    }

    /// The sole member a one-member union / intersection prints as — `None` for anything
    /// else, a frozen head included ([`Self::sole_member_peels`]).
    ///
    /// Inlined at each ask: for a type that is no union or intersection the answer is the
    /// kind test alone, which a call would only wrap.
    #[expect(
        clippy::inline_always,
        reason = "a kind test unless the type is a composite: a call would only wrap it"
    )]
    #[inline(always)]
    pub(super) fn transparent_sole_member<'t>(&self, ty: &'t TSType) -> Option<&'t TSType>
    where
        'a: 't,
    {
        match ty {
            TSType::Union(u)
                if self.sole_member_peels(u.span.start, self.view.ty_list(u.types)) =>
            {
                Some(self.view.ty(self.view.ty_list(u.types)[0]))
            }
            TSType::Intersection(i)
                if self.sole_member_peels(i.span.start, self.view.ty_list(i.types)) =>
            {
                Some(self.view.ty(self.view.ty_list(i.types)[0]))
            }
            _ => None,
        }
    }

    /// The one-member arm of [`Self::unwrap_redundant_parens`]: `types` is a single member
    /// and no format-ignore directive in the composite's head gap freezes it — a frozen
    /// sole member is the composite's own verbatim slice, `|` included
    /// (`union_prettier_ignore_single_member`), so the seam must keep seeing the composite.
    pub(super) fn sole_member_peels(&self, head: u32, types: &[TyId]) -> bool {
        types.len() == 1 && self.composite_leading_run_freeze(head, types).is_none()
    }

    /// The node a type effectively renders as once a redundant paren shell carrying
    /// only *leading* comments is stripped — so the **enclosing gap** owns those
    /// comments rather than the paren.
    ///
    /// Where the shell is redundant (prettier strips it too), its leading comments are
    /// physically in the enclosing construct's own gap — a type-argument list's
    /// `<`→first-argument gap, a function type's `=>`→return gap — and that gap's
    /// emitter is what knows the construct's layout: the list's delimiter-line prefix,
    /// the return's continuation hang. Handing it the **unwrapped** node is what makes
    /// the two agree, because `build_parenthesized_type_unwrap_doc` (and
    /// `build_type_doc_for_type_arg`'s `Parenthesized` arm) emit those same comments —
    /// leaving the shell on would print them twice. Ownership of a gap is one
    /// emitter's, never two ([`comments.md`](../../../../docs/comments.md) hazard 3).
    ///
    /// A shell with **trailing** comments keeps its shell: those sit *after* the type,
    /// a gap the enclosing construct does not emit, so the paren doc must stay their
    /// emitter. Nested shells peel while each is leading-only.
    ///
    /// This is what makes the two authorings of one comment agree — `f() => // c⏎T`
    /// and `f() => (// c⏎T)` reach one fixed point instead of two, which is the
    /// `unformatted_ours_*` variants' whole claim.
    pub(super) fn leading_paren_unwrapped<'t>(&self, ty: &'t TSType) -> &'t TSType
    where
        'a: 't,
    {
        match ty {
            TSType::Parenthesized(p) if self.paren_inner_comment_flags(p).1 => ty,
            TSType::Parenthesized(p) => {
                self.leading_paren_unwrapped(self.view.ty(p.type_annotation))
            }
            other => other,
        }
    }
}
