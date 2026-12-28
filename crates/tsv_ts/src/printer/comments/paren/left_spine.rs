// Left-spine hoisting: the shell runs hoisted ahead of an expression's whole doc, the spine walk,
// and the claims over it.

use super::super::Printer;
use super::{
    HoistedLeftSpine, LeftSpineClaim, LeftSpineStep, LeftSpineSteps, left_side_child,
    left_side_child_is_parenthesized, left_spine_has_no_shell, left_spine_shell_is_comment_free,
    printed_left_spine_step,
};
use crate::ast;
use crate::parser::is_jsdoc_type_cast_comment;
use crate::printer::ParenContext;
use crate::printer::chain::{chain_paren_leading_gap, tag_paren_leading_start};
use tsv_lang::Span;
use tsv_lang::doc::arena::DocId;
use tsv_lang::source_scan::{has_newline_after_position, has_newline_before_position};

impl<'a> Printer<'a> {
    /// The expression's left-side child whose stripped shell's run the printer HOISTS
    /// ahead of the expression's whole doc — prettier's `getLeftSide` ([`left_side_child`])
    /// minus the nodes whose pair RETAINS its leading run, where nothing is hoisted:
    ///
    /// - a member, call or non-null whose base pair keeps the run
    ///   ([`chain_paren_leading_gap`] — the sealed optional chain, the IIFE callee, the
    ///   non-null operand that needs its parens or carries a trailing `//`);
    /// - a tagged template whose tag pair keeps it — a function tag or a sealed optional
    ///   chain ([`tag_paren_leading_start`]);
    /// - an assignment whose target needs its parens (a type-assertion target — the
    ///   cataloged "Assignment-target shell, leading comment").
    ///
    /// And plus the steps the PRINTED form takes past [`left_side_child`]'s shape: a chain
    /// link steps over a non-null the chain flattens
    /// ([`Self::chain_flattened_non_null_operand`]), a cast or a postfix update steps to
    /// its operand where that prints first and bare ([`Self::bare_cast_operand`]), and an
    /// instantiation steps to its operand where no pair stands around it
    /// ([`Self::instantiation_operand_prints_pair`]) — prettier's `getLeftSide` reaches it
    /// through `node.expression` too. The builder prints the stripped shell's run ahead of
    /// the operand, so the readers must walk on to see it: `x = (// c⏎a)<T>` hangs under
    /// the operator as `x = (// c⏎a)()` does.
    ///
    /// Askers that walk the whole spine take [`Self::hoisted_left_spine`], which also
    /// stops at a shell the chain prints mid-chain.
    ///
    /// Two askers, one definition: a restricted production must hold a hoisted run inside a
    /// hanging pair ([`Printer::build_restricted_production_paren_doc`]) — and must NOT wrap
    /// a second pair around one that survives — and an assignment must lay its value out
    /// under the operator so the hoisted run's hardline lands at the value's indent
    /// ([`Printer::build_assignment_layout`] and the declarator's twin). A walk that
    /// descended a retained pair told the declarator to hang a value whose run never left
    /// its shell (`const a = ( // c⏎x + y⏎)!` hung under `=`, then hugged it again on the
    /// reparse).
    pub(crate) fn hoisted_left_side_child<'e>(
        &self,
        expr: &'e ast::Expression,
    ) -> Option<&'e ast::Expression>
    where
        'a: 'e,
    {
        use ast::ExpressionKind;
        if let Some(operand) = self.bare_cast_operand(expr) {
            return Some(operand);
        }
        // An instantiation strips its operand's redundant shell and prints the run ahead of
        // the operand ([`Printer::build_shell_operand_doc`]), unless a pair stands there.
        if let ExpressionKind::TSInstantiationExpression(inst) = &expr.kind {
            return (!self.instantiation_operand_prints_pair(inst, expr.span))
                .then_some(self.view.expr(inst.expression));
        }
        let child = left_side_child(self.view, expr)?;
        // A chain link's step lands past a non-null the chain flattens.
        let link_step = || {
            self.chain_flattened_non_null_operand(child)
                .unwrap_or(child)
        };
        match &expr.kind {
            // A frozen member prints its stripped shells and their comments inside its own
            // verbatim slice, as the chain base the linearizer makes it
            // (`Printer::member_lookup_frozen`), so nothing below it is hoisted: a walk that
            // stepped into its object would hoist a run the slice prints too
            // (`v = (// c⏎arr)⏎// prettier-ignore⏎[k].p` would print `// c` twice).
            ExpressionKind::MemberExpression(member) if self.member_lookup_frozen(member) => None,
            ExpressionKind::MemberExpression(_) | ExpressionKind::CallExpression(_) => {
                self.chain_link_leading_gap(expr).is_none().then(link_step)
            }
            // The chain's base-pair answer covers the sealed optional chain and the
            // shell a trailing `//` retains; the non-null's own builder ALSO keeps the
            // pair — as the family's expanded shell, run inside — whenever the operand
            // needs its parens (`( // c⏎x + y⏎)!`), and that pair the linearizer never
            // sees.
            ExpressionKind::TSNonNullExpression(non_null) => {
                (chain_paren_leading_gap(self.view, expr, self.comments).is_none()
                    && !self
                        .needs_parens(self.view.expr(non_null.expression), ParenContext::NonNull))
                .then(link_step)
            }
            // The tag's required pair keeps its run at the call's two shapes — a function
            // tag and a sealed optional chain (`` ( // c⏎a?.b())`x` ``).
            &ExpressionKind::TaggedTemplateExpression(tagged) => {
                tag_paren_leading_start(self.view, self.view.tagged_tpl(tagged), expr.span)
                    .is_none()
                    .then_some(child)
            }
            ExpressionKind::AssignmentExpression(assign) => (!self.needs_parens(
                self.view.expr(assign.left),
                ParenContext::AssignmentTarget {
                    operator: assign.operator,
                },
            ))
            .then_some(child),
            _ => Some(child),
        }
    }

    /// The operand of a non-null `child` that a chain link above it FLATTENS: one whose
    /// operand needs its parens, so the linearizer prints that operand as the chain's
    /// parenthesized base with the `!` after it, and the run in the non-null's shell
    /// leads the chain's head, outside the pair (`((// c⏎(a) * 2)!).b` prints
    /// `// c⏎(a * 2)!.b`) — where the standalone non-null builder keeps it inside. Asked
    /// by [`Self::hoisted_left_side_child`] at a member, a call and a non-null parent
    /// (the three chain links), whose step then lands on the operand, its gap the chain
    /// head's whole window. `None` for any other `child`, and for a non-null whose own
    /// pair keeps the run ([`chain_paren_leading_gap`]).
    fn chain_flattened_non_null_operand<'e>(
        &self,
        child: &'e ast::Expression,
    ) -> Option<&'e ast::Expression>
    where
        'a: 'e,
    {
        let ast::ExpressionKind::TSNonNullExpression(non_null) = &child.kind else {
            return None;
        };
        (chain_paren_leading_gap(self.view, child, self.comments).is_none()
            && self.needs_parens(self.view.expr(non_null.expression), ParenContext::NonNull))
        .then_some(self.view.expr(non_null.expression))
    }

    /// The operand of a cast (`as` / `satisfies`) or a postfix update when it prints
    /// FIRST and BARE in that node's doc: no pair of its own there
    /// ([`printed_left_spine_step`]), and no comment in the operand's stripped shell or
    /// between it and the keyword, so the node keeps no shell
    /// ([`Printer::build_asi_operand_shell_doc`] is never reached with anything to hold).
    /// The run the operand's own spine hoists then leads the node's whole doc, which is
    /// why [`Self::hoisted_left_side_child`] descends it (`((// c⏎(a)).b) as T` prints
    /// `// c⏎a.b as T`). `None` for any other node, and wherever the shell or a pair
    /// stands — the operand's run is then held inside it.
    fn bare_cast_operand<'e>(&self, expr: &'e ast::Expression) -> Option<&'e ast::Expression>
    where
        'a: 'e,
    {
        use ast::ExpressionKind;
        let (operand, boundary) = match &expr.kind {
            ExpressionKind::TSAsExpression(cast) => (
                cast.expression,
                self.view.ty(cast.type_annotation).span().start,
            ),
            ExpressionKind::TSSatisfiesExpression(cast) => (
                cast.expression,
                self.view.ty(cast.type_annotation).span().start,
            ),
            ExpressionKind::UpdateExpression(update) if !update.prefix => {
                (update.argument, expr.span().end)
            }
            _ => return None,
        };
        let (_, parenthesized) = printed_left_spine_step(self.view, expr, self.in_for_init.get())?;
        let shell_free = |start: u32, end: u32| {
            start >= end || self.comments_in_source_between(start, end).next().is_none()
        };
        (!parenthesized
            && shell_free(expr.span().start, self.view.expr(operand).span().start)
            && shell_free(self.view.expr(operand).span().end, boundary))
        .then_some(self.view.expr(operand))
    }

    /// Whether the grouping shell the parser erased between `expr` and its left-spine
    /// `child` is one the printer RE-EMITS — a pair the position requires, or one a comparison
    /// region keeps ([`Printer::relational_sibling_pair_is_kept`],
    /// [`Printer::region_keeps_shell`]).
    ///
    /// The two comment classes answer the enclosing "does this run reach the keyword's
    /// line?" question differently, and this is the whole of the difference. A `//`, or any
    /// comment on its own line, is emitted by the SHELL GAP and hoisted out in front of the
    /// pair at a cast, a ternary test and their siblings — prettier does the same and tsv
    /// matches — so a walk reading that class descends through an emitted pair. A comment
    /// the leftmost leaf OWNS does not travel: ownership prints it from that leaf's own doc,
    /// which is *inside* the pair, so a pair the printer emits holds it and it can never
    /// reach the keyword at all. A walk reading THAT class stops here
    /// ([`Self::stripped_left_side_child`]).
    ///
    /// Reading it the other way is what doubles a pair: the restricted production wraps a
    /// hanging pair around a run that never needed holding
    /// (`return (⏎ (/* a⏎b */ a as any).b⏎);` for `return (/* a⏎b */ a as any).b;`), pinned by
    /// `statements/return_throw/operand_paren_required_inner_pair_multiline_block_prettier_divergence`.
    pub(crate) fn left_shell_paren_is_emitted(
        &self,
        expr: &ast::Expression,
        child: &ast::Expression,
    ) -> bool {
        // No shell between them at all, so there is no pair to re-emit. The predicate below
        // asks only whether the CHILD prints parenthesized at its position, which is a
        // question about the printed form and not about the erased shell — the two differ
        // exactly where the printer SYNTHESIZES a pair the author never wrote, and this
        // caller wants only the re-emitted ones.
        expr.span().start != child.span().start
            && (left_side_child_is_parenthesized(self.view, expr, child, self.in_for_init.get())
                || self.relational_sibling_pair_is_kept(child)
                || self.region_keeps_shell(child))
    }

    /// The walk down `expr`'s left spine through every shell whose run the printer hoists
    /// ([`HoistedLeftSpine`]) — the one walk each "what does the hoist print ahead of this
    /// expression" asker takes, so none of them reads a shell the chain prints mid-chain.
    pub(crate) fn hoisted_left_spine<'p, 'e>(
        &'p self,
        expr: &'e ast::Expression,
    ) -> HoistedLeftSpine<'p, 'a, 'e> {
        HoistedLeftSpine(Some(self.left_spine_steps(expr)))
    }

    /// Every step down `expr`'s left spine, a shell the chain prints mid-chain included and
    /// flagged ([`LeftSpineSteps`]) — the walk for "what does the doc open with", which a
    /// mid-chain shell's run does not answer but a shell below it still can: the chain's
    /// head is printed first, so the head's own shell run leads the doc even under a
    /// mid-chain shell (`(// d⏎ (// d⏎ a).b).m()` opens with the inner `// d`), and so
    /// does a comment the head's leaf OWNS, wherever on the spine it sits.
    pub(crate) fn left_spine_steps<'p, 'e>(
        &'p self,
        expr: &'e ast::Expression,
    ) -> LeftSpineSteps<'p, 'a, 'e> {
        LeftSpineSteps {
            printer: self,
            node: Some(expr),
            chain_root: None,
            mid_chain_gaps: None,
        }
    }

    /// Where the shells below a left-spine step start printing INSIDE a group that `node`
    /// wraps its left side in, or `None` when the step opens no such group.
    ///
    /// A binary chain prepends its own leading region outside its group, and that region
    /// runs to its LEFTMOST operand, past every link it flattens; the operand's doc, and
    /// every shell run hoisted inside it, prints inside the group. A glued block's soft
    /// `line` there collapses while the group fits (`return (/* d */⏎ a).b + 1` prints
    /// `return /* d */ a.b + 1`), so it does not give the run a line of its own
    /// ([`Self::comment_takes_line_in_group`]) — except a run an enclosing node CLAIMS
    /// ([`Self::left_spine_run_claim`]): an outer binary's claim prints the region ahead
    /// of its own chain, outside the inner group, so the run's line breaks with whatever
    /// the outer chain prints in (`return ((/* d */⏎ a) + 1) * 2` keeps `/* d */` on the
    /// keyword's line while it fits, and on a line of its own inside the return's pair
    /// once that breaks).
    pub(crate) fn left_spine_group_start(&self, node: &ast::Expression) -> Option<u32> {
        match &node.kind {
            ast::ExpressionKind::BinaryExpression(binary) => {
                let mut link = binary;
                while let Some(left) = self.flattenable_left(link) {
                    link = left;
                }
                Some(self.view.expr(link.left).span().start)
            }
            _ => None,
        }
    }

    /// Whether a comment followed by a newline in a shell gap INSIDE a group
    /// ([`Self::left_spine_group_start`]) still breaks its line there: a `//`, a block the
    /// source opens a line for (the leading emitter's hardline), or a multi-line block,
    /// whose interior forces the group open. A glued single-line block takes the soft
    /// `line`, which the fitting group keeps flat.
    pub(crate) fn comment_takes_line_in_group(&self, comment: &ast::Comment) -> bool {
        !comment.is_block
            || comment.multiline
            || has_newline_before_position(self.source, comment.span.start)
    }

    /// [`Self::hoisted_left_side_child`] stopped at the first shell the printer re-emits —
    /// the walk for a comment the leftmost leaf OWNS, which a pair holds rather than hoists
    /// ([`Self::left_shell_paren_is_emitted`] states the difference).
    pub(crate) fn stripped_left_side_child<'e>(
        &self,
        expr: &'e ast::Expression,
    ) -> Option<&'e ast::Expression>
    where
        'a: 'e,
    {
        let child = self.hoisted_left_side_child(expr)?;
        (!self.left_shell_paren_is_emitted(expr, child)).then_some(child)
    }

    /// The leftmost node an expression's doc prints FIRST, for the OWNED-comment reading:
    /// `expr` itself, or the leaf past every grouping shell the parser erased from its left
    /// spine that the printer does not re-emit.
    ///
    /// The sibling of [`Self::left_spine_printed_start`], and deliberately not the same walk
    /// — the two answer the same shape of question for the two comment classes, so they take
    /// the two step functions. That one walks [`Self::hoisted_left_side_child`], because a
    /// gap-emitted run is hoisted out in front of a pair the printer re-emits; this one walks
    /// [`Self::stripped_left_side_child`], because an owned comment is printed from inside
    /// that pair and never travels ([`Self::left_shell_paren_is_emitted`]).
    pub(crate) fn stripped_left_spine_leaf<'e>(
        &self,
        expr: &'e ast::Expression,
    ) -> &'e ast::Expression
    where
        'a: 'e,
    {
        let mut node = expr;
        while let Some(child) = self.stripped_left_side_child(node) {
            node = child;
        }
        node
    }

    /// Whether [`Self::stripped_left_spine_leaf`]'s walk down `expr` goes through a sequence:
    /// the pair it always prints then holds the comment the leaf owns, as a pair the printer
    /// re-emits does.
    pub(in crate::printer) fn left_spine_opens_in_sequence_pair(
        &self,
        expr: &ast::Expression,
    ) -> bool {
        let mut node = expr;
        while !matches!(node.kind, ast::ExpressionKind::SequenceExpression(_)) {
            match self.stripped_left_side_child(node) {
                Some(child) => node = child,
                None => return false,
            }
        }
        true
    }

    /// Whether a stripped shell on the expression's left spine holds a comment the hoist
    /// gives a line of its own — a `//`, or a block followed by a newline — so the
    /// expression's doc opens with that run and a hardline
    /// (`(⏎// c⏎a as any) ? b : c` prints as `// c⏎(a as any) ? b : c`).
    ///
    /// Walks [`Self::left_spine_steps`] to the leaf, reading each node→child gap in source.
    /// A shell the chain prints mid-chain counts only the comment the head's leaf OWNS —
    /// the leaf prints it ahead of the head, so it leads the doc
    /// (`x = (⏎/** @type {T} */⏎(f).b).c(zz)` opens with the cast's comment on its own
    /// line) — while the rest of its run does not; a shell below it still does. A comment in such a gap always LEADS the child
    /// (the gap holds nothing that could own a trailing comment), so the question is
    /// whether a newline follows it — prettier's `hasLeadingOwnLineComment`, asked of every
    /// node on the way down exactly as `returnArgumentHasLeadingComment` asks it — and,
    /// inside a group a step above opened ([`Self::left_spine_group_start`]), whether the
    /// comment breaks its line there at all. The member object→property gap is not this
    /// walk's: a comment there is the chain's own business
    /// (`Printer::has_breaking_comments_in_member_chain`).
    #[inline]
    pub(crate) fn left_spine_shell_has_own_line_comment(&self, expr: &ast::Expression) -> bool {
        if left_spine_shell_is_comment_free(self.source, expr.span().start) {
            return false;
        }
        self.left_spine_shell_has_own_line_comment_walk(expr)
    }

    /// Whether `child`'s doc opens on a line of its own with a run no claim takes — one
    /// holding a comment that stays with its own site ([`Self::left_spine_region_stays_per_site`]:
    /// an honored format-ignore directive, a bundler annotation). The value heads that claim
    /// ([`Self::left_spine_run_claim`]) give such a run the layout the claim would: printed
    /// by `child`, it otherwise lands glued to the head's keyword or operator, where the
    /// reparse reads it as that gap's — a directive there inert, its freeze lost.
    ///
    /// A run the claim declines for any other reason keeps its own layout: an owned comment
    /// (a JSDoc cast) is its leaf's to place.
    #[inline]
    pub(crate) fn left_spine_declined_run_leads(&self, child: &ast::Expression) -> bool {
        self.left_spine_shell_has_own_line_comment(child)
            && self.left_spine_region_stays_per_site(
                child.span().start,
                self.left_spine_printed_start(child),
            )
    }

    /// The walk of [`Self::left_spine_shell_has_own_line_comment`], behind its one-byte gate.
    #[inline(never)]
    fn left_spine_shell_has_own_line_comment_walk(&self, expr: &ast::Expression) -> bool {
        let mut group_start = None;
        self.left_spine_steps(expr).any(
            |LeftSpineStep {
                 node,
                 child,
                 mid_chain,
             }| {
                let shell_start = node.span().start;
                let child_start = child.span().start;
                let in_group = group_start.is_some_and(|start| shell_start >= start);
                if group_start.is_none() && !mid_chain {
                    group_start = self.left_spine_group_start(node);
                }
                shell_start < child_start
                    && self
                        .comments_in_source_between(shell_start, child_start)
                        .any(|c| {
                            (!mid_chain || c.owned_by_node)
                                // a `//` ends its line at any of the four terminators
                                && (!c.is_block
                                    || has_newline_after_position(self.source, c.span.end))
                                && (!in_group || self.comment_takes_line_in_group(c))
                        })
            },
        )
    }

    /// Whether an INDENTABLE block in a stripped shell on `value`'s left spine leads its
    /// doc — prettier's `chooseLayout` fourth disjunct one shell deeper than the operator
    /// gap the seam scans ([`Self::indentable_block_leads_value`]). The value's printer
    /// strips the shell and prints the comment ahead of its head, so the reparse finds it
    /// in the operator gap and hangs the value; the first pass must hang it too
    /// (`x = (/*⏎ */ a.b).m(1)`).
    ///
    /// Walks [`Self::left_spine_steps`]: every hoisted shell's comments count, and in a
    /// shell the chain prints mid-chain only the comment the head's leaf OWNS, which is
    /// printed from the leaf, ahead of the head (`x = (// c⏎/*⏎ */ a.b).m(1).n(2)` prints
    /// the block first and `// c` after `a`).
    ///
    /// Asked at every operator→value seam, so the common answer is one byte: a value that
    /// does not open on a `(` has no shell ([`left_spine_has_no_shell`]).
    #[inline]
    pub(crate) fn left_spine_indentable_leads_value(&self, value: &ast::Expression) -> bool {
        !left_spine_has_no_shell(self.source, value)
            && self.left_spine_indentable_leads_value_walk(value)
    }

    /// [`Self::left_spine_indentable_leads_value`] past its one-byte gate.
    #[inline(never)]
    fn left_spine_indentable_leads_value_walk(&self, value: &ast::Expression) -> bool {
        if left_spine_shell_is_comment_free(self.source, value.span().start) {
            return false;
        }
        self.left_spine_steps(value).any(|step| {
            let shell_start = step.node.span().start;
            let child_start = step.child.span().start;
            shell_start < child_start
                && self
                    .comments_in_source_between(shell_start, child_start)
                    .any(|c| {
                        (!step.mid_chain || c.owned_by_node) && self.block_comment_is_indentable(c)
                    })
        })
    }

    /// Where this expression's doc STARTS PRINTING: past every stripped grouping paren on
    /// its left spine, which is the leftmost leaf [`Self::hoisted_left_spine`] reaches.
    ///
    /// The start twin of [`ast::Expression::printed_end`], and the same difference read
    /// from the other end — a region holding nothing but the `(`s the printer erases,
    /// whitespace, and any comment inside them. Unlike `printed_end` it is not a pure AST
    /// question: whether a pair is stripped or RETAINED depends on `needs_parens` and on what
    /// the pair holds, so it is the walk that answers it, never a paren scan. A retained pair
    /// prints its own parens and keeps its run inside them, so the walk stops there and the
    /// printed start is the node's own span start.
    ///
    /// This is what an ENCLOSING gap must read as its far end. A comment in a stripped shell
    /// sits *inside* the expression's span, yet the hoist prints it ahead of the node — in
    /// exactly the position a comment in the gap *before* the span would land. A seam that
    /// bounds its scan at `span().start` is therefore blind to it and answers one question two
    /// ways by authoring (`docs/comments.md` §The left-spine shell run: the seam above the node
    /// must know the run is coming). ⚠️ For the **layout** half of that question only — an
    /// emitter must keep bounding its scan at `span().start`, since the node's own doc prints
    /// the hoisted run and claiming it again DOUBLE-PRINTS it.
    pub(crate) fn left_spine_printed_start(&self, expr: &ast::Expression) -> u32 {
        if left_spine_has_no_shell(self.source, expr) {
            return expr.span().start;
        }
        self.hoisted_left_spine(expr)
            .last()
            .map_or(expr, |(_, leaf)| leaf)
            .span()
            .start
    }

    /// The claim a hoist site at `node` makes over its left spine's shells, when a pair the
    /// printer prints on that spine holds a comment below it — `x = ((/*c*/ (a) ** 2) ** 2)
    /// ** 2`, whose `/*c*/` sits in the shell of the `**` operand that prints inside the
    /// outer chain's pair. `child` is `node`'s hoisted left-side child, and `child_in_pair`
    /// answers whether `node` prints it inside a pair — each site's own builder's
    /// question, asked only past the comment gate; the root conditional, `await` and `new`
    /// also answer yes for a child whose doc opens with a run on a line of its own
    /// ([`Self::left_spine_shell_has_own_line_comment`]), which they claim pair or no pair.
    /// `start` is where the region opens: `node`'s own start, past the keyword at a value
    /// head (`...`, `await`, `new`), and at the operand for the chain a non-null seals (the
    /// non-null's own shell is its builder's to print).
    ///
    /// Without the claim each hoist site prints only its OWN gap, ahead of its own doc —
    /// so a run in a shell below a printed pair lands just inside that pair, where the
    /// reparse reads it as the enclosing node's gap and hoists it one pair further, one
    /// pair per pass. The fixed point is the run leading `node`'s whole doc, which is
    /// where [`Self::left_spine_shell_has_own_line_comment`] and
    /// [`Self::left_spine_printed_start`] already tell the seams above it the run comes
    /// from: so `node` prints the whole region, and every site below declines it.
    ///
    /// `None` — each site prints its own gap, as before — when `node` lies inside a region
    /// an enclosing node already claims, when no printed pair has a comment below it, and
    /// when the region holds a comment that must stay with its own site
    /// ([`Self::left_spine_region_stays_per_site`]). The walk is
    /// [`Self::hoisted_left_spine`] — so it ends before a shell the chain prints
    /// mid-chain, and at every pair a construct keeps for its run — through the kinds
    /// whose hoist site honors the claim: a binary, a member, a call, a tagged template, a
    /// conditional, a sequence head, a cast's or postfix update's bare operand, an
    /// instantiation's stripped operand ([`Self::build_shell_operand_doc`]), and a
    /// non-null — a link of the member / call chain above it, whose head window holds the
    /// operand's shell, or a standalone one, whose leading run declines the claimed region
    /// like every other site's (`((/* c */ (x).a())! + 1).b` prints `/* c */ (x.a()! + 1).b`).
    /// It stops at an assignment target, whose shell keeps its own emitter.
    ///
    /// Asked at every hoist site, so the common answer is one byte: a claim needs a shell
    /// INSIDE `child` (the comment must sit below a printed pair, and the shallowest such
    /// pair is `child`'s own), and a `child` that does not open on a `(` has none
    /// ([`left_spine_has_no_shell`]). Only a `child` that does reaches the walk.
    #[inline]
    pub(crate) fn left_spine_run_claim(
        &self,
        node: Span,
        start: u32,
        child: &ast::Expression,
        child_in_pair: impl FnOnce() -> bool,
    ) -> Option<LeftSpineClaim> {
        if left_spine_has_no_shell(self.source, child) {
            return None;
        }
        self.left_spine_run_claim_walk(node, start, child, child_in_pair)
            .filter(|claim| {
                if self.relational_sibling_pair_is_kept(child) {
                    !self.kept_pair_run_stays_per_site(claim.region)
                } else {
                    !self.left_spine_region_stays_per_site(claim.region.start, claim.region.end)
                }
            })
    }

    /// [`Self::left_spine_run_claim`] past its one-byte gate, ahead of the question which
    /// comments of the region may move at all, a caller's own.
    #[inline(never)]
    fn left_spine_run_claim_walk(
        &self,
        node: Span,
        start: u32,
        child: &ast::Expression,
        child_in_pair: impl FnOnce() -> bool,
    ) -> Option<LeftSpineClaim> {
        if left_spine_shell_is_comment_free(self.source, child.span().start)
            || self
                .claimed_left_spine_run
                .get()
                .is_some_and(|claim| claim.region.start <= start && start < claim.region.end)
            || !self.has_comments_to_emit_between(start, child.span().end)
        {
            return None;
        }
        let mut below_pair = child_in_pair().then(|| child.span().start);
        let mut leaf = child;
        let mut in_chain = false;
        for (node, next) in self.hoisted_left_spine(child) {
            // A non-null is a hoist site, but for the one the match names: a link of the
            // member / call chain above it, its operand's shell inside that chain's head
            // window, or a standalone one, whose own leading run declines the claimed region
            // (`Printer::build_ts_non_null_doc`).
            let is_hoist_site = match &node.kind {
                // A standalone non-null with a comment ahead of its `!` builds its operand
                // whole, not as a chain it flattens, so an operand that is a non-null keeping
                // a pair of its own keeps the run in it
                // (`Printer::build_commented_non_null_operand_doc`).
                ast::ExpressionKind::TSNonNullExpression(non_null) => {
                    let operand = self.view.expr(non_null.expression).span();
                    in_chain
                        || next.span() == operand
                        || !self.has_comments_to_emit_between(operand.end, node.span().end)
                }
                _ => matches!(
                    node.kind,
                    ast::ExpressionKind::MemberExpression(_)
                        | ast::ExpressionKind::CallExpression(_)
                        | ast::ExpressionKind::BinaryExpression(_)
                        | ast::ExpressionKind::TaggedTemplateExpression(_)
                        | ast::ExpressionKind::ConditionalExpression(_)
                        | ast::ExpressionKind::SequenceExpression(_)
                        | ast::ExpressionKind::TSAsExpression(_)
                        | ast::ExpressionKind::TSSatisfiesExpression(_)
                        | ast::ExpressionKind::UpdateExpression(_)
                        | ast::ExpressionKind::TSInstantiationExpression(_)
                ),
            };
            if !is_hoist_site {
                break;
            }
            if left_side_child_is_parenthesized(self.view, node, next, self.in_for_init.get()) {
                below_pair = below_pair.or_else(|| Some(next.span().start));
            }
            leaf = next;
            in_chain = matches!(
                node.kind,
                ast::ExpressionKind::MemberExpression(_) | ast::ExpressionKind::CallExpression(_)
            ) || (in_chain
                && matches!(node.kind, ast::ExpressionKind::TSNonNullExpression(_)));
        }
        let leaf_start = leaf.span().start;
        let below_pair = below_pair?;
        (below_pair < leaf_start && self.has_comments_to_emit_between(below_pair, leaf_start)).then(
            || LeftSpineClaim {
                claimer: node,
                region: Span::new(start, leaf_start),
            },
        )
    }

    /// `build`'s doc, a pair a position prints around `expr`, and the comment run that prints
    /// ahead of its `(`: a run the author wrote in a shell on `expr`'s left spine
    /// (`fn(p, ((// c⏎x && l).y = 1))`), claimed from the sites below ([`Self::left_spine_run_claim`]).
    ///
    /// For a position whose own gap emitter stops at `expr`'s start, so that no enclosing node
    /// has claimed the run: left to its own site it would print just inside the pair, where the
    /// reparse reads it as the position's gap and moves it out on the next pass. The claimer is
    /// an empty span, which no node has, since every site inside `build` must decline the run.
    ///
    /// A type cast's comment stays: printed ahead of a `(` it casts what that pair holds, so
    /// ahead of this one it would cast `expr` whole.
    pub(in crate::printer) fn build_pair_and_leading_run(
        &self,
        expr: &ast::Expression,
        build: impl FnOnce() -> DocId,
    ) -> (Option<DocId>, DocId) {
        self.build_pair_and_leading_run_past(expr, expr.span().start, build)
    }

    /// [`Self::build_pair_and_leading_run`] for a position whose gap emitter runs past
    /// `expr`'s start, to `gap_end` — a conditional's branch, whose gap takes in a nested
    /// conditional's test shell. What the gap prints is claimed from the sites in `build` too,
    /// and left out of the run.
    pub(in crate::printer) fn build_pair_and_leading_run_past(
        &self,
        expr: &ast::Expression,
        gap_end: u32,
        build: impl FnOnce() -> DocId,
    ) -> (Option<DocId>, DocId) {
        let (region, pair) = self.build_pair_claiming_leading_run(expr, gap_end, build);
        let run = region.and_then(|region| self.build_rhs_comments_opt(gap_end, region.end));
        (run, pair)
    }

    /// [`Self::build_pair_and_leading_run_past`] for a position that prints the run as its own
    /// gap prints one: the claimed region in place of the run's doc.
    pub(in crate::printer) fn build_pair_claiming_leading_run(
        &self,
        expr: &ast::Expression,
        gap_end: u32,
        build: impl FnOnce() -> DocId,
    ) -> (Option<Span>, DocId) {
        let start = expr.span().start;
        let claimer = Span::new(start, start);
        let claim = (!left_spine_has_no_shell(self.source, expr))
            .then(|| self.left_spine_run_claim_walk(claimer, start, expr, || true))
            .flatten()
            .filter(|claim| !self.kept_pair_run_stays_per_site(claim.region))
            .or_else(|| {
                self.has_comments_to_emit_between(start, gap_end)
                    .then(|| LeftSpineClaim {
                        claimer,
                        region: Span::new(start, gap_end),
                    })
            });
        let pair = self.with_left_spine_claim(claim, build);
        (claim.map(|claim| claim.region), pair)
    }

    /// Whether a comment in `expr`'s own left-spine shells is followed by a pair the printer
    /// prints on that spine (`((/* c */ (a | b).d) + 1)`). Inside a pair around `expr` it would
    /// stand between two `(`s, where no token binds it and the reparse reads it as the gap
    /// ahead of `expr`, so the position prints it there ([`Self::build_pair_and_leading_run`]).
    pub(in crate::printer) fn leading_run_opens_on_pair(&self, expr: &ast::Expression) -> bool {
        let start = expr.span().start;
        !left_spine_has_no_shell(self.source, expr)
            && !left_spine_shell_is_comment_free(self.source, start)
            && self
                .hoisted_left_spine(expr)
                .find(|(node, next)| self.left_shell_paren_is_emitted(node, next))
                .is_some_and(|(_, next)| {
                    self.has_comments_to_emit_between(start, next.span().start)
                })
    }

    /// Whether the run ahead of a kept pair holds a comment that may not leave the pair: a
    /// format-ignore directive, as at every claim ([`Self::left_spine_region_stays_per_site`]),
    /// or a type cast's comment no token binds, which ahead of the pair would cast all of it.
    /// A bound one ([`tsv_lang::Comment::owned_by_node`]) prints with its token, whoever claims
    /// the rest of the run. A bundler annotation leaves.
    #[cold]
    fn kept_pair_run_stays_per_site(&self, region: Span) -> bool {
        self.comments_in_source_between(region.start, region.end)
            .any(|c| self.is_honored_directive(c) || self.is_unbound_cast_comment(c))
    }

    /// Whether `comment` is a type cast's (`/** @type {T} */`) that no token binds: the author
    /// broke the line behind it, ahead of a token that is no `(`, so it casts nothing, and
    /// printed directly ahead of a pair it would cast that pair.
    pub(in crate::printer) fn is_unbound_cast_comment(&self, comment: &ast::Comment) -> bool {
        comment.is_block
            && !comment.owned_by_node
            && is_jsdoc_type_cast_comment(comment.content(self.source))
    }

    /// [`Self::build_pair_and_leading_run`]'s two parts as one doc, where `in_pair` says the
    /// position prints a pair around `expr` at all; a plain call where it does not.
    pub(in crate::printer) fn build_behind_leading_run_if(
        &self,
        expr: &ast::Expression,
        in_pair: bool,
        build: impl FnOnce() -> DocId,
    ) -> DocId {
        if !in_pair {
            return build();
        }
        let (run, pair) = self.build_pair_and_leading_run(expr, build);
        self.prepend_opt(run, pair)
    }

    /// Whether a left-spine region holds a comment whose own site must keep printing it, so
    /// no claim is made over it ([`Self::left_spine_run_claim`]):
    ///
    /// - an honored format-ignore directive — each construct freezes its own child
    ///   (`Printer::left_spine_operand_frozen_span`), so a directive cannot move;
    /// - a bundler annotation (`/* @__PURE__ */`, [`tsv_lang::is_tree_shaking_annotation`],
    ///   matched anywhere in the comment, so `/** @__PURE__ */` too) — it marks the
    ///   call or function it is printed in front of, and the claim would print it in front
    ///   of the whole region's pairs instead.
    fn left_spine_region_stays_per_site(&self, start: u32, end: u32) -> bool {
        self.comments_in_source_between(start, end).any(|c| {
            self.is_honored_directive(c)
                || (c.is_block && tsv_lang::is_tree_shaking_annotation(c.content(self.source)))
        })
    }

    /// Where a site whose leading gap opens at `gap_start` reads it from: past the armed
    /// claim's region ([`Printer::claimed_left_spine_run`]) where the gap opens inside it,
    /// since the claimer prints that part.
    pub(in crate::printer) fn past_claimed_left_spine_run(&self, gap_start: u32) -> u32 {
        match self.claimed_left_spine_run.get() {
            Some(claim) if claim.region.start <= gap_start && gap_start < claim.region.end => {
                claim.region.end
            }
            _ => gap_start,
        }
    }

    /// Run `build` with `claim` armed ([`Printer::claimed_left_spine_run`]); a plain call
    /// when there is none. The claimer's hoist site must sit INSIDE `build`, since it
    /// reads the armed claim to print the region.
    ///
    /// `build` is called from one place, so it inlines into the site whole: every hoist
    /// site wraps its builder in this, and almost none arms a claim. Forced: under a plain
    /// `#[inline]` the release build retired 0.50% more TS format instructions (0.25%
    /// Svelte) for a 656 B smaller binary.
    #[expect(clippy::inline_always)]
    #[inline(always)]
    pub(crate) fn with_left_spine_claim<T>(
        &self,
        claim: Option<LeftSpineClaim>,
        build: impl FnOnce() -> T,
    ) -> T {
        let saved = claim.map(|claim| self.claimed_left_spine_run.replace(Some(claim)));
        let out = build();
        if let Some(saved) = saved {
            self.claimed_left_spine_run.set(saved);
        }
        out
    }
}
