// Union and intersection type printing for TypeScript
//
// Handles:
// - Union types: `A | B | C`
// - Intersection types: `A & B & C`
// - Comment handling between type members
//
// ## Module Organization
//
// - `mod.rs` - shared types and the member-pair helpers
// - `members.rs` - union member docs: leading and separator comment runs, per-member Doc building
// - `member_shells.rs` - member shell runs: hoisted and transparent-head shells, pair layout
// - `union.rs` - union type docs: flat and broken layouts, seam-facing entry points
// - `queries.rs` - hug decisions and comment-presence predicates
// - `intersection.rs` - intersection type docs: layouts, line-comment variants, first-member hoisting

mod intersection;
mod member_shells;
mod members;
mod queries;
mod union;

use super::Printer;
use super::helpers::{
    TypeParenRule, outermost_paren, type_needs_parens_in_union_or_intersection,
    unwrap_parenthesized,
};
use crate::ast::AstView;
use crate::ast::{TSParenthesizedType, TSType};
use crate::printer::CommentVec;
use tsv_lang::Span;
use tsv_lang::doc::DocBuf;
use tsv_lang::doc::arena::DocId;

/// The union VALUE doc an operator seam prints, from
/// [`Printer::build_union_value_doc`] — the doc together with the two facts the seam's
/// own layout must agree with.
pub(in crate::printer) struct UnionValueDoc {
    pub doc: DocId,
    /// Whether the gap's glued leading run was handed INTO the union (the union prints
    /// it, after the pipe its broken layout synthesizes); the seam emits the gap's
    /// comments itself ONLY when this is `false` (docs/comments.md hazard 3).
    pub run_handed: bool,
    /// Whether the SEAM keeps its operator or delimiter glued to the union — `: { … } |
    /// null`, `Foo<{ … } | null>` — the answer every seam's own layout must agree with.
    /// Holds when `doc` prints hugged AND the seam's gap holds no block comment at all:
    /// the union's own join declines only for a block GLUED to its first member
    /// ([`Printer::union_prints_hugged_with`]), but a block the author separated from
    /// the member (`: /* c */⏎{ … } | null`) must still take the seam's non-hug layout,
    /// whose emitter keeps the run on its own line — the hug arm would glue it onto the
    /// member, which the next pass reads as the glued spelling and declines (F1). Under
    /// the non-hug layout the run leads a union that still hugs below it, the one form
    /// both spellings reach. A SINGLE-member union is its member, so only a separated
    /// block declines there ([`Printer::union_seam_hugs`]).
    pub hugged: bool,
}

/// What stands AHEAD of a union, for the hug question ([`Printer::union_prints_hugged_with`]):
/// a block comment glued to the first member sits in the enclosing seam's gap, outside
/// `union.span`, and whether the union may keep hugging behind it is a fact about that
/// seam, which the union cannot read off its own span.
#[derive(Clone, Copy)]
enum UnionLeadingGap {
    /// An enclosing SEAM whose gap runs from `gap_start` (just past its operator or
    /// opening delimiter) to the first member: the value seams (the alias `=`, the
    /// annotation `:`, the function-type `=>`, the mapped-type value), the containers (a
    /// type argument's `<`, a tuple's or indexed access's `[`, a paren shell's `(`), and
    /// the keywords (`as` / `satisfies`, a type parameter's `extends` / `=`, a
    /// conditional's `extends` / `?` / `:`, a mapped `in`). A block comment GLUED to the
    /// first member — ending on the member's line, whether the seam broke ahead of it or
    /// not, and whether handed in from the seam's gap ([`Printer::build_union_value_doc`],
    /// `handed`) or authored around the union's leading pipe (`| /* c */ { … }`,
    /// `/* c */ | { … }`) — declines the hug ([`Printer::union_prints_hugged_with`]):
    /// prettier's own rule, the comment binds to the first member and
    /// `types.some((t) => hasComment(t))` bails. A block the author separated from the
    /// member (`/* c */⏎{ … }`) binds to the union instead and leaves the hug intact; the
    /// seam's non-hug layout then carries it on its own line ([`UnionValueDoc::hugged`]).
    /// One rule at every seam, so each spelling is one fixed point
    /// (`union_hug_gap_block_comment` and its `_container` / `_cast` / `_keyword`
    /// siblings).
    Seam { gap_start: u32, handed: Option<u32> },
    /// A PARENT starts where the union does — the type predicate's annotation at `is`,
    /// a conditional's CHECK type: prettier binds a block glued ahead of the union to
    /// that parent, not to the member, so the union answers the hug from its own span
    /// alone and keeps hugging behind it (`union_hug_gap_block_comment`'s `is` control,
    /// the `_keyword` sibling's check type).
    Parent,
}

