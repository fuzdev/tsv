//! How a tree's readers reach a stored node from the field that refers to it.
//!
//! One [`AstView`] serves every family of the tree the stores hold: the expressions, the
//! statements, the types, and the payloads and the elements of the lists built by value,
//! stored one store per row type. An edge is an id
//! ([`ExprId`], [`StmtId`], [`TyId`] or a payload's own), a list an id run or a value run
//! over the stores, and every read of one goes through the view. The view is one word: a walk
//! reaches a row through a load of the store's slice header and an indexed load, and holds one
//! register for the view.

use tsv_lang::store::{PoolText, Run};

use super::stores::{PayloadStores, RunStores};
use super::{
    AstStores, BindingExtra, BindingExtraId, CatchClause, CatchId, Comment, Decorator,
    EscapedNameId, ExprId, Expression, ForHeadId, ForInit, ParsedTs, Program, Statement, StmtId,
    TSType, Text, TyId,
};

/// The read access every consumer of the tree holds: resolves edges and lists.
///
/// `Copy`, and bound to the stores of the document whose tree it reads.
#[derive(Clone, Copy)]
pub struct AstView<'a> {
    stores: &'a AstStores,
}

// One word, in the check build too: a walk's frame and registers are what it pays for.
#[cfg(test)]
const _: () = assert!(size_of::<AstView<'static>>() == size_of::<usize>());

impl<'a> AstView<'a> {
    /// The expression `id` names. A miss ends in the store's shared cold path.
    #[inline]
    pub fn expr(self, id: ExprId) -> &'a Expression {
        self.stores.exprs.get(id)
    }

    /// The expression `id` names, when it is present.
    #[inline]
    pub fn opt_expr(self, id: Option<ExprId>) -> Option<&'a Expression> {
        id.map(|id| self.expr(id))
    }

    /// The ids of `list`: call and `new` arguments, sequence and template expressions.
    #[inline]
    pub fn expr_list(self, list: Run<ExprId>) -> &'a [ExprId] {
        self.stores.expr_lists.slice(list)
    }

    /// The ids of `list`, holes included: array elements and array-pattern elements.
    #[inline]
    pub fn expr_opt_list(self, list: Run<Option<ExprId>>) -> &'a [Option<ExprId>] {
        self.stores.expr_opt_lists.slice(list)
    }

    /// The expressions of `run`, held by value: parameter lists.
    #[inline]
    pub fn exprs(self, run: Run<Expression>) -> &'a [Expression] {
        self.stores.exprs.slice(run)
    }

    /// The statement `id` names. A miss ends in the store's shared cold path.
    #[inline]
    pub fn stmt(self, id: StmtId) -> &'a Statement {
        self.stores.stmts.get(id)
    }

    /// The statement `id` names, when it is present.
    #[inline]
    pub fn opt_stmt(self, id: Option<StmtId>) -> Option<&'a Statement> {
        id.map(|id| self.stmt(id))
    }

    /// The ids of `list`: a program's, a block's, a `case`'s, a static block's or a
    /// namespace's body.
    #[inline]
    pub fn stmt_list(self, list: Run<StmtId>) -> &'a [StmtId] {
        self.stores.stmt_lists.slice(list)
    }

    /// The type `id` names. A miss ends in the store's shared cold path.
    #[inline]
    pub fn ty(self, id: TyId) -> &'a TSType {
        self.stores.tys.get(id)
    }

    /// The type `id` names, when it is present.
    #[inline]
    pub fn opt_ty(self, id: Option<TyId>) -> Option<&'a TSType> {
        id.map(|id| self.ty(id))
    }

    /// The ids of `list`: a union's or an intersection's members, a tuple's elements, a
    /// template literal type's interpolations, a type-argument list.
    #[inline]
    pub fn ty_list(self, list: Run<TyId>) -> &'a [TyId] {
        self.stores.ty_lists.slice(list)
    }

    /// The `for` head `id` names, when it is present.
    #[inline]
    pub fn opt_for_head(self, id: Option<ForHeadId>) -> Option<&'a ForInit> {
        id.map(|id| self.for_head(id))
    }

    /// The catch clause `id` names, when it is present.
    #[inline]
    pub fn opt_catch(self, id: Option<CatchId>) -> Option<&'a CatchClause> {
        id.map(|id| self.catch(id))
    }

    /// The binding extras `id` names, when they are present.
    #[inline]
    pub fn opt_binding_extra(self, id: Option<BindingExtraId>) -> Option<&'a BindingExtra> {
        id.map(|id| self.binding_extra(id))
    }

    /// The decorators of `list`, when the holder has a list: absent and empty are distinct.
    #[inline]
    pub fn opt_decorators(self, list: Option<Run<Decorator>>) -> Option<&'a [Decorator]> {
        list.map(|list| self.decorators(list))
    }

    /// The text `text` names: a decoded or normalized string of the tree. A miss ends in the
    /// pool's shared cold path.
    ///
    /// Out of line because only the rare text reads it — an escaped name, a decoded string or
    /// template value, a carriage-return-folded template raw — so every name reader's common,
    /// span-identity arm stays small enough to inline where it is read. A reader that works
    /// on past the call saves registers across it on that span-identity arm too, so the printer's
    /// name seam hands its escaped arm whole to a cold function of its own.
    #[inline(never)]
    pub fn text(self, text: PoolText<Text>) -> &'a str {
        self.stores.text.get(text)
    }

    /// The text of the escaped name `id` names (an [`IdentName`]'s `escaped`): its row's pool
    /// text. Only the rare escaped arm of a name reader asks it.
    ///
    /// [`IdentName`]: super::IdentName
    #[inline]
    pub fn escaped_text(self, id: EscapedNameId) -> &'a str {
        self.text(self.escaped_name(id).text)
    }

    /// The comments of `list`: a program's, or an embedded parse's. A miss ends in the
    /// store's shared cold path.
    #[inline]
    pub fn comments(self, list: Run<Comment>) -> &'a [Comment] {
        self.stores.comments.slice(list)
    }

    /// The payload stores, for the accessors their macro declares beside them.
    #[inline]
    pub(super) fn payloads(self) -> &'a PayloadStores {
        &self.stores.payloads
    }

    /// The value-run stores, for the accessors their macro declares beside them.
    #[inline]
    pub(super) fn runs(self) -> &'a RunStores {
        &self.stores.runs
    }

    /// Whether the parser proved that the statement at `start` prints as its own source
    /// (`parser/verbatim.rs`).
    #[inline]
    pub(crate) fn is_verbatim(self, start: u32) -> bool {
        self.stores
            .verbatim
            .get(start as usize / 64)
            .is_some_and(|word| (word >> (start % 64)) & 1 != 0)
    }

    /// Whether the document holds a binary the parser flagged `may_close_type_arguments`
    /// (`BinaryExpression::may_close_type_arguments`), which no JS document does.
    /// Every type-argument region the printer's region rules look for ends at one, so where
    /// this is `false` they find none.
    #[inline]
    pub(crate) fn holds_type_argument_closer(self) -> bool {
        self.stores.holds_type_argument_closer
    }

    /// The stores the view reads, for the crate's own readers of what no accessor answers
    /// (the store-range guard, `crate::__private::holds_address`).
    #[inline]
    pub(crate) fn stores(self) -> &'a AstStores {
        self.stores
    }
}

impl AstStores {
    /// The view reading these stores.
    #[inline]
    pub fn view(&self) -> AstView<'_> {
        AstView { stores: self }
    }
}

impl ParsedTs {
    /// The view reading this tree's stores.
    #[inline]
    pub fn view(&self) -> AstView<'_> {
        self.stores.view()
    }
}

/// A program as a reading entry point takes it: the tree and the view its edges resolve
/// through.
#[derive(Clone, Copy)]
pub struct ParsedTsRef<'a> {
    /// The tree.
    pub program: &'a Program,
    /// The view over the stores the tree's edges index.
    pub view: AstView<'a>,
}

impl<'a> From<&'a ParsedTs> for ParsedTsRef<'a> {
    #[inline]
    fn from(parsed: &'a ParsedTs) -> Self {
        ParsedTsRef {
            program: &parsed.program,
            view: parsed.view(),
        }
    }
}
