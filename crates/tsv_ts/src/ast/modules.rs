//! ES Module import/export declarations
//!
//! Contains all import and export declaration types, specifiers,
//! and TypeScript module reference types.

use crate::ast::AstView;
use tsv_lang::Span;

use super::{
    ClassDeclaration, ExprId, FunctionDeclaration, Identifier, Literal, Run, StmtId,
    TSDeclareFunction, TSEntityName, TSInterfaceDeclaration,
};

/// Export named declaration: `export const x = 1;`, `export { x }`, `export { x } from "y"`
#[derive(Debug, Clone, Copy)]
pub struct ExportNamedDeclaration {
    /// The declaration being exported (VariableDeclaration, FunctionDeclaration, ClassDeclaration)
    /// None when using specifiers
    pub declaration: Option<StmtId>,
    /// Export specifiers: `export { a, b as c }`
    pub specifiers: Run<ExportSpecifier>,
    /// Re-export source: `export { x } from "y"` or None for local exports
    pub source: Option<Literal>,
    /// Import attributes: `export { x } from "y" with { type: "json" }`.
    /// `None` = no `with` clause; `Some` of an empty run = empty `with {}` (preserved,
    /// matching acorn/prettier). Only a re-export (with `source`) can carry a
    /// clause (spec: `WithClause` attaches to `export ExportFromClause FromClause`).
    pub attributes: Option<Run<ImportAttribute>>,
    /// Export kind: "value" for regular exports, "type" for type-only exports
    pub export_kind: ExportKind,
}

/// Export kind for TypeScript type-only exports
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportKind {
    /// Regular value export: `export { x }`
    #[default]
    Value,
    /// Type-only export: `export type { X }`
    Type,
}

/// Export default declaration: `export default x`, `export default function() {}`
#[derive(Debug, Clone, Copy)]
pub struct ExportDefaultDeclaration {
    /// The expression or declaration being exported as default
    pub declaration: ExportDefaultValue,
}

/// Function declaration that may be ambient (TSDeclareFunction) or regular (FunctionDeclaration)
///
/// Used when parsing export function declarations which can be either
/// in ambient context (declare module) or regular context.
#[derive(Debug, Clone, Copy)]
pub enum ExportFunctionDeclaration {
    Declaration(FunctionDeclaration),
    Declare(TSDeclareFunction),
}

/// Value of export default - can be expression or declaration
#[derive(Debug, Clone, Copy)]
pub enum ExportDefaultValue {
    // Variants held inline by value: the enum lives only in an `ExportDefaultDeclaration`,
    // a row of its own payload store reached through an `ExportDefaultId`, so its width
    // sets nothing beside it; inlining the declaration variants avoids a store hop on the
    // format read path and matches `ExportFunctionDeclaration` (which holds the same
    // structs inline).
    Expression(ExprId),
    FunctionDeclaration(FunctionDeclaration),
    /// A bodiless function declaration: a `declare function`, an overload
    /// signature, or a bodiless signature inside a `declare namespace`.
    TSDeclareFunction(TSDeclareFunction),
    ClassDeclaration(ClassDeclaration),
    /// `export default interface Foo {}` (TypeScript)
    TSInterfaceDeclaration(TSInterfaceDeclaration),
}

impl ExportDefaultValue {
    /// The exported value's own span — where the `export default` keyword's gap ends,
    /// whichever form follows it.
    pub fn span(&self, view: AstView<'_>) -> Span {
        match self {
            ExportDefaultValue::Expression(expr) => view.expr(*expr).span(),
            ExportDefaultValue::FunctionDeclaration(func) => func.span,
            ExportDefaultValue::TSDeclareFunction(func) => func.span,
            ExportDefaultValue::ClassDeclaration(class) => class.span,
            ExportDefaultValue::TSInterfaceDeclaration(iface) => iface.span,
        }
    }
}

/// Export all declaration: `export * from "y"` or `export * as ns from "y"`
/// Also handles type-only: `export type * from "y"`
#[derive(Debug, Clone, Copy)]
pub struct ExportAllDeclaration {
    /// For `export * as ns from "y"`, the namespace binding name. Per ecma262
    /// `ModuleExportName : IdentifierName | StringLiteral`, so `export * as 'str' from`
    /// is also valid.
    pub exported: Option<ModuleExportName>,
    /// Module source
    pub source: Literal,
    /// Import attributes: `export * from "y" with { type: "json" }`.
    /// `None` = no `with` clause; `Some` of an empty run = empty `with {}`.
    pub attributes: Option<Run<ImportAttribute>>,
    /// Export kind: "value" or "type" (for `export type * from`)
    pub export_kind: ExportKind,
}

/// TypeScript export assignment: `export = value;`
/// CommonJS-style export for TypeScript modules
#[derive(Debug, Clone, Copy)]
pub struct TSExportAssignment {
    pub expression: ExprId,
}

/// TypeScript UMD namespace export: `export as namespace Foo;`
/// Declares a global (UMD) name a module is also available under; appears in
/// ambient `.d.ts` files.
#[derive(Debug, Clone, Copy)]
pub struct TSNamespaceExportDeclaration {
    /// The global namespace name
    pub id: Identifier,
}

/// Export specifier: `export { x }` or `export { x as y }` or `export { type x }`
#[derive(Debug, Clone, Copy)]
pub struct ExportSpecifier {
    /// Local name (what's exported from this module). A string in a re-export,
    /// e.g. `export { 'str' } from 'y'`.
    pub local: ModuleExportName,
    /// Exported name (what it's called externally, may be same as local)
    pub exported: ModuleExportName,
    /// Export kind for inline type modifier: `export { type A, b }`
    pub export_kind: ExportKind,
    pub span: Span,
}

