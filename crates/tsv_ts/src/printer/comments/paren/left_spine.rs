// Left-spine hoisting: the shell runs hoisted ahead of an expression's whole doc, the spine walk,
// and the claims over it.

use super::super::Printer;
use super::{
    HoistedLeftSpine, LeftSpineClaim, LeftSpineStep, LeftSpineSteps, left_side_child,
    left_side_child_is_parenthesized, left_spine_has_no_shell, left_spine_shell_is_comment_free,
    printed_left_spine_step,
};
use crate::ast;
use crate::printer::ParenContext;
use crate::printer::chain::{chain_paren_leading_gap, tag_paren_leading_start};
use tsv_lang::Span;
use tsv_lang::source_scan::{has_newline_after_position, has_newline_before_position};

impl<'a> Printer<'a> {
    /// Split the comments between an opening `(` and the value that follows into the run
    /// the `(` LINE keeps and the run that LEADS the value, and report whether the caller
    /// must open its parens ([`Printer::push_leading_comment_run`]'s own report — tsv
    /// has no `propagateBreaks`, so a hardline in here is invisible to the group).
    ///
    /// ⚠️ **The `(`-line share is the call family's, and `import(…)` is a call shape.**
    /// A `//` the author parked after the `(` stays there in every other spelling —
    /// `fn( // c`, `new Foo( // c`, `obj.fn( // c`, `require( // c`, a cataloged
    /// divergence from prettier, which relocates it to the argument's leading line — and
    /// both `import(…)` spellings take the same answer (a dissent there would be an
    /// unconsidered difference, not a decision). Routing the share through
    /// [`Printer::delimiter_line_comment_prefix`] is what makes it one rule: the same
    /// pull, the same "only when the shell breaks anyway" gate, and the same
    /// pulled-comment exclusion. Pinned by
    /// `expressions/calls/import_open_paren_comment_prettier_divergence`, which carries
    /// both spellings because they share this seam.
    ///
    /// The gap is a call-argument leading run — `import(…)`'s first argument, for both
    /// the dynamic-import EXPRESSION and the TS import TYPE — so it takes the argument
    /// list's mode and the shared emitter decides its separators per comment.
    ///
    /// ⚠️ **The three-way rule cannot be approximated by a whole-range scan**, which is
    /// what this site did before: it asked "is there a newline anywhere between the `(`
    /// and this comment", so the second comment of a run the author GLUED
    /// (`import(⏎/* a */ /* b */⏎'./a')`) read as own-line, split the pair, and forced
    /// the parens open — where prettier keeps the pair and, for a run with no line
    /// comment, collapses the whole call. Own-line-ness is per comment and anchored on
    /// its own neighbours ([`Printer::is_own_line_comment`]), and the author blank the
    /// old loop's bare `hardline` deleted is likewise the emitter's to preserve.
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
            ExpressionKind::MemberExpression(_) | ExpressionKind::CallExpression(_) => {
                chain_paren_leading_gap(self.view, expr, self.comments)
                    .is_none()
                    .then(link_step)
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
    /// `child` is one the printer RE-EMITS — a pair `needs_parens` requires there.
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
            && left_side_child_is_parenthesized(self.view, expr, child, self.in_for_init.get())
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
    /// (`Printer::has_line_comments_in_member_chain`).
    pub(crate) fn left_spine_shell_has_own_line_comment(&self, expr: &ast::Expression) -> bool {
        if left_spine_shell_is_comment_free(self.source, expr.span().start) {
            return false;
        }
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
                                && has_newline_after_position(self.source, c.span.end)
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
    }

    /// [`Self::left_spine_run_claim`] past its one-byte gate.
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
        for (node, next) in self.hoisted_left_spine(child) {
            // A non-null is a hoist site either way: a link of the member / call chain
            // above it, its operand's shell inside that chain's head window, or a
            // standalone one, whose own leading run declines the claimed region
            // (`Printer::build_ts_non_null_doc`).
            if !matches!(
                node.kind,
                ast::ExpressionKind::MemberExpression(_)
                    | ast::ExpressionKind::CallExpression(_)
                    | ast::ExpressionKind::TSNonNullExpression(_)
                    | ast::ExpressionKind::BinaryExpression(_)
                    | ast::ExpressionKind::TaggedTemplateExpression(_)
                    | ast::ExpressionKind::ConditionalExpression(_)
                    | ast::ExpressionKind::SequenceExpression(_)
                    | ast::ExpressionKind::TSAsExpression(_)
                    | ast::ExpressionKind::TSSatisfiesExpression(_)
                    | ast::ExpressionKind::UpdateExpression(_)
                    | ast::ExpressionKind::TSInstantiationExpression(_)
            ) {
                break;
            }
            if below_pair.is_none()
                && left_side_child_is_parenthesized(self.view, node, next, self.in_for_init.get())
            {
                below_pair = Some(next.span().start);
            }
            leaf = next;
        }
        let leaf_start = leaf.span().start;
        let below_pair = below_pair?;
        (below_pair < leaf_start
            && self.has_comments_to_emit_between(below_pair, leaf_start)
            && !self.left_spine_region_stays_per_site(start, leaf_start))
        .then(|| LeftSpineClaim {
            claimer: node,
            region: Span::new(start, leaf_start),
        })
    }

    /// Whether a left-spine region holds a comment whose own site must keep printing it, so
    /// no claim is made over it ([`Self::left_spine_run_claim`]):
    ///
    /// - an honored format-ignore directive — each construct freezes its own child
    ///   (`Printer::left_spine_operand_frozen_span`), so a directive cannot move;
    /// - a bundler annotation (`/* @__PURE__ */`, [`tsv_lang::is_tree_shaking_annotation`],
    ///   matched anywhere in the comment, so `/** @__PURE__ */` too) — it marks the
    ///   call or function it is printed in front of, and the claim would print it in front
    ///   of the whole region's pairs instead, where it marks nothing.
    fn left_spine_region_stays_per_site(&self, start: u32, end: u32) -> bool {
        self.comments_in_source_between(start, end).any(|c| {
            self.is_honored_directive(c)
                || (c.is_block && tsv_lang::is_tree_shaking_annotation(c.content(self.source)))
        })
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