/// What [`Printer::build_intersection_member_body_doc`] hands back for one continuation
/// member — three answers its caller's loop needs and cannot re-derive, named because a
/// bare tuple of them reads as three unrelated values at the call site.
struct IntersectionMemberBody {
    /// The member's doc parts: leading comments, the member, the trailing comments and `&`.
    parts: DocBuf,
    /// Whether a leading run went in carrying a **breakable** separator — a `line` only an
    /// enclosing group can decide, which an object-adjacent boundary supplies none of.
    run_breaks: bool,
    /// The member's lifted trailing run, held for the boundary that FOLLOWS it — the only
    /// place it can be queued at the indent it will flush at
    /// ([`Printer::push_hoisted_member_doc`]). `None` for a member that took no hoist, and
    /// for the LAST member, which has no boundary after it.
    held_run: Option<DocId>,
}

/// Which own-line test a member's stripped-shell leading run is graded by — prettier's own
/// asymmetry, and a fact about WHICH of its handlers answers the position rather than a
/// choice of ours ([`Printer::member_shell_run_keeps_its_line`]).
#[derive(Clone, Copy, PartialEq)]
enum ShellRunOwnLine {
    /// `handleUnionTypeComments` — it binds every in-union comment to the PRECEDING member
    /// and prints an own-line one above the `| `, and its own-line test reads BACKWARDS
    /// only (`hasNewline(text, locStart(comment), { backwards: true })`,
    /// [`Printer::is_own_line_comment`]). A union's LATER member, the only position with a
    /// preceding member to bind to.
    PrecedingMember,
    /// `printLeadingComment`, whose hardline wants a newline on BOTH sides
    /// ([`Printer::block_comment_isolated_own_line`]). Every INTERSECTION member — no
    /// union handler fires there — and a union's FIRST member, which has no preceding
    /// member for the handler to bind to, so it falls to the leading rule like any other
    /// value. Measured at all three: `B | (⏎/* c */ C)` hoists, while `B & (⏎/* c */ C)`
    /// and `(⏎/* c */ C) | B` collapse, each agreeing with its own shell-free authoring.
    LeadingComment,
}

/// An intersection member's own stripped-shell leading run, at the seam where the MEMBER
/// GAP owns it rather than the shell ([`Printer::intersection_member_shell_run`]).
///
/// Two sinks, because the run straddles the boundary separator, and `claim` is the region
/// both halves came out of — what the shell's own emitters stand down under
/// ([`Printer::with_claimed_shell_leading_run`]).
///
/// ⚠️ **No loop reads these fields.** Three parts, each of which is a DROP, a REORDER or a
/// DOUBLE-PRINT if taken alone, so they are placed by exactly two seams that pair them with
/// the thing that makes each safe: [`Printer::push_member_shell_run_boundary`] (the pull
/// and the hardline it obliges) and [`Printer::push_member_shell_run_body`] (the run and
/// the claim). The compact and forced-multiline loops are twins and both take the same two
/// calls — the shape [`Printer::push_hoisted_member_doc`] is built around, for the same
/// reason it gives.
struct MemberShellRun {
    /// A `//` the author left on the BOUNDARY's own line, inside a shell that strips: the
    /// `&` is what that line becomes, so the comment keeps it. `None` at every other
    /// spelling, including a shell whose own `(` opens a line of its own — there the
    /// comment's line is the MEMBER's, and pulling it up would be a relocation.
    boundary_line: Option<DocId>,
    /// The rest of the run, at the member's own gap.
    rest: DocBuf,
    /// The whole region — the claim the member doc is built under.
    claim: Span,
}