/// Import kind: value import or type-only import
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportKind {
    #[default]
    Value,
    Type,
}

// The import-phase proposals' phase is the public `crate::ImportPhase` an import record
// carries: one type for the AST and the records. Neither proposal is in acorn yet, so
// parsing them is a deliberate divergence from the Svelte/acorn oracle — see
// `docs/conformance_svelte_ts.md` §Import-phase proposals.
pub use crate::imports::ImportPhase;

/// Import declaration: `import x from "y"`, `import { a, b } from "y"`, etc.
#[derive(Debug, Clone, Copy)]
pub struct ImportDeclaration {
    /// Import specifiers (default, named, or namespace)
    pub specifiers: Run<ImportSpecifier>,
    /// Module source (string literal)
    pub source: Literal,
    /// Import attributes: `import x from "y" with { type: "json" }`.
    /// `None` = no `with` clause; `Some` of an empty run = empty `with {}`.
    pub attributes: Option<Run<ImportAttribute>>,
    /// Import kind: "value" or "type" (for `import type { ... }`)
    pub import_kind: ImportKind,
    /// Import phase: `Source`/`Defer` for `import source …` / `import defer …`, `None`
    /// for an ordinary import.
    pub phase: Option<ImportPhase>,
}

/// Import specifier variants
#[derive(Debug, Clone, Copy)]
pub enum ImportSpecifier {
    /// Default import: `import x from "y"`
    Default(ImportDefaultSpecifier),
    /// Named import: `import { a, b as c } from "y"`
    Named(ImportNamedSpecifier),
    /// Namespace import: `import * as ns from "y"`
    Namespace(ImportNamespaceSpecifier),
}

/// Default import specifier: `import x from "y"`
#[derive(Debug, Clone, Copy)]
pub struct ImportDefaultSpecifier {
    /// Local binding name
    pub local: Identifier,
    pub span: Span,
}

/// Named import specifier: `import { a } from "y"` or `import { a as b } from "y"`
#[derive(Debug, Clone, Copy)]
pub struct ImportNamedSpecifier {
    /// Imported name (the name in the module). A string for arbitrary module
    /// namespace names, e.g. `import { 'str' as b } from 'y'`.
    pub imported: ModuleExportName,
    /// Local binding name (may be same as imported, or different for `as` renames).
    /// Always an identifier — a string imported name requires an `as` binding.
    pub local: Identifier,
    /// Import kind for inline type modifier: `import { type A, B } from "y"`
    pub import_kind: ImportKind,
    pub span: Span,
}

/// Namespace import specifier: `import * as ns from "y"`
#[derive(Debug, Clone, Copy)]
pub struct ImportNamespaceSpecifier {
    /// Local binding name
    pub local: Identifier,
    pub span: Span,
}

/// Import attribute: `{ type: "json" }` or `{ "resolution-mode": "import" }`
#[derive(Debug, Clone, Copy)]
pub struct ImportAttribute {
    pub key: ImportAttributeKey,
    pub value: Literal,
    pub span: Span,
}

/// Import attribute key: a bare identifier (`type`) or a string literal
/// (`"resolution-mode"`). Per ecma262 `AttributeKey : IdentifierName | StringLiteral`.
#[derive(Debug, Clone, Copy)]
pub enum ImportAttributeKey {
    Identifier(Identifier),
    Literal(Literal),
}

impl ImportAttributeKey {
    pub fn span(&self) -> Span {
        match self {
            ImportAttributeKey::Identifier(id) => id.span,
            ImportAttributeKey::Literal(lit) => lit.span,
        }
    }
}

/// Module export name: a bare identifier (`x`) or a string literal (`'str'`).
/// Per ecma262 `ModuleExportName : IdentifierName | StringLiteral` (ES2022
/// arbitrary module namespace names). Used for import/export specifier names
/// and the `export * as` namespace name. Mirrors `ImportAttributeKey`.
#[derive(Debug, Clone, Copy)]
pub enum ModuleExportName {
    Identifier(Identifier),
    Literal(Literal),
}

impl ModuleExportName {
    pub fn span(&self) -> Span {
        match self {
            ModuleExportName::Identifier(id) => id.span,
            ModuleExportName::Literal(lit) => lit.span,
        }
    }
}

/// TypeScript import equals declaration: `import x = require("y")` or `import x = A.B`
#[derive(Debug, Clone, Copy)]
pub struct TSImportEqualsDeclaration {
    /// The local binding name
    pub id: Identifier,
    /// The module reference (either external module or entity name)
    pub module_reference: TSModuleReference,
    /// Import kind: "value" or "type"
    pub import_kind: ImportKind,
    /// Whether this is an export: `export import x = require("y")`
    pub is_export: bool,
}

/// Module reference: either external module reference or entity name
#[derive(Debug, Clone, Copy)]
pub enum TSModuleReference {
    /// `require("module")`
    ExternalModuleReference(TSExternalModuleReference),
    /// `A.B.C` (entity name)
    EntityName(TSEntityName),
}

/// External module reference: `require("module")`
#[derive(Debug, Clone, Copy)]
pub struct TSExternalModuleReference {
    /// The module specifier (string literal)
    pub expression: Literal,
    pub span: Span,
}