/// What the per-boundary loop has already resolved about ONE continuation member, before
/// it can choose that member's separator ([`Printer::intersection_member_facts`]).
///
/// Bundled because the two loops are TWINS — the compact, width-decided one and the
/// forced-multiline one — and each of these is a fact a boundary rule reads. A fact
/// resolved at one loop and not the other is how a single authoring reaches two fixed
/// points depending on whether some unrelated gap happened to carry an isolated comment,
/// which is the standing hazard this module keeps paying for. Resolved once, for both.
///
/// Each is also an answer the loop needs for its OWN decision, so threading them to the
/// body builder rather than letting it re-derive them saves a second byte scan and a
/// second comment search over a range the loop has just walked.
struct IntersectionMemberFacts {
    /// `list_member_frozen` — Rule A, also feeding the loop's must-break tracking.
    frozen: bool,
    /// The `&` this member follows. `None` both where the whole intersection is
    /// comment-free — nothing bounded by it can have anything to place — and where the
    /// byte is not there to find.
    separator: Option<u32>,
    /// The member's own stripped-shell leading run, where the MEMBER GAP owns it
    /// ([`MemberShellRun`]).
    shell_run: Option<MemberShellRun>,
}

/// Who emits an intersection's leading-`&` gap run (`[span.start, first.start)`) — the
/// print-once seam between the leading-gap line-comment route and the body builders it
/// delegates to. Exactly one of the two prints the run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LeadingGap {
    /// The body builder emits it (the ordinary route): its own block-only extraction,
    /// `& /* c */ A & B`.
    Emit,
    /// The leading-gap route already emitted the WHOLE run (blocks and lines, in source
    /// order) ahead of the body, so the body must not emit it again — that would
    /// double-print the gap's blocks (docs/comments.md hazard 3).
    Claimed,
}

/// An intersection's first-member leading run, and how the body must then be built — the
/// shared answer for the two routes that own the leading-`&` gap and emit it themselves
/// ([`Printer::build_intersection_leading_gap_line_comment_doc`] and the hoist inside
/// [`Printer::build_intersection_type_doc`]).
///
/// Two shapes reach it, disjoint by construction because
/// [`Printer::head_stripped_paren_shell`] returns the node it was asked about only for the
/// one shape its last arm names (a transparent composite under a shell run, where the
/// enclosing claim spans both halves and this route stands down on `head_region_claimed`)
/// — the shell **is** the member
/// ([`Printer::intersection_first_member_hoist_comments`]), or it sits one link **inside**
/// it (`(⏎// c⏎A)[] & B`). They differ only in WHICH span the
/// claim covers; the body answers both the same way, because "this shell's leading run is
/// already emitted" is the whole of what either has to say. The first shape's member is
/// still paren-STRIPPED — but by the ordinary hoist, which strips it for its TRAILING run
/// and holds that run for the boundary that follows, so this type carries no verdict of
/// its own about the parens.
///
/// ⚠️ Both shapes must be answered at BOTH routes. Answered at only one, the sibling left
/// the edge shell printing its run at whatever indent it was built at, welded onto the
/// block the gap had already emitted — the same defect, one route over.
struct IntersectionHeadRun<'c> {
    /// The comments this route emits ahead of the body, in source order. Empty when
    /// neither shape applies (or the first member is frozen, whose shell comments ride
    /// inside its verbatim slice).
    run: CommentVec<'c>,
    /// The shell whose own copy of `run` must stand down while the body builds — the
    /// member's own for the hoist shape, the leading-EDGE one for the other. `None`
    /// exactly when `run` is empty.
    claimed_shell: Option<Span>,
}

/// Member-parens predicate for a union/intersection with `member_count` members.
///
/// A single-member union/intersection collapses to its member (Prettier drops
/// single-element union/intersection nodes in postprocess), so the lone member prints
/// in the union's own position and needs no precedence parens of its own — any required
/// parens come from the union's parent context, applied one level up. 2+ members use the
/// normal `|`/`&` precedence rule.
pub(super) fn union_member_parens(member_count: usize) -> TypeParenRule {
    if member_count == 1 {
        |_, _| false
    } else {
        type_needs_parens_in_union_or_intersection
    }
}

/// Whether a parenthesized union member is a pure paren-union (`(A | B)`), the
/// one paren shape that needs the extra per-member offset. Its layout comes from
/// `build_parenthesized_union_doc`, which puts `(`/`)` on their own lines at the
/// bare member indent — one level too shallow once the `| ` prefix is accounted
/// for. Every other parenthesized member already closes at the right level:
/// object-trailing intersections (`(A & { … })`) double-indent their body via
/// `build_parenthesized_intersection_trailing_object_doc`, and function /
/// constructor / conditional parens let their inner type supply the indent and
/// ride the closing `)` on the inner's last line (`) => void)`).
fn is_paren_union_member(view: AstView<'_>, ts_type: &TSType) -> bool {
    matches!(unwrap_parenthesized(view, ts_type), TSType::Union(_))
}

/// Which composite's member seam a lifted trailing run is being asked about. The two
/// containers differ in two ways that both bear on the hoist, so they are named once rather
/// than passed as a pair of bare flags:
///
/// - **which paren arms EXPAND** — the trailing-object alignment is gated on
///   `DefaultParenIndent::Nested` inside `Printer::build_type_doc_maybe_parens_impl`, so
///   `(A & { … })` reaches `build_parenthesized_intersection_trailing_object_doc`'s aligned
///   `})` closer from a UNION member and the bare flat wrapper from an INTERSECTION member,
///   whose level comes from the `& `-line indent ([`Printer::member_seam_trailing_shell`]);
/// - **what sits between the member and the run** — nothing in a union, where the run still
///   trails the member on its own line, but a `" &"` in an intersection, whose loop emits
///   the separator before placing the run. An INLINE comment cannot cross that: it renders
///   where it is queued. So a union hoists its run whole and an intersection SPLITS it at
///   the first `//`, handing the inline prefix back to the member
///   ([`Printer::intersection_hoisted_run_split`]).
#[derive(Clone, Copy, PartialEq)]
enum MemberSeam {
    /// A UNION member: `| ` opens the member's line and the run trails it.
    Union,
    /// An INTERSECTION member: the `&` is emitted between the member and the run.
    Intersection,
}

/// Which paren layout a union / intersection member's pair prints — the three-way routing
/// [`Printer::build_union_member_offset_doc`] takes, named once because
/// [`Printer::member_seam_trailing_shell`] has to agree with it. An EXPANDING pair owns the
/// shell's trailing gap and prints its run at its own interior indent; a flat one leaves the
/// run at the member seam. Spelled twice, this is exactly the pair that drifts — a third
/// expanding arm would have to be learned by the builder AND the hoist gate, and a gate
/// wider than the layout answering it is a DROPPED comment
/// ([`comments.md`](../../../../docs/comments.md) hazard 4).
#[derive(Clone, Copy, PartialEq)]
enum MemberPairLayout {
    /// No pair at all — `member_parens` says this member needs none, so any shell it
    /// carries is redundant and strips.
    None,
    /// The bare `("(", inner, ")")` wrapper: both delimiters ride the inner type's own
    /// first and last lines, however far the inner itself breaks.
    Flat,
    /// `build_parenthesized_union_doc` — `(` and `)` take their own lines around the inner
    /// union's members. EXPANDS.
    ParenUnion,
    /// `build_parenthesized_intersection_trailing_object_doc` — the aligned `})` closer.
    /// EXPANDS. Gated on `DefaultParenIndent::Nested`, so a UNION member only
    /// ([`MemberSeam`]).
    AlignedObject,
}

impl MemberPairLayout {
    /// Whether the pair opens over hardlines, and so OWNS the shell's trailing gap rather
    /// than leaving its run to the member seam.
    fn expands(self) -> bool {
        matches!(self, Self::ParenUnion | Self::AlignedObject)
    }
}

/// The **redundant** paren shell of a union / intersection member: the pair the comment-free
/// rule strips (`(b)` → `b`). `None` both for a member whose parens the precedence rule
/// REQUIRES (`(a | b) | c`, a function / conditional operand) and for a member that carries
/// no shell at all.
///
/// The LEADING side's opening, and only that side's. A leading `//` inside a required pair
/// stays where the author wrote it — the pair OPENS over hardlines to hold it
/// ([`Printer::build_open_required_paren_doc`]) — so only a pair that strips can hoist one
/// out ahead of the `| `. The TRAILING side asks a different question and reads
/// [`Printer::member_seam_trailing_shell`] instead: a trailing run lifts out of a REQUIRED
/// pair too, so what decides its home is the printed pair's SHAPE, not its redundancy.
fn redundant_member_shell<'t>(p: &Printer<'_>, t: &'t TSType) -> Option<&'t TSParenthesizedType> {
    if type_needs_parens_in_union_or_intersection(p, t) {
        return None;
    }
    outermost_paren(t)
}
